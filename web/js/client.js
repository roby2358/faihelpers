/**
 * The one WebSocket to the service. call(cmd, args) sends {id, cmd, args} and resolves with
 * the reply's result (rejects with its error); on(event, fn) subscribes to an event by name;
 * onConnect(fn) runs after every connect, the first and each reconnect, so a view can
 * fetch its state. A lost connection rejects the calls in flight and reconnects with backoff.
 */

const RECONNECT_DELAYS_MS = [500, 1000, 2000, 5000, 10000];

export class Client {
    constructor(url) {
        this.url = url;
        this.socket = null;
        this.nextId = 1;
        this.pending = new Map();
        this.subscribers = new Map();
        this.connectHandlers = [];
        this.failures = 0;
    }

    connect() {
        const socket = new WebSocket(this.url);
        this.socket = socket;
        socket.addEventListener('open', () => this.opened());
        socket.addEventListener('message', (e) => this.received(JSON.parse(e.data)));
        socket.addEventListener('close', () => this.closed());
    }

    call(cmd, args) {
        if (!this.socket || this.socket.readyState !== WebSocket.OPEN) {
            return Promise.reject(new Error('not connected to the service'));
        }
        const id = this.nextId++;
        return new Promise((resolve, reject) => {
            this.pending.set(id, { resolve, reject });
            this.socket.send(JSON.stringify({ id, cmd, args }));
        });
    }

    on(event, fn) {
        if (!this.subscribers.has(event)) this.subscribers.set(event, []);
        this.subscribers.get(event).push(fn);
    }

    onConnect(fn) {
        this.connectHandlers.push(fn);
    }

    opened() {
        this.failures = 0;
        for (const fn of this.connectHandlers) fn();
    }

    received(message) {
        if (message.event !== undefined) {
            for (const fn of this.subscribers.get(message.event) || []) fn(message);
            return;
        }
        const waiter = this.pending.get(message.id);
        if (!waiter) return;
        this.pending.delete(message.id);
        if (message.ok) waiter.resolve(message.result);
        else waiter.reject(new Error(message.error));
    }

    closed() {
        for (const waiter of this.pending.values()) waiter.reject(new Error('connection to the service lost'));
        this.pending.clear();
        const delay = RECONNECT_DELAYS_MS[Math.min(this.failures, RECONNECT_DELAYS_MS.length - 1)];
        this.failures++;
        for (const fn of this.subscribers.get('disconnected') || []) fn({ delay_ms: delay });
        setTimeout(() => this.connect(), delay);
    }
}
