/**
 * Autosave - snapshots of every docmem kept in IndexedDB so a run survives a
 * reload. Two slots: `current` is rewritten by each save in this page
 * session; `previous` is the last snapshot of the session before, set aside
 * at page load so a new run cannot overwrite it before the user restores it.
 */
import { Docmem } from '../docmem_tools/docmem.js';
import { TomlSerializer } from './toml.js';

const DB_NAME = 'faihelpers';
const STORE = 'autosave';
const CURRENT = 'current';
const PREVIOUS = 'previous';

function request(req) {
    return new Promise((resolve, reject) => {
        req.onsuccess = () => resolve(req.result);
        req.onerror = () => reject(req.error);
    });
}

async function openStore(mode) {
    const open = indexedDB.open(DB_NAME, 1);
    open.onupgradeneeded = () => open.result.createObjectStore(STORE);
    const db = await request(open);
    return db.transaction(STORE, mode).objectStore(STORE);
}

async function readSlot(slot) {
    const store = await openStore('readonly');
    return (await request(store.get(slot))) || null;
}

async function writeSlot(slot, snapshot) {
    const store = await openStore('readwrite');
    await request(store.put(snapshot, slot));
}

async function clearSlot(slot) {
    const store = await openStore('readwrite');
    await request(store.delete(slot));
}

/** Snapshot every docmem: { savedAt, docmems: [{ id, toml }] }. */
export async function buildSnapshot() {
    const serializer = new TomlSerializer();
    const docmems = [];
    for (const root of await Docmem.getAllRoots()) {
        const docmem = new Docmem(root.id);
        await docmem.ready();
        docmems.push({ id: root.id, toml: await serializer.serializeToToml(docmem, root.id) });
    }
    return { savedAt: new Date().toISOString(), docmems };
}

export async function saveSnapshot() {
    await writeSlot(CURRENT, await buildSnapshot());
}

/**
 * Page load: set the last session's snapshot aside as `previous`. Resolves
 * to the snapshot available for restore, or null.
 */
export async function rotateSnapshot() {
    const current = await readSlot(CURRENT);
    if (current) {
        await writeSlot(PREVIOUS, current);
        await clearSlot(CURRENT);
    }
    return await readSlot(PREVIOUS);
}

export async function readPreviousSnapshot() {
    return await readSlot(PREVIOUS);
}

/** Load every docmem in the snapshot, replacing any root with the same id. */
export async function restoreSnapshot(snapshot) {
    const serializer = new TomlSerializer();
    for (const { toml } of snapshot.docmems) {
        await serializer.deserializeFromToml(toml);
    }
}
