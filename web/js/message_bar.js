/** The message bar at the foot of the page. type is success, error or info. */
export function showMessage(text, type) {
    document.getElementById('message-text').textContent = text;
    document.getElementById('message-bar').className = `message-bar ${type}`;
}

/** Runs a command, showing its error on the message bar; resolves undefined on failure. */
export async function runCommand(client, cmd, args) {
    try {
        return await client.call(cmd, args);
    } catch (error) {
        showMessage(`${cmd}: ${error.message}`, 'error');
        return undefined;
    }
}
