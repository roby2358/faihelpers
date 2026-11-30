/**
 * The Tasks tab: pick or create a task docmem, start and stop the harness, add and hand-edit
 * tasks, and show the tree, the harness status and the log the service sends. Every action
 * is one command; the service decides what is legal.
 */
import { showMessage, runCommand } from './message_bar.js';

const TASK_LIST_TYPE = 'task_list';
const TEXT_PREVIEW = 160;

const el = (id) => document.getElementById(id);

let client = null;
let selectedRootId = null;
let selectedNodeId = null;
let harness = { state: 'stopped', root: null, current: null, budget: null, spent: 0 };
let nodes = [];
const expandedSummaries = new Set();
// Tree fetches: one in flight at a time; a change during one asks for one more.
let treeFetching = false;
let treeStale = false;

const run = (cmd, args) => runCommand(client, cmd, args);

// Log

function logText(line) {
    return `${new Date(line.at).toLocaleTimeString()} ${line.line}\n`;
}

function appendLog(line) {
    const pre = el('tasks-log');
    pre.textContent += logText(line);
    pre.scrollTop = pre.scrollHeight;
}

async function fetchLog() {
    const lines = await run('tasks.log', {});
    if (lines === undefined) return;
    const pre = el('tasks-log');
    pre.textContent = lines.map(logText).join('');
    pre.scrollTop = pre.scrollHeight;
}

// Root selection

async function fetchRoots() {
    const roots = await run('roots.list', {});
    if (roots === undefined) return;
    const taskRoots = roots.filter((r) => r.context_type === TASK_LIST_TYPE);
    const select = el('tasks-root-select');
    select.innerHTML = '';
    for (const r of taskRoots) {
        const option = document.createElement('option');
        option.value = r.id;
        option.textContent = `${r.id} (${r.context_name})`;
        select.appendChild(option);
    }
    if (!taskRoots.some((r) => r.id === selectedRootId)) {
        selectedRootId = taskRoots[0]?.id || null;
        nodes = [];
    }
    if (selectedRootId) select.value = selectedRootId;
}

// Status

function renderStatus() {
    const s = harness;
    const where = s.root ? ` ${s.root}` : '';
    const current = s.current ? ` (${s.current})` : '';
    const limit = s.budget === null ? '' : ` / ${s.budget.toLocaleString()}`;
    el('tasks-status').textContent = `${s.state}${where}${current} | ${s.spent.toLocaleString()}${limit} tokens`;
    el('tasks-start-btn').disabled = s.state === 'started';
    el('tasks-stop-btn').disabled = s.state === 'stopped';
}

function setHarness(status) {
    harness = { state: status.state, root: status.root, current: status.current, budget: status.budget, spent: status.spent };
    renderStatus();
    renderTree();
}

async function fetchStatus() {
    const status = await run('tasks.status', {});
    if (status !== undefined) setHarness(status);
}

// Tree

async function fetchTree() {
    if (treeFetching) {
        treeStale = true;
        return;
    }
    treeFetching = true;
    do {
        treeStale = false;
        const root = selectedRootId;
        const fetched = root ? await run('tree.get', { root }) : [];
        if (root === selectedRootId && fetched !== undefined) nodes = fetched;
    } while (treeStale);
    treeFetching = false;
    renderTree();
}

function shorten(text, max) {
    const oneLine = text.replace(/\s+/g, ' ').trim();
    return oneLine.length > max ? oneLine.slice(0, max - 1) + '…' : oneLine;
}

function button(label, title, onClick) {
    const b = document.createElement('button');
    b.className = 'btn';
    b.textContent = label;
    b.title = title;
    b.addEventListener('click', (e) => { e.stopPropagation(); onClick(); });
    return b;
}

/** The rows to show: preorder with depth, nothing beneath a collapsed summary, no root. */
function visibleRows() {
    const byId = new Map(nodes.map((n) => [n.id, n]));
    const depth = new Map();
    const hidden = new Set();
    const rows = [];
    for (const node of nodes) {
        if (node.parent_id === null) {
            depth.set(node.id, -1);
            continue;
        }
        depth.set(node.id, depth.get(node.parent_id) + 1);
        const parent = byId.get(node.parent_id);
        const collapsed = parent.context_type === 'summary' && !expandedSummaries.has(parent.id);
        if (hidden.has(parent.id) || collapsed) {
            hidden.add(node.id);
            continue;
        }
        rows.push({ node, depth: depth.get(node.id) });
    }
    return rows;
}

function renderTree() {
    const container = el('tasks-tree');
    if (!selectedRootId) {
        container.innerHTML = '<div class="empty-state">Create or select a task docmem</div>';
        return;
    }
    container.innerHTML = '';
    for (const { node, depth } of visibleRows()) container.appendChild(renderRow(node, depth));
}

function summaryRow(row, stateEl, textEl, node) {
    row.classList.add('summary', node.context_value);
    const open = expandedSummaries.has(node.id);
    stateEl.textContent = `${open ? '▾' : '▸'} ${node.id} ${node.context_value}`;
    textEl.textContent = shorten(node.text || '(no summary)', TEXT_PREVIEW);
    row.addEventListener('click', () => {
        if (open) expandedSummaries.delete(node.id); else expandedSummaries.add(node.id);
        renderTree();
    });
}

function taskRow(row, stateEl, textEl, actions, node) {
    const lens = node.context_name ? ` lens=${node.context_name}` : '';
    stateEl.textContent = `${node.id}${lens}`;
    textEl.textContent = shorten(node.text, TEXT_PREVIEW);
    row.addEventListener('click', () => { selectedNodeId = node.id; renderTree(); });
    actions.append(
        button('edit', 'Edit instruction and state block', () => editTask(node)),
        button('↑', 'Move before previous sibling', () => run('tasks.move', { id: node.id, direction: 'up' })),
        button('↓', 'Move after next sibling', () => run('tasks.move', { id: node.id, direction: 'down' })),
        button('requeue', 'Set status=queued', () => run('tasks.requeue', { id: node.id })),
        button('✕', 'Delete task and subtree', () => deleteTask(node))
    );
}

function otherRow(stateEl, textEl, node) {
    stateEl.textContent = `${node.id} ${node.context_type}:${node.context_name}:${node.context_value}`;
    textEl.textContent = shorten(node.text || '', TEXT_PREVIEW);
}

function renderRow(node, depth) {
    const row = document.createElement('div');
    row.className = 'task-row';
    row.dataset.id = node.id;
    row.style.paddingLeft = `${0.5 + depth * 1.5}rem`;
    if (node.id === selectedNodeId) row.classList.add('selected');
    if (harness.current === node.id) row.classList.add('running');

    const stateEl = document.createElement('span');
    stateEl.className = 'task-row-state';
    const textEl = document.createElement('span');
    textEl.className = 'task-row-text';
    const actions = document.createElement('span');
    actions.className = 'task-row-actions';

    if (node.context_type === 'summary') summaryRow(row, stateEl, textEl, node);
    else if (node.context_type === 'task') taskRow(row, stateEl, textEl, actions, node);
    else otherRow(stateEl, textEl, node);

    row.append(stateEl, textEl, actions);
    return row;
}

// Actions

async function editTask(node) {
    const edited = window.prompt('Task text (state block first):', node.text);
    if (edited === null) return;
    await run('tasks.edit', { id: node.id, text: edited });
}

async function deleteTask(node) {
    if (!window.confirm(`Delete task ${node.id} and everything beneath it?`)) return;
    if ((await run('tasks.delete', { id: node.id })) === undefined) return;
    if (selectedNodeId === node.id) selectedNodeId = null;
}

async function addTask() {
    if (!selectedRootId) {
        showMessage('Create or select a task docmem first', 'error');
        return;
    }
    const text = el('tasks-new-text').value.trim();
    const lens = el('tasks-new-lens').value.trim();
    const node = await run('tasks.add', { root: selectedRootId, text, lens });
    if (node === undefined) return;
    el('tasks-new-text').value = '';
    showMessage(`Added task ${node.id}`, 'success');
}

/** Blank means no budget; anything else must be a positive whole number. */
function readBudget() {
    const raw = el('tasks-budget').value.trim();
    if (!raw) return { ok: true, budget: null };
    const budget = Number(raw);
    if (!Number.isInteger(budget) || budget <= 0) return { ok: false, budget: null };
    return { ok: true, budget };
}

async function startHarness() {
    if (!selectedRootId) {
        showMessage('Create or select a task docmem first', 'error');
        return;
    }
    const { ok, budget } = readBudget();
    if (!ok) {
        showMessage('Token budget must be a positive whole number', 'error');
        return;
    }
    const model = el('chat-model').value;
    await run('tasks.start', { root: selectedRootId, model, budget });
}

async function createRoot() {
    const id = el('tasks-new-root').value.trim();
    if (!id) return;
    if ((await run('tasks.create', { id })) === undefined) return;
    el('tasks-new-root').value = '';
    selectedRootId = id;
    await refresh();
    showMessage(`Created task docmem ${id}`, 'success');
}

async function refresh() {
    await fetchRoots();
    await Promise.all([fetchStatus(), fetchTree()]);
}

export function initTasks(theClient) {
    client = theClient;
    el('tasks-root-select').addEventListener('change', async (e) => {
        selectedRootId = e.target.value;
        selectedNodeId = null;
        nodes = [];
        await fetchTree();
    });
    el('tasks-create-root-btn').addEventListener('click', createRoot);
    el('tasks-start-btn').addEventListener('click', startHarness);
    el('tasks-stop-btn').addEventListener('click', () => run('tasks.stop', {}));
    el('tasks-refresh-btn').addEventListener('click', refresh);
    el('tasks-add-btn').addEventListener('click', addTask);
    client.on('roots_changed', () => fetchRoots().then(fetchTree));
    client.on('docmem_changed', (e) => { if (e.root === selectedRootId) fetchTree(); });
    client.on('harness', setHarness);
    client.on('log', appendLog);
    client.onConnect(() => Promise.all([refresh(), fetchLog()]));
    renderStatus();
    renderTree();
}
