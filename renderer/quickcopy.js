/* ═══════════════════════════════════════════════════════════════
   Quick Copy – find a prompt and copy it without the full app
   ═══════════════════════════════════════════════════════════════ */

const Model = window.PromptLibraryQuickCopy;
const Templates = window.PromptLibraryTemplates;

const BLOCKED_MESSAGE = 'Your library needs attention. Open Prompt Library to see what to do. Your prompts are safe.';
const LOAD_FAILED_MESSAGE = 'Could not load your prompts. Your prompts are safe. Close this window and try again, or open Prompt Library.';
const COPY_FAILED_MESSAGE = 'Could not copy to the clipboard. Try again.';
const HINT_LIST = '↑↓ to choose · Enter to copy · Esc to close';
const HINT_FILL = 'Enter to copy · Esc to go back';
const MAX_VARIABLES = 50;

async function invoke(cmd, args) {
    for (let i = 0; i < 20; i++) {
        if (window.__TAURI__ && window.__TAURI__.core) {
            return window.__TAURI__.core.invoke(cmd, args);
        }
        await new Promise(resolve => setTimeout(resolve, 100));
    }
    throw new Error('The app is not ready.');
}

// ─── DOM ────────────────────────────────────────────────────────
const $ = id => document.getElementById(id);
const search = $('qcSearch');
const list = $('qcList');
const fillForm = $('qcFill');
const fillTitle = $('qcFillTitle');
const fields = $('qcFields');
const fillBadge = $('qcFillBadge');
const backButton = $('qcBack');
const blocked = $('qcBlocked');
const blockedText = $('qcBlockedText');
const openMainButton = $('qcOpenMain');
const openFullButton = $('qcOpenFull');
const empty = $('qcEmpty');
const errorText = $('qcError');
const statusText = $('qcStatus');
const hint = $('qcHint');

// ─── State ──────────────────────────────────────────────────────
let prompts = [];
let matches = [];
let selected = -1;
let fillPrompt = null;
let copying = false;
let loadToken = 0;

function prefersReducedMotion() {
    return !!(window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches);
}

function announce(message) {
    // Clear first so a repeated message is announced again.
    statusText.textContent = '';
    setTimeout(() => { statusText.textContent = message; }, 30);
}

function showError(message) {
    errorText.textContent = message;
    errorText.hidden = false;
    announce(message);
}

function clearError() {
    errorText.textContent = '';
    errorText.hidden = true;
}

function setListMode() {
    fillPrompt = null;
    fillForm.hidden = true;
    fields.replaceChildren();
    fillBadge.hidden = true;
    blocked.hidden = true;
    search.hidden = false;
    hint.textContent = HINT_LIST;
}

function showBlocked(message) {
    setListMode();
    search.hidden = true;
    list.replaceChildren();
    list.hidden = true;
    empty.hidden = true;
    search.setAttribute('aria-expanded', 'false');
    search.removeAttribute('aria-activedescendant');
    blockedText.textContent = message;
    blocked.hidden = false;
    hint.textContent = 'Esc to close';
    openMainButton.focus();
}

// ─── Rendering ──────────────────────────────────────────────────
function pinIcon() {
    const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    svg.setAttribute('viewBox', '0 0 24 24');
    svg.setAttribute('class', 'qc-pin');
    svg.setAttribute('aria-hidden', 'true');
    svg.setAttribute('focusable', 'false');
    const path = document.createElementNS('http://www.w3.org/2000/svg', 'path');
    path.setAttribute('fill', 'currentColor');
    path.setAttribute('d', 'M16 3l5 5-3 1-4 4 1 5-2 2-4-4-5 5-1-1 5-5-4-4 2-2 5 1 4-4z');
    svg.append(path);
    return svg;
}

function previewText(text) {
    return String(text || '').replace(/\s+/g, ' ').trim().slice(0, 200);
}

function buildRow(prompt, index) {
    const li = document.createElement('li');
    li.className = 'qc-option';
    li.id = `qcOption${index}`;
    li.setAttribute('role', 'option');
    li.setAttribute('aria-selected', 'false');
    li.dataset.index = String(index);

    const body = document.createElement('div');
    body.className = 'qc-option-body';

    const name = document.createElement('div');
    name.className = 'qc-option-name';
    const nameText = document.createElement('span');
    nameText.className = 'qc-option-name-text';
    nameText.textContent = prompt.name || 'Untitled prompt';
    name.append(nameText);
    if (prompt.favorite) {
        const pinned = document.createElement('span');
        pinned.className = 'visually-hidden';
        pinned.textContent = ', Pinned';
        name.append(pinIcon(), pinned);
    }

    const preview = document.createElement('div');
    preview.className = 'qc-option-preview';
    preview.textContent = previewText(prompt.text);

    body.append(name, preview);
    li.append(body);
    return li;
}

function renderList() {
    const query = search.value;
    matches = Model.filterPrompts(prompts, query);
    list.replaceChildren(...matches.map(buildRow));
    list.hidden = matches.length === 0;
    search.setAttribute('aria-expanded', matches.length ? 'true' : 'false');

    if (!prompts.length) {
        empty.textContent = 'No prompts yet. Open Prompt Library to add one.';
        empty.hidden = false;
    } else if (!matches.length) {
        empty.textContent = `No prompts match "${query.trim()}".`;
        empty.hidden = false;
    } else {
        empty.hidden = true;
    }
    if (selected >= matches.length) selected = matches.length ? 0 : -1;
    updateSelection();
}

function updateSelection() {
    for (const row of list.children) {
        row.setAttribute('aria-selected', row.dataset.index === String(selected) ? 'true' : 'false');
    }
    const row = selected >= 0 ? $(`qcOption${selected}`) : null;
    if (row) {
        search.setAttribute('aria-activedescendant', row.id);
        row.scrollIntoView({ block: 'nearest' });
    } else {
        search.removeAttribute('aria-activedescendant');
    }
}

// ─── Loading ────────────────────────────────────────────────────
async function applyTheme() {
    try {
        const settings = await invoke('get_settings');
        if (settings && (settings.theme === 'light' || settings.theme === 'dark')) {
            document.documentElement.setAttribute('data-theme', settings.theme);
        }
    } catch {
        // Keep the default theme; the picker still works.
    }
}

async function load() {
    const token = ++loadToken;
    copying = false;
    search.value = '';
    selected = -1;
    prompts = [];
    clearError();
    setListMode();
    list.hidden = false;
    applyTheme();

    let status;
    let folders;
    try {
        status = await invoke('get_library_status');
        if (token !== loadToken) return;
        if (!status || !status.ready) {
            showBlocked(BLOCKED_MESSAGE);
            return;
        }
        folders = await invoke('get_folders');
    } catch {
        if (token === loadToken) showBlocked(LOAD_FAILED_MESSAGE);
        return;
    }
    if (token !== loadToken) return;

    prompts = Model.collectPrompts(folders);
    selected = prompts.length ? 0 : -1;
    renderList();
    search.focus();
}

// ─── Choosing and copying ───────────────────────────────────────
function choose(index) {
    if (copying || fillPrompt) return;
    const prompt = matches[index];
    if (!prompt) return;
    selected = index;
    updateSelection();
    clearError();

    const variables = Templates.extractTemplateVariables(prompt.text);
    if (!variables.length) {
        copyText(String(prompt.text || ''), $(`qcOption${index}`));
        return;
    }
    if (variables.length > MAX_VARIABLES) {
        showError('This prompt has too many fill-in fields. Open Prompt Library and edit it to use 50 or fewer.');
        return;
    }
    showFillForm(prompt, variables);
}

function showFillForm(prompt, variables) {
    fillPrompt = { prompt, variables };
    fillTitle.textContent = prompt.name || 'Untitled prompt';
    fields.replaceChildren(...variables.map((variable, i) => {
        const group = document.createElement('div');
        group.className = 'qc-field';
        const input = document.createElement('input');
        input.type = 'text';
        input.id = `qcField${i}`;
        input.autocomplete = 'off';
        input.dataset.key = variable.key;
        const label = document.createElement('label');
        label.htmlFor = input.id;
        label.textContent = Templates.formatVariableLabel(variable.name);
        group.append(label, input);
        return group;
    }));
    fillBadge.hidden = true;
    list.hidden = true;
    empty.hidden = true;
    search.hidden = true;
    fillForm.hidden = false;
    hint.textContent = HINT_FILL;
    fields.querySelector('input')?.focus();
}

function closeFillForm() {
    if (copying) return;
    clearError();
    setListMode();
    renderList();
    search.focus();
}

function fillAndCopy() {
    if (!fillPrompt || copying) return;
    const values = new Map();
    for (const input of fields.querySelectorAll('input')) {
        values.set(input.dataset.key, input.value);
    }
    copyText(Templates.fillTemplate(fillPrompt.prompt.text, values), null);
}

function showCopiedBadge(row) {
    if (row) {
        const badge = document.createElement('span');
        badge.className = 'qc-badge';
        badge.textContent = 'Copied';
        badge.setAttribute('aria-hidden', 'true');
        row.append(badge);
    } else {
        fillBadge.hidden = false;
    }
}

async function copyText(text, row) {
    if (copying) return;
    copying = true;
    clearError();
    let copied = false;
    try {
        copied = (await invoke('copy_to_clipboard', { text })) === true;
    } catch {
        copied = false;
    }
    if (!copied) {
        copying = false;
        showError(COPY_FAILED_MESSAGE);
        return;
    }
    announce('Copied');
    showCopiedBadge(row);
    const token = loadToken;
    setTimeout(async () => {
        if (token !== loadToken) return;
        try {
            await invoke('close_quickcopy');
        } catch {
            // The prompt is already on the clipboard; leaving the window open is harmless.
        }
        // The window reloads its state each time it is reopened.
        copying = false;
    }, prefersReducedMotion() ? 0 : 600);
}

async function closeWindow() {
    try {
        await invoke('close_quickcopy');
    } catch {
        // Nothing to lose by staying open.
    }
}

async function openMain() {
    try {
        await invoke('open_main_window');
    } catch {
        showError('Could not open Prompt Library. Your prompts are safe. Open it from the menu bar or taskbar icon.');
    }
}

// ─── Events ─────────────────────────────────────────────────────
search.addEventListener('input', () => {
    clearError();
    selected = 0;
    renderList();
});

search.addEventListener('keydown', (event) => {
    if (event.isComposing) return;
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
        event.preventDefault();
        selected = Model.moveSelection(selected, event.key === 'ArrowDown' ? 1 : -1, matches.length);
        updateSelection();
    } else if (event.key === 'Enter') {
        event.preventDefault();
        if (!event.repeat && selected >= 0) choose(selected);
    }
});

// Keep focus in the search box when a row is clicked; hover never moves selection.
list.addEventListener('mousedown', (event) => event.preventDefault());
list.addEventListener('click', (event) => {
    const row = event.target.closest('.qc-option');
    if (row) choose(Number(row.dataset.index));
});

fillForm.addEventListener('submit', (event) => {
    event.preventDefault();
    fillAndCopy();
});
backButton.addEventListener('click', closeFillForm);
openMainButton.addEventListener('click', openMain);
openFullButton.addEventListener('click', openMain);

document.addEventListener('keydown', (event) => {
    if (event.key !== 'Escape' || event.isComposing) return;
    event.preventDefault();
    if (fillPrompt) closeFillForm();
    else closeWindow();
});

// ─── Boot ───────────────────────────────────────────────────────
load();
(async () => {
    for (let i = 0; i < 20 && !window.__TAURI__?.event; i++) {
        await new Promise(resolve => setTimeout(resolve, 100));
    }
    try {
        await window.__TAURI__?.event?.listen('quickcopy-opened', () => { load(); });
    } catch {
        // Without the event the window still works; it just keeps its last state.
    }
})();
