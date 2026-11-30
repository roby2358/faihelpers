//! R-135 Own page only: /ws and the static files answer only the service's own address; a
//! Config shows no key in Debug output.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use std::path::PathBuf;

use common::server::*;
use faihelpers::server::Config;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// The status code of a GET with exactly these headers, over a plain connection.
async fn status(addr: std::net::SocketAddr, path: &str, host: &str, origin: Option<&str>) -> u16 {
    let mut request = format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n");
    if let Some(origin) = origin {
        request.push_str(&format!("Origin: {origin}\r\n"));
    }
    request.push_str("\r\n");
    let mut stream = TcpStream::connect(addr).await.expect("connect");
    stream.write_all(request.as_bytes()).await.expect("send");
    let mut buffer = [0u8; 12];
    within(stream.read_exact(&mut buffer)).await.expect("read the status line");
    std::str::from_utf8(&buffer[9..12]).unwrap().parse().unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_the_services_own_origin_and_host_are_accepted() {
    let live = live(vec![]).await;
    let port = live.addr.port();
    let own = format!("127.0.0.1:{port}");
    let named = format!("localhost:{port}");

    // No Origin: a script or test client.
    assert_eq!(status(live.addr, "/ws", &own, None).await, 101);
    // The service's own page, by either host name.
    assert_eq!(status(live.addr, "/ws", &own, Some(&format!("http://{own}"))).await, 101);
    assert_eq!(status(live.addr, "/ws", &named, Some(&format!("http://{named}"))).await, 101);
    // Another site, another port, and the opaque origin.
    assert_eq!(status(live.addr, "/ws", &own, Some("http://evil.example")).await, 403);
    assert_eq!(status(live.addr, "/ws", &own, Some(&format!("http://127.0.0.1:{}", port + 1))).await, 403);
    assert_eq!(status(live.addr, "/ws", &own, Some("null")).await, 403);
    // A rebinding page: right address, wrong Host, on the socket and on a static file.
    assert_eq!(status(live.addr, "/ws", "evil.example", None).await, 403);
    assert_eq!(status(live.addr, "/", "evil.example", None).await, 403);
    assert_eq!(status(live.addr, "/", &own, None).await, 200);
    live.shutdown().await;
}

#[test]
fn config_debug_never_shows_the_key() {
    let mut config = Config { db: PathBuf::from("x.db"), port: 8137, api_key: Some("sk-secret-key-text".to_string()) };
    let shown = format!("{config:?}");
    assert!(!shown.contains("sk-secret-key-text"), "key in {shown}");
    assert!(shown.contains("<set>"), "{shown}");
    config.api_key = None;
    assert!(format!("{config:?}").contains("<unset>"));
}
