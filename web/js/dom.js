/**
 * Small page helpers shared by the tabs: element lookup, the roots bar, text downloads and
 * coalesced refetches.
 */

export const el = (id) => document.getElementById(id);

/** A node's context as type:name:value. */
export const contextString = (node) => `${node.context_type}:${node.context_name}:${node.context_value}`;

/** Fills container with one link per root; a click marks it active and calls onPick(id). */
function renderRootLinks(container, roots, activeRootId, linkClassName, onPick) {
    container.innerHTML = '';
    for (const root of roots) {
        const link = document.createElement('a');
        link.href = '#';
        link.className = `root-link ${linkClassName}`;
        link.classList.toggle('active', root.id === activeRootId);
        link.dataset.rootId = root.id;
        link.title = root.id;
        link.textContent = root.id;
        link.addEventListener('click', (e) => {
            e.preventDefault();
            for (const other of container.children) other.classList.toggle('active', other === link);
            onPick(root.id);
        });
        container.appendChild(link);
    }
}

/** Shows an empty-state message in container. */
export function emptyState(container, message) {
    container.innerHTML = '';
    const div = document.createElement('div');
    div.className = 'empty-state';
    div.textContent = message;
    container.appendChild(div);
}

/**
 * Draws the roots bar and returns the root it leaves selected: selectedRootId if it is still
 * among roots, else the first root, else null.
 */
export function renderRootsBar(container, roots, selectedRootId, linkClassName, onPick) {
    const selection = roots.some((r) => r.id === selectedRootId) ? selectedRootId : (roots[0]?.id ?? null);
    if (roots.length === 0) emptyState(container, 'No root nodes found');
    else renderRootLinks(container, roots, selection, linkClassName, onPick);
    return selection;
}

/** Offers text to the user as a file download. */
export function downloadText(text, filename) {
    const url = URL.createObjectURL(new Blob([text], { type: 'text/plain' }));
    const a = document.createElement('a');
    a.href = url;
    a.download = filename;
    document.body.appendChild(a);
    a.click();
    a.remove();
    URL.revokeObjectURL(url);
}

/**
 * fn wrapped so that one call runs at a time; a call made while one runs asks for one more
 * run after it, so the last change is always fetched.
 */
export function coalesce(fn) {
    let running = false;
    let stale = false;
    return async () => {
        if (running) {
            stale = true;
            return;
        }
        running = true;
        try {
            do {
                stale = false;
                await fn();
            } while (stale);
        } finally {
            running = false;
        }
    };
}
