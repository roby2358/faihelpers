/**
 * The page: tab switching, the one client, and the five tabs bound to it.
 */
import { Client } from './client.js';
import { showMessage } from './message_bar.js';
import { initChat } from './chat.js';
import { initTasks } from './tasks_panel.js';
import { initView } from './view_panel.js';
import { initDocmem } from './docmem_panel.js';
import { initPersist } from './persist_panel.js';

function initTabs() {
    const buttons = document.querySelectorAll('.tab-button');
    for (const button of buttons) {
        button.addEventListener('click', () => {
            for (const b of buttons) b.classList.toggle('active', b === button);
            for (const tab of document.querySelectorAll('.tab-content')) {
                tab.classList.toggle('active', tab.id === `${button.dataset.tab}-tab`);
            }
        });
    }
}

const client = new Client(`ws://${location.host}/ws`);
client.on('disconnected', (e) => showMessage(`Connection lost; reconnecting in ${Math.round(e.delay_ms / 1000)}s`, 'error'));
client.on('retry_wait', (e) => showMessage(`${e.source}: ${e.message}`, 'info'));
initTabs();
initChat(client);
initTasks(client);
initView(client);
initDocmem(client);
initPersist(client);
client.connect();
