/**
 * The Persist tab: pick a docmem from the roots bar, save it as a .toml download, load .toml
 * files, dump every docmem to one file, import a text file by lines or by paragraphs, remove
 * a docmem, and reseed a seed docmem. Files are read and offered in the page; the service
 * receives and returns their text.
 */
import { showMessage, runCommand } from './message_bar.js';
import { el, renderRootsBar, downloadText } from './dom.js';
import { loadDocmem } from './docmem_panel.js';

const DUMP_FILENAME = 'dump.toml';

let client = null;
let selectedRootId = null;
let seedIds = [];

const run = (cmd, args) => runCommand(client, cmd, args);

function renderReseed() {
    el('persist-reseed-btn').disabled = !seedIds.includes(selectedRootId);
}

function pickRoot(rootId) {
    selectedRootId = rootId;
    renderReseed();
}

async function fetchRoots() {
    const roots = await run('roots.list', {});
    if (roots === undefined) return;
    selectedRootId = renderRootsBar(el('persist-roots-bar'), roots, selectedRootId, 'persist-root-link', pickRoot);
    renderReseed();
}

async function fetchSeeds() {
    const ids = await run('seed.list', {});
    if (ids === undefined) return;
    seedIds = ids;
    renderReseed();
}

/** The selected root id, or null with a message when there is none. */
function requireSelection(action) {
    if (!selectedRootId) showMessage(`No docmem selected to ${action}`, 'error');
    return selectedRootId;
}

async function save() {
    const root = requireSelection('save');
    if (!root) return;
    const text = await run('toml.export', { root });
    if (text === undefined) return;
    const filename = `${root}.toml`;
    downloadText(text, filename);
    showMessage(`Saved ${filename}`, 'success');
}

async function dumpAll() {
    const text = await run('toml.export_all', {});
    if (text === undefined) return;
    downloadText(text, DUMP_FILENAME);
    showMessage(`Dumped every docmem to ${DUMP_FILENAME}`, 'success');
}

async function remove() {
    const id = requireSelection('remove');
    if (!id) return;
    if (!window.confirm(`Are you sure you want to remove docmem "${id}"? This will permanently delete it and all its content.`)) return;
    if ((await run('docmem.delete', { id })) === undefined) return;
    showMessage('Docmem removed successfully', 'success');
}

async function reseed() {
    const id = requireSelection('reseed');
    if (!id) return;
    if (!window.confirm(`Reset docmem "${id}" to its shipped content? Every change made to it is lost.`)) return;
    if ((await run('seed.reseed', { id })) === undefined) return;
    showMessage(`Reseeded ${id}`, 'success');
}

async function loadToml(file) {
    const ids = await run('toml.import', { text: await file.text() });
    if (ids === undefined) return;
    showMessage(`Loaded docmem: ${ids.join(', ')}`, 'success');
    loadDocmem(ids[0]);
}

function importText(mode) {
    return async (file) => {
        const root = await run('text.import', { name: file.name, text: await file.text(), mode });
        if (root !== undefined) showMessage(`Imported ${file.name} by ${mode} as ${root}`, 'success');
    };
}

// Each upload: the button that opens the hidden file input, and what is done with the file.
const UPLOADS = [
    { button: 'persist-load-btn', input: 'persist-file-input', use: loadToml },
    { button: 'persist-upload-text-btn', input: 'persist-text-file-input', use: importText('lines') },
    { button: 'persist-upload-paragraph-btn', input: 'persist-paragraph-file-input', use: importText('paragraphs') },
];

function bindUpload(upload) {
    const input = el(upload.input);
    el(upload.button).addEventListener('click', () => input.click());
    input.addEventListener('change', async () => {
        const file = input.files[0];
        if (!file) return;
        try {
            await upload.use(file);
        } finally {
            input.value = '';
        }
    });
}

export function initPersist(theClient) {
    client = theClient;
    el('persist-save-btn').addEventListener('click', save);
    el('persist-dump-all-btn').addEventListener('click', dumpAll);
    el('persist-remove-btn').addEventListener('click', remove);
    el('persist-reseed-btn').addEventListener('click', reseed);
    for (const upload of UPLOADS) bindUpload(upload);
    client.on('roots_changed', fetchRoots);
    client.onConnect(() => Promise.all([fetchRoots(), fetchSeeds()]));
    renderReseed();
}
