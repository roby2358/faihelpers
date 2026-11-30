// The browser check of the Chat and Tasks tabs (U-1, U-2), against the ui_fixture example
// serving web/ with a scripted model. Run by `just cc-ui-check`, which starts the fixture.
// Usage: node check.mjs <port>
// Exit 0: every step passed. Exit 1: a step failed. Exit 2: no browser could be launched.

import { chromium } from 'playwright-core';

const STEP_TIMEOUT_MS = 10000;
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

let failed = false;
try {
    await page.goto(base);
    await checkChat();
    await checkTasks();
    if (consoleErrors.length > 0) throw new Error(`console errors:\n${consoleErrors.join('\n')}`);
    console.log('no console errors');
} catch (error) {
    failed = true;
    console.error(`UI check failed: ${error.message}`);
} finally {
    await browser.close();
}
process.exit(failed ? 1 : 0);
