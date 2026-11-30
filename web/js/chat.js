/**
 * The Chat tab: start a chat with a model, send, continue and stop, and show the transcript
 * and status the service sends. The run itself is on the server.
 */
import { showMessage, runCommand } from './message_bar.js';

const el = (id) => document.getElementById(id);

let client = null;
let working = false;
let lastRequest = null;

function updateStatusLine() {
    const state = working ? 'Working...' : 'Ready';
    const s = lastRequest;
    el('chat-status').textContent = s
        ? `${state} | reasoning: ${s.reasoning} | context length: ${s.context_length.toLocaleString()} | max tokens: ${s.max_tokens.toLocaleString()}`
        : state;
}

function setWorking(isWorking) {
    working = isWorking;
    el('chat-input').disabled = working;
    el('chat-send-btn').disabled = working;
    el('chat-continue-btn').disabled = working;
    el('chat-stop-btn').disabled = !working;
    updateStatusLine();
    if (!working) el('chat-input').focus();
}

function showTranscript(lines) {
    const area = el('chat-messages');
    area.value = lines.join('\n');
    area.scrollTop = area.scrollHeight;
}

function append(line) {
    const area = el('chat-messages');
    area.value = area.value ? `${area.value}\n${line}` : line;
    area.scrollTop = area.scrollHeight;
}

const turnLine = (role, text) => `\n${role}> ${text}`;

const run = (cmd, args) => runCommand(client, cmd, args);

function selectModel(model) {
    const select = el('chat-model');
    if (Array.from(select.options).some((o) => o.value === model)) select.value = model;
}

async function refetch() {
    const [status, transcript] = await Promise.all([run('chat.status', {}), run('chat.transcript', {})]);
    if (status === undefined || transcript === undefined) return;
    lastRequest = status.last_request;
    el('chat-container').style.display = status.model === null ? 'none' : 'flex';
    if (status.model !== null) selectModel(status.model);
    showTranscript(transcript.map((m) => turnLine(m.role, m.text)));
    setWorking(status.working);
}

async function startChat() {
    const model = el('chat-model').value;
    if ((await run('chat.start', { model })) === undefined) return;
    el('chat-container').style.display = 'flex';
    showTranscript([]);
    el('chat-input').focus();
    showMessage('Chat session started', 'success');
}

async function sendMessage() {
    const text = el('chat-input').value.trim();
    if (!text || working) return;
    if ((await run('chat.send', { text })) === undefined) return;
    el('chat-input').value = '';
}

export function initChat(theClient) {
    client = theClient;
    el('chat-start-btn').addEventListener('click', startChat);
    el('chat-send-btn').addEventListener('click', sendMessage);
    el('chat-continue-btn').addEventListener('click', () => run('chat.continue', {}));
    el('chat-stop-btn').addEventListener('click', () => run('chat.stop', {}));
    el('chat-input').addEventListener('keydown', (e) => {
        if (e.key === 'Enter' && !e.shiftKey) sendMessage();
    });
    client.on('chat_turn', (e) => append(turnLine(e.role, e.text)));
    client.on('chat_error', (e) => {
        append(`error> ${e.message}`);
        showMessage(`Error: ${e.message}`, 'error');
    });
    client.on('chat_status', (e) => {
        if (e.context_length !== null) {
            lastRequest = { context_length: e.context_length, max_tokens: e.max_tokens, reasoning: e.reasoning };
        }
        setWorking(e.working);
    });
    client.on('roots_changed', refetch);
    client.onConnect(refetch);
    setWorking(false);
}
