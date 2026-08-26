/* ═══════════════════════════════════════════════════════════════
   Quick Save – Compact prompt saver (Tauri v2)
   ═══════════════════════════════════════════════════════════════ */

// ─── Platform Detection ────────────────────────────────────────
(function detectPlatform() {
    const ua = (navigator.userAgent || '').toLowerCase();
    const platform = (navigator.platform || '').toLowerCase();
    let p = 'windows';
    if (ua.includes('mac') || platform.includes('mac') || ua.includes('iphone') || ua.includes('ipad')) {
        p = 'macos';
    } else if (ua.includes('linux')) {
        p = 'linux';
    }
    document.documentElement.setAttribute('data-platform', p);
})();

async function invoke(cmd, args) {
    for (let i = 0; i < 20; i++) {
        if (window.__TAURI__ && window.__TAURI__.core) {
            try {
                return await window.__TAURI__.core.invoke(cmd, args);
            } catch (error) {
                const message = typeof error === 'string'
                    ? error
                    : (error?.message || 'Something went wrong. Please try again.');
                showQuickSaveMessage(message, true);
                throw error;
            }
        }
        await new Promise(resolve => setTimeout(resolve, 100));
    }
    console.error('Tauri API not available for command:', cmd);
    return null;
}

// ─── DOM ────────────────────────────────────────────────────────
const qsFolder = document.getElementById('qsFolder');
const qsName = document.getElementById('qsName');
const qsText = document.getElementById('qsText');
const qsSave = document.getElementById('qsSave');
const qsCancel = document.getElementById('qsCancel');
const qsClose = document.getElementById('qsClose');
const qsToast = document.getElementById('qsToast');
const qsToastMessage = document.getElementById('qsToastMessage');

function showQuickSaveMessage(message, isError = false) {
    qsToastMessage.textContent = message;
    qsToast.classList.toggle('error', isError);
    qsToast.classList.add('visible');
    setTimeout(() => qsToast.classList.remove('visible'), 2600);
}

// ─── Auto-Resize Textarea ──────────────────────────────────────
function autoResize() {
    qsText.style.height = 'auto';
    const maxH = window.innerHeight * 0.55;
    qsText.style.height = Math.min(qsText.scrollHeight, maxH) + 'px';
}

qsText.addEventListener('input', autoResize);

// ─── Init ───────────────────────────────────────────────────────
async function init() {
    // Load theme
    const settings = await invoke('get_settings');
    if (settings) {
        document.documentElement.setAttribute('data-theme', settings.theme || 'dark');
    }

    // Load folders
    const folders = await invoke('get_folders');
    if (folders && folders.length > 0) {
        qsFolder.replaceChildren(...folders.map(f => {
            const option = document.createElement('option');
            option.value = f.id;
            option.textContent = `${f.name} (${f.prompts.length})`;
            return option;
        }));

        // Pre-select the most recently used folder
        const lastFolderId = localStorage.getItem('qs_last_folder');
        if (lastFolderId && folders.some(f => f.id === lastFolderId)) {
            qsFolder.value = lastFolderId;
        }
    } else {
        qsFolder.innerHTML = '<option value="">No folders</option>';
    }

    // Auto-focus the prompt text directly
    setTimeout(() => qsText.focus(), 150);
}

// ─── Save ───────────────────────────────────────────────────────
async function savePrompt() {
    const folderId = qsFolder.value;
    const text = qsText.value.trim();
    // Name is optional - auto-generate from text if empty
    let name = qsName.value.trim();

    if (!folderId) return;
    if (!text) {
        qsText.focus();
        return;
    }

    if (!name) {
        name = text.substring(0, 35).replace(/\n/g, ' ');
        if (text.length > 35) name += '…';
    }

    // Remember the folder for next time
    localStorage.setItem('qs_last_folder', folderId);

    await invoke('create_prompt', {
        folderId: folderId,
        name: name,
        text: text,
        tags: [],
        images: [],
    });

    // Show success toast then close
    showQuickSaveMessage('Saved');
    setTimeout(async () => {
        await invoke('close_quicksave');
    }, 600);
}

// ─── Close ──────────────────────────────────────────────────────
async function closeWindow() {
    await invoke('close_quicksave');
}

// ─── Event Listeners ────────────────────────────────────────────
qsSave.addEventListener('click', savePrompt);
qsCancel.addEventListener('click', closeWindow);
qsClose.addEventListener('click', closeWindow);

document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') {
        closeWindow();
    }
    if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {
        e.preventDefault();
        savePrompt();
    }
});

// ─── Boot ───────────────────────────────────────────────────────
init();
