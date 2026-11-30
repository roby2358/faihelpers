// The browser check of the five tabs (U-1, U-3 to U-5), against the ui_fixture example
// serving web/ with a scripted model. Run by `just cc-ui-check`, which starts the fixture.
// Usage: node check.mjs <port>
// Exit 0: every step passed. Exit 1: a step failed. Exit 2: no browser could be launched.

import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright-core';

const STEP_TIMEOUT_MS = 10000;
const HOUSE_STYLE_TOML = fileURLToPath(new URL('../../toml/house-style.toml', import.meta.url));
const HOUSE_STYLE_ROOT = 'house-style';
const HOUSE_STYLE_PASS = 'jenkzqas';
const HOUSE_STYLE_PASS_HEADING = "ESTABLISH THE STORY'S CONTRACT";
const SEED_ROOT = 'root-prompt';
const EDITED_TEXT = 'Edited in the Docmem tab by the UI check.';
const port = process.argv[2];
if (!port) {
    console.error('usage: node check.mjs <port>');
    process.exit(1);
}
const base = `http://127.0.0.1:${port}/`;

let browser;
try {
    browser = await chromium.launch({ headless: true });
} catch (error) {
    console.error(`cannot launch a browser, so the UI check was not run: ${error.message.split('\n')[0]}`);
    process.exit(2);
}

const consoleErrors = [];
const page = await browser.newPage();
page.setDefaultTimeout(STEP_TIMEOUT_MS);
page.on('console', (m) => { if (m.type() === 'error') consoleErrors.push(m.text()); });
page.on('pageerror', (e) => consoleErrors.push(e.message));

const transcript = () => page.locator('#chat-messages').inputValue();
const chatStatus = () => page.locator('#chat-status');

async function untilTranscriptHas(text) {
    await page.waitForFunction((t) => document.getElementById('chat-messages').value.includes(t), text);
}

async function send(text) {
    await page.fill('#chat-input', text);
    await page.press('#chat-input', 'Enter');
}

async function checkChat() {
    await page.selectOption('#chat-model', 'qwen/qwen3.5-9b');
    await page.click('#chat-start-btn');
    await page.locator('#chat-container').waitFor({ state: 'visible' });

    await send('hi');
    await untilTranscriptHas('user> hi');
    await untilTranscriptHas('assistant> Hello from the fixture.');
    await chatStatus().filter({ hasText: /^Ready \| reasoning: true \| context length: / }).waitFor();

    await send('retry');
    await page.locator('#message-text').filter({ hasText: 'chat: API Error: Network failure: scripted failure; retrying in 5s' }).waitFor();
    await page.waitForFunction(() => (document.getElementById('chat-messages').value.match(/assistant> Hello from the fixture\./g) || []).length === 2);

    await send('hang');
    await chatStatus().filter({ hasText: /^Working\.\.\./ }).waitFor();
    if (!(await page.locator('#chat-send-btn').isDisabled())) throw new Error('Send is enabled while the chat is working');
    await page.click('#chat-stop-btn');
    await chatStatus().filter({ hasText: /^Ready/ }).waitFor();
    if ((await transcript()).includes('error>')) throw new Error('a stopped run showed an error');
    console.log('chat: start, send, retry notice, working status and stop: ok');
}

async function addTask(text) {
    await page.fill('#tasks-new-text', text);
    await page.click('#tasks-add-btn');
    await page.locator('.task-row-text', { hasText: text }).waitFor();
}

async function checkTasks() {
    await page.click('.tab-button[data-tab="tasks"]');
    await page.fill('#tasks-new-root', 'work');
    await page.click('#tasks-create-root-btn');
    await page.locator('#tasks-root-select option[value="work"]').waitFor({ state: 'attached' });
    await addTask('First task');
    await addTask('Second task');
    const ids = await page.locator('.task-row').evaluateAll((rows) => rows.map((r) => r.dataset.id));
    if (ids.length !== 2) throw new Error(`expected two task rows, found ${ids.length}`);

    // A task row shows the state block on one side and the instruction alone on the other.
    const firstRow = page.locator(`.task-row[data-id="${ids[0]}"]`);
    const rowInstruction = await firstRow.locator('.task-row-text').textContent();
    if (rowInstruction !== 'First task') throw new Error(`the instruction cell reads "${rowInstruction}", not the instruction alone`);
    const rowState = await firstRow.locator('.task-row-state').textContent();
    if (!rowState.includes('{status=queued}')) throw new Error(`the state cell does not show the block: "${rowState}"`);

    await page.click('#tasks-start-btn');
    // Each task folds under a summary of its own, shown collapsed; opening it shows the task.
    await page.waitForFunction(() => document.querySelectorAll('.task-row.summary.done').length === 2);
    if ((await page.locator('.task-row:not(.summary)').count()) !== 0) throw new Error('a task row is shown outside its summary');
    for (let i = 0; i < 2; i++) await page.locator('.task-row.summary.done:has-text("▸")').first().click();
    for (const id of ids) await page.locator(`.task-row[data-id="${id}"]`).waitFor();
    await page.locator('#tasks-status').filter({ hasText: /^stopped work \| 30 tokens$/ }).waitFor();
    const log = await page.locator('#tasks-log').textContent();
    for (const id of ids) {
        if (!log.includes(`running ${id}`)) throw new Error(`the log does not show ${id} running:\n${log}`);
        if (!log.includes(`${id}; done`)) throw new Error(`the log does not show ${id} done:\n${log}`);
    }

    // The log is fetched with tasks.log when the page opens.
    await page.reload();
    await page.click('.tab-button[data-tab="tasks"]');
    await page.locator('#tasks-log', { hasText: `${ids[1]}; done` }).waitFor();
    console.log(`tasks: create, add two, start, both fold as done, log streamed and refetched: ok (${ids.join(', ')})`);
}

const tab = (name) => page.click(`.tab-button[data-tab="${name}"]`);
const message = (text) => page.locator('#message-text').filter({ hasText: text }).waitFor();
const viewText = () => page.locator('#view-content-panel .view-serialized-text');

async function checkPersistImport() {
    await tab('persist');
    await page.setInputFiles('#persist-file-input', HOUSE_STYLE_TOML);
    await message(`Loaded docmem: ${HOUSE_STYLE_ROOT}`);
    await page.click(`.persist-root-link[data-root-id="${HOUSE_STYLE_ROOT}"]`);
    if (!(await page.locator('#persist-reseed-btn').isDisabled())) throw new Error('Reseed is enabled for a docmem that is not a seed');
    await page.click(`.persist-root-link[data-root-id="${SEED_ROOT}"]`);
    if (await page.locator('#persist-reseed-btn').isDisabled()) throw new Error(`Reseed is disabled for the seed ${SEED_ROOT}`);
    console.log(`persist: load ${HOUSE_STYLE_ROOT}.toml, Reseed only for seeds: ok`);
}

async function checkView() {
    await tab('view');
    await page.click(`.view-root-link[data-root-id="${HOUSE_STYLE_ROOT}"]`);
    await viewText().filter({ hasText: HOUSE_STYLE_PASS_HEADING }).waitFor();
    await page.fill('#view-token-limit', '100');
    await page.click('#view-expand-btn');
    await page.locator('.view-stats').filter({ hasText: /nodes \(expanded to 100 tokens\)$/ }).waitFor();
    await page.click('#view-structure-btn');
    await page.locator('.view-stats').filter({ hasText: /nodes \(structure\)$/ }).waitFor();
    await page.click('#view-serialize-btn');
    await page.locator('.view-stats').filter({ hasText: /nodes \(serialized\)$/ }).waitFor();
    await viewText().filter({ hasText: HOUSE_STYLE_PASS_HEADING }).waitFor();
    console.log(`view: ${HOUSE_STYLE_ROOT} expanded in full, to 100 tokens, as structure and serialized: ok`);
}

async function checkDocmemEdit() {
    await tab('docmem');
    const node = page.locator(`#docmem-node-${HOUSE_STYLE_PASS}`);
    await node.locator('.docmem-node-header button[title="Update content and context"]').first().click();
    if ((await page.inputValue('#update-node-id')) !== HOUSE_STYLE_PASS) throw new Error('the edit button did not fill the update form');
    await page.fill('#update-content', EDITED_TEXT);
    await page.click('#update-btn');
    await node.locator(':scope > .docmem-node-text').filter({ hasText: EDITED_TEXT }).waitFor();
    // The View tab still shows the serialized docmem and redraws it from the change event.
    await tab('view');
    await viewText().filter({ hasText: EDITED_TEXT }).waitFor();
    console.log(`docmem: edit ${HOUSE_STYLE_PASS} from the tree, tree and view redrawn: ok`);
}

async function checkPersistExport() {
    await tab('persist');
    await page.click(`.persist-root-link[data-root-id="${HOUSE_STYLE_ROOT}"]`);
    const [download] = await Promise.all([page.waitForEvent('download'), page.click('#persist-save-btn')]);
    if (download.suggestedFilename() !== `${HOUSE_STYLE_ROOT}.toml`) throw new Error(`the download is named ${download.suggestedFilename()}`);
    const text = await readFile(await download.path(), 'utf8');
    if (!text.includes(EDITED_TEXT)) throw new Error(`the exported TOML does not hold the edit:\n${text.slice(0, 500)}`);
    console.log(`persist: save ${HOUSE_STYLE_ROOT}.toml, the edit is in the download: ok`);
}

const OPS_ROOT = 'ui-ops';
const treeNode = (id) => page.locator(`#docmem-node-${id}`);
// The ids of a node's children, in tree order.
const childIds = async (id) => (await page.locator(`#docmem-node-${id} > .docmem-node-children > .docmem-node`).evaluateAll((els) => els.map((e) => e.id.replace('docmem-node-', ''))));
const childTexts = async (id) => page.locator(`#docmem-node-${id} > .docmem-node-children > .docmem-node > .docmem-node-text`).allTextContents();
const confirmNext = () => page.once('dialog', (d) => d.accept());

async function fillContext(prefix, type, name, value) {
    await page.fill(`#${prefix}-context-type`, type);
    await page.fill(`#${prefix}-context-name`, name);
    await page.fill(`#${prefix}-context-value`, value);
}

// Every operation form of the Docmem tab on a fresh docmem.
async function checkDocmemOperations() {
    await tab('docmem');
    await page.fill('#docmem-id-input', OPS_ROOT);
    await page.click('#create-docmem-btn');
    await message(`Docmem created: ${OPS_ROOT}`);
    await treeNode(OPS_ROOT).waitFor();

    const append = async (text) => {
        await page.fill('#append-parent-id', OPS_ROOT);
        await fillContext('append', 'note', 'n', 'v');
        await page.fill('#append-content', text);
        await page.click('#append-btn');
        await page.locator(`#docmem-node-${OPS_ROOT} > .docmem-node-children > .docmem-node > .docmem-node-text`).filter({ hasText: text }).waitFor();
    };
    await append('alpha');
    await append('beta');
    const [alpha, beta] = await childIds(OPS_ROOT);

    await page.fill('#insert-before-node-id', beta);
    await fillContext('insert-before', 'note', 'n', 'v');
    await page.fill('#insert-before-content', 'gamma');
    await page.click('#insert-before-btn');
    await page.fill('#insert-after-node-id', beta);
    await fillContext('insert-after', 'note', 'n', 'v');
    await page.fill('#insert-after-content', 'delta');
    await page.click('#insert-after-btn');
    await page.waitForFunction(() => document.querySelectorAll('#docmem-tree .docmem-node-children > .docmem-node').length === 4);
    if ((await childTexts(OPS_ROOT)).join(',') !== 'alpha,gamma,beta,delta') throw new Error(`insert before and after: the order is ${(await childTexts(OPS_ROOT)).join(',')}`);
    const [, gamma, , delta] = await childIds(OPS_ROOT);

    // Collapse and expand by the header.
    await page.locator(`#docmem-node-${OPS_ROOT} > .docmem-node-header`).click();
    await page.locator(`#docmem-node-${OPS_ROOT} > .docmem-node-children`).waitFor({ state: 'detached' });
    await page.locator(`#docmem-node-${OPS_ROOT} > .docmem-node-header`).click();
    await page.locator(`#docmem-node-${OPS_ROOT} > .docmem-node-children`).waitFor();

    await page.fill('#find-node-id', alpha);
    await page.click('#find-btn');
    await page.locator('#find-result .docmem-node-text').filter({ hasText: 'alpha' }).waitFor();

    await page.fill('#update-context-node-id', alpha);
    await fillContext('update-context', 'topic', 'n2', 'v2');
    await page.click('#update-context-btn');
    await treeNode(alpha).locator('> .docmem-node-header .docmem-node-type').filter({ hasText: 'topic:n2:v2' }).waitFor();

    // Move delta under alpha, copy gamma after beta.
    await page.fill('#move-node-id', delta);
    await page.fill('#move-target-id', alpha);
    await page.selectOption('#move-mode', 'append-child');
    await page.click('#move-btn');
    await treeNode(alpha).locator('> .docmem-node-children > .docmem-node').waitFor();
    await page.fill('#copy-node-id', gamma);
    await page.fill('#copy-target-id', beta);
    await page.selectOption('#copy-mode', 'after');
    await page.click('#copy-btn');
    await page.waitForFunction(() => [...document.querySelectorAll('#docmem-tree .docmem-node-text')].filter((e) => e.textContent === 'gamma').length === 2);
    if ((await childTexts(OPS_ROOT)).join(',') !== 'alpha,gamma,beta,gamma') throw new Error(`move and copy: the order is ${(await childTexts(OPS_ROOT)).join(',')}`);

    // Summarize alpha through gamma.
    await page.fill('#summary-start-node-id', alpha);
    await page.fill('#summary-end-node-id', gamma);
    await fillContext('summary', 'summary', 's', 'v');
    await page.fill('#summary-content', 'the summary');
    await page.click('#summary-btn');
    await page.waitForFunction(() => [...document.querySelectorAll('#docmem-tree .docmem-node-text')].some((e) => e.textContent === 'the summary'));
    if ((await childIds(OPS_ROOT)).length !== 3) throw new Error('add summary: the summary did not take the range under it');

    // Delete beta from its X button, after the confirmation.
    confirmNext();
    await treeNode(beta).locator('> .docmem-node-header button[title="Delete node"]').click();
    await treeNode(beta).waitFor({ state: 'detached' });
    console.log(`docmem: create, append, insert before and after, collapse, find, context, move, copy, summary, delete: ok`);
}

const viewRoot = (id) => page.click(`.view-root-link[data-root-id="${id}"]`);

// Dump all, both text uploads, Remove and Reseed on the Persist tab.
async function checkPersistOperations() {
    await tab('persist');
    const [dump] = await Promise.all([page.waitForEvent('download'), page.click('#persist-dump-all-btn')]);
    if (dump.suggestedFilename() !== 'dump.toml') throw new Error(`the dump is named ${dump.suggestedFilename()}`);
    const dumped = await readFile(await dump.path(), 'utf8');
    for (const root of [OPS_ROOT, HOUSE_STYLE_ROOT, SEED_ROOT]) {
        if (!dumped.includes(`# docmem ${root}`)) throw new Error(`the dump has no docmem ${root}`);
    }

    const upload = async (input, name, text, mode) => {
        await page.setInputFiles(input, { name, mimeType: 'text/plain', buffer: Buffer.from(text) });
        const note = await page.locator('#message-text').filter({ hasText: `Imported ${name} by ${mode} as ` }).textContent();
        return note.split(' as ')[1];
    };
    const byLines = await upload('#persist-text-file-input', 'ui-lines.txt', 'one\ntwo\n\nthree\n', 'lines');
    const byParagraphs = await upload('#persist-paragraph-file-input', 'ui-paragraphs.txt', 'first\nstill first\n\nsecond\n', 'paragraphs');
    await tab('view');
    for (const [root, nodes] of [[byLines, 4], [byParagraphs, 3]]) {
        await viewRoot(root);
        await page.click('#view-structure-btn');
        await page.locator('.view-stats').filter({ hasText: `${nodes} nodes (structure)` }).waitFor();
    }

    // Remove the line import after the confirmation.
    await tab('persist');
    await page.click(`.persist-root-link[data-root-id="${byLines}"]`);
    confirmNext();
    await page.click('#persist-remove-btn');
    await message('Docmem removed successfully');
    await page.locator(`.persist-root-link[data-root-id="${byLines}"]`).waitFor({ state: 'detached' });

    // Edit a seed node, then reseed the seed: its shipped text comes back.
    await tab('docmem');
    await page.click('#roots-list [data-node-id="root-prompt"]');
    const seedNode = treeNode('fairoot');
    await seedNode.locator('.docmem-node-header button[title="Update content and context"]').first().click();
    await page.fill('#update-content', 'changed by the UI check');
    await page.click('#update-btn');
    await seedNode.locator(':scope > .docmem-node-text').filter({ hasText: 'changed by the UI check' }).waitFor();
    await tab('persist');
    await page.click(`.persist-root-link[data-root-id="${SEED_ROOT}"]`);
    confirmNext();
    await page.click('#persist-reseed-btn');
    await message(`Reseeded ${SEED_ROOT}`);
    await tab('docmem');
    await seedNode.locator(':scope > .docmem-node-text').filter({ hasText: 'Whoami' }).waitFor();
    console.log('persist: dump all, upload by lines and by paragraphs, remove, reseed: ok');
}

let failed = false;
try {
    await page.goto(base);
    await checkChat();
    await checkTasks();
    await checkPersistImport();
    await checkView();
    await checkDocmemEdit();
    await checkPersistExport();
    await checkDocmemOperations();
    await checkPersistOperations();
    if (consoleErrors.length > 0) throw new Error(`console errors:\n${consoleErrors.join('\n')}`);
    console.log('no console errors');
} catch (error) {
    failed = true;
    console.error(`UI check failed: ${error.message}`);
} finally {
    await browser.close();
}
process.exit(failed ? 1 : 0);
