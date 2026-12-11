/* ═══════════════════════════════════════════════════════════════
   Prompt Library – Application Logic (Tauri v2)
   ═══════════════════════════════════════════════════════════════ */

// ─── Platform Detection ────────────────────────────────────────
// Tag the document so CSS can render native chrome conventions
// (traffic-light style buttons on macOS, sharper right-side controls on Windows).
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
    // Wait for Tauri to be ready (up to 2 seconds)
    for (let i = 0; i < 20; i++) {
        if (window.__TAURI__ && window.__TAURI__.core) {
            try {
                return await window.__TAURI__.core.invoke(cmd, args);
            } catch (error) {
                const message = typeof error === 'string'
                    ? error
                    : (error?.message || 'Something went wrong. Please try again.');
                console.error(`Command failed (${cmd}):`, error);
                window.dispatchEvent(new CustomEvent('app-error', { detail: message }));
                throw error;
            } finally {
                if (/^(set_|add_|create_|update_|rename_|delete_|move_|reorder_|toggle_|restore_|recover_|reset_|start_fresh_library|discard_|retry_attachment_cleanup)/.test(cmd)) scheduleRuntimeRefresh();
            }
        }
        await new Promise(resolve => setTimeout(resolve, 100));
    }
    console.error('Tauri API not available for command:', cmd);
    return null;
}

// Helper to convert a local file path to a URL the webview can load
function filePathToUrl(filePath) {
    if (!filePath) return '';
    if (filePath.startsWith('data:image/')) return filePath;
    // Tauri v2: use convertFileSrc if available, otherwise use asset:// protocol
    if (window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.convertFileSrc) {
        return window.__TAURI__.core.convertFileSrc(filePath);
    }
    // Fallback: convert path to asset:// URL
    const normalized = filePath.replace(/\\/g, '/');
    return 'asset://localhost/' + normalized;
}

// ─── State ─────────────────────────────────────────────────────
let folders = [];
let activeFolderId = null;
let editingPromptId = null;
let contextFolderId = null;
let modalImages = []; // { filename, dataUrl }
let pendingModalAttachments = new Set();
let pendingSettingsAttachments = new Set();
let attachmentCleanupQueue = Promise.resolve();
let emptyStateMode = 'first-run';
let modalReturnFocus = null;
let variableDialogResolve = null;
let variableReturnFocus = null;
let currentSort = 'newest';
let visiblePromptCount = 100;
let visiblePromptKey = '';
let appSettings = {
    theme: 'dark',
    shortcut: 'CommandOrControl+Shift+S',
    quickcopy_shortcut: '',
    sidebar_background: '',
    main_background: '',
    glass_mode: 'apple',
    surface_opacity: 0.82,
    surface_brightness: 1,
    card_opacity: 0.78,
    glass_blur: 14,
    background_visibility: 0.24,
    accent_color: '#79BFFF',
};
let settingsDraft = null;
let settingsDirty = false;
let pendingWorkspaceBackground = '';

// ─── DOM References ────────────────────────────────────────────
const $ = (sel) => document.querySelector(sel);
const $$ = (sel) => document.querySelectorAll(sel);

const folderList = $('#folderList');
const promptGrid = $('#promptGrid');
const emptyState = $('#emptyState');
const emptyStateEyebrow = $('#emptyStateEyebrow');
const emptyStateTitle = $('#emptyStateTitle');
const emptyStateDescription = $('#emptyStateDescription');
const emptyStatePrimary = $('#emptyStatePrimary');
const emptyStateSecondary = $('#emptyStateSecondary');
const emptyStatePrivacy = $('#emptyStatePrivacy');
const folderTitle = $('#folderTitle');
const folderBadge = $('#folderBadge');
const promptCount = $('#promptCount');
const searchInput = $('#searchInput');
const modalOverlay = $('#modalOverlay');
const modalTitle = $('#modalTitle');
const modalSubtitle = $('#modalSubtitle');
const modalSaveBtn = $('#modalSave');
const promptForm = $('#promptForm');
const folderForm = $('#folderForm');
const promptName = $('#promptName');
const promptText = $('#promptText');
const promptTags = $('#promptTags');
const promptTagChips = $('#promptTagChips');
const promptFormError = $('#promptFormError');
const promptOptionsToggle = $('#promptOptionsToggle');
const promptOptionsSummary = $('#promptOptionsSummary');
const promptOptionalFields = $('#promptOptionalFields');
const variableOverlay = $('#variableOverlay');
const variableTitle = $('#variableTitle');
const variableDescription = $('#variableDescription');
const variableForm = $('#variableForm');
const variableFields = $('#variableFields');
const variableFormError = $('#variableFormError');
const imagePreviewList = $('#imagePreviewList');
const imageUploadZone = $('#imageUploadZone');
const imageUploadBtn = $('#imageUploadBtn');
const contextMenu = $('#contextMenu');
const toast = $('#toast');
const toastMessage = $('#toastMessage');
const lightboxOverlay = $('#lightboxOverlay');
const lightboxImg = $('#lightboxImg');
const lightboxClose = $('#lightboxClose');
const sidebar = $('#sidebar');
const mainContent = $('#mainContent');
const appLayout = $('.app-layout');
const sidebarCollapseBtn = $('#sidebarCollapseBtn');
const sidebarExpandBtn = $('#sidebarExpandBtn');
const confirmOverlay = $('#confirmOverlay');
const confirmTitle = $('#confirmTitle');
const confirmDesc = $('#confirmDesc');
const confirmOk = $('#confirmOk');
const confirmCancel = $('#confirmCancel');
const sortMenu = $('#sortMenu');
const sortBtn = $('#sortBtn');
const charCount = $('#charCount');
const charCounter = $('#charCounter');
const workspaceBgPreview = $('#workspaceBgPreview');
const workspaceBgStatus = $('#workspaceBgStatus');
const workspaceBgUploadBtn = $('#workspaceBgUploadBtn');
const workspaceBgClearBtn = $('#workspaceBgClearBtn');
const themeTransitionLayer = $('#themeTransitionLayer');
const appBackground = $('#appBackground');
const themeToggleBtn = $('#themeToggle');
const surfaceGlassSlider = $('#surfaceGlassSlider');
const surfaceBrightnessSlider = $('#surfaceBrightnessSlider');
const bgVisibilitySlider = $('#bgVisibilitySlider');
const surfaceGlassValue = $('#surfaceGlassValue');
const surfaceBrightnessValue = $('#surfaceBrightnessValue');
const bgVisibilityValue = $('#bgVisibilityValue');
const accentColorPicker = $('#accentColorPicker');
const accentColorValue = $('#accentColorValue');
const accentColorChip = $('#accentColorChip');
const backupLibraryBtn = $('#backupLibraryBtn');
const restoreLibraryBtn = $('#restoreLibraryBtn');
const libraryBackupStatus = $('#libraryBackupStatus');
const libraryHealthStatus = $('#libraryHealthStatus');
let libraryHealthInProgress = false;
let runtimeLibraryReady = false;
const checkLibraryHealthBtn = $('#checkLibraryHealthBtn');
const recoveryOverlay = $('#recoveryOverlay');
const recoveryDetail = $('#recoveryDetail');
const recoverAutomaticBtn = $('#recoverAutomaticBtn');
const recoverPortableBtn = $('#recoverPortableBtn');
const startFreshBtn = $('#startFreshBtn');

// ─── Helpers ───────────────────────────────────────────────────
const escapeHtml = window.PromptLibraryEscape.escapeHtml;

function formatDate(iso) {
    if (!iso) return '';
    const d = new Date(iso);
    const now = new Date();
    const diff = now - d;
    if (diff < 60000) return 'Just now';
    if (diff < 3600000) {
        const m = Math.floor(diff / 60000);
        return `${m}m ago`;
    }
    if (diff < 86400000) {
        const h = Math.floor(diff / 3600000);
        return `${h}h ago`;
    }
    if (diff < 604800000) {
        const days = Math.floor(diff / 86400000);
        return `${days}d ago`;
    }
    return d.toLocaleDateString('en-US', { month: 'short', day: 'numeric' });
}

let toastHideTimer;
function showToast(message = 'Copied to clipboard!') {
    clearTimeout(toastHideTimer);
    toastMessage.textContent = message;
    toast.classList.add('visible');
    toastHideTimer = setTimeout(() => toast.classList.remove('visible'), 2200);
}

const frozenControlGroups = new WeakMap();
function setControlsBusy(container, busy) {
    const dialog = container.matches('[role="dialog"]') ? container : container.querySelector('[role="dialog"]') || container;
    if (busy) {
        if (frozenControlGroups.has(container)) return;
        const controls = [...container.querySelectorAll('input, textarea, select, button')];
        frozenControlGroups.set(container, { controls: controls.map(control => [control, control.disabled]), focus: document.activeElement });
        controls.forEach(control => { control.disabled = true; });
        dialog.setAttribute('aria-busy', 'true');
        dialog.tabIndex = -1;
        dialog.focus({ preventScroll: true });
    } else {
        const previous = frozenControlGroups.get(container);
        if (!previous) return;
        previous.controls.forEach(([control, disabled]) => { control.disabled = disabled; });
        frozenControlGroups.delete(container);
        dialog.removeAttribute('aria-busy');
        if (container.classList.contains('active') && document.activeElement === dialog && previous.focus instanceof HTMLElement && previous.focus.isConnected) previous.focus.focus();
    }
}

function trapFocusWithin(container, event) {
    const focusable = [...container.querySelectorAll(
        'button:not([disabled]):not([hidden]), input:not([disabled]):not([hidden]), select:not([disabled]), textarea:not([disabled]):not([hidden]), summary, a[href], [tabindex]:not([tabindex="-1"])'
    )].filter(element => element.offsetParent !== null);
    if (!focusable.length) {
        event.preventDefault();
        const dialog = container.querySelector('[role="dialog"]') || container;
        dialog.tabIndex = -1;
        dialog.focus({ preventScroll: true });
        return;
    }

    const first = focusable[0];
    const last = focusable[focusable.length - 1];
    if (event.shiftKey && (document.activeElement === first || !focusable.includes(document.activeElement))) {
        event.preventDefault();
        last.focus();
    } else if (!event.shiftKey && (document.activeElement === last || !focusable.includes(document.activeElement))) {
        event.preventDefault();
        first.focus();
    }
}

function closeVariableDialog(result = null) {
    variableOverlay.classList.remove('active');
    variableOverlay.setAttribute('aria-hidden', 'true');
    variableOverlay.setAttribute('inert', '');
    const resolve = variableDialogResolve;
    variableDialogResolve = null;
    if (resolve) resolve(result);
    if (variableReturnFocus instanceof HTMLElement && document.contains(variableReturnFocus)) {
        variableReturnFocus.focus();
    }
    variableReturnFocus = null;
}

function showVariableDialog(prompt, variables, returnFocus) {
    if (variableDialogResolve) closeVariableDialog(null);
    variableReturnFocus = returnFocus || document.activeElement;
    variableTitle.textContent = `Complete “${prompt.name}”`;
    variableDescription.textContent = variables.length === 1
        ? 'Fill in this detail. It is used only for this copy and is not saved.'
        : `Fill in these ${variables.length} details. They are used only for this copy and are not saved.`;
    variableFormError.textContent = '';
    variableFormError.classList.remove('visible');
    variableFields.replaceChildren();

    variables.forEach((variable, index) => {
        const group = document.createElement('div');
        group.className = 'variable-field';

        const label = document.createElement('label');
        const inputId = `variableInput${index}`;
        const readableName = window.PromptLibraryTemplates.formatVariableLabel(variable.name);
        label.className = 'form-label variable-field-label';
        label.htmlFor = inputId;
        label.textContent = readableName;

        const textarea = document.createElement('textarea');
        textarea.className = 'form-textarea variable-input';
        textarea.id = inputId;
        textarea.rows = 2;
        textarea.maxLength = 50000;
        textarea.dataset.variableKey = variable.key;
        textarea.placeholder = `Enter ${readableName.toLocaleLowerCase()}`;
        textarea.autocomplete = 'off';
        textarea.setAttribute('aria-describedby', `${inputId}Token`);
        textarea.addEventListener('input', () => {
            textarea.removeAttribute('aria-invalid');
            variableFormError.textContent = '';
            variableFormError.classList.remove('visible');
        });

        const token = document.createElement('small');
        token.className = 'variable-token';
        token.id = `${inputId}Token`;
        token.textContent = `Replaces {{${variable.name}}}`;

        group.append(label, textarea, token);
        variableFields.append(group);
    });

    variableOverlay.removeAttribute('inert');
    variableOverlay.setAttribute('aria-hidden', 'false');
    variableOverlay.classList.add('active');
    variableFields.querySelector('.variable-input')?.focus();
    return new Promise(resolve => {
        variableDialogResolve = resolve;
    });
}

async function copyPrompt(prompt, triggerElement) {
    const variables = window.PromptLibraryTemplates.extractTemplateVariables(prompt.text);
    if (variables.length > 50) {
        showToast('This prompt has too many fill-in fields. Edit it to use 50 or fewer.');
        return;
    }

    let text = prompt.text;
    if (variables.length) {
        const values = await showVariableDialog(prompt, variables, triggerElement);
        if (!values) return;
        text = window.PromptLibraryTemplates.fillTemplate(prompt.text, values);
    }

    const copied = await invoke('copy_to_clipboard', { text });
    showToast(copied
        ? (variables.length ? 'Completed prompt copied' : 'Copied to clipboard!')
        : 'Could not copy to the clipboard');
}

function formatBytes(bytes) {
    const value = Number(bytes) || 0;
    if (value < 1024) return `${value} B`;
    if (value < 1024 * 1024) return `${(value / 1024).toFixed(1)} KB`;
    return `${(value / (1024 * 1024)).toFixed(1)} MB`;
}

function totalPromptCount() {
    return folders.reduce((total, folder) => total + (folder.prompts?.length || 0), 0);
}

function renderEmptyState(folderPromptCount, query) {
    const model = window.PromptLibraryOnboarding.getEmptyStateModel({
        folderPromptCount,
        totalPromptCount: totalPromptCount(),
        query,
    });
    emptyStateMode = model.mode;
    emptyState.dataset.mode = model.mode;
    emptyStateEyebrow.textContent = model.eyebrow;
    emptyStateTitle.textContent = model.title;
    emptyStateDescription.textContent = model.description;
    emptyStatePrimary.textContent = model.primaryLabel;
    emptyStateSecondary.hidden = !model.showRestore;
    emptyStatePrivacy.hidden = !model.showPrivacy;
    // Declared here rather than at the top of the file because the starter
    // controls are defined further down, next to the rest of their behaviour.
    const starterButton = document.getElementById('emptyStateStarter');
    if (starterButton) starterButton.hidden = !model.showStarter;
}

let recoveryCheckInProgress = false;
window.addEventListener('app-error', async (event) => {
    showToast(event.detail || 'Something went wrong. Please try again.');
    const api = window.__TAURI__?.core;
    if (!api || recoveryCheckInProgress) return;
    recoveryCheckInProgress = true;
    try {
        // Use the raw API here: a failed status check must not recursively emit
        // app-error. A failed rollback needs a visible recovery route immediately.
        const status = await api.invoke('get_library_status');
        if (status && !status.ready) showRecovery(status);
    } catch {
        // Retain the original actionable error when status is unavailable.
    } finally {
        recoveryCheckInProgress = false;
    }
});

// Roughly half the calls into the backend are not individually guarded, and a
// Tauri command that returns Err rejects its promise. Without this the failure
// was invisible: the state assignment never happened, the re-render never ran,
// and the user saw the action quietly do nothing. Commands reject with the
// message string the backend chose, which is already written for users.
window.addEventListener('unhandledrejection', (event) => {
    const reason = event.reason;
    const message = typeof reason === 'string'
        ? reason
        : (reason && reason.message) || 'Something went wrong. Please try again.';
    showToast(message);
    // Left unprevented so the original rejection still reaches the console.
});

function escapeCssUrl(url) {
    return String(url || '').replace(/"/g, '\\"');
}

function clampNumber(value, min, max, fallback) {
    const number = Number(value);
    if (!Number.isFinite(number)) return fallback;
    return Math.min(max, Math.max(min, number));
}

function sanitizeHexColor(value, fallback = '#79BFFF') {
    const normalized = String(value || '').trim();
    const match = normalized.match(/^#?([0-9a-fA-F]{6})$/);
    if (!match) return fallback.toUpperCase();
    return `#${match[1].toUpperCase()}`;
}

function hexToRgb(hex) {
    const normalized = sanitizeHexColor(hex).slice(1);
    return {
        r: parseInt(normalized.slice(0, 2), 16),
        g: parseInt(normalized.slice(2, 4), 16),
        b: parseInt(normalized.slice(4, 6), 16),
    };
}

function mixRgb(a, b, weight = 0.5) {
    const amount = clampNumber(weight, 0, 1, 0.5);
    return {
        r: Math.round(a.r + (b.r - a.r) * amount),
        g: Math.round(a.g + (b.g - a.g) * amount),
        b: Math.round(a.b + (b.b - a.b) * amount),
    };
}

function rgbToCss(rgb) {
    return `rgb(${rgb.r}, ${rgb.g}, ${rgb.b})`;
}

function rgbaToCss(rgb, alpha) {
    return `rgba(${rgb.r}, ${rgb.g}, ${rgb.b}, ${alpha})`;
}

async function resolveStoredImageUrl(filename) {
    if (!filename) return '';
    const path = await invoke('get_image_path', { filename });
    return path ? filePathToUrl(path) : '';
}

function getWorkspaceBackgroundFilename(settings = appSettings) {
    return settings?.main_background || settings?.sidebar_background || '';
}

function applyWorkspaceBackground(imageUrl) {
    const backgroundValue = imageUrl ? `url("${escapeCssUrl(imageUrl)}")` : 'none';
    document.body.style.setProperty('--workspace-bg-image', backgroundValue);
    appBackground?.style.setProperty('--app-bg-image', backgroundValue);
}

function updateBackgroundPreview(previewEl, statusEl, clearBtn, imageUrl, hasImage, areaLabel) {
    if (!previewEl || !statusEl || !clearBtn) return;
    previewEl.style.setProperty('--preview-image', imageUrl ? `url("${escapeCssUrl(imageUrl)}")` : 'none');
    previewEl.classList.toggle('is-empty', !hasImage);

    const label = previewEl.querySelector('span');
    if (label) {
        label.textContent = hasImage ? 'Custom image' : 'No image';
    }

    statusEl.textContent = hasImage ? `${areaLabel} background active` : 'No image selected';
    clearBtn.disabled = !hasImage;
}

let workspacePreviewGeneration = 0;
async function previewWorkspaceBackground(backgroundFilename) {
    const generation = ++workspacePreviewGeneration;
    const backgroundUrl = await resolveStoredImageUrl(backgroundFilename);
    if (generation !== workspacePreviewGeneration) return;

    applyWorkspaceBackground(backgroundUrl);
    document.body.classList.toggle('has-workspace-image', !!backgroundFilename);
    updateBackgroundPreview(
        workspaceBgPreview,
        workspaceBgStatus,
        workspaceBgClearBtn,
        backgroundUrl,
        !!backgroundFilename,
        'Window'
    );
}

async function applyWorkspaceBackgrounds(settings = appSettings) {
    await previewWorkspaceBackground(getWorkspaceBackgroundFilename(settings));
}

function normalizeGlassSettings(settings = appSettings) {
    const glassMode = 'apple';
    const surfaceOpacity = clampNumber(settings.surface_opacity, 0.08, 0.98, 0.82);
    const surfaceBrightness = clampNumber(settings.surface_brightness, 0.72, 1.38, 1);
    const backgroundVisibility = clampNumber(settings.background_visibility, 0, 1, 0.24);
    const revealRatio = backgroundVisibility;
    const brightnessRatio = clampNumber((surfaceBrightness - 0.72) / 0.66, 0, 1, 0.42);
    const cardOpacity = clampNumber(
        surfaceOpacity + 0.04 - revealRatio * 0.07,
        0.18,
        0.96,
        0.78
    );
    const glassBlur = Math.round(clampNumber(
        9 + (1 - revealRatio) * 7 + surfaceOpacity * 5 + (surfaceBrightness - 1) * 10,
        6,
        26,
        14
    ));
    const accentColor = sanitizeHexColor(settings.accent_color, '#79BFFF');
    const glassEdgeOpacity = clampNumber(0.08 + brightnessRatio * 0.08, 0.08, 0.18, 0.14);
    const glassHighlightOpacity = clampNumber(0.1 + brightnessRatio * 0.16, 0.1, 0.28, 0.18);
    const surfaceTopGlowOpacity = clampNumber(0.04 + brightnessRatio * 0.15, 0.04, 0.2, 0.08);

    return {
        ...settings,
        glass_mode: glassMode,
        surface_opacity: surfaceOpacity,
        surface_brightness: surfaceBrightness,
        card_opacity: cardOpacity,
        glass_blur: glassBlur,
        background_visibility: backgroundVisibility,
        accent_color: accentColor,
        glass_edge_opacity: glassEdgeOpacity,
        glass_highlight_opacity: glassHighlightOpacity,
        surface_top_glow_opacity: surfaceTopGlowOpacity,
    };
}

function syncGlassControls(settings = appSettings) {
    const normalized = normalizeGlassSettings(settings);
    const surfaceOpacity = Math.round(normalized.surface_opacity * 100);
    const surfaceBrightness = Math.round(normalized.surface_brightness * 100);
    const backgroundVisibility = Math.round(normalized.background_visibility * 100);
    const accentColor = normalized.accent_color;

    if (surfaceGlassSlider) surfaceGlassSlider.value = String(surfaceOpacity);
    if (surfaceBrightnessSlider) surfaceBrightnessSlider.value = String(surfaceBrightness);
    if (bgVisibilitySlider) bgVisibilitySlider.value = String(backgroundVisibility);
    if (accentColorPicker) accentColorPicker.value = accentColor.toLowerCase();

    if (surfaceGlassValue) surfaceGlassValue.textContent = `${surfaceOpacity}%`;
    if (surfaceBrightnessValue) surfaceBrightnessValue.textContent = `${surfaceBrightness}%`;
    if (bgVisibilityValue) bgVisibilityValue.textContent = `${backgroundVisibility}%`;
    if (accentColorValue) accentColorValue.textContent = accentColor;
    if (accentColorChip) accentColorChip.style.background = accentColor;
}

function applyAccentColor(settings = appSettings) {
    const accentColor = sanitizeHexColor(settings.accent_color, '#79BFFF');
    const base = hexToRgb(accentColor);
    const white = { r: 255, g: 255, b: 255 };
    const deepBlue = { r: 25, g: 58, b: 108 };
    const inkBlue = { r: 23, g: 50, b: 78 };
    const accentHover = mixRgb(base, white, 0.12);
    const accentText = document.documentElement.getAttribute('data-theme') === 'light'
        ? rgbToCss(mixRgb(base, inkBlue, 0.58))
        : rgbToCss(mixRgb(base, white, 0.5));
    const buttonStart = mixRgb(base, white, 0.28);
    const buttonMid = mixRgb(base, white, 0.1);
    const buttonEnd = mixRgb(base, deepBlue, 0.24);
    const buttonStartHover = mixRgb(buttonStart, white, 0.12);
    const buttonMidHover = mixRgb(buttonMid, white, 0.1);
    const buttonEndHover = mixRgb(buttonEnd, white, 0.08);

    document.documentElement.style.setProperty('--accent', accentColor);
    document.documentElement.style.setProperty('--accent-hover', rgbToCss(accentHover));
    document.documentElement.style.setProperty('--accent-subtle', rgbaToCss(base, 0.14));
    document.documentElement.style.setProperty('--accent-glow', rgbaToCss(base, 0.2));
    document.documentElement.style.setProperty('--accent-text', accentText);
    document.documentElement.style.setProperty('--accent-ring', rgbaToCss(base, 0.24));
    document.documentElement.style.setProperty(
        '--button-accent',
        `linear-gradient(180deg, rgba(255, 255, 255, 0.24) 0%, rgba(255, 255, 255, 0.06) 34%, rgba(255, 255, 255, 0) 100%), linear-gradient(180deg, ${rgbToCss(buttonStart)} 0%, ${rgbToCss(buttonMid)} 48%, ${rgbToCss(buttonEnd)} 100%)`
    );
    document.documentElement.style.setProperty(
        '--button-accent-hover',
        `linear-gradient(180deg, rgba(255, 255, 255, 0.3) 0%, rgba(255, 255, 255, 0.08) 34%, rgba(255, 255, 255, 0) 100%), linear-gradient(180deg, ${rgbToCss(buttonStartHover)} 0%, ${rgbToCss(buttonMidHover)} 48%, ${rgbToCss(buttonEndHover)} 100%)`
    );
}

function applyGlassSettings(settings = appSettings) {
    const normalizedSettings = normalizeGlassSettings(settings);
    const surfaceOpacity = normalizedSettings.surface_opacity;
    const cardOpacity = normalizedSettings.card_opacity;
    const glassBlur = normalizedSettings.glass_blur;
    const backgroundVisibility = normalizedSettings.background_visibility;
    const glassEdgeOpacity = normalizedSettings.glass_edge_opacity;
    const glassHighlightOpacity = normalizedSettings.glass_highlight_opacity;
    const surfaceTopGlowOpacity = normalizedSettings.surface_top_glow_opacity;

    document.documentElement.removeAttribute('data-glass-style');
    document.documentElement.style.setProperty('--surface-glass-opacity', surfaceOpacity.toFixed(2));
    document.documentElement.style.setProperty('--card-glass-opacity', cardOpacity.toFixed(2));
    document.documentElement.style.setProperty('--glass-blur-strength', `${glassBlur}px`);
    document.documentElement.style.setProperty('--background-image-strength', backgroundVisibility.toFixed(2));
    document.documentElement.style.setProperty('--glass-edge-opacity', glassEdgeOpacity.toFixed(2));
    document.documentElement.style.setProperty('--glass-highlight-opacity', glassHighlightOpacity.toFixed(2));
    document.documentElement.style.setProperty('--surface-top-glow-opacity', surfaceTopGlowOpacity.toFixed(2));

    applyAccentColor(normalizedSettings);
    syncGlassControls(normalizedSettings);
    return normalizedSettings;
}

function collectGlassSettingsFromControls() {
    return normalizeGlassSettings({
        glass_mode: 'apple',
        surface_opacity: clampNumber((surfaceGlassSlider?.value || 82) / 100, 0.08, 0.98, 0.82),
        surface_brightness: clampNumber((surfaceBrightnessSlider?.value || 100) / 100, 0.72, 1.38, 1),
        background_visibility: clampNumber((bgVisibilitySlider?.value || 24) / 100, 0, 1, 0.24),
        accent_color: sanitizeHexColor(accentColorPicker?.value, '#79BFFF'),
    });
}

async function hydrateSettings(settings) {
    if (!settings) return;
    appSettings = { ...appSettings, ...settings };
    document.documentElement.setAttribute('data-theme', appSettings.theme || 'dark');

    if (typeof shortcutDisplay !== 'undefined' && shortcutDisplay) {
        shortcutDisplay.textContent = appSettings.shortcut || 'CommandOrControl+Shift+S';
    }
    renderQuickCopyShortcut();

    appSettings = applyGlassSettings(appSettings);
    await applyWorkspaceBackgrounds(appSettings);
}

// ─── Confirmation Dialog ───────────────────────────────────────
let confirmResolve = null;
let confirmReturnFocus = null;

function showConfirm(title, desc, confirmLabel = 'Delete') {
    if (confirmResolve) return Promise.reject(new Error('A confirmation is already open'));
    confirmReturnFocus = document.activeElement;
    confirmTitle.textContent = title;
    confirmDesc.textContent = desc;
    confirmOk.textContent = confirmLabel;
    confirmOverlay.removeAttribute('inert');
    confirmOverlay.setAttribute('aria-hidden', 'false');
    confirmOverlay.classList.add('active');
    confirmCancel.focus();
    return new Promise((resolve) => {
        confirmResolve = resolve;
    });
}

function closeConfirm(confirmed) {
    confirmOverlay.classList.remove('active');
    confirmOverlay.setAttribute('aria-hidden', 'true');
    confirmOverlay.setAttribute('inert', '');
    if (confirmResolve) confirmResolve(confirmed);
    confirmResolve = null;
    confirmOk.textContent = 'Delete';
    if (confirmReturnFocus?.isConnected) confirmReturnFocus.focus();
    confirmReturnFocus = null;
}

confirmOk.addEventListener('click', () => closeConfirm(true));
confirmCancel.addEventListener('click', () => closeConfirm(false));

confirmOverlay.addEventListener('click', (e) => {
    if (e.target === confirmOverlay) closeConfirm(false);
});

// ─── Sidebar Collapse / Expand ─────────────────────────────────
let layoutRefreshTimer = null;
let sidebarRevealTimer = null;

function refreshWorkspaceLayout() {
    mainContent.classList.add('is-layout-shifting');
    clearTimeout(layoutRefreshTimer);
    layoutRefreshTimer = setTimeout(() => {
        mainContent.classList.remove('is-layout-shifting');
        window.dispatchEvent(new Event('resize'));
    }, 380);
}

function playSidebarReveal() {
    clearTimeout(sidebarRevealTimer);
    sidebar.classList.remove('is-revealing');
    void sidebar.offsetWidth;
    sidebar.classList.add('is-revealing');
    sidebarRevealTimer = setTimeout(() => {
        sidebar.classList.remove('is-revealing');
    }, 520);
}

function setSidebarCollapsed(collapsed) {
    const wasCollapsed = sidebar.classList.contains('collapsed');
    sidebar.classList.toggle('collapsed', collapsed);
    appLayout.classList.toggle('sidebar-collapsed', collapsed);
    sidebarExpandBtn.classList.toggle('is-visible', collapsed);
    if (!collapsed && wasCollapsed) {
        playSidebarReveal();
    }
    refreshWorkspaceLayout();
}

sidebarCollapseBtn.addEventListener('click', () => setSidebarCollapsed(true));
sidebarExpandBtn.addEventListener('click', () => setSidebarCollapsed(false));

// ─── Lightbox ──────────────────────────────────────────────────
let lightboxGeneration = 0;
let lightboxReturnFocus = null;
async function openOriginalImage(filename, trigger) {
    const generation = ++lightboxGeneration;
    lightboxReturnFocus = trigger || document.activeElement;
    lightboxImg.removeAttribute('src');
    lightboxOverlay.classList.add('active');
    lightboxOverlay.setAttribute('aria-busy', 'true');
    lightboxClose.focus();
    try {
        const path = await invoke('get_image_path', { filename });
        if (generation === lightboxGeneration && lightboxOverlay.classList.contains('active')) lightboxImg.src = filePathToUrl(path);
    } catch {
        if (generation === lightboxGeneration) { closeLightbox(); showToast('This image could not be opened. Your saved prompt is unchanged.'); }
    } finally {
        if (generation === lightboxGeneration) lightboxOverlay.removeAttribute('aria-busy');
    }
}

function closeLightbox() {
    lightboxGeneration++;
    lightboxOverlay.classList.remove('active');
    lightboxOverlay.removeAttribute('aria-busy');
    lightboxImg.removeAttribute('src');
    if (lightboxReturnFocus?.isConnected) lightboxReturnFocus.focus();
    lightboxReturnFocus = null;
}

const previewQueue = window.PromptLibraryMedia.createQueue();
const previewSessions = new WeakMap();
function releaseImagePreviews(container) {
    const session = previewSessions.get(container);
    if (session) { session.live = false; session.observer.disconnect(); previewSessions.delete(container); }
}
function bindImagePreviews(container, descriptors) {
    releaseImagePreviews(container);
    const session = { live: true, observer: null };
    const states = new WeakMap();
    session.observer = new IntersectionObserver(entries => {
        for (const entry of entries) {
            const image = entry.target;
            const state = states.get(image);
            state.version++;
            image.removeAttribute('src');
            if (!entry.isIntersecting || !session.live) continue;
            const version = state.version;
            const current = () => session.live && state.version === version && image.isConnected;
            previewQueue.run(() => window.__TAURI__.core.invoke('get_image_preview', { filename: state.source }), current)
                .then(url => {
                    if (current() && typeof url === 'string' && url.startsWith('data:image/png;base64,')) image.src = url;
                }).catch(() => {
                    if (current()) { image.alt = 'Preview unavailable'; image.title = 'Open image to try viewing the original.'; }
                });
        }
    }, { rootMargin: '100px' });
    previewSessions.set(container, session);
    descriptors.forEach(({ image, source, button }) => {
        states.set(image, { source, version: 0 });
        image.decoding = 'async';
        button.addEventListener('click', event => { event.stopPropagation(); openOriginalImage(source, button); });
        session.observer.observe(image);
    });
}

lightboxClose.addEventListener('click', closeLightbox);
lightboxOverlay.addEventListener('click', (e) => {
    if (e.target === lightboxOverlay) closeLightbox();
});

// ─── Render Functions ──────────────────────────────────────────
function renderFolders() {
    const totalPrompts = folders.reduce((sum, f) => sum + f.prompts.length, 0);
    promptCount.textContent = `${totalPrompts} prompt${totalPrompts !== 1 ? 's' : ''}`;

    folderList.innerHTML = folders.map((folder, index) => {
        const colorDot = folder.color
            ? `<span class="folder-color-dot" style="background:${escapeHtml(folder.color)}"></span>`
            : '';
        return `
        <div class="folder-item ${folder.id === activeFolderId ? 'active' : ''}"
             data-id="${escapeHtml(folder.id)}" draggable="true" style="--stagger:${index + 1}">
          ${colorDot}
          <svg class="folder-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/>
          </svg>
          <span class="folder-name">${escapeHtml(folder.name)}</span>
          <span class="folder-count">${folder.prompts.length}</span>
        </div>
      `;
    }).join('');

    // Click + context menu handlers
    folderList.querySelectorAll('.folder-item').forEach(el => {
        el.addEventListener('click', () => {
            activeFolderId = el.dataset.id;
            renderFolders();
            renderPrompts();
        });
        el.addEventListener('contextmenu', (e) => {
            e.preventDefault();
            contextFolderId = el.dataset.id;
            contextMenu.style.left = e.clientX + 'px';
            contextMenu.style.top = e.clientY + 'px';
            contextMenu.classList.add('visible');
        });

        // ── Folder drag & drop reorder ──
        el.addEventListener('dragstart', (e) => {
            const payload = JSON.stringify({ type: 'folder', folderId: el.dataset.id });
            e.dataTransfer.setData('text/plain', payload);
            e.dataTransfer.effectAllowed = 'move';
            el.classList.add('dragging');
        });
        el.addEventListener('dragend', () => el.classList.remove('dragging'));
        el.addEventListener('dragover', (e) => {
            e.preventDefault();
            e.dataTransfer.dropEffect = 'move';
            el.classList.add('drag-over');
        });
        el.addEventListener('dragleave', () => el.classList.remove('drag-over'));
        el.addEventListener('drop', async (e) => {
            e.preventDefault();
            el.classList.remove('drag-over');

            let payload;
            try { payload = JSON.parse(e.dataTransfer.getData('text/plain')); } catch { return; }

            // Handle prompt drop (move between folders)
            if (payload.type === 'prompt') {
                const toFolderId = el.dataset.id;
                if (payload.fromFolderId !== toFolderId) {
                    folders = await invoke('move_prompt', { fromFolderId: payload.fromFolderId, toFolderId, promptId: payload.promptId });
                    renderFolders();
                    renderPrompts();
                    showToast('Prompt moved!');
                }
                return;
            }

            // Handle folder reorder
            if (payload.type === 'folder') {
                if (!payload.folderId || payload.folderId === el.dataset.id) return;
                const ids = folders.map(f => f.id);
                const fromIdx = ids.indexOf(payload.folderId);
                const toIdx = ids.indexOf(el.dataset.id);
                if (fromIdx === -1 || toIdx === -1) return;
                ids.splice(fromIdx, 1);
                ids.splice(toIdx, 0, payload.folderId);
                folders = await invoke('reorder_folders', { folderIds: ids });
                renderFolders();
                renderPrompts();
            }
        });
    });
}

function renderPrompts() {
    releaseImagePreviews(promptGrid);
    const folder = folders.find(f => f.id === activeFolderId);
    if (!folder) return;

    folderTitle.textContent = folder.name;
    const query = searchInput.value.toLowerCase().trim();
    const promptKey = `${activeFolderId}\u0000${query}\u0000${currentSort}`;
    if (promptKey !== visiblePromptKey) {
        visiblePromptKey = promptKey;
        visiblePromptCount = 100;
    }
    let prompts = folder.prompts;

    if (query) {
        prompts = prompts.filter(p =>
            p.name.toLowerCase().includes(query) ||
            p.text.toLowerCase().includes(query) ||
            (p.tags && p.tags.some(t => t.toLowerCase().includes(query)))
        );
    }

    folderBadge.textContent = prompts.length;

    // Apply sort
    prompts = sortPrompts(prompts, currentSort);

    if (prompts.length === 0) {
        promptGrid.style.display = 'none';
        renderEmptyState(prompts.length, query);
        emptyState.style.display = 'flex';
        return;
    }

    promptGrid.style.display = 'grid';
    emptyState.style.display = 'none';

    promptGrid.innerHTML = prompts.slice(0, visiblePromptCount).map((p, i) => {
        const allTags = (p.tags || []).filter(t => t.trim());
        const visibleTags = allTags.slice(0, 3);
        const extraCount = allTags.length - 3;
        let tagsHtml = visibleTags
            .map(t => `<span class="tag">${escapeHtml(t.trim())}</span>`)
            .join('');
        if (extraCount > 0) {
            tagsHtml += `<span class="tag tag-more">+${extraCount} more</span>`;
        }

        const imagesHtml = (p.images && p.images.length > 0)
            ? `<div class="card-images">${p.images.slice(0, 3).map((img, idx) => {
                return `<button class="image-preview-open card-image-open" type="button" data-prompt-id="${escapeHtml(p.id)}" data-img-idx="${idx}" aria-label="Open image ${idx + 1}"><img class="card-image-thumb" alt="Image ${idx + 1}"></button>`;
            }).join('')}${p.images.length > 3 ? `<button class="card-images-more" type="button" data-id="${escapeHtml(p.id)}">+${p.images.length - 3} images</button>` : ''}</div>`
            : '';

        const dateHtml = p.updated_at || p.created_at
            ? `<span class="card-date">${formatDate(p.updated_at || p.created_at)}</span>`
            : '';

        const colorStripe = (folder && folder.color)
            ? `<div class="card-color-stripe" style="background:${escapeHtml(folder.color)}"></div>`
            : '';

        const starClass = p.favorite ? 'star-btn active' : 'star-btn';
        const hasVariables = window.PromptLibraryTemplates.extractTemplateVariables(p.text).length > 0;
        const copyLabel = hasVariables ? 'Fill & Copy' : 'Copy';

        return `
      <div class="prompt-card${p.favorite ? ' is-favorite' : ''}" data-id="${escapeHtml(p.id)}" style="animation-delay: ${Math.min(i * 0.06, 0.24)}s" draggable="true">
        ${colorStripe}
        <div class="card-header">
          <span class="card-name">${escapeHtml(p.name)}</span>
          <div class="card-actions">
            <button class="card-btn ${starClass}" data-id="${escapeHtml(p.id)}" title="${p.favorite ? 'Unpin' : 'Pin'}" aria-label="${p.favorite ? 'Unpin prompt' : 'Pin prompt'}">
              <svg viewBox="0 0 24 24" fill="${p.favorite ? 'currentColor' : 'none'}" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                <polygon points="12 2 15.09 8.26 22 9.27 17 14.14 18.18 21.02 12 17.77 5.82 21.02 7 14.14 2 9.27 8.91 8.26 12 2"/>
              </svg>
            </button>
            <button class="card-btn edit-btn" data-id="${escapeHtml(p.id)}" title="Edit" aria-label="Edit prompt">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                <path d="M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7"/>
                <path d="M18.5 2.5a2.121 2.121 0 0 1 3 3L12 15l-4 1 1-4 9.5-9.5z"/>
              </svg>
            </button>
            <button class="card-btn copy-btn" data-id="${escapeHtml(p.id)}" title="${copyLabel}" aria-label="${hasVariables ? 'Fill in variables and copy prompt' : 'Copy prompt'}">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                <rect x="9" y="9" width="13" height="13" rx="2" ry="2"/>
                <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/>
              </svg>
            </button>
            <button class="card-btn delete-btn" data-id="${escapeHtml(p.id)}" title="Delete" aria-label="Delete prompt">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                <polyline points="3 6 5 6 21 6"/>
                <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>
              </svg>
            </button>
          </div>
        </div>
        <p class="card-preview">${escapeHtml(p.text.length > 400 ? `${p.text.slice(0, 400)}…` : p.text)}</p>
        ${imagesHtml}
        <div class="card-footer">
          <div class="card-tags">${tagsHtml}</div>
          ${dateHtml}
          <button class="card-copy-main" data-id="${escapeHtml(p.id)}">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <rect x="9" y="9" width="13" height="13" rx="2" ry="2"/>
              <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/>
            </svg>
            ${copyLabel}
          </button>
        </div>
      </div>
    `;
    }).join('');

    if (prompts.length > visiblePromptCount) {
        const remaining = prompts.length - visiblePromptCount;
        const more = document.createElement('button');
        more.type = 'button';
        more.className = 'btn-secondary show-more-prompts';
        more.textContent = `Show more prompts (${remaining} remaining)`;
        more.addEventListener('click', () => {
            const previousCount = visiblePromptCount;
            visiblePromptCount += 100;
            renderPrompts();
            promptGrid.querySelectorAll('.prompt-card')[previousCount]
                ?.querySelector('.copy-btn')?.focus();
        });
        promptGrid.append(more);
    }

    // Card action handlers
    promptGrid.querySelectorAll('.copy-btn, .card-copy-main').forEach(btn => {
        btn.addEventListener('click', async (e) => {
            e.stopPropagation();
            const prompt = findPrompt(btn.dataset.id);
            if (prompt) {
                await copyPrompt(prompt, btn);
            }
        });
    });

    // Star / Favorite toggle
    promptGrid.querySelectorAll('.star-btn').forEach(btn => {
        btn.addEventListener('click', async (e) => {
            e.stopPropagation();
            folders = await invoke('toggle_favorite', { folderId: activeFolderId, promptId: btn.dataset.id });
            renderPrompts();
        });
    });

    promptGrid.querySelectorAll('.edit-btn').forEach(btn => {
        btn.addEventListener('click', (e) => {
            e.stopPropagation();
            openPromptModal(btn.dataset.id);
        });
    });

    // Delete with confirmation + animation
    promptGrid.querySelectorAll('.delete-btn').forEach(btn => {
        btn.addEventListener('click', async (e) => {
            e.stopPropagation();
            const promptId = btn.dataset.id;
            const prompt = findPrompt(promptId);
            if (!prompt) return;
            const folderId = activeFolderId;
            const expectedPrompt = window.PromptLibraryDrafts.promptSnapshot(prompt);
            const name = prompt.name;

            const confirmed = await showConfirm(
                `Delete "${name}"?`,
                'This prompt will be permanently removed.'
            );
            if (!confirmed) return;

            // Animate out
            const card = btn.closest('.prompt-card');
            if (card) {
                card.classList.add('card-removing');
                await new Promise(r => setTimeout(r, 320));
            }

            try {
                folders = await invoke('delete_prompt', { folderId, promptId, expectedPrompt });
                renderFolders(); renderPrompts();
            } catch (error) {
                card?.classList.remove('card-removing');
                await refreshCommittedFolders().catch(() => undefined);
                throw error;
            }
        });
    });

    // Double-click to edit
    promptGrid.querySelectorAll('.prompt-card').forEach(card => {
        card.addEventListener('dblclick', (e) => {
            // Don't trigger if clicking buttons or images
            if (e.target.closest('.card-btn, .card-copy-main, .card-image-open, .card-images-more, .star-btn')) return;
            openPromptModal(card.dataset.id);
        });

        // ── Prompt drag & drop (move between folders) ──
        card.addEventListener('dragstart', (e) => {
            const payload = JSON.stringify({ type: 'prompt', fromFolderId: activeFolderId, promptId: card.dataset.id });
            e.dataTransfer.setData('text/plain', payload);
            e.dataTransfer.effectAllowed = 'move';
            card.classList.add('dragging');
        });
        card.addEventListener('dragend', () => card.classList.remove('dragging'));
    });

    bindImagePreviews(promptGrid, [...promptGrid.querySelectorAll('.card-image-open')].map(button => ({
        image: button.querySelector('img'), button,
        source: findPrompt(button.dataset.promptId)?.images[Number(button.dataset.imgIdx)],
    })));
    promptGrid.querySelectorAll('.card-images-more').forEach(button => {
        button.addEventListener('click', event => { event.stopPropagation(); openPromptModal(button.dataset.id); });
    });
}

async function refreshCommittedFolders() {
    const latest = await invoke('get_folders');
    if (!Array.isArray(latest)) return;
    folders = latest;
    if (!folders.some(folder => folder.id === activeFolderId)) activeFolderId = folders[0]?.id || null;
    renderFolders(); renderPrompts();
}

function findPrompt(promptId) {
    const folder = folders.find(f => f.id === activeFolderId);
    if (!folder) return null;
    return folder.prompts.find(p => p.id === promptId);
}

// ─── Sort Logic ────────────────────────────────────────────────
function sortPrompts(prompts, mode) {
    const sorted = [...prompts];
    switch (mode) {
        case 'newest':
            sorted.sort((a, b) => new Date(b.created_at || 0) - new Date(a.created_at || 0));
            break;
        case 'oldest':
            sorted.sort((a, b) => new Date(a.created_at || 0) - new Date(b.created_at || 0));
            break;
        case 'name-asc':
            sorted.sort((a, b) => a.name.localeCompare(b.name));
            break;
        case 'name-desc':
            sorted.sort((a, b) => b.name.localeCompare(a.name));
            break;
        case 'updated':
            sorted.sort((a, b) => new Date(b.updated_at || b.created_at || 0) - new Date(a.updated_at || a.created_at || 0));
            break;
    }
    return sorted;
}

// ─── Image Preview Management ──────────────────────────────────
function updatePromptOptionsSummary() {
    const tagCount = modalTags.length;
    const parts = [];
    if (tagCount) parts.push(`${tagCount} tag${tagCount === 1 ? '' : 's'}`);
    if (modalImages.length) parts.push(`${modalImages.length} image${modalImages.length === 1 ? '' : 's'}`);
    promptOptionsSummary.textContent = parts.length ? parts.join(' · ') : 'Optional';
}

let modalTags = [];

function renderTagChips() {
    promptTagChips.replaceChildren(...modalTags.map((tag, index) => {
        const item = document.createElement('li');
        item.className = 'tag tag-chip';
        const label = document.createElement('span');
        label.textContent = tag;
        const remove = document.createElement('button');
        remove.type = 'button';
        remove.className = 'tag-chip-remove';
        remove.setAttribute('aria-label', `Remove tag ${tag}`);
        remove.textContent = '×';
        remove.addEventListener('click', () => {
            modalTags = modalTags.filter((_, i) => i !== index);
            renderTagChips();
            promptTags.focus();
        });
        item.append(label, remove);
        return item;
    }));
    promptTagChips.hidden = modalTags.length === 0;
    updatePromptOptionsSummary();
}

// Moves whatever is typed into the tag list and clears the box for the next tag.
function commitTagInput() {
    if (!promptTags.value.trim()) return;
    modalTags = window.PromptLibraryTags.addTags(modalTags, promptTags.value);
    promptTags.value = '';
    renderTagChips();
}

function setPromptOptionsExpanded(expanded) {
    promptOptionsToggle.setAttribute('aria-expanded', String(expanded));
    promptOptionsToggle.classList.toggle('is-expanded', expanded);
    promptOptionalFields.hidden = !expanded;
}

function clearPromptFormError() {
    promptFormError.textContent = '';
    promptFormError.classList.remove('visible');
    promptName.removeAttribute('aria-invalid');
    promptText.removeAttribute('aria-invalid');
}

function showPromptFormError(message, field) {
    promptFormError.textContent = message;
    promptFormError.classList.add('visible');
    field.setAttribute('aria-invalid', 'true');
    field.focus();
}

function renderImagePreviews() {
    releaseImagePreviews(imagePreviewList);
    imagePreviewList.innerHTML = modalImages.map((img, idx) => {
        return `
    <div class="image-preview-item" data-idx="${idx}">
      <button class="image-preview-open" type="button" aria-label="Open image ${idx + 1}"><img alt="Preview ${idx + 1}"></button>
      <button class="image-preview-remove" data-idx="${idx}" type="button" aria-label="Remove image ${idx + 1}">×</button>
    </div>
  `;
    }).join('');

    bindImagePreviews(imagePreviewList, [...imagePreviewList.querySelectorAll('.image-preview-item')].map((item, index) => ({
        image: item.querySelector('img'), button: item.querySelector('.image-preview-open'), source: modalImages[index].filename,
    })));

    // Remove buttons
    imagePreviewList.querySelectorAll('.image-preview-remove').forEach(btn => {
        btn.addEventListener('click', (e) => {
            e.stopPropagation();
            const idx = parseInt(btn.dataset.idx);
            modalImages.splice(idx, 1);
            renderImagePreviews();
        });
    });
    updatePromptOptionsSummary();
}

async function discardPendingAttachments(filenames) {
    const unique = [...new Set(filenames.filter(Boolean))];
    if (!unique.length) return;
    unique.forEach(filename => {
        pendingModalAttachments.delete(filename);
        pendingSettingsAttachments.delete(filename);
    });
    const cleanup = attachmentCleanupQueue
        .catch(() => undefined)
        .then(() => invoke('discard_attachments', { filenames: unique }));
    attachmentCleanupQueue = cleanup;
    try {
        await cleanup;
    } catch (error) {
        console.error('Could not clean up unused attachments:', error);
    }
}

let imageImportQueue = Promise.resolve();
const editorImageWork = new Map();
function queueImageImport(operation) {
    const task = imageImportQueue.catch(() => undefined).then(operation);
    imageImportQueue = task.catch(() => undefined);
    return task;
}
async function withEditorImageWork(generation, operation) {
    const work = editorImageWork.get(generation) || { count: 0, label: modalSaveBtn.textContent };
    editorImageWork.set(generation, work);
    work.count++;
    if (generation === modalEditorGeneration) { modalSaveBtn.disabled = true; modalSaveBtn.textContent = 'Loading images...'; }
    try { return await operation(); }
    finally {
        work.count--;
        if (!work.count) {
            editorImageWork.delete(generation);
            if (generation === modalEditorGeneration && !modalSaveInProgress) { modalSaveBtn.disabled = false; modalSaveBtn.textContent = work.label; }
        }
    }
}
async function discardStaleImageResults(filenames) {
    // Other accepted drafts may already own the same content-addressed file.
    const unused = filenames.filter(name => !pendingModalAttachments.has(name) && !pendingSettingsAttachments.has(name));
    await discardPendingAttachments(unused);
}

function editorAcceptsImages(generation) {
    return generation === modalEditorGeneration && !modalSaveInProgress && modalMode === 'prompt' && modalOverlay.classList.contains('active');
}

const MAX_PROMPT_IMAGES = 50;
function editorHasImageRoom(generation, count = 1) {
    if (!editorAcceptsImages(generation)) return false;
    const remaining = MAX_PROMPT_IMAGES - modalImages.length;
    if (count > remaining) {
        showToast(remaining > 0 ? `You can add ${remaining} more image${remaining === 1 ? '' : 's'} to this prompt. Choose fewer images.` : 'This prompt already has 50 images. Remove one before adding another.');
        return false;
    }
    return true;
}

async function addImageFromDataUrl(dataUrl, generation = modalEditorGeneration) {
    return withEditorImageWork(generation, () => queueImageImport(async () => {
    if (!editorHasImageRoom(generation)) return false;
    await attachmentCleanupQueue.catch(() => undefined);
    const result = await invoke('save_image', { dataUrl });
    if (result && result.filename) {
        if (!editorAcceptsImages(generation)) { await discardStaleImageResults([result.filename]); return false; }
        pendingModalAttachments.add(result.filename);
        modalImages.push({ filename: result.filename });
        setPromptOptionsExpanded(true);
        renderImagePreviews();
        return true;
    }

    }));
}

// ─── Modal ─────────────────────────────────────────────────────
let modalEditorGeneration = 0;
let editorFolderId = null;
let editorPromptSnapshot = null;
let renameOriginalName = '';
let modalMode = 'prompt'; // 'prompt' | 'folder' | 'rename'

async function openPromptModal(promptId = null) {
    if (modalSaveInProgress) return;
    const generation = ++modalEditorGeneration;
    modalSaveBtn.disabled = false;
    modalReturnFocus = document.activeElement;
    modalMode = 'prompt';
    editorFolderId = activeFolderId;
    editorPromptSnapshot = window.PromptLibraryDrafts.promptSnapshot(promptId ? findPrompt(promptId) : null);
    editingPromptId = promptId;
    pendingModalAttachments.clear();
    promptForm.style.display = 'flex';
    folderForm.style.display = 'none';
    clearPromptFormError();
    const editorCopy = window.PromptLibraryOnboarding.getPromptEditorCopy({
        editing: !!promptId,
        firstPrompt: !promptId && totalPromptCount() === 0,
    });
    modalTitle.textContent = editorCopy.title;
    modalSubtitle.textContent = editorCopy.subtitle;
    modalSaveBtn.textContent = editorCopy.saveLabel;

    if (promptId) {
        const prompt = findPrompt(promptId);
        if (prompt) {
            promptName.value = prompt.name;
            promptText.value = prompt.text;
            modalTags = [...(prompt.tags || [])];
            modalImages = (prompt.images || []).map(img => ({ filename: typeof img === 'string' ? img : img.filename }));
        }
    } else {
        promptName.value = '';
        promptText.value = '';
        modalTags = [];
        modalImages = [];
    }

    if (generation !== modalEditorGeneration) return;
    promptTags.value = '';
    renderTagChips();
    setPromptOptionsExpanded(modalTags.length > 0 || modalImages.length > 0);
    renderImagePreviews();
    updateCharCounter();
    modalOverlay.classList.add('active');
    promptName.focus();
}

function openFolderModal(rename = false, currentName = '') {
    if (modalSaveInProgress) return;
    modalEditorGeneration++;
    modalSaveBtn.disabled = false;
    modalReturnFocus = document.activeElement;
    modalMode = rename ? 'rename' : 'folder';
    editorFolderId = contextFolderId;
    renameOriginalName = currentName;
    promptForm.style.display = 'none';
    folderForm.style.display = 'flex';
    modalTitle.textContent = rename ? 'Rename Folder' : 'New Folder';
    modalSubtitle.textContent = rename ? 'Choose a clear name for this folder.' : 'Group related prompts together.';
    modalSaveBtn.textContent = rename ? 'Save Name' : 'Create Folder';
    const folderNameInput = $('#folderName');
    folderNameInput.value = currentName;
    modalOverlay.classList.add('active');
    folderNameInput.focus();
}

let modalSaveInProgress = false;
async function closeModal({ afterSave = false } = {}) {
    if (modalSaveInProgress && !afterSave) return;
    modalEditorGeneration++;
    releaseImagePreviews(imagePreviewList);
    imagePreviewList.replaceChildren();
    modalOverlay.classList.remove('active');
    editingPromptId = null;
    editorPromptSnapshot = null;
    editorFolderId = null;
    modalImages = [];
    const pending = [...pendingModalAttachments];
    pendingModalAttachments.clear();
    await discardPendingAttachments(pending);
    if (modalReturnFocus instanceof HTMLElement && document.contains(modalReturnFocus) && modalReturnFocus.offsetParent !== null) {
        modalReturnFocus.focus();
    } else { $('#addPromptBtn').focus(); }
    modalReturnFocus = null;
}

async function saveModal() {
    if (modalSaveInProgress) return;
    if (editorImageWork.get(modalEditorGeneration)?.count) { showToast('Wait for the images to finish loading before saving.'); return; }
    modalSaveInProgress = true;
    try {
        await saveModalContents();
    } finally {
        setControlsBusy(modalOverlay, false);
        const invalid = modalOverlay.querySelector('[aria-invalid="true"]');
        if (invalid && modalOverlay.classList.contains('active') && modalOverlay.contains(document.activeElement)) invalid.focus();
        modalSaveInProgress = false;
    }
}

async function saveModalContents() {
    let successMessage = '';
    if (modalMode === 'prompt') {
        const name = promptName.value.trim();
        const text = promptText.value.trim();
        // A tag typed without pressing Enter is still saved.
        commitTagInput();
        const tags = modalTags;

        clearPromptFormError();
        if (!name) {
            showPromptFormError('Give this prompt a short, recognizable name.', promptName);
            return;
        }
        if (!text) {
            showPromptFormError('Add the instructions you want to save.', promptText);
            return;
        }

        // Extract filenames for storage (not dataUrls)
        const imageFilenames = modalImages.map(img => typeof img === 'string' ? img : (img.filename || img));
        const wasFirstPrompt = !editingPromptId && totalPromptCount() === 0;
        const idleLabel = modalSaveBtn.textContent;
        setControlsBusy(modalOverlay, true);
        modalSaveBtn.textContent = 'Saving...';
        try {
            if (editingPromptId) {
                folders = await invoke('update_prompt', { folderId: editorFolderId, promptId: editingPromptId, changes: { expectedPrompt: editorPromptSnapshot, name, text, tags, images: imageFilenames } });
                successMessage = 'Prompt updated';
            } else {
                folders = await invoke('create_prompt', { folderId: editorFolderId, name, text, tags, images: imageFilenames });
                successMessage = wasFirstPrompt ? 'Your first prompt is ready' : 'Prompt created';
            }
        } catch (error) {
            await refreshCommittedFolders().catch(() => undefined);
            showPromptFormError(String(error).replace(/^Error:\s*/, ''), promptText);
            return;
        } finally {
            modalSaveBtn.textContent = idleLabel;
        }
    } else if (modalMode === 'folder') {
        const name = $('#folderName').value.trim();
        if (!name) return;
        setControlsBusy(modalOverlay, true);
        folders = await invoke('create_folder', { name });
        activeFolderId = folders[folders.length - 1].id;
    } else if (modalMode === 'rename') {
        const name = $('#folderName').value.trim();
        if (!name) return;
        setControlsBusy(modalOverlay, true);
        folders = await invoke('rename_folder', { id: editorFolderId, name, expectedName: renameOriginalName });
    }

    await closeModal({ afterSave: true });
    renderFolders();
    renderPrompts();
    if (successMessage) showToast(successMessage);
}

// ─── Image Upload Button ───────────────────────────────────────
imageUploadBtn.addEventListener('click', async () => {
    const generation = modalEditorGeneration;
    if (!editorHasImageRoom(generation)) return;
    return withEditorImageWork(generation, () => queueImageImport(async () => {
    if (!editorHasImageRoom(generation)) return;
    await attachmentCleanupQueue.catch(() => undefined);
    const result = await invoke('select_images');
    if (result && Array.isArray(result)) {
        if (!editorHasImageRoom(generation, result.length)) { await discardStaleImageResults(result.map(image => image.filename)); return; }
        for (const img of result) {
            if (img && img.filename) {
                pendingModalAttachments.add(img.filename);
                modalImages.push({ filename: img.filename });
            }
        }
        if (result.length) setPromptOptionsExpanded(true);
        renderImagePreviews();
    }
    }));
});

// ─── Drag & Drop on upload zone ────────────────────────────────
imageUploadZone.addEventListener('dragover', (e) => {
    e.preventDefault();
    imageUploadZone.classList.add('drag-over');
});

imageUploadZone.addEventListener('dragleave', () => {
    imageUploadZone.classList.remove('drag-over');
});

imageUploadZone.addEventListener('drop', async (e) => {
    e.preventDefault();
    imageUploadZone.classList.remove('drag-over');
    const generation = modalEditorGeneration;
    if (!editorAcceptsImages(generation)) return;

    const files = Array.from(e.dataTransfer.files).filter(f => f.type.startsWith('image/'));
    for (const file of files) {
        if (!editorHasImageRoom(generation)) break;
        await withEditorImageWork(generation, async () => {
            const dataUrl = await readFileAsDataUrl(file);
            await addImageFromDataUrl(dataUrl, generation);
        });
    }
});

function readFileAsDataUrl(file) {
    if (!file || !Number.isFinite(file.size) || file.size <= 0 || file.size > 25 * 1024 * 1024) {
        return Promise.reject(new Error('Choose a non-empty image no larger than 25 MB. Your prompt was not changed.'));
    }
    return new Promise((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => resolve(reader.result);
        reader.onerror = () => reject(new Error('This image could not be read. Choose it again or try another image.'));
        reader.onabort = () => reject(new Error('Image loading was cancelled. Your prompt was not changed.'));
        reader.readAsDataURL(file);
    });
}

// ─── Ctrl+V Paste ──────────────────────────────────────────────
document.addEventListener('paste', async (e) => {
    // Only handle when modal is open
    if (!modalOverlay.classList.contains('active')) return;
    if (modalMode !== 'prompt') return;
    const generation = modalEditorGeneration;
    if (!editorAcceptsImages(generation)) return;

    // Check for image in clipboard items
    const items = Array.from(e.clipboardData.items);
    const imageItem = items.find(item => item.type.startsWith('image/'));

    if (imageItem) {
        e.preventDefault();
        if (!editorHasImageRoom(generation)) return;
        const file = imageItem.getAsFile();
        if (file) {
            await withEditorImageWork(generation, async () => {
                const dataUrl = await readFileAsDataUrl(file);
                if (await addImageFromDataUrl(dataUrl, generation)) showToast('Image pasted!');
            });
            return;
        }
    }

    // Leave ordinary text paste alone when no more images can be added.
    if (modalImages.length >= MAX_PROMPT_IMAGES) return;
    await withEditorImageWork(generation, () => queueImageImport(async () => {
    if (!editorHasImageRoom(generation)) return;
    await attachmentCleanupQueue.catch(() => undefined);
    const result = await invoke('read_clipboard_image');
    if (result && result.filename) {
        e.preventDefault();
        if (!editorAcceptsImages(generation)) { await discardStaleImageResults([result.filename]); return; }
        pendingModalAttachments.add(result.filename);
        modalImages.push({ filename: result.filename });
        setPromptOptionsExpanded(true);
        renderImagePreviews();
        showToast('Image pasted!');
    }
    }));
});

// ─── Character Counter ─────────────────────────────────────────
function updateCharCounter() {
    const len = promptText.value.length;
    charCount.textContent = len.toLocaleString();
    charCounter.classList.remove('warning', 'danger');
    if (len > 8000) charCounter.classList.add('danger');
    else if (len > 4000) charCounter.classList.add('warning');
}

promptText.addEventListener('input', updateCharCounter);

// ─── Sort Dropdown ─────────────────────────────────────────────
sortBtn.addEventListener('click', (e) => {
    e.stopPropagation();
    sortMenu.classList.toggle('visible');
});

sortMenu.querySelectorAll('.sort-option').forEach(opt => {
    opt.addEventListener('click', (e) => {
        e.stopPropagation();
        currentSort = opt.dataset.sort;
        sortMenu.querySelectorAll('.sort-option').forEach(o => o.classList.remove('active'));
        opt.classList.add('active');
        sortMenu.classList.remove('visible');
        renderPrompts();
    });
});

// ─── Event Listeners ───────────────────────────────────────────
$('#addPromptBtn').addEventListener('click', () => openPromptModal());
emptyStatePrimary.addEventListener('click', () => {
    if (emptyStateMode === 'search') {
        searchInput.value = '';
        searchInput.focus();
        renderPrompts();
        return;
    }
    openPromptModal();
});
emptyStateSecondary.addEventListener('click', () => restoreLibraryBtn?.click());
promptOptionsToggle.addEventListener('click', () => {
    const expanded = promptOptionsToggle.getAttribute('aria-expanded') === 'true';
    setPromptOptionsExpanded(!expanded);
    if (expanded === false) promptTags.focus();
});
// A comma, typed or pasted, also finishes a tag.
promptTags.addEventListener('input', () => {
    if (promptTags.value.includes(',')) commitTagInput();
});
promptTags.addEventListener('keydown', (e) => {
    if (e.ctrlKey || e.metaKey || e.altKey || e.isComposing) return;
    if (e.key === 'Enter' && !e.shiftKey) {
        e.preventDefault();
        commitTagInput();
    } else if (e.key === 'Backspace' && !promptTags.value && modalTags.length) {
        modalTags = modalTags.slice(0, -1);
        renderTagChips();
    }
});
promptName.addEventListener('input', clearPromptFormError);
promptText.addEventListener('input', clearPromptFormError);
$('#addFolderBtn').addEventListener('click', () => openFolderModal());
$('#modalClose').addEventListener('click', closeModal);
$('#modalCancel').addEventListener('click', closeModal);
$('#modalSave').addEventListener('click', saveModal);

modalOverlay.addEventListener('click', (e) => {
    if (e.target === modalOverlay) closeModal();
});

$('#variableClose').addEventListener('click', () => closeVariableDialog(null));
$('#variableCancel').addEventListener('click', () => closeVariableDialog(null));
variableOverlay.addEventListener('click', (event) => {
    if (event.target === variableOverlay) closeVariableDialog(null);
});
variableForm.addEventListener('submit', (event) => {
    event.preventDefault();
    const values = new Map();
    const inputs = [...variableFields.querySelectorAll('.variable-input')];
    for (const input of inputs) {
        if (!input.value.trim()) {
            const label = input.previousElementSibling?.textContent || 'this field';
            variableFormError.textContent = `Add a value for “${label}”.`;
            variableFormError.classList.add('visible');
            input.setAttribute('aria-invalid', 'true');
            input.focus();
            return;
        }
        values.set(input.dataset.variableKey, input.value);
    }
    closeVariableDialog(values);
});

// Context menu
$('#ctxRename').addEventListener('click', () => {
    const folder = folders.find(f => f.id === contextFolderId);
    if (folder) openFolderModal(true, folder.name);
    contextMenu.classList.remove('visible');
});

// Delete folder with confirmation
$('#ctxDelete').addEventListener('click', async () => {
    contextMenu.classList.remove('visible');
    if (!contextFolderId) return;

    const folder = folders.find(f => f.id === contextFolderId);
    if (!folder) return;
    const reviewed = window.PromptLibraryDrafts.folderSnapshot(folder);
    const name = reviewed.name;
    const count = reviewed.promptIds.length;

    const confirmed = await showConfirm(
        `Delete "${name}"?`,
        count > 0
            ? `This folder contains ${count} prompt${count !== 1 ? 's' : ''} that will also be deleted.`
            : 'This empty folder will be permanently removed.'
    );
    if (!confirmed) return;

    try {
        folders = await invoke('delete_folder', { id: reviewed.id, expectedName: reviewed.name, expectedPromptIds: reviewed.promptIds });
    } catch (error) {
        await refreshCommittedFolders().catch(() => undefined);
        throw error;
    }
    if (activeFolderId === reviewed.id && folders.length > 0) {
        activeFolderId = folders[0].id;
    }
    renderFolders();
    renderPrompts();
});

document.addEventListener('click', () => {
    contextMenu.classList.remove('visible');
    sortMenu.classList.remove('visible');
});

// Folder color swatches in context menu
document.querySelectorAll('#ctxColors .color-swatch').forEach(swatch => {
    swatch.addEventListener('click', async (e) => {
        e.stopPropagation();
        if (!contextFolderId) return;
        const color = swatch.dataset.color;
        folders = await invoke('set_folder_color', { id: contextFolderId, color });
        contextMenu.classList.remove('visible');
        renderFolders();
        renderPrompts();
    });
});

// Search
searchInput.addEventListener('input', () => {
    renderPrompts();
});

// Theme toggle
themeToggleBtn?.addEventListener('click', () => {
    toggleThemeWithReveal(themeToggleBtn);
});

// Window controls
$('#winMinimize').addEventListener('click', () => invoke('window_minimize'));
$('#winMaximize').addEventListener('click', async () => {
    await invoke('window_maximize');
    syncWindowMaximized();
});
$('#winClose').addEventListener('click', () => invoke('window_close'));

// The frameless shell is clipped to rounded corners, which would show the
// desktop through the screen corners once the window is edge to edge. Drop the
// clip while maximized or fullscreen. Read through the window API rather than
// tracking our own flag, so a maximize the app did not initiate -- the green
// button, a double-clicked title bar, an OS snap -- stays in sync.
async function syncWindowMaximized() {
    try {
        const api = window.__TAURI__ && window.__TAURI__.window;
        if (!api || !api.getCurrentWindow) return;
        const current = api.getCurrentWindow();
        const [maximized, fullscreen] = await Promise.all([
            current.isMaximized(),
            current.isFullscreen(),
        ]);
        document.body.classList.toggle('window-maximized', maximized || fullscreen);
    } catch (error) {
        // Keep the rounded shell rather than flashing square corners.
        console.warn('Could not read window state:', error);
    }
}

window.addEventListener('resize', syncWindowMaximized);
syncWindowMaximized();

// ─── Settings Panel ─────────────────────────────────────────────
const settingsOverlay = $('#settingsOverlay');
const settingsSaveBtn = $('#settingsSaveBtn');
const settingsCancelBtn = $('#settingsCancelBtn');
const settingsSaveState = $('#settingsSaveState');
const shortcutDisplay = $('#shortcutDisplay');
const shortcutRecorder = $('#shortcutRecorder');
const recorderKeys = $('#recorderKeys');
let isRecording = false;
let recordedShortcut = '';
// Which shortcut the shared recorder is editing: 'quicksave' or 'quickcopy'.
let recorderTarget = 'quicksave';
const quickcopyDisplay = $('#quickcopyDisplay');
const quickcopyOffBtn = $('#quickcopyOffBtn');
const recorderTargets = {
    quicksave: {
        button: () => $('#shortcutRecordBtn'),
        command: 'set_shortcut',
        apply: (shortcut) => { shortcutDisplay.textContent = shortcut; appSettings.shortcut = shortcut; },
    },
    quickcopy: {
        button: () => $('#quickcopyRecordBtn'),
        command: 'set_quickcopy_shortcut',
        apply: (shortcut) => { appSettings.quickcopy_shortcut = shortcut; renderQuickCopyShortcut(); },
    },
};

function renderQuickCopyShortcut() {
    const shortcut = String(appSettings.quickcopy_shortcut || '').trim();
    quickcopyDisplay.textContent = shortcut || 'Off';
    quickcopyOffBtn.hidden = !shortcut;
}

(function describeQuickCopyLauncher() {
    const platform = document.documentElement.getAttribute('data-platform');
    const place = platform === 'macos' ? 'the menu bar' : platform === 'windows' ? 'the system tray' : 'the menu bar or system tray';
    $('#quickcopyHint').textContent = `Opens a small window to search and copy a prompt. You can also click the Prompt Library icon in ${place}.`;
})();
let settingsReturnFocus = null;
let settingsOperationBusy = false;
let settingsGeneration = 0;
const settingsImageWork = new Map();
function setSettingsOperationBusy(busy) {
    settingsOperationBusy = busy;
    if (busy) stopRecording();
    setControlsBusy(settingsOverlay, busy);
    if (!busy) {
        updateSettingsSaveState({ preserveMessage: true });
        checkLibraryHealthBtn.disabled = libraryHealthInProgress;
        $('#retryCleanupBtn').disabled = !runtimeLibraryReady;
    }
}

function updateSettingsSaveState({ preserveMessage = false } = {}) {
    if (!settingsSaveBtn || !settingsCancelBtn || !settingsSaveState) return;
    settingsSaveBtn.disabled = settingsOperationBusy || (settingsImageWork.get(settingsGeneration) || 0) > 0 || !settingsDirty;
    settingsCancelBtn.disabled = settingsOperationBusy;
    if (!preserveMessage) settingsSaveState.textContent = settingsDirty ? 'Unsaved changes' : 'Saved';
}

function setSettingsDirty(dirty) {
    settingsDirty = dirty;
    updateSettingsSaveState();
}

function startSettingsDraft() {
    settingsGeneration++;
    settingsDraft = { ...appSettings };
    pendingSettingsAttachments.clear();
    pendingWorkspaceBackground = getWorkspaceBackgroundFilename(appSettings);
    applyGlassSettings(settingsDraft);
    previewWorkspaceBackground(pendingWorkspaceBackground).catch((error) => {
        console.error('Failed to preview workspace background:', error);
    });
    setSettingsDirty(false);
}

async function closeSettingsPanel({ revert = true, force = false } = {}) {
    if (settingsOperationBusy && !force) return;
    settingsGeneration++;
    settingsOverlay.classList.remove('active');
    settingsOverlay.setAttribute('inert', '');
    settingsOverlay.setAttribute('aria-hidden', 'true');
    stopRecording();
    if (revert) {
        await hydrateSettings(appSettings);
    }
    settingsDraft = null;
    pendingWorkspaceBackground = '';
    setSettingsDirty(false);
    const pending = [...pendingSettingsAttachments];
    pendingSettingsAttachments.clear();
    await discardPendingAttachments(pending);
    if (settingsReturnFocus instanceof HTMLElement && settingsReturnFocus.offsetParent !== null) settingsReturnFocus.focus();
    else $('#settingsBtn').focus();
    settingsReturnFocus = null;
}

async function saveSettingsChanges() {
    if (!settingsDraft || settingsOperationBusy) return;
    if (settingsImageWork.get(settingsGeneration)) { settingsSaveState.textContent = 'Wait for the background image to finish loading.'; return; }
    if (!settingsDirty) {
        await closeSettingsPanel({ revert: false, force: true });
        return;
    }

    setSettingsOperationBusy(true);
    settingsSaveState.textContent = 'Saving appearance...';

    try {
        const payload = {
            glassMode: 'apple',
            surfaceOpacity: settingsDraft.surface_opacity,
            surfaceBrightness: settingsDraft.surface_brightness,
            cardOpacity: settingsDraft.card_opacity,
            glassBlur: settingsDraft.glass_blur,
            backgroundVisibility: settingsDraft.background_visibility,
            accentColor: settingsDraft.accent_color,
            backgroundFilename: pendingWorkspaceBackground,
        };

        let settings = await invoke('set_appearance_settings', { settings: payload });
        if (!settings) {
            settings = await invoke('get_settings');
        }

        await hydrateSettings(settings);
        await closeSettingsPanel({ revert: false, force: true });
        showToast('Appearance saved!');
    } catch (error) {
        console.error('Failed to save settings:', error);
        const errorText = String(error || 'Unknown error').replace(/^Error:\s*/, '');
        settingsSaveState.textContent = `Save failed: ${errorText}`;
        settingsCancelBtn.disabled = false;
        settingsSaveBtn.disabled = false;
    } finally { setSettingsOperationBusy(false); }
}

async function openSettingsPanel() {
    if (settingsOperationBusy) return;
    settingsReturnFocus = document.activeElement;
    await hydrateSettings(await invoke('get_settings'));
    startSettingsDraft();
    settingsOverlay.removeAttribute('inert');
    settingsOverlay.setAttribute('aria-hidden', 'false');
    settingsOverlay.classList.add('active');
    $('#settingsClose').focus();
    refreshRuntimeStatus();
    refreshLibraryHealth().catch((error) => {
        console.error('Could not refresh library health:', error);
    });
}
$('#settingsBtn').addEventListener('click', openSettingsPanel);

$('#settingsClose').addEventListener('click', async () => {
    await closeSettingsPanel();
});

settingsCancelBtn?.addEventListener('click', async () => {
    await closeSettingsPanel();
});

settingsSaveBtn?.addEventListener('click', async () => {
    await saveSettingsChanges();
});

settingsOverlay.addEventListener('click', async (e) => {
    if (e.target === settingsOverlay) {
        await closeSettingsPanel();
    }
});

function startRecording(target) {
    recorderTarget = target;
    // One recorder serves both shortcuts; show it beneath the row being changed.
    recorderTargets[target].button().closest('.settings-row').after(shortcutRecorder);
    shortcutRecorder.style.display = 'flex';
    $('#recorderCancel').focus();
    isRecording = true;
    recordedShortcut = '';
    recorderKeys.textContent = 'Waiting...';
}

$('#shortcutRecordBtn').addEventListener('click', () => startRecording('quicksave'));
$('#quickcopyRecordBtn').addEventListener('click', () => startRecording('quickcopy'));

quickcopyOffBtn.addEventListener('click', async () => {
    if (settingsOperationBusy) return;
    setSettingsOperationBusy(true);
    let turnedOff = false;
    try {
        await invoke('set_quickcopy_shortcut', { shortcut: '' });
        recorderTargets.quickcopy.apply('');
        turnedOff = true;
        showToast('Quick copy shortcut turned off.');
    } catch (e) {
        showToast('Could not change shortcut: ' + e);
    }
    await refreshRuntimeStatus();
    setSettingsOperationBusy(false);
    // The Turn Off button is now hidden, so keep focus on a visible control.
    if (turnedOff) $('#quickcopyRecordBtn').focus();
});

$('#recorderCancel').addEventListener('click', () => {
    stopRecording();
});

$('#recorderSave').addEventListener('click', async () => {
    if (!recordedShortcut || settingsOperationBusy) return;
    const requested = recordedShortcut;
    const target = recorderTargets[recorderTarget];
    setSettingsOperationBusy(true);
    try {
        await invoke(target.command, { shortcut: requested });
        target.apply(requested);
        showToast('Shortcut updated!');
    } catch (e) {
        showToast('Could not change shortcut: ' + e);
    }
    stopRecording();
    await refreshRuntimeStatus();
    setSettingsOperationBusy(false);
});

async function pickWorkspaceBackground() {
    if (settingsOperationBusy) return;
    const generation = settingsGeneration;
    settingsImageWork.set(generation, (settingsImageWork.get(generation) || 0) + 1);
    updateSettingsSaveState({ preserveMessage: true });
    settingsSaveState.textContent = 'Loading background image...';
    try {
        return await queueImageImport(async () => {
            if (generation !== settingsGeneration || settingsOperationBusy || !settingsOverlay.classList.contains('active')) return;
            await attachmentCleanupQueue.catch(() => undefined);
            const result = await invoke('select_images');
            const image = Array.isArray(result) ? result[0] : null;
            if (!image || !image.filename) return;
            if (generation !== settingsGeneration || settingsOperationBusy || !settingsOverlay.classList.contains('active')) {
                await discardStaleImageResults(result.map(image => image.filename));
                return;
            }
            pendingSettingsAttachments.add(image.filename);
            if (!settingsDraft) settingsDraft = { ...appSettings };
            pendingWorkspaceBackground = image.filename;
            settingsDraft = { ...settingsDraft, main_background: image.filename, sidebar_background: image.filename };
            try {
                await previewWorkspaceBackground(image.filename);
                if (generation === settingsGeneration && settingsOverlay.classList.contains('active')) setSettingsDirty(true);
            } finally {
                await discardStaleImageResults(result.slice(1).map(other => other.filename).filter(name => name !== image.filename));
            }
        });
    } finally {
        const count = (settingsImageWork.get(generation) || 1) - 1;
        if (count) settingsImageWork.set(generation, count); else settingsImageWork.delete(generation);
        if (generation === settingsGeneration) updateSettingsSaveState();
    }
}

async function clearWorkspaceBackground() {
    if (settingsOperationBusy) return;
    settingsGeneration++;
    if (!settingsDraft) settingsDraft = { ...appSettings };
    pendingWorkspaceBackground = '';
    settingsDraft = {
        ...settingsDraft,
        main_background: '',
        sidebar_background: '',
    };
    await previewWorkspaceBackground('');
    setSettingsDirty(true);
}

workspaceBgUploadBtn?.addEventListener('click', () => pickWorkspaceBackground());
workspaceBgClearBtn?.addEventListener('click', () => clearWorkspaceBackground());

function setBackupControlsBusy(isBusy, message = '') {
    setSettingsOperationBusy(isBusy);
    if (backupLibraryBtn) backupLibraryBtn.disabled = isBusy;
    if (restoreLibraryBtn) restoreLibraryBtn.disabled = isBusy;
    document.querySelectorAll('#settingsOverlay .retained-open-btn').forEach(button => { button.disabled = isBusy; });
    if (message && libraryBackupStatus) libraryBackupStatus.textContent = message;
}

backupLibraryBtn?.addEventListener('click', async () => {
    if (settingsOperationBusy) return;
    setBackupControlsBusy(true, 'Choose where to save your backup...');
    try {
        const result = await invoke('backup_library');
        if (!result) {
            libraryBackupStatus.textContent = 'Backup cancelled. Your library was not changed.';
            return;
        }
        const attachmentNote = result.missing_attachment_count
            ? ` ${result.missing_attachment_count} missing attachment${result.missing_attachment_count === 1 ? '' : 's'} could not be included.`
            : '';
        libraryBackupStatus.textContent = `Backup saved: ${result.prompt_count} prompt${result.prompt_count === 1 ? '' : 's'} and ${result.attachment_count} attachment${result.attachment_count === 1 ? '' : 's'}.${attachmentNote}`;
        showToast('Library backup saved');
    } catch (error) {
        libraryBackupStatus.textContent = `Backup failed: ${String(error).replace(/^Error:\s*/, '')}`;
    } finally {
        setBackupControlsBusy(false);
    }
});

async function chooseAndRestoreBackup(recovering = false) {
    const preview = await invoke('choose_backup_for_restore');
    if (!preview) return null;
    return confirmAndRestoreBackup(preview, recovering);
}

async function confirmAndRestoreBackup(preview, recovering = false) {
    const { summary, token } = preview;
    const filename = summary.path.split(/[\\/]/).pop();
    const missing = summary.missing_attachment_count;
    const description = `${filename} contains ${summary.folder_count} folder${summary.folder_count === 1 ? '' : 's'}, ${summary.prompt_count} prompt${summary.prompt_count === 1 ? '' : 's'}, and ${summary.attachment_count} image${summary.attachment_count === 1 ? '' : 's'}. `
        + (missing
            ? `${missing} referenced image${missing === 1 ? ' is' : 's are'} missing and will not appear after restore. `
            : '')
        + (recovering
            ? 'Your damaged database and current attachments will be preserved.'
            : 'This replaces your current library after creating a safety backup.');
    const confirmed = await showConfirm(
        missing ? 'Restore an incomplete backup?' : 'Restore this backup?',
        description,
        missing ? 'Restore Without Missing Images' : 'Restore Backup'
    );
    if (!confirmed) {
        await invoke('cancel_backup_restore', { token });
        return null;
    }
    return invoke('restore_library', { token, allowIncomplete: missing > 0 });
}

restoreLibraryBtn?.addEventListener('click', async () => {
    if (settingsOperationBusy) return;

    setBackupControlsBusy(true, 'Choose the backup you want to restore...');
    try {
        const result = await chooseAndRestoreBackup();
        if (!result) {
            libraryBackupStatus.textContent = 'Restore cancelled. Your library was not changed.';
            return;
        }

        folders = await invoke('get_folders');
        if (!folders.some(folder => folder.id === activeFolderId)) {
            activeFolderId = folders[0]?.id || null;
        }
        await hydrateSettings(await invoke('get_settings'));
        renderFolders();
        renderPrompts();
        updatePromptCount();
        await closeSettingsPanel({ revert: false, force: true });

        const missingNote = result.missing_attachment_count
            ? ` ${result.missing_attachment_count} referenced attachment${result.missing_attachment_count === 1 ? ' was' : 's were'} missing from that backup.`
            : '';
        showToast(`Library restored: ${result.prompt_count} prompt${result.prompt_count === 1 ? '' : 's'}.${missingNote}`);
    } catch (error) {
        libraryBackupStatus.textContent = `Restore failed: ${String(error).replace(/^Error:\s*/, '')}`;
    } finally {
        setBackupControlsBusy(false);
    }
});

async function refreshLibraryHealth() {
    if (!libraryHealthStatus || !checkLibraryHealthBtn || libraryHealthInProgress) return;
    libraryHealthInProgress = true;
    checkLibraryHealthBtn.disabled = true;
    libraryHealthStatus.textContent = 'Checking the database and attachments...';
    try {
        const health = await invoke('get_library_health');
        const model = PromptLibraryOperations.healthMessage(health,
            formatBytes(health.database_size_bytes + health.attachment_size_bytes));
        libraryHealthStatus.textContent = model.text;
        libraryHealthStatus.classList.toggle('has-warning', model.warning);
    } catch (error) {
        libraryHealthStatus.textContent = `Check failed: ${String(error).replace(/^Error:\s*/, '')}`;
        libraryHealthStatus.classList.add('has-warning');
        const status = await invoke('get_library_status');
        if (!status.ready) {
            await closeSettingsPanel({ revert: false, force: true });
            showRecovery(status);
        }
    } finally {
        libraryHealthInProgress = false;
        checkLibraryHealthBtn.disabled = settingsOperationBusy;
    }
}

checkLibraryHealthBtn?.addEventListener('click', () => refreshLibraryHealth());

// ─── Starter Prompts and Reset ──────────────────────────────────

const addStarterPromptsBtn = $('#addStarterPromptsBtn');
const starterPromptsStatus = $('#starterPromptsStatus');
const resetLibraryBtn = $('#resetLibraryBtn');
const resetLibraryStatus = $('#resetLibraryStatus');
const emptyStateStarter = $('#emptyStateStarter');

async function addStarterPrompts(button, status) {
    const fromSettings = button === addStarterPromptsBtn;
    if (fromSettings && settingsOperationBusy) return;
    if (fromSettings) setSettingsOperationBusy(true);
    if (button) button.disabled = true;
    if (status) status.textContent = 'Adding starter prompts...';
    try {
        const result = await invoke('add_starter_prompts');
        folders = result.folders;
        if (!folders.some(f => f.id === activeFolderId && f.prompts.length)) {
            activeFolderId = folders.find(f => f.prompts.length)?.id || folders[0]?.id || null;
        }
        renderFolders();
        renderPrompts();
        const message = result.added > 0
            ? `Added ${result.added} starter prompt${result.added === 1 ? '' : 's'}.`
            : 'Starter prompts are already in your library.';
        if (status) status.textContent = message;
        showToast(message);
    } catch (error) {
        const message = `Could not add them: ${String(error).replace(/^Error:\s*/, '')}`;
        if (status) status.textContent = message;
        showToast(message);
    } finally {
        if (button) button.disabled = false;
        if (fromSettings) setSettingsOperationBusy(false);
    }
}

addStarterPromptsBtn?.addEventListener('click', () => addStarterPrompts(addStarterPromptsBtn, starterPromptsStatus));
emptyStateStarter?.addEventListener('click', () => addStarterPrompts(emptyStateStarter, null));

resetLibraryBtn?.addEventListener('click', async () => {
    if (settingsOperationBusy) return;
    const confirmed = await showConfirm(
        'Clear the library?',
        'Every folder and prompt is removed. A complete backup is kept in the app\'s recovery folder. Use Restore backup in Settings to bring it back; the file chooser opens that folder.',
        'Clear Library'
    );
    if (!confirmed) return;

    setSettingsOperationBusy(true);
    resetLibraryBtn.disabled = true;
    if (resetLibraryStatus) resetLibraryStatus.textContent = 'Clearing the library...';
    try {
        const result = await invoke('reset_library');
        folders = result.folders;
        activeFolderId = folders[0] ? folders[0].id : null;
        searchInput.value = '';
        renderFolders();
        renderPrompts();
        if (resetLibraryStatus) {
            resetLibraryStatus.textContent = result.preservedDatabase
                ? `Library cleared. Restore backup can open the saved copy: ${result.safetyBackup}`
                : 'Library cleared.';
        }
        await hydrateSettings(await invoke('get_settings'));
        await closeSettingsPanel({ revert: false, force: true });
        showToast('Library cleared. Use Restore backup in Settings to bring it back.');
    } catch (error) {
        if (resetLibraryStatus) {
            resetLibraryStatus.textContent = `Could not clear it: ${String(error).replace(/^Error:\s*/, '')}`;
        }
    } finally {
        resetLibraryBtn.disabled = false;
        setSettingsOperationBusy(false);
    }
});

let automaticRecoveryAvailable = false;

function setRecoveryBusy(isBusy, message = '') {
    if (recoverAutomaticBtn) recoverAutomaticBtn.disabled = isBusy || !automaticRecoveryAvailable;
    if (recoverPortableBtn) recoverPortableBtn.disabled = isBusy;
    if (startFreshBtn) startFreshBtn.disabled = isBusy;
    document.querySelectorAll('#recoveryOverlay .retained-open-btn').forEach(button => { button.disabled = isBusy; });
    if (message && recoveryDetail) recoveryDetail.textContent = message;
}

function showRecovery(status) {
    if (!recoveryOverlay) return;
    recoveryDetail.textContent = status.problem || 'The local database could not be opened safely.';
    automaticRecoveryAvailable = !!status.automatic_backup_available;
    recoverAutomaticBtn.disabled = !automaticRecoveryAvailable;
    if (!automaticRecoveryAvailable) {
        recoverAutomaticBtn.title = 'No usable automatic backup was found';
    } else {
        recoverAutomaticBtn.removeAttribute('title');
    }
    recoveryOverlay.removeAttribute('inert');
    recoveryOverlay.setAttribute('aria-hidden', 'false');
    recoveryOverlay.classList.add('active');
    if (!document.querySelector('.support-overlay.active, .retained-overlay.active, .confirm-overlay.active')) recoverPortableBtn.focus();
}

async function loadLibraryWorkspace() {
    folders = await invoke('get_folders');
    await hydrateSettings(await invoke('get_settings'));
    if (!folders.some(folder => folder.id === activeFolderId)) {
        activeFolderId = folders[0]?.id || null;
    }
    renderFolders();
    renderPrompts();
    setSidebarCollapsed(sidebar.classList.contains('collapsed'));
}

async function completeRecovery(message) {
    recoveryOverlay.classList.remove('active');
    recoveryOverlay.setAttribute('inert', '');
    recoveryOverlay.setAttribute('aria-hidden', 'true');
    await loadLibraryWorkspace();
    await setupDataChangeListener();
    await refreshRuntimeStatus();
    $('#addPromptBtn').focus();
    showToast(message);
}

recoverAutomaticBtn?.addEventListener('click', async () => {
    setRecoveryBusy(true, 'Restoring the latest usable automatic backup...');
    try {
        await invoke('recover_latest_automatic_backup');
        await completeRecovery('Library recovered from automatic backup');
    } catch (error) {
        recoveryDetail.textContent = `Recovery failed: ${String(error).replace(/^Error:\s*/, '')}`;
    } finally {
        setRecoveryBusy(false);
    }
});

recoverPortableBtn?.addEventListener('click', async () => {
    setRecoveryBusy(true, 'Choose a Prompt Library backup file...');
    try {
        const result = await chooseAndRestoreBackup(true);
        if (!result) {
            recoveryDetail.textContent = 'No file was selected. Your library was not changed.';
            return;
        }
        await completeRecovery('Library recovered from backup file');
    } catch (error) {
        recoveryDetail.textContent = `Recovery failed: ${String(error).replace(/^Error:\s*/, '')}`;
    } finally {
        setRecoveryBusy(false);
    }
});

startFreshBtn?.addEventListener('click', async () => {
    const confirmed = await showConfirm(
        'Start with an empty library?',
        'Your current database and attachments will be preserved for later recovery, but the app will open with an empty My Prompts folder.',
        'Start Empty'
    );
    if (!confirmed) return;
    setRecoveryBusy(true, 'Creating a new empty library...');
    try {
        await invoke('start_fresh_library');
        await completeRecovery('New empty library created');
    } catch (error) {
        recoveryDetail.textContent = `Could not start a new library: ${String(error).replace(/^Error:\s*/, '')}`;
    } finally {
        setRecoveryBusy(false);
    }
});

function previewGlassSettings() {
    if (!settingsDraft) settingsDraft = { ...appSettings };
    const payload = collectGlassSettingsFromControls();
    settingsDraft = {
        ...settingsDraft,
        ...payload,
    };
    settingsDraft = applyGlassSettings(settingsDraft);
    setSettingsDirty(true);
}

[surfaceGlassSlider, surfaceBrightnessSlider, bgVisibilitySlider].forEach((slider) => {
    slider?.addEventListener('input', previewGlassSettings);
});

accentColorPicker?.addEventListener('input', previewGlassSettings);

function stopRecording() {
    const restoreFocus = shortcutRecorder.contains(document.activeElement);
    isRecording = false;
    shortcutRecorder.style.display = 'none';
    recordedShortcut = '';
    if (restoreFocus && settingsOverlay.classList.contains('active')) recorderTargets[recorderTarget].button().focus();
}

// ─── Motion Enhancements ───────────────────────────────────────
const rippleSelector = [
    '.btn-primary',
    '.btn-secondary',
    '.btn-icon',
    '.folder-item',
    '.prompt-card',
    '.card-btn',
    '.card-copy-main',
    '.sort-option',
    '.segmented-option',
    '.settings-close',
    '.shortcut-record-btn',
    '.settings-media-btn',
    '.image-upload-btn',
    '.theme-toggle',
    '.win-btn',
].join(', ');

function createRipple(target, clientX, clientY) {
    if (!target || target.disabled) return;
    const rect = target.getBoundingClientRect();
    const size = Math.max(rect.width, rect.height) * 1.8;
    const ripple = document.createElement('span');
    ripple.className = 'ui-ripple';
    ripple.style.width = `${size}px`;
    ripple.style.height = `${size}px`;
    ripple.style.left = `${clientX - rect.left - size / 2}px`;
    ripple.style.top = `${clientY - rect.top - size / 2}px`;
    target.appendChild(ripple);
    ripple.addEventListener('animationend', () => ripple.remove(), { once: true });
}

function createAmbientPulse(clientX, clientY) {
    const pulse = document.createElement('span');
    pulse.className = 'ui-ambient-pulse';
    pulse.style.left = `${clientX}px`;
    pulse.style.top = `${clientY}px`;
    document.body.appendChild(pulse);
    pulse.addEventListener('animationend', () => pulse.remove(), { once: true });
}

document.addEventListener('pointerdown', (e) => {
    if (e.button !== 0) return;
    const target = e.target.closest(rippleSelector);
    if (target) {
        createRipple(target, e.clientX, e.clientY);
        return;
    }

    if (e.target.closest('input, textarea, select, option, [contenteditable="true"]')) return;
    createAmbientPulse(e.clientX, e.clientY);
});

// ─── Theme Transition ──────────────────────────────────────────
let isThemeTransitioning = false;

function getThemeRevealMetrics(triggerEl) {
    const rect = triggerEl.getBoundingClientRect();
    const originX = rect.left + rect.width / 2;
    const originY = rect.top + rect.height / 2;
    const maxX = Math.max(originX, window.innerWidth - originX);
    const maxY = Math.max(originY, window.innerHeight - originY);
    const radius = Math.hypot(maxX, maxY);
    return { originX, originY, radius };
}

function applyThemeState(theme) {
    document.documentElement.setAttribute('data-theme', theme);
    appSettings.theme = theme;
    applyAccentColor(settingsDraft || appSettings);
}

async function toggleThemeWithReveal(triggerEl) {
    if (isThemeTransitioning) return;

    const html = document.documentElement;
    const current = html.getAttribute('data-theme');
    const next = current === 'dark' ? 'light' : 'dark';
    const { originX, originY, radius } = getThemeRevealMetrics(triggerEl);

    html.style.setProperty('--theme-reveal-x', `${originX}px`);
    html.style.setProperty('--theme-reveal-y', `${originY}px`);
    html.style.setProperty('--theme-reveal-radius', `${radius}px`);

    isThemeTransitioning = true;
    triggerEl.classList.add('is-busy');

    try {
        if (typeof document.startViewTransition === 'function') {
            const transition = document.startViewTransition(() => {
                applyThemeState(next);
            });

            await transition.ready;
            html.classList.add('theme-view-transition-active');

            const reveal = document.documentElement.animate(
                {
                    clipPath: [
                        `circle(0px at ${originX}px ${originY}px)`,
                        `circle(${radius}px at ${originX}px ${originY}px)`,
                    ],
                },
                {
                    duration: 620,
                    easing: 'cubic-bezier(0.22, 1, 0.36, 1)',
                    pseudoElement: '::view-transition-new(root)',
                }
            );

            await Promise.allSettled([transition.finished, reveal.finished]);
            html.classList.remove('theme-view-transition-active');
        } else if (themeTransitionLayer) {
            themeTransitionLayer.style.setProperty('--theme-reveal-x', `${originX}px`);
            themeTransitionLayer.style.setProperty('--theme-reveal-y', `${originY}px`);
            themeTransitionLayer.className = `theme-transition-layer to-${next}`;
            void themeTransitionLayer.offsetWidth;
            themeTransitionLayer.classList.add('is-prepared');
            applyThemeState(next);
            requestAnimationFrame(() => themeTransitionLayer.classList.add('is-expanding'));
            await new Promise(resolve => setTimeout(resolve, 620));
            themeTransitionLayer.className = 'theme-transition-layer';
        } else {
            applyThemeState(next);
        }

        await invoke('set_theme', { theme: next });
    } catch (error) {
        console.error('Failed to persist theme:', error);
        applyThemeState(next);
    } finally {
        html.classList.remove('theme-view-transition-active');
        if (themeTransitionLayer) {
            themeTransitionLayer.className = 'theme-transition-layer';
        }
        triggerEl.classList.remove('is-busy');
        isThemeTransitioning = false;
    }
}

document.addEventListener('keydown', (e) => {
    if (!isRecording || supportOverlay.classList.contains('active')) return;
    if (e.key === 'Escape') { e.preventDefault(); e.stopImmediatePropagation(); stopRecording(); recorderTargets[recorderTarget].button().focus(); return; }
    if (e.key === 'Tab') return;
    if (!e.ctrlKey && !e.metaKey && !e.altKey && !e.shiftKey && ['Enter', ' '].includes(e.key) && e.target.closest('.recorder-actions button')) return;
    e.preventDefault();
    e.stopPropagation();

    // Build the shortcut string in Tauri format
    const parts = [];
    if (e.ctrlKey || e.metaKey) parts.push('CommandOrControl');
    if (e.altKey) parts.push('Alt');
    if (e.shiftKey) parts.push('Shift');

    // Map the actual key
    const key = e.key;
    const ignoredKeys = ['Control', 'Meta', 'Alt', 'Shift'];
    if (ignoredKeys.includes(key)) {
        recorderKeys.textContent = parts.join('+') + '+...';
        return;
    }

    // Map special keys
    const keyMap = {
        ' ': 'Space',
        'ArrowUp': 'Up',
        'ArrowDown': 'Down',
        'ArrowLeft': 'Left',
        'ArrowRight': 'Right',
        'Enter': 'Enter',
        'Backspace': 'Backspace',
        'Delete': 'Delete',
        'Tab': 'Tab',
        'Escape': 'Escape',
    };

    const mappedKey = keyMap[key] || key.toUpperCase();
    parts.push(mappedKey);

    recordedShortcut = parts.join('+');
    recorderKeys.textContent = recordedShortcut;
}, true);

// Keyboard shortcuts
document.addEventListener('keydown', async (e) => {
    if (lightboxOverlay.classList.contains('active')) {
        if (e.key === 'Tab') trapFocusWithin(lightboxOverlay, e);
        if (e.key === 'Escape') { e.preventDefault(); closeLightbox(); }
        return;
    }
    if (supportOverlay.classList.contains('active')) {
        if (e.key === 'Tab') trapFocusWithin(supportOverlay, e);
        if (e.key === 'Escape') { e.preventDefault(); await closeSupportReport(); }
        return;
    }
    if (isRecording) {
        if (e.key === 'Tab') trapFocusWithin(shortcutRecorder, e);
        return;
    }

    if (variableOverlay.classList.contains('active')) {
        if (e.key === 'Tab') trapFocusWithin(variableOverlay, e);
        if (e.key === 'Escape') {
            e.preventDefault();
            closeVariableDialog(null);
        } else if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {
            e.preventDefault();
            variableForm.requestSubmit();
        }
        return;
    }

    if (confirmOverlay.classList.contains('active')) {
        if (e.key === 'Tab') trapFocusWithin(confirmOverlay, e);
        if (e.key === 'Escape') {
            e.preventDefault();
            closeConfirm(false);
        }
        return;
    }

    if (retainedOverlay.classList.contains('active')) {
        if (e.key === 'Tab') trapFocusWithin(retainedOverlay, e);
        if (e.key === 'Escape') { e.preventDefault(); closeRetainedCopies(); }
        return;
    }
    if (recoveryOverlay.classList.contains('active')) {
        if (e.key === 'Tab') trapFocusWithin(recoveryOverlay, e);
        if ((e.ctrlKey || e.metaKey) && ['n', 'f', 'b'].includes(e.key)) e.preventDefault();
        return;
    }
    if (settingsOverlay.classList.contains('active')) {
        if (e.key === 'Tab') trapFocusWithin(settingsOverlay, e);
        if (e.key === 'Escape') { e.preventDefault(); await closeSettingsPanel(); }
        if ((e.ctrlKey || e.metaKey) && ['n', 'f', 'b'].includes(e.key)) e.preventDefault();
        return;
    }

    if (e.key === 'Tab' && modalOverlay.classList.contains('active')) {
        trapFocusWithin(modalOverlay, e);
    }

    // Workspace shortcuts must not replace a draft or move focus behind its dialog.
    if (modalOverlay.classList.contains('active') && (e.ctrlKey || e.metaKey)
        && ['n', 'f', 'b'].includes(e.key.toLowerCase())) {
        e.preventDefault();
        return;
    }

    // Escape closes overlays
    if (e.key === 'Escape') {
        if (settingsOverlay.classList.contains('active')) {
            await closeSettingsPanel();
        } else if (lightboxOverlay.classList.contains('active')) {
            closeLightbox();
        } else if (modalOverlay.classList.contains('active')) {
            await closeModal();
        }
        contextMenu.classList.remove('visible');
    }

    // Ctrl+N → new prompt
    if ((e.ctrlKey || e.metaKey) && e.key === 'n') {
        e.preventDefault();
        openPromptModal();
    }

    // Ctrl+Enter → save modal
    if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {
        if (modalOverlay.classList.contains('active')) {
            e.preventDefault();
            saveModal();
        }
    }

    // Ctrl+F → focus search
    if ((e.ctrlKey || e.metaKey) && e.key === 'f') {
        e.preventDefault();
        searchInput.focus();
    }

    // Ctrl+B → toggle sidebar
    if ((e.ctrlKey || e.metaKey) && e.key === 'b') {
        e.preventDefault();
        setSidebarCollapsed(!sidebar.classList.contains('collapsed'));
    }
});

// ─── Local operations and explicitly reviewed diagnostics ──────
let runtimeRefreshTimer = null;
function scheduleRuntimeRefresh() {
    clearTimeout(runtimeRefreshTimer);
    runtimeRefreshTimer = setTimeout(refreshRuntimeStatus, 150);
}

async function refreshRuntimeStatus() {
    try {
        // Status refresh must not trigger recursive app-error recovery checks.
        const status = await window.__TAURI__.core.invoke('get_runtime_status');
        runtimeLibraryReady = status.library_ready;
        const shortcut = PromptLibraryOperations.shortcutMessage(status);
        const hasWarning = shortcut.warning || status.attachment_cleanup_warning || status.automatic_backup_warning;
        $('#operationsBanner').hidden = !status.library_ready || !hasWarning;
        $('#operationsBannerText').textContent = status.automatic_backup_warning
            ? 'Your library is saved, but an automatic backup needs attention. Open Settings to back up and check your library.'
            : status.attachment_cleanup_warning
                ? 'Your library is saved, but unused image cleanup needs attention. Open Settings to retry.'
                : shortcut.text;
        $('#shortcutStatus').textContent = shortcut.text;
        $('#shortcutStatus').classList.toggle('has-warning', shortcut.warning);
        const quickCopy = PromptLibraryOperations.quickCopyShortcutMessage(status, appSettings.quickcopy_shortcut);
        $('#quickcopyStatus').textContent = quickCopy.text;
        $('#quickcopyStatus').classList.toggle('has-warning', quickCopy.warning);
        $('#cleanupStatus').textContent = status.attachment_cleanup_warning
            ? 'Some unused images could not be removed. Saved prompts are safe. Retry cleanup after checking free space and folder access.'
            : 'No cleanup failure is recorded. Retry Cleanup checks for unused images without removing images your library uses.';
        $('#cleanupStatus').classList.toggle('has-warning', status.attachment_cleanup_warning);
        $('#retryCleanupBtn').disabled = !status.library_ready;
        document.querySelectorAll('.app-version-label').forEach(element => {
            element.textContent = `Prompt Library Desktop ${status.app_version} · ${status.platform} · ${status.architecture}`;
        });
    } catch (error) {
        $('#shortcutStatus').textContent = 'App status could not be checked. Reopen Settings to retry.';
        $('#quickcopyStatus').textContent = 'App status could not be checked. Reopen Settings to retry.';
        $('#cleanupStatus').textContent = 'Cleanup status could not be checked. Reopen Settings to retry.';
        console.error('Could not refresh app status:', error);
    }
}

$('#retryCleanupBtn').addEventListener('click', async () => {
    if (settingsOperationBusy) return;
    if (pendingModalAttachments.size || pendingSettingsAttachments.size || editorImageWork.size || settingsImageWork.size) { $('#cleanupStatus').textContent = 'Save or cancel your image changes before retrying cleanup.'; return; }
    setSettingsOperationBusy(true);
    $('#retryCleanupBtn').disabled = true;
    $('#cleanupStatus').textContent = 'Checking unused images…';
    try {
        const count = await invoke('retry_attachment_cleanup');
        showToast(`Cleanup complete: ${count} unused image${count === 1 ? '' : 's'} removed.`);
    } catch (error) {
        showToast('Cleanup could not finish. Saved prompts are safe.');
    } finally { await refreshRuntimeStatus(); setSettingsOperationBusy(false); }
});

$('#operationsSettingsBtn').addEventListener('click', openSettingsPanel);

const supportOverlay = $('#supportOverlay');
const supportPreview = $('#supportReportPreview');
const supportStatus = $('#supportReportStatus');
const supportSave = $('#supportSaveBtn');
const supportCancel = $('#supportCancelBtn');
let supportToken = null;
let supportGeneration = 0;
let supportBusy = false;
let supportReturnFocus = null;

async function closeSupportReport() {
    if (supportBusy) return;
    supportGeneration++;
    const token = supportToken;
    supportToken = null;
    supportPreview.value = '';
    supportOverlay.classList.remove('active');
    if (supportReturnFocus instanceof HTMLElement && supportReturnFocus.offsetParent !== null) supportReturnFocus.focus();
    supportReturnFocus = null;
    if (token) {
        try { await invoke('cancel_support_report', { token }); }
        catch (error) { console.error('Could not release report preview:', error); }
    }
}

async function openSupportReport() {
    if (supportOverlay.classList.contains('active')) return;
    stopRecording();
    const generation = ++supportGeneration;
    supportReturnFocus = document.activeElement;
    supportToken = null;
    supportPreview.value = '';
    supportSave.disabled = true;
    supportStatus.textContent = 'Preparing a private report…';
    supportOverlay.classList.add('active');
    supportCancel.focus();
    try {
        const preview = await invoke('prepare_support_report');
        if (generation !== supportGeneration) {
            await invoke('cancel_support_report', { token: preview.token });
            return;
        }
        supportToken = preview.token;
        supportPreview.value = JSON.stringify(preview.report, null, 2);
        supportStatus.textContent = 'Review the exact contents above. Saving does not send this report.';
        supportSave.disabled = false;
    } catch (error) {
        if (generation === supportGeneration) supportStatus.textContent = 'The report could not be prepared. Your library was not changed. Close this window and try again.';
    }
}

document.querySelectorAll('.review-support-btn').forEach(button => button.addEventListener('click', openSupportReport));
supportCancel.addEventListener('click', closeSupportReport);
supportSave.addEventListener('click', async () => {
    if (!supportToken || supportBusy) return;
    supportBusy = true;
    supportCancel.disabled = true;
    supportSave.disabled = true;
    supportStatus.textContent = 'Choose where to save your report…';
    let saved = false;
    try {
        saved = await invoke('save_support_report', { token: supportToken });
        supportStatus.textContent = saved ? 'Report saved.' : 'Cancelled. No report was saved. You can try again or close this window.';
    } catch (error) {
        supportStatus.textContent = `Report could not be saved: ${String(error).replace(/^Error:\s*/, '')}`;
    } finally {
        supportBusy = false;
        supportCancel.disabled = false;
        supportSave.disabled = false;
        supportSave.focus();
    }
    if (saved) { await closeSupportReport(); showToast('Support report saved. Nothing was sent.'); }
});

// ─── Retained recovery copies ──────────────────────────────────
const retainedOverlay = $('#retainedOverlay');
const retainedList = $('#retainedList');
const retainedStatus = $('#retainedStatus');
let retainedGeneration = 0;
let retainedLoading = false;
let retainedBusy = false;
let retainedReturnFocus = null;

function setRetainedBusy(busy) {
    retainedBusy = busy;
    retainedOverlay.querySelectorAll('button, select').forEach(control => { control.disabled = busy; });
    $('#retainedRefreshBtn').disabled = busy || retainedLoading;
    $('#retainedKeepBtn').disabled = busy || retainedLoading || recoveryOverlay.classList.contains('active');
    $('#retainedKeepBtn').title = recoveryOverlay.classList.contains('active') ? 'Recover your library before keeping a new copy' : 'Save a complete local recovery backup without replacing your library';
    retainedList.setAttribute('aria-busy', String(busy || retainedLoading));
}

function closeRetainedCopies(restoreFocus = true) {
    if (retainedBusy) return;
    retainedGeneration++;
    retainedOverlay.classList.remove('active');
    retainedList.replaceChildren();
    if (restoreFocus) {
        if (retainedReturnFocus instanceof HTMLElement && retainedReturnFocus.offsetParent !== null) retainedReturnFocus.focus();
        else if (recoveryOverlay.classList.contains('active')) recoverPortableBtn.focus();
        else $('#settingsBtn').focus();
    }
    retainedReturnFocus = null;
}

async function refreshRetainedCopies() {
    if (retainedLoading || retainedBusy) return;
    const generation = retainedGeneration;
    retainedLoading = true;
    retainedList.replaceChildren();
    retainedStatus.textContent = 'Counting retained copies. No files are being changed…';
    $('#retainedTitle').focus({ preventScroll: true });
    setRetainedBusy(false);
    try {
        const inventory = await invoke('list_retained_copies');
        if (generation !== retainedGeneration) return;
        retainedStatus.textContent = `${inventory.entries.length} retained copies · ${formatBytes(inventory.known_size_bytes)} in recognized copies.`
            + (inventory.unrecognized_entries ? ` ${inventory.unrecognized_entries} unrecognized entries are excluded from this total and left untouched.` : '')
            + (inventory.entries.length ? ' Contents are checked when you preview a restore.' : ' No retained copies were found. You can still choose a backup file.');
        for (const entry of inventory.entries) {
            const model = PromptLibraryRecovery.copyModel(entry);
            const row = document.createElement('section');
            row.className = 'retained-copy';
            const title = document.createElement('h3');
            title.textContent = entry.origin;
            const details = document.createElement('p');
            const date = entry.modified_seconds == null ? 'Date unavailable' : new Date(entry.modified_seconds * 1000).toLocaleString();
            details.textContent = `${entry.name} · ${date} · ${formatBytes(entry.size_bytes)}`;
            const note = document.createElement('p');
            note.className = 'retained-copy-note';
            note.textContent = model.note;
            row.append(title, details, note);
            let imageSource = null;
            if (model.needsImages) {
                const label = document.createElement('label');
                label.textContent = 'Images for this library';
                imageSource = document.createElement('select');
                imageSource.id = `retained-images-${entry.id}`;
                label.htmlFor = imageSource.id;
                imageSource.add(new Option('Choose images…', ''));
                imageSource.add(new Option('Images currently in the app', 'live'));
                inventory.entries.filter(copy => copy.kind === 'images').forEach(copy => imageSource.add(new Option(copy.name, copy.id)));
                row.append(label, imageSource);
            }
            const actions = document.createElement('div');
            actions.className = 'retained-actions';
            if (model.action) {
                const preview = document.createElement('button');
                preview.type = 'button';
                preview.className = 'support-action support-action-primary retained-preview';
                preview.textContent = model.action;
                preview.setAttribute('aria-label', `${model.action}: ${entry.name}`);
                preview.addEventListener('click', () => previewRetainedCopy(entry, imageSource, note));
                actions.append(preview);
            }
            if (entry.can_remove) {
                const remove = document.createElement('button');
                remove.type = 'button';
                remove.className = 'support-action support-action-secondary retained-remove';
                remove.textContent = 'Review Removal';
                remove.setAttribute('aria-label', `Review removal: ${entry.name}`);
                remove.addEventListener('click', () => removeRetainedCopy(entry));
                actions.append(remove);
            }
            row.append(actions);
            retainedList.append(row);
        }
        // New list contents should start at the heading, even when the footer
        // was focused before the asynchronous rows arrived.
        retainedList.parentElement.scrollTop = 0;
    } catch (error) {
        if (generation === retainedGeneration) retainedStatus.textContent = `The retained-copy list could not be completed: ${String(error).replace(/^Error:\s*/, '')}. No files were changed. Refresh to retry.`;
    } finally {
        retainedLoading = false;
        setRetainedBusy(false);
    }
}

async function openRetainedCopies() {
    if (retainedBusy || retainedOverlay.classList.contains('active')) return;
    if (retainedLoading) { showToast('The previous copy check is finishing. Try again in a moment.'); return; }
    stopRecording();
    retainedReturnFocus = document.activeElement;
    retainedGeneration++;
    retainedOverlay.classList.add('active');
    $('#retainedTitle').focus({ preventScroll: true });
    await refreshRetainedCopies();
}

async function previewRetainedCopy(entry, imageSource, note) {
    if (retainedBusy || retainedLoading) return;
    if (imageSource && !imageSource.value) {
        retainedStatus.textContent = 'Choose which images belong to this preserved library. The app will not guess a pairing.';
        imageSource.focus();
        return;
    }
    setRetainedBusy(true);
    retainedStatus.textContent = entry.kind === 'portable'
        ? 'Checking the selected backup. Your library has not been replaced…'
        : 'Preparing a portable recovery copy. The preserved original will not be changed. The prepared copy is kept even if you cancel replacement…';
    let restored = false;
    try {
        const preview = await invoke('preview_retained_copy', { id: entry.id, imageSourceId: imageSource?.value || null });
        note.textContent = PromptLibraryRecovery.checkedSummary(preview.summary);
        const result = await confirmAndRestoreBackup(preview, recoveryOverlay.classList.contains('active'));
        if (!result) {
            retainedStatus.textContent = 'Restore cancelled. Your library was not changed. Any prepared portable copy is retained; refresh to see it.';
            return;
        }
        restored = true;
        await closeSettingsPanel({ revert: false, force: true });
        await completeRecovery(`Library restored: ${result.prompt_count} prompts.`);
        setRetainedBusy(false);
        closeRetainedCopies(false);
    } catch (error) {
        retainedStatus.textContent = restored
            ? 'The backup was restored, but the workspace could not refresh. Your files were kept. Restart the app to open the restored library.'
            : `This copy could not be used: ${String(error).replace(/^Error:\s*/, '')}. The preserved original has not been removed.`;
    } finally {
        setRetainedBusy(false);
        if (retainedOverlay.classList.contains('active')) $('#retainedCloseBtn').focus();
    }
}

async function removeRetainedCopy(entry) {
    if (retainedBusy || retainedLoading) return;
    setRetainedBusy(true);
    retainedStatus.textContent = 'Checking this copy and another complete safety backup before offering removal…';
    let token = null;
    try {
        const review = await invoke('review_retained_removal', { id: entry.id });
        token = review.token;
        const confirmed = await showConfirm('Permanently remove this retained copy?',
            `${review.name} uses ${formatBytes(review.size_bytes)}. This cannot be undone. It removes only this retained copy; your current library is kept. Another complete portable recovery copy will remain, but it may contain different data.`, 'Remove This Copy');
        if (!confirmed) {
            await invoke('cancel_retained_removal', { token });
            token = null;
            retainedStatus.textContent = 'Removal cancelled. No files were removed.';
            return;
        }
        const removed = await invoke('remove_retained_copy', { token });
        token = null;
        setRetainedBusy(false);
        await refreshRetainedCopies();
        retainedStatus.textContent = `Removed one retained copy (${formatBytes(removed)}). ` + retainedStatus.textContent;
    } catch (error) {
        retainedStatus.textContent = `Removal stopped: ${String(error).replace(/^Error:\s*/, '')}`;
    } finally {
        if (token) {
            try { await invoke('cancel_retained_removal', { token }); }
            catch (error) { console.error('Could not release the removal preview:', error); }
        }
        setRetainedBusy(false);
        $('#retainedCloseBtn').focus();
    }
}

document.querySelectorAll('.retained-open-btn').forEach(button => button.addEventListener('click', openRetainedCopies));
$('#retainedCloseBtn').addEventListener('click', () => closeRetainedCopies());
$('#retainedRefreshBtn').addEventListener('click', refreshRetainedCopies);
$('#retainedKeepBtn').addEventListener('click', async () => {
    if (retainedBusy || retainedLoading) return;
    setRetainedBusy(true);
    retainedStatus.textContent = 'Keeping a complete local recovery copy. Your library will not be replaced…';
    try {
        await invoke('keep_current_recovery_copy');
        setRetainedBusy(false);
        await refreshRetainedCopies();
        retainedStatus.textContent = 'A complete current copy was kept. ' + retainedStatus.textContent;
    } catch (error) {
        retainedStatus.textContent = `Could not keep a complete copy: ${String(error).replace(/^Error:\s*/, '')}. Your library was not replaced.`;
    } finally { setRetainedBusy(false); $('#retainedCloseBtn').focus(); }
});


// ─── Init ──────────────────────────────────────────────────────
async function init() {
    const status = await invoke('get_library_status');
    if (status.ready) {
        await loadLibraryWorkspace();
        await setupDataChangeListener();
    } else {
        showRecovery(status);
    }
    await refreshRuntimeStatus();
    requestAnimationFrame(() => {
        document.body.classList.remove('app-booting');
        document.body.classList.add('app-ready');
    });
}

let dataChangeListenerReady = false;
async function setupDataChangeListener() {
    if (dataChangeListenerReady) return;
    if (window.__TAURI__ && window.__TAURI__.event) {
        await window.__TAURI__.event.listen('folders-changed', async () => {
            scheduleRuntimeRefresh();
            folders = await invoke('get_folders');
            renderFolders();
            renderPrompts();
        });
        dataChangeListenerReady = true;
    }
}

init().catch(() => {
    document.body.classList.remove('app-booting');
    document.body.classList.add('app-ready');
});
