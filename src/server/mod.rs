//! The service: one process that owns the store, at most one harness run, at most one chat
//! run, the focus registry, the recent log lines and the connected clients. HTTP serves the
//! web UI's static files at /; everything else goes over the WebSocket at /ws. Only requests
//! from the service's own page are answered.

pub mod config;
pub mod protocol;
mod chat_run;
mod dispatch;

use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Request, State};
use axum::http::{header, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tower_http::services::ServeDir;

use crate::agent_loop::RequestStats;
use crate::clock::Clock;
use crate::commands::Memory;
use crate::model::ModelSource;
use crate::store::{Change, Store};
use crate::supervisor::{HarnessEvent, Reporter, Supervisor};
use chat_run::ChatBoard;
use dispatch::Handler;
use protocol::{error_text, Event, Source};

pub use chat_run::{CHAT_ID, CHAT_LABEL_LENGTH, CONTINUE_MESSAGE};
pub use config::Config;

/// The connected clients, each by the channel its socket writer drains.
#[derive(Default)]
struct Hub {
    clients: Mutex<Vec<mpsc::UnboundedSender<String>>>,
}

impl Hub {
    fn clients(&self) -> MutexGuard<'_, Vec<mpsc::UnboundedSender<String>>> {
        self.clients.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn join(&self, client: mpsc::UnboundedSender<String>) {
        self.clients().push(client);
    }

    /// Sends to every client still connected, dropping the ones that are gone.
    fn broadcast(&self, text: &str) {
        self.clients().retain(|client| client.send(text.to_string()).is_ok());
    }

    fn count(&self) -> usize {
        let mut clients = self.clients();
        clients.retain(|client| !client.is_closed());
        clients.len()
    }
}

pub struct Server<S: ModelSource> {
    memory: Arc<Mutex<Memory>>,
    supervisor: Supervisor<S>,
    chat: Arc<Mutex<ChatBoard>>,
    /// The stats of the latest chat model request, kept by the event forwarder.
    last_request: Arc<Mutex<Option<RequestStats>>>,
    events: mpsc::UnboundedSender<Event>,
    hub: Arc<Hub>,
    /// The harness and chat run tasks, for shutdown to wait on.
    runs: Mutex<Vec<JoinHandle<()>>>,
    commands: HashMap<&'static str, Handler<S>>,
    shutdown: CancellationToken,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn change_event(change: Change) -> Event {
    match change {
        Change::Docmem { root, node } => Event::DocmemChanged { root, node },
        Change::Roots => Event::RootsChanged,
    }
}

fn harness_event(event: HarnessEvent) -> Event {
    match event {
        HarnessEvent::Status(status) => Event::Harness(status),
        HarnessEvent::Log(line) => Event::Log(line),
        HarnessEvent::RetryWait { message, delay } => {
            Event::RetryWait { source: Source::Harness, message, delay_ms: delay.as_millis() as u64 }
        }
    }
}

/// Broadcasts each event in order. A chat status with stats records them as the latest; one
/// without is sent with the latest, so a status reads the stats of every request before it.
async fn forward(mut events: mpsc::UnboundedReceiver<Event>, hub: Arc<Hub>, last_request: Arc<Mutex<Option<RequestStats>>>) {
    while let Some(event) = events.recv().await {
        let event = match event {
            Event::ChatStatus { working, stats: Some(stats) } => {
                *lock(&last_request) = Some(stats);
                Event::ChatStatus { working, stats: Some(stats) }
            }
            Event::ChatStatus { working, stats: None } => Event::ChatStatus { working, stats: *lock(&last_request) },
            other => other,
        };
        hub.broadcast(&event.to_json().to_string());
    }
}

impl<S: ModelSource> Server<S> {
    /// The server over an opened store. Every store write, harness report and chat turn is
    /// forwarded into one channel; a task on the current runtime broadcasts it.
    pub fn new(mut store: Store, source: S, log_clock: Box<dyn Clock>) -> Arc<Server<S>> {
        let (events, receiver) = mpsc::unbounded_channel();
        let sink = events.clone();
        store.observe(Box::new(move |change| {
            let _ = sink.send(change_event(change));
        }));
        let memory = Arc::new(Mutex::new(Memory::new(store)));
        let sink = events.clone();
        let reporter: Reporter = Arc::new(move |event| {
            let _ = sink.send(harness_event(event));
        });
        let supervisor = Supervisor::new(memory.clone(), source, log_clock, reporter);
        let hub = Arc::new(Hub::default());
        let last_request = Arc::new(Mutex::new(None));
        tokio::spawn(forward(receiver, hub.clone(), last_request.clone()));
        Arc::new(Server {
            memory,
            supervisor,
            chat: Arc::new(Mutex::new(ChatBoard::new())),
            last_request,
            events,
            hub,
            runs: Mutex::new(Vec::new()),
            commands: dispatch::table(),
            shutdown: CancellationToken::new(),
        })
    }

    pub fn memory(&self) -> &Arc<Mutex<Memory>> {
        &self.memory
    }

    pub fn supervisor(&self) -> &Supervisor<S> {
        &self.supervisor
    }

    /// Clients connected now.
    pub fn client_count(&self) -> usize {
        self.hub.count()
    }

    fn lock_memory(&self) -> MutexGuard<'_, Memory> {
        lock(&self.memory)
    }

    fn emit(&self, event: Event) {
        let _ = self.events.send(event);
    }

    /// Keeps a run's task so that shutdown can wait for it.
    fn keep_run(&self, run: JoinHandle<()>) {
        let mut runs = lock(&self.runs);
        runs.retain(|r| !r.is_finished());
        runs.push(run);
    }

    /// Runs one command from the table. Store work is synchronous, so callers run this off
    /// the async workers.
    pub fn dispatch(&self, cmd: &str, args: Value) -> Result<Value, String> {
        let handler = self.commands.get(cmd).ok_or_else(|| format!("unknown command: {cmd}"))?;
        handler(self, args)
    }

    /// One client message in, its one reply out.
    pub async fn handle(self: &Arc<Self>, text: String) -> String {
        let request = match protocol::parse_request(&text) {
            Ok(request) => request,
            Err((id, error)) => return protocol::reply(id, Err(error)),
        };
        let server = self.clone();
        let (cmd, args) = (request.cmd, request.args);
        let outcome = tokio::task::spawn_blocking(move || server.dispatch(&cmd, args))
            .await
            .unwrap_or_else(|e| Err(format!("internal error: {e}")));
        protocol::reply(request.id, outcome)
    }

    /// Cancels any run and waits for it to unwind; a task run ends as aborted.
    pub async fn stop_runs(&self) {
        self.supervisor.stop();
        let _ = self.chat_stop();
        let runs: Vec<JoinHandle<()>> = lock(&self.runs).drain(..).collect();
        for run in runs {
            let _ = run.await;
        }
    }
}

/// Listens on the loopback address only.
pub async fn bind(port: u16) -> Result<TcpListener, String> {
    TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await.map_err(|e| format!("cannot listen on 127.0.0.1:{port}: {e}"))
}

/// The static files at / and the socket at /ws, answering only requests that name this
/// service's own address as Host and, on /ws, as Origin when they send one.
pub fn router<S: ModelSource>(server: Arc<Server<S>>, web_dir: PathBuf, port: u16) -> Router {
    let own = Arc::new(OwnAddress::new(port));
    Router::new()
        .route("/ws", get(upgrade::<S>))
        .fallback_service(ServeDir::new(web_dir))
        .layer(middleware::from_fn(move |request: Request, next: Next| own_page_only(own.clone(), request, next)))
        .with_state(server)
}

/// The two names the service's own page is reached by, as Host values and as Origin values.
struct OwnAddress {
    hosts: [String; 2],
    origins: [String; 2],
}

impl OwnAddress {
    fn new(port: u16) -> OwnAddress {
        let hosts = [format!("127.0.0.1:{port}"), format!("localhost:{port}")];
        let origins = hosts.clone().map(|host| format!("http://{host}"));
        OwnAddress { hosts, origins }
    }

    fn allows(&self, request: &Request) -> bool {
        let header = |name| request.headers().get(name);
        let is_one_of = |value: &header::HeaderValue, allowed: &[String; 2]| allowed.iter().any(|a| value.as_bytes() == a.as_bytes());
        let host_ok = header(header::HOST).is_some_and(|host| is_one_of(host, &self.hosts));
        let origin_ok = request.uri().path() != "/ws" || header(header::ORIGIN).is_none_or(|origin| is_one_of(origin, &self.origins));
        host_ok && origin_ok
    }
}

/// 403 for a Host that is not this service's, and for an Origin on /ws that is not its own
/// page; no Origin means a client that is not a browser page.
async fn own_page_only(own: Arc<OwnAddress>, request: Request, next: Next) -> Response {
    if own.allows(&request) {
        return next.run(request).await;
    }
    (StatusCode::FORBIDDEN, "forbidden").into_response()
}

async fn upgrade<S: ModelSource>(socket: WebSocketUpgrade, State(server): State<Arc<Server<S>>>) -> Response {
    socket.on_upgrade(move |socket| connection(server, socket))
}

/// One client: replies and events go out through one channel; messages are handled in
/// order. Closing the socket ends only this; runs belong to the server.
async fn connection<S: ModelSource>(server: Arc<Server<S>>, socket: WebSocket) {
    let (mut outgoing, mut incoming) = socket.split();
    let (sender, mut queue) = mpsc::unbounded_channel::<String>();
    server.hub.join(sender.clone());
    let writer = tokio::spawn(async move {
        while let Some(text) = queue.recv().await {
            if outgoing.send(Message::Text(text.into())).await.is_err() {
                break;
            }
        }
    });
    loop {
        let message = tokio::select! {
            _ = server.shutdown.cancelled() => break,
            message = incoming.next() => message,
        };
        let reply = match message {
            Some(Ok(Message::Text(text))) => server.handle(text.to_string()).await,
            Some(Ok(Message::Binary(_))) => protocol::reply(Value::Null, Err("messages must be text".to_string())),
            Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
            Some(Ok(_)) => continue,
        };
        if sender.send(reply).is_err() {
            break;
        }
    }
    writer.abort();
}

/// A started server: its address, its state, and the task serving it.
pub struct Running<S: ModelSource> {
    pub addr: SocketAddr,
    pub server: Arc<Server<S>>,
    serve: JoinHandle<()>,
}

/// Process start after the store is opened: seed, listen on 127.0.0.1:<port> (0 picks a
/// free port), serve. No run is started.
pub async fn launch<S: ModelSource>(
    mut store: Store,
    source: S,
    log_clock: Box<dyn Clock>,
    web_dir: PathBuf,
    port: u16,
) -> Result<Running<S>, String> {
    store.seed().map_err(error_text)?;
    let listener = bind(port).await?;
    let addr = listener.local_addr().map_err(error_text)?;
    let server = Server::new(store, source, log_clock);
    let app = router(server.clone(), web_dir, addr.port());
    let shutdown = server.shutdown.clone();
    let serve = tokio::spawn(async move {
        let serving = axum::serve(listener, app).with_graceful_shutdown(async move { shutdown.cancelled().await });
        if let Err(error) = serving.await {
            eprintln!("server error: {error}");
        }
    });
    Ok(Running { addr, server, serve })
}

impl<S: ModelSource> Running<S> {
    /// Closes every socket, stops serving, then cancels any run and waits for it.
    pub async fn shutdown(self) {
        self.server.shutdown.cancel();
        let _ = self.serve.await;
        self.server.stop_runs().await;
    }
}
