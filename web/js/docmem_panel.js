/**
 * The Docmem tab: the list of roots, the loaded docmem's tree with expand and collapse, and
 * one form per node operation. Each form is one command; the tree redraws from the
 * docmem_changed events the service sends for the loaded docmem.
 */
import { showMessage, runCommand } from './message_bar.js';
import { el, coalesce, contextString } from './dom.js';

let client = null;
let currentRootId = null;
let nodes = [];
const collapsed = new Set();

const run = (cmd, args) => runCommand(client, cmd, args);

const val = (id) => el(id).value.trim();

const context = (prefix) => ({
    context_type: val(`${prefix}-context-type`),
    context_name: val(`${prefix}-context-name`),
    context_value: val(`${prefix}-context-value`),
});

const relocation = (prefix) => ({ mode: el(`${prefix}-mode`).value, id: val(`${prefix}-node-id`), target: val(`${prefix}-target-id`) });

const insertion = (mode, anchorId, prefix) => ({ mode, anchor: val(anchorId), ...context(prefix), text: val(`${prefix}-content`) });

// The operation forms: the button, the command it sends with the form's fields, and the
// message for the node the command returns.
const FORMS = [
    { button: 'append-btn', cmd: 'node.create', args: () => insertion('append-child', 'append-parent-id', 'append'), done: (n) => `Node created: ${n.id}` },
    { button: 'insert-before-btn', cmd: 'node.create', args: () => insertion('before', 'insert-before-node-id', 'insert-before'), done: (n) => `Node inserted before: ${n.id}` },
    { button: 'insert-after-btn', cmd: 'node.create', args: () => insertion('after', 'insert-after-node-id', 'insert-after'), done: (n) => `Node inserted after: ${n.id}` },
    { button: 'update-btn', cmd: 'node.update_content', args: () => ({ id: val('update-node-id'), text: val('update-content') }), done: (n) => `Node updated: ${n.id}` },
    { button: 'update-context-btn', cmd: 'node.update_context', args: () => ({ id: val('update-context-node-id'), ...context('update-context') }), done: (n) => `Context updated: ${n.id}` },
    { button: 'move-btn', cmd: 'node.move', args: () => relocation('move'), done: (n) => `Node moved: ${n.id}` },
    { button: 'copy-btn', cmd: 'node.copy', args: () => relocation('copy'), done: (n) => `Node copied: ${n.id}` },
    {
        button: 'summary-btn',
        cmd: 'node.add_summary',
        args: () => ({ ...context('summary'), text: val('summary-content'), start: val('summary-start-node-id'), end: val('summary-end-node-id') }),
        done: (n) => `Summary created: ${n.id}`,
    },
];

async function submit(form) {
    const node = await run(form.cmd, form.args());
    if (node !== undefined) showMessage(form.done(node), 'success');
}

function setValue(id, value) {
    el(id).value = value;
}

function scrollTo(id) {
    el(id).scrollIntoView({ behavior: 'smooth', block: 'center' });
}

function copyNodeId(id) {
    navigator.clipboard.writeText(id).then(
        () => showMessage('Node ID copied to clipboard', 'success'),
        (error) => showMessage(`Could not copy the node id: ${error.message}`, 'error')
    );
}

function span(className, text) {
    const s = document.createElement('span');
    s.className = className;
    s.textContent = text;
    return s;
}

function div(className, text) {
    const d = document.createElement('div');
    d.className = className;
    d.textContent = text;
    return d;
}

// Roots list

function rootEntry(root) {
    const entry = document.createElement('div');
    entry.className = 'found-node';
    const id = span('node-id-copy', root.id);
    id.dataset.nodeId = root.id;
    id.style.cssText = 'color: #0066cc; cursor: pointer; text-decoration: underline;';
    id.addEventListener('click', () => {
        loadDocmem(root.id);
        showMessage(`Docmem loaded: ${root.id}`, 'success');
    });
    const strong = document.createElement('strong');
    strong.textContent = 'Root Node:';
    entry.append(
        strong, document.createElement('br'),
        'ID: ', id, document.createElement('br'),
        `Content: ${root.text || '(empty)'}`, document.createElement('br'),
        `Tokens: ${root.token_count}`, document.createElement('br'),
        `Order: ${root.order.toFixed(3)}`, document.createElement('br'),
        `Created: ${root.created_at}`, document.createElement('br'),
        `Context: ${contextString(root)}`
    );
    return entry;
}

async function fetchRoots() {
    const roots = await run('roots.list', {});
    if (roots === undefined) return;
    const list = el('roots-list');
    list.innerHTML = '';
    if (roots.length === 0) list.textContent = 'No root nodes found';
    roots.forEach((root, i) => {
        if (i > 0) {
            const hr = document.createElement('hr');
            hr.style.margin = '0.5rem 0';
            list.appendChild(hr);
        }
        list.appendChild(rootEntry(root));
    });
    if (currentRootId && !roots.some((r) => r.id === currentRootId)) unloadDocmem();
}

// Tree

const fetchTree = coalesce(async () => {
    const root = currentRootId;
    if (!root) return;
    const fetched = await run('tree.get', { root });
    if (fetched === undefined || root !== currentRootId) return;
    nodes = fetched;
    renderTree();
});

/** Children by parent id, in the preorder the server sent. */
function childrenByParent() {
    const children = new Map();
    for (const node of nodes) {
        if (!children.has(node.parent_id)) children.set(node.parent_id, []);
        children.get(node.parent_id).push(node);
    }
    return children;
}

function actionButton(label, title, className, onClick) {
    const b = document.createElement('button');
    b.className = className;
    b.textContent = label;
    b.title = title;
    b.addEventListener('click', (e) => { e.stopPropagation(); onClick(); });
    return b;
}

function treeHeader(node, hasChildren, open) {
    const header = document.createElement('div');
    header.className = 'docmem-node-header';
    header.dataset.nodeId = node.id;
    const icon = span('docmem-expand-icon', hasChildren ? (open ? '▼' : '▶') : ' ');
    const type = span('docmem-node-type', `${contextString(node)} (`);
    const id = span('node-id-copy', node.id);
    id.dataset.nodeId = node.id;
    id.style.cssText = 'cursor: pointer; text-decoration: underline;';
    id.addEventListener('click', (e) => { e.stopPropagation(); copyNodeId(node.id); });
    type.append(id, ')');
    header.append(
        icon, type,
        span('docmem-node-meta', `(tokens: ${node.token_count}, order: ${node.order.toFixed(3)})`),
        actionButton('+', 'Append child', 'node-action-btn', () => fillAppend(node)),
        actionButton('✎', 'Update content and context', 'node-action-btn', () => fillUpdate(node)),
        actionButton('X', 'Delete node', 'node-action-btn delete-btn', () => deleteNode(node))
    );
    if (hasChildren) {
        header.addEventListener('click', () => {
            if (open) collapsed.add(node.id); else collapsed.delete(node.id);
            renderTree();
        });
    }
    return header;
}

function treeNode(node, children) {
    const kids = children.get(node.id) || [];
    const open = !collapsed.has(node.id);
    const element = document.createElement('div');
    element.className = `docmem-node ${node.context_type}`;
    element.id = `docmem-node-${node.id}`;
    element.appendChild(treeHeader(node, kids.length > 0, open));
    if (node.text) element.appendChild(div('docmem-node-text', node.text));
    if (kids.length > 0 && open) {
        const box = document.createElement('div');
        box.className = 'docmem-node-children';
        box.dataset.parentId = node.id;
        for (const kid of kids) box.appendChild(treeNode(kid, children));
        element.appendChild(box);
    }
    return element;
}

function renderTree() {
    const container = el('docmem-tree');
    container.innerHTML = '';
    const children = childrenByParent();
    for (const root of children.get(null) || []) container.appendChild(treeNode(root, children));
}

// Node actions from the tree

function fillAppend(node) {
    setValue('append-parent-id', node.id);
    scrollTo('append-parent-id');
}

function fillUpdate(node) {
    setValue('update-node-id', node.id);
    setValue('update-content', node.text);
    setValue('update-context-node-id', node.id);
    setValue('update-context-context-type', node.context_type);
    setValue('update-context-context-name', node.context_name);
    setValue('update-context-context-value', node.context_value);
    scrollTo('update-node-id');
}

async function deleteNode(node) {
    if (node.parent_id === null) {
        showMessage('Cannot delete root node', 'error');
        return;
    }
    if (!window.confirm(`Are you sure you want to delete node ${node.id}? This will also delete all its children.`)) return;
    if ((await run('node.delete', { id: node.id })) !== undefined) showMessage(`Node deleted: ${node.id}`, 'success');
}

// Find, expand and serialize

async function findNode() {
    const id = val('find-node-id');
    const node = await run('node.get', { id });
    if (node === undefined) return;
    const result = el('find-result');
    result.innerHTML = '';
    if (node === null) {
        showMessage(`Node not found: ${id}`, 'error');
        return;
    }
    const found = div('found-node', '');
    found.append(
        div('docmem-node-type', `${contextString(node)} (${node.id})`),
        div('docmem-node-meta', `parent: ${node.parent_id ?? '(root)'} | tokens: ${node.token_count} | order: ${node.order.toFixed(3)} | readonly: ${node.readonly}`),
        div('docmem-node-text', node.text)
    );
    result.appendChild(found);
    const inTree = el(`docmem-node-${node.id}`);
    if (inTree) inTree.scrollIntoView({ behavior: 'smooth', block: 'center' });
}

function renderExpanded(shownNodes) {
    const container = el('expanded-content');
    container.style.display = 'block';
    const heading = document.createElement('h3');
    heading.textContent = `Expanded Content (${shownNodes.length} nodes)`;
    const list = document.createElement('div');
    list.id = 'expanded-nodes';
    for (const node of shownNodes) {
        const item = div('expanded-node', '');
        item.append(
            div('docmem-node-type', contextString(node)),
            div('docmem-node-text', node.text),
            div('docmem-node-meta', `Tokens: ${node.token_count} | Order: ${node.order.toFixed(3)}`)
        );
        list.appendChild(item);
    }
    container.replaceChildren(heading, list);
}

async function expandDocmem() {
    const maxTokens = Number(el('expand-token-limit').value);
    if (!Number.isInteger(maxTokens) || maxTokens < 1) {
        showMessage('Please enter a valid token limit', 'error');
        return;
    }
    const result = await run('docmem.expand', { id: currentRootId, max_tokens: maxTokens });
    if (result !== undefined) renderExpanded(result.nodes);
}

async function serializeDocmem() {
    const all = await run('tree.get', { root: currentRootId });
    if (all !== undefined) renderExpanded(all);
}

// Loading

function showLoaded(loaded) {
    el('docmem-loaded').style.display = loaded ? 'block' : 'none';
    el('docmem-none').style.display = loaded ? 'none' : 'block';
}

/** Shows the docmem with this root id in the tab. */
export function loadDocmem(rootId) {
    currentRootId = rootId;
    nodes = [];
    collapsed.clear();
    setValue('docmem-id-input', rootId);
    el('expanded-content').style.display = 'none';
    el('find-result').innerHTML = '';
    showLoaded(true);
    renderTree();
    fetchTree();
}

function unloadDocmem() {
    currentRootId = null;
    nodes = [];
    showLoaded(false);
    renderTree();
}

async function createDocmem() {
    const id = val('docmem-id-input') || `docmem_${Date.now()}`;
    if ((await run('docmem.create', { id })) === undefined) return;
    loadDocmem(id);
    showMessage(`Docmem created: ${id}`, 'success');
}

export function initDocmem(theClient) {
    client = theClient;
    el('create-docmem-btn').addEventListener('click', createDocmem);
    el('refresh-roots-btn').addEventListener('click', () => Promise.all([fetchRoots(), fetchTree()]));
    el('find-btn').addEventListener('click', findNode);
    el('expand-btn').addEventListener('click', expandDocmem);
    el('serialize-btn').addEventListener('click', serializeDocmem);
    for (const form of FORMS) el(form.button).addEventListener('click', () => submit(form));
    client.on('roots_changed', fetchRoots);
    client.on('docmem_changed', (e) => { if (e.root === currentRootId) fetchTree(); });
    client.onConnect(() => Promise.all([fetchRoots(), fetchTree()]));
}
