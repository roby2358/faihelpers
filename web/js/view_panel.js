/**
 * The View tab: pick a docmem from the roots bar and read it expanded to a token count, in
 * full, as its structure, or serialized. The shown view is redrawn when its docmem changes.
 */
import { showMessage, runCommand } from './message_bar.js';
import { el, coalesce, contextString, renderRootsBar, emptyState } from './dom.js';

const EXPAND_ALL_TOKENS = 1000000;

let client = null;
let selectedRootId = null;
// What the content panel shows: {kind: 'expand', maxTokens} | {kind: 'structure'} | {kind: 'serialize'}.
let shown = { kind: 'expand', maxTokens: EXPAND_ALL_TOKENS };

const run = (cmd, args) => runCommand(client, cmd, args);

const nodeBlock = (node) => `${node.id} ${contextString(node)} ${node.updated_at}\n${node.text}`;

/** Text views over the whole docmem, with the node count of its tree. */
function wholeDocmemView(cmd, label) {
    return async (root) => {
        const [text, nodes] = await Promise.all([run(cmd, { id: root }), run('tree.get', { root })]);
        if (text === undefined || nodes === undefined) return undefined;
        return { stats: `${nodes.length} nodes (${label})`, text };
    };
}

// Each view kind fetches {stats, text} for a root; undefined when a command failed.
const VIEWS = {
    expand: async (root, view) => {
        const result = await run('docmem.expand', { id: root, max_tokens: view.maxTokens });
        if (result === undefined) return undefined;
        const { nodes, total } = result;
        return {
            stats: `${nodes.length} of ${total} nodes (expanded to ${view.maxTokens} tokens)`,
            text: nodes.map(nodeBlock).join('\n\n'),
        };
    },
    structure: wholeDocmemView('docmem.structure', 'structure'),
    serialize: wholeDocmemView('docmem.serialize', 'serialized'),
};

const renderContent = coalesce(async () => {
    const panel = el('view-content-panel');
    const root = selectedRootId;
    if (!root) {
        emptyState(panel, 'Select a root node to view its expanded content');
        return;
    }
    const content = await VIEWS[shown.kind](root, shown);
    if (content === undefined || root !== selectedRootId) return;
    if (!content.text) {
        emptyState(panel, 'No content to display');
        return;
    }
    const stats = document.createElement('div');
    stats.className = 'view-stats';
    stats.textContent = content.stats;
    const pre = document.createElement('pre');
    pre.className = 'view-serialized-text';
    pre.textContent = content.text;
    panel.replaceChildren(stats, pre);
});

function pickRoot(rootId) {
    selectedRootId = rootId;
    shown = { kind: 'expand', maxTokens: EXPAND_ALL_TOKENS };
    renderContent();
}

async function fetchRoots() {
    const roots = await run('roots.list', {});
    if (roots === undefined) return;
    selectedRootId = renderRootsBar(el('view-roots-bar'), roots, selectedRootId, 'view-root-link', pickRoot);
    await renderContent();
}

function show(view) {
    if (!selectedRootId) {
        showMessage('No root selected', 'error');
        return;
    }
    shown = view;
    renderContent();
}

function expandToLimit() {
    const maxTokens = Number(el('view-token-limit').value);
    if (!Number.isInteger(maxTokens) || maxTokens < 1) {
        showMessage('Please enter a valid token limit', 'error');
        return;
    }
    show({ kind: 'expand', maxTokens });
}

export function initView(theClient) {
    client = theClient;
    el('view-expand-btn').addEventListener('click', expandToLimit);
    el('view-expand-all-btn').addEventListener('click', () => show({ kind: 'expand', maxTokens: EXPAND_ALL_TOKENS }));
    el('view-structure-btn').addEventListener('click', () => show({ kind: 'structure' }));
    el('view-serialize-btn').addEventListener('click', () => show({ kind: 'serialize' }));
    client.on('roots_changed', fetchRoots);
    client.on('docmem_changed', (e) => { if (e.root === selectedRootId) renderContent(); });
    client.onConnect(fetchRoots);
}
