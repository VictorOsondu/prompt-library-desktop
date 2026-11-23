#!/usr/bin/env node
// Asserts the main window chrome fits its own column at every supported width.
//
// The static conflict check catches the usual cause (two rules fighting over one
// layout property). This catches the symptom whatever the cause: a wider button,
// a longer label, a new toolbar item. Both are needed -- the header action row
// overflowed by 35px at the default window size and every check in the repo
// passed, because nothing rendered the page.
//
// Playwright is locked in tools/browser, separate from the shipped desktop app.
// CI installs that exact dependency graph for this job only:
//
//   npm ci --prefix tools/browser --ignore-scripts
//   node tools/browser/node_modules/playwright/cli.js install --with-deps chromium
//   node scripts/check-layout.mjs

import { pathToFileURL } from 'node:url';
import { resolve } from 'node:path';
import { createRequire } from 'node:module';

const PAGE = pathToFileURL(resolve('renderer/index.html')).href;

// 800 is the minWidth enforced in src-tauri/tauri.conf.json; 1100 is the
// configured default. The rest bracket the responsive breakpoints.
const WIDTHS = [800, 900, 1000, 1100, 1280, 1440, 1920];

const requireBrowser = createRequire(new URL('../tools/browser/package.json', import.meta.url));
const browserManifest = requireBrowser('./package.json');
const installedBrowser = requireBrowser('./node_modules/playwright/package.json');
if (installedBrowser.version !== browserManifest.devDependencies.playwright) {
    throw new Error('Browser tooling has drifted. Run npm ci --prefix tools/browser --ignore-scripts.');
}
const { chromium } = requireBrowser('./node_modules/playwright');
const browser = await chromium.launch(process.env.PLAYWRIGHT_EXECUTABLE_PATH
    ? { executablePath: process.env.PLAYWRIGHT_EXECUTABLE_PATH }
    : {});
const page = await browser.newPage();
page.setDefaultTimeout(15000);
const watchdog = setTimeout(() => { console.error('Browser check exceeded its 90-second limit'); process.exit(1); }, 90000);
watchdog.unref();

const EVIDENCE_PREFIX = process.env.READINESS_EVIDENCE_PREFIX || 'current';
if (!/^[a-z0-9-]+$/.test(EVIDENCE_PREFIX)) throw new Error('Invalid evidence prefix');
const failures = [];
page.on('pageerror', error => failures.push(`Unhandled browser error: ${error.message}`));
// Initialize the real workspace against a known backend contract. Running with
// no API let init's error handler make a broken boot look like a usable window.
await page.addInitScript(() => {
    window.__TAURI__ = { core: { invoke: async command => {
        if (command === 'get_library_status') return { ready: true };
        if (command === 'get_folders') return [{ id: 'default', name: 'My Prompts', color: '', prompts: [] }];
        if (command === 'get_settings') return { theme: 'dark' };
        if (command === 'get_runtime_status') return { app_version: '1.0.0', platform: 'macos', architecture: 'aarch64', library_ready: true, shortcut_state: 'active', active_shortcut: 'Ctrl+Shift+S' };
        throw new Error(`Unexpected boot command: ${command}`);
    } } };
});

for (const width of WIDTHS) {
    await page.setViewportSize({ width, height: 750 });
    await page.goto(PAGE);

    const measured = await page.evaluate(() => {
        const box = selector => {
            const element = document.querySelector(selector);
            if (!element) return null;
            const rect = element.getBoundingClientRect();
            return { right: Math.round(rect.right), width: Math.round(rect.width) };
        };
        const header = document.querySelector('.main-header');
        return {
            viewport: window.innerWidth,
            headerOverflow: header ? header.scrollWidth - header.clientWidth : null,
            documentOverflow:
                document.documentElement.scrollWidth - document.documentElement.clientWidth,
            addPrompt: box('#addPromptBtn'),
            search: box('.search-box'),
        };
    });

    if (measured.headerOverflow === null || measured.addPrompt === null) {
        failures.push(`${width}px: header or action button missing from the page`);
        continue;
    }
    if (measured.headerOverflow > 0) {
        failures.push(
            `${width}px: header content overflows its column by ${measured.headerOverflow}px`
        );
    }
    if (measured.documentOverflow > 0) {
        failures.push(`${width}px: page scrolls horizontally by ${measured.documentOverflow}px`);
    }
    if (measured.addPrompt.right > measured.viewport) {
        failures.push(
            `${width}px: "New Prompt" is clipped -- right edge at ` +
            `${measured.addPrompt.right}px, window is ${measured.viewport}px`
        );
    }
    if (measured.addPrompt.width < 100) {
        failures.push(
            `${width}px: "New Prompt" squeezed to ${measured.addPrompt.width}px, ` +
            'its label will not fit'
        );
    }

    const status = failures.length === 0 ? 'ok' : 'see failures';
    console.log(
        `  ${String(width).padStart(4)}px  header overflow ${measured.headerOverflow}px  ` +
        `search ${measured.search?.width ?? '?'}px  button ${measured.addPrompt.width}px  ${status}`
    );
}

// Exercise the two UI paths most affected by the readiness work: the
// confirmation focus cycle and bounded rendering of a large folder.
await page.locator('body.app-ready').waitFor();
if (await page.locator('#toast').getAttribute('role') !== 'status'
    || await page.locator('#toast').getAttribute('aria-live') !== 'polite') failures.push('Operation notices are not announced accessibly.');
await page.evaluate(() => {
    folders = [{
        id: 'layout-check-folder',
        name: 'Layout check',
        color: '',
        prompts: Array.from({ length: 250 }, (_, index) => ({
            id: `layout-check-${index}`,
            name: `Prompt ${index}`,
            text: 'A short prompt for layout verification.',
            tags: [],
            images: [],
            created_at: '2026-01-01T00:00:00Z',
            updated_at: '2026-01-01T00:00:00Z',
            favorite: false,
        })),
    }];
    activeFolderId = 'layout-check-folder';
    renderPrompts();
});
if (await page.locator('.prompt-card').count() !== 100) {
    failures.push('Large folder did not stop at the first 100 cards.');
}
await page.locator('.show-more-prompts').click();
if (await page.locator('.prompt-card').count() !== 200) {
    failures.push('Show more did not reveal the next 100 cards.');
}
if (!await page.locator('.prompt-card').nth(100).locator('.copy-btn').evaluate(
    element => element === document.activeElement
)) {
    failures.push('Show more did not move keyboard focus to the new cards.');
}

await page.locator('.prompt-card .edit-btn').first().focus();
await page.waitForFunction(() => getComputedStyle(document.querySelector('.prompt-card .edit-btn')).opacity === '1');

await page.locator('#addPromptBtn').focus();
await page.evaluate(() => { window.layoutConfirmation = showConfirm('Check focus', 'Check dialog navigation'); });
if (!await page.locator('#confirmCancel').evaluate(element => element === document.activeElement)) {
    failures.push('Confirmation did not focus Cancel.');
}
await page.keyboard.press('Shift+Tab');
if (!await page.locator('#confirmOk').evaluate(element => element === document.activeElement)) {
    failures.push('Confirmation did not trap backward keyboard focus.');
}
await page.keyboard.press('Escape');
if (!await page.locator('#addPromptBtn').evaluate(element => element === document.activeElement)) {
    failures.push('Confirmation did not restore keyboard focus.');
}
if (await page.evaluate(() => document.querySelector('#confirmOverlay').classList.contains('active'))) {
    failures.push('Escape did not close the confirmation dialog.');
}

// Exercise actual editor event handlers with a delayed backend response. A
// keyboard shortcut bypasses a disabled button, so button state alone is not a guard.
await page.evaluate(() => {
    window.auditWrites = 0;
    window.__TAURI__ = { core: { invoke: async command => {
        if (command === 'create_prompt') {
            window.auditWrites++;
            return new Promise(resolve => { window.finishAuditSave = () => resolve(folders); });
        }
        if (command === 'discard_attachments') return 0;
        throw new Error(`Unexpected audit command: ${command}`);
    } } };
    openPromptModal();
});
await page.locator('#promptName').fill('Concurrency check');
await page.locator('#promptText').fill('Keep my prompt and images safe.');
// An old 100 ms autofocus timer must not redirect an already selected field.
await page.waitForTimeout(160);
if (!await page.evaluate(() => document.activeElement === promptText && promptName.value === 'Concurrency check' && promptText.value === 'Keep my prompt and images safe.')) failures.push('Dialog autofocus redirected user input.');
const sidebarBeforeModalShortcuts = await page.evaluate(() => sidebar.classList.contains('collapsed'));
for (const shortcut of ['Control+n', 'Meta+n', 'Control+f', 'Meta+f', 'Control+b', 'Meta+b']) await page.keyboard.press(shortcut);
if (!await page.evaluate(() => modalOverlay.contains(document.activeElement) && promptName.value === 'Concurrency check' && promptText.value === 'Keep my prompt and images safe.')) failures.push('Workspace shortcuts discarded the draft or escaped its dialog.');
if (await page.evaluate(() => sidebar.classList.contains('collapsed')) !== sidebarBeforeModalShortcuts) failures.push('A modal workspace shortcut changed the sidebar.');
await page.evaluate(() => {
    window.auditSave = saveModal();
    saveModal();
    closeModal();
});
if (await page.evaluate(() => window.auditWrites) !== 1) {
    failures.push('Repeated editor submission wrote more than one prompt.');
}
if (!await page.locator('#modalOverlay').evaluate(element => element.classList.contains('active'))) {
    failures.push('Editor closed and discarded pending attachments during a save.');
}
if (!await page.locator('#promptName').isDisabled() || !await page.locator('#promptText').isDisabled()) failures.push('Pending save allowed edits after capturing the payload.');
await page.keyboard.press('Tab');
if (!await page.evaluate(() => modalOverlay.contains(document.activeElement))) failures.push('Pending save let focus escape the editor.');

await page.evaluate(async () => {
    if (!window.finishAuditSave) throw new Error(JSON.stringify({
        writes: window.auditWrites, name: promptName.value, text: promptText.value,
        mode: modalMode, saving: modalSaveInProgress, error: document.getElementById('promptFormError')?.textContent,
        api: !!window.__TAURI__?.core,
    }));
    window.finishAuditSave(); await window.auditSave;
});
if (await page.locator('#modalOverlay').evaluate(element => element.classList.contains('active'))) {
    failures.push('Successful save did not close the editor.');
}

// Serialize stale import cleanup before a newer import of identical bytes.
// A stale update must carry the original reviewed row and keep the user's
// unsaved draft after refreshing committed state from another window.
await page.evaluate(async () => {
    const original = structuredClone(folders[0].prompts[0]);
    window.auditOriginalPrompt = original;
    const committed = structuredClone(folders);
    committed[0].prompts[0].text = 'Saved in another window';
    window.__TAURI__.core.invoke = async (command, args) => {
        if (command === 'update_prompt') { window.auditStaleUpdate = args; throw new Error('This prompt changed. Your draft is still open.'); }
        if (command === 'get_folders') return committed;
        if (command === 'discard_attachments') return 0;
        throw new Error(`Unexpected stale-edit command: ${command}`);
    };
    openPromptModal(original.id);
});
await page.locator('#promptText').fill('My unsaved draft');
await page.evaluate(() => saveModal());
if (!await page.evaluate(() => window.auditStaleUpdate.changes.expectedPrompt.text === window.auditOriginalPrompt.text
    && window.auditStaleUpdate.changes.text === 'My unsaved draft'
    && promptText.value === 'My unsaved draft' && modalOverlay.classList.contains('active')
    && folders[0].prompts[0].text === 'Saved in another window'
    && modalOverlay.contains(document.activeElement))) failures.push('Stale editor update lost its baseline, draft, refreshed state or focus.');
await page.evaluate(() => closeModal());

await page.evaluate(() => {
    window.auditImageEvents = [];
    window.auditImageCalls = 0;
    window.auditImageName = 'a'.repeat(64) + '.png';
    const canvas = document.createElement('canvas'); canvas.width = canvas.height = 1;
    window.auditImageData = canvas.toDataURL('image/png');
    window.__TAURI__.core.invoke = async (command, args) => {
        if (command === 'save_image') {
            window.auditImageCalls++;
            window.auditImageEvents.push(`image-${window.auditImageCalls}`);
            if (window.auditImageCalls === 1) return new Promise(resolve => { window.auditResolveImage = resolve; });
            return { filename: window.auditImageName, data_url: window.auditImageData };
        }
        if (command === 'discard_attachments') { window.auditImageEvents.push('discard'); return args.filenames.length; }
        if (command === 'get_library_status') return { ready: true };
        throw new Error(`Unexpected image fixture command: ${command}`);
    };
    openPromptModal();
    window.auditOldImage = addImageFromDataUrl(window.auditImageData);
});
await page.waitForFunction(() => !!window.auditResolveImage);
await page.evaluate(async () => {
    await closeModal();
    await openPromptModal();
    window.auditNewImage = addImageFromDataUrl(window.auditImageData);
    await saveModal();
});
if (await page.evaluate(() => window.auditImageCalls) !== 1) failures.push('Image imports were allowed to overtake stale cleanup.');
if (!await page.locator('#modalSave').isDisabled()) failures.push('Editor could save before its images loaded.');
await page.evaluate(async () => {
    window.auditResolveImage({ filename: window.auditImageName, data_url: window.auditImageData });
    await Promise.all([window.auditOldImage, window.auditNewImage]);
});
if (!await page.evaluate(() => window.auditImageEvents.join(',') === 'image-1,discard,image-2' && modalImages.length === 1 && pendingModalAttachments.has(window.auditImageName))) failures.push('A stale image result removed or entered the newer editor.');
if (await page.locator('#modalSave').isDisabled()) failures.push('Editor stayed disabled after image imports completed.');
await page.evaluate(() => closeModal());

// A delayed thumbnail must not attach old images to a fresh prompt.
await page.evaluate(() => {
    folders = [{ id: 'image-folder', name: 'Images', color: '', prompts: [{ id: 'image-prompt', name: 'Old editor', text: 'Old text', tags: [], images: ['saved.png'], favorite: false, created_at: '', updated_at: '' }] }];
    activeFolderId = 'image-folder';
    window.auditPreviewResolvers = [];
    window.__TAURI__.core.invoke = async command => {
        if (command === 'get_image_preview') return new Promise(resolve => { window.auditPreviewResolvers.push(resolve); window.auditResolvePreview = value => window.auditPreviewResolvers.splice(0).forEach(finish => finish(value)); });
        if (command === 'get_library_status') return { ready: true };
        throw new Error(command);
    };
    window.auditOldEditor = openPromptModal('image-prompt');
});
await page.locator('#imagePreviewList .image-preview-open').first().scrollIntoViewIfNeeded();
await page.locator('#imagePreviewList .image-preview-remove').first().focus();
await page.waitForFunction(() => getComputedStyle(document.querySelector('#imagePreviewList .image-preview-remove')).opacity === '1');
await page.waitForFunction(() => !!window.auditResolvePreview);
await page.evaluate(async () => {
    await openPromptModal();
    window.auditResolvePreview(window.auditImageData);
    await window.auditOldEditor;
});
if (!await page.evaluate(() => editingPromptId === null && promptName.value === '' && modalImages.length === 0)) failures.push('Old image previews overwrote a new editor.');
await page.evaluate(() => closeModal());

// Reject excess images before FileReader/native work; never crowd a new draft.
await page.evaluate(async () => {
    await openPromptModal();
    modalImages = Array.from({ length: 50 }, (_, index) => ({ filename: `existing-${index}.png` }));
    window.auditCapacityCalls = 0;
    window.__TAURI__.core.invoke = async command => {
        if (command === 'get_library_status') return { ready: true };
        if (command === 'get_image_preview') return window.auditImageData;
        window.auditCapacityCalls++;
        throw new Error(`Unexpected excess image command: ${command}`);
    };
    if (await addImageFromDataUrl(window.auditImageData)) throw new Error('Accepted a 51st image');
    imageUploadBtn.click();
    if (window.auditCapacityCalls || modalImages.length !== 50 || modalSaveBtn.disabled) throw new Error('Excess image invoked native work or stuck the editor');
    await closeModal();
});
// A picker result larger than the remaining space is cleaned without altering the draft.
await page.evaluate(async () => {
    await openPromptModal();
    modalImages = Array.from({ length: 49 }, (_, index) => ({ filename: `existing-${index}.png` }));
    window.auditCapacityDiscarded = [];
    window.__TAURI__.core.invoke = async (command, args) => {
        if (command === 'select_images') return [{ filename: 'extra-a.png' }, { filename: 'extra-b.png' }];
        if (command === 'discard_attachments') { window.auditCapacityDiscarded.push(...args.filenames); return args.filenames.length; }
        if (command === 'get_image_preview') return window.auditImageData;
        if (command === 'get_library_status') return { ready: true };
        throw new Error(command);
    };
    imageUploadBtn.click();
});
await page.waitForFunction(() => window.auditCapacityDiscarded.length === 2 && !modalSaveBtn.disabled);
if (!await page.evaluate(() => modalImages.length === 49)) failures.push('An excess picker result changed the existing draft.');
await page.evaluate(() => closeModal());

// Many valid attachments must not create unbounded native work or full-image URLs.
await page.evaluate(() => {
    window.auditPreviewPending = [];
    window.auditPreviewActive = 0;
    window.auditPreviewPeak = 0;
    window.auditOriginalCalls = 0;
    folders = [{ id: 'many-images', name: 'Images', color: '', prompts: Array.from({ length: 120 }, (_, index) => ({
        id: `many-${index}`, name: `Prompt ${index}`, text: 'Text', tags: [], images: Array(50).fill('saved.png'), favorite: false, created_at: '', updated_at: '',
    })) }];
    activeFolderId = 'many-images';
    window.__TAURI__.core.invoke = async command => {
        if (command === 'get_image_preview') {
            window.auditPreviewActive++;
            window.auditPreviewPeak = Math.max(window.auditPreviewPeak, window.auditPreviewActive);
            return new Promise(resolve => window.auditPreviewPending.push(() => { window.auditPreviewActive--; resolve(window.auditImageData); }));
        }
        if (command === 'get_image_path') { window.auditOriginalCalls++; return new Promise(resolve => { window.auditResolveOriginal = resolve; }); }
        if (command === 'get_library_status') return { ready: true };
        throw new Error(command);
    };
    searchInput.value = '';
    renderPrompts();
});
await page.locator('.card-image-open').first().scrollIntoViewIfNeeded();
await page.waitForFunction(() => window.auditPreviewPending.length >= 1);
if (await page.locator('.card-image-thumb').count() !== 300) failures.push('Card preview count exceeded three per card or 100 cards.');
if (!await page.evaluate(() => window.auditPreviewPeak <= 2 && window.auditOriginalCalls === 0 && !document.querySelector('.card-image-thumb[src]'))) failures.push('Previews used unbounded work or eagerly opened original images.');
if (!await page.locator('.prompt-card').first().evaluate(card => {
    const box = card.getBoundingClientRect();
    return [...card.children].every(child => { const rect = child.getBoundingClientRect(); return rect.top >= box.top && rect.bottom <= box.bottom; });
})) failures.push('A populated card grid clipped its content.');
await page.locator('.card-image-open').first().click();
await page.waitForFunction(() => !!window.auditResolveOriginal);
await page.keyboard.press('Tab');
if (!await page.evaluate(() => lightboxOverlay.contains(document.activeElement))) failures.push('Image dialog did not contain keyboard focus.');
await page.keyboard.press('Escape');
await page.evaluate(() => {
    window.auditResolveOriginal('/synthetic/full.png');
    folders[0].prompts = [];
    renderPrompts();
    window.auditPreviewPending.splice(0).forEach(resolve => resolve());
});
await page.waitForFunction(() => window.auditPreviewActive === 0);
if (!await page.evaluate(() => !lightboxOverlay.classList.contains('active') && !lightboxImg.hasAttribute('src') && window.auditPreviewPeak <= 2)) failures.push('A late image response escaped a closed or replaced view.');
console.log('Image-heavy cards are bounded, previews load lazily, original images require a choice and late results stay isolated.');

// Enforce byte limits before allocating a FileReader, and settle read failures.
await page.evaluate(async () => {
    const original = window.FileReader;
    let constructed = 0;
    window.FileReader = class { constructor() { constructed++; } readAsDataURL() { this.onerror(); } };
    try {
        let rejected = false;
        try { await readFileAsDataUrl({ size: 25 * 1024 * 1024 + 1 }); } catch { rejected = true; }
        if (!rejected || constructed) throw new Error('Oversized image allocated a FileReader');
        rejected = false;
        try { await readFileAsDataUrl({ size: 1 }); } catch { rejected = true; }
        if (!rejected) throw new Error('FileReader error did not settle');
        window.FileReader = class { readAsDataURL() { this.onabort(); } };
        rejected = false;
        try { await readFileAsDataUrl({ size: 1 }); } catch { rejected = true; }
        if (!rejected) throw new Error('FileReader abort did not settle');
    } finally { window.FileReader = original; }
});
console.log('Background-save input guards, serialized image cleanup, stale preview isolation and FileReader failures checked.');

await page.evaluate(async () => {
    window.__TAURI__.core.invoke = async command => {
        if (command !== 'add_starter_prompts') throw new Error(command);
        return { added: 1, folders: [
            { id: 'default', name: 'My Prompts', color: '', prompts: [] },
            { id: 'starter', name: 'Personal', color: '', prompts: [{
                id: 'starter-prompt', name: 'Starter example', text: 'Explain {{topic}}',
                images: [], tags: [], created_at: '', updated_at: '', favorite: false,
            }] },
        ] };
    };
    activeFolderId = 'default';
    await addStarterPrompts(document.getElementById('emptyStateStarter'), null);
});
if (await page.locator('.prompt-card').count() !== 1
    || await page.evaluate(() => activeFolderId) !== 'starter') {
    failures.push('Adding the starter pack did not reveal its prompts.');
}

// Cancelling confirmation must release its potentially large private copy and
// must never reach the destructive restore command.
await page.evaluate(() => {
    window.auditCancelledToken = null;
    window.__TAURI__.core.invoke = async (command, args) => {
        if (command === 'choose_backup_for_restore') return {
            token: 'cancel-fixture',
            summary: { path: '/synthetic/backup.zip', folder_count: 1, prompt_count: 1,
                attachment_count: 0, missing_attachment_count: 0 },
        };
        if (command === 'cancel_backup_restore') {
            window.auditCancelledToken = args.token;
            return null;
        }
        throw new Error(`Cancel invoked unexpected command: ${command}`);
    };
    window.auditCancelledRestore = chooseAndRestoreBackup();
});
await page.locator('#confirmCancel').click();
const cancellation = await page.evaluate(async () => ({
    result: await window.auditCancelledRestore,
    token: window.auditCancelledToken,
}));
if (cancellation.result !== null || cancellation.token !== 'cancel-fixture') {
    failures.push('Restore cancellation did not release the confirmed selection.');
}

console.log('Existing editor, starter and restore-cancellation checks passed.');

// Operational warnings remain visible, and support export requires a reviewed,
// backend-owned preview. Exercise cancellation, retry and focus at minimum size.
await page.setViewportSize({ width: 800, height: 550 });
await page.evaluate(async () => {
    window.auditRuntime = { app_version: '1.0.0', platform: 'macos', architecture: 'aarch64',
        library_ready: true, shortcut_state: 'fallback', active_shortcut: '<active-key>',
        attachment_cleanup_warning: true, automatic_backup_warning: true };
    window.auditSupportSaves = [];
    window.auditSupportCancelled = [];
    window.auditCleanupCalls = 0;
    window.auditSaveResult = 'cancel';
    window.__TAURI__.core.invoke = async (command, args) => {
        if (command === 'get_runtime_status') return window.auditRuntime;
        if (command === 'set_appearance_settings') { window.auditAppearanceWrites = (window.auditAppearanceWrites || 0) + 1; return new Promise((resolve, reject) => { window.auditRejectAppearance = reject; }); }
        if (command === 'get_settings') return { theme: 'dark' };
        if (command === 'get_library_status') return { ready: true };
        if (command === 'get_library_health') return { database_ok: true, prompt_count: 1,
            attachment_count: 1, unusable_attachment_count: 1, missing_attachment_count: 0,
            automatic_backup_count: 1, database_size_bytes: 10, attachment_size_bytes: 10 };
        if (command === 'retry_attachment_cleanup') {
            window.auditCleanupCalls++;
            if (window.auditCleanupCalls === 1) throw new Error('Cleanup fixture');
            window.auditRuntime.attachment_cleanup_warning = false;
            return 1;
        }
        if (command === 'prepare_support_report') return {
            token: 'support-fixture', report: { format: 'prompt-library-support', app_version: '1.0.0', library_ready: window.auditRuntime.library_ready, prompt_count: window.auditRuntime.library_ready ? 1 : null },
        };
        if (command === 'save_support_report') {
            window.auditSupportSaves.push(args);
            if (window.auditSaveResult === 'error') throw new Error('Report save fixture');
            return window.auditSaveResult === 'success';
        }
        if (command === 'cancel_support_report') { window.auditSupportCancelled.push(args.token); return null; }
        throw new Error(`Unexpected operations command: ${command}`);
    };
    await refreshRuntimeStatus();
});
if (!await page.locator('#operationsBanner').isVisible()) failures.push('Operational warning was hidden.');
console.log('Opening operations Settings.');
await page.locator('#operationsSettingsBtn').click();
await page.locator('#settingsOverlay.active').waitFor();
await page.waitForFunction(() => document.getElementById('libraryHealthStatus').textContent.includes('damaged'));
if (await page.locator('#settingsOverlay').getAttribute('role') !== 'dialog') failures.push('Settings lacks dialog semantics.');
if (!(await page.locator('#shortcutStatus').textContent()).includes('currently uses <active-key>')) failures.push('Actual fallback shortcut was not displayed as text.');
if (!(await page.locator('#libraryHealthStatus').textContent()).startsWith('Needs attention')) failures.push('Damaged image was described as healthy.');
await page.evaluate(() => pendingSettingsAttachments.add('unsaved-background.png'));
await page.locator('#retryCleanupBtn').click();
if (await page.evaluate(() => window.auditCleanupCalls) !== 0
    || !(await page.locator('#cleanupStatus').textContent()).includes('Save or cancel')) failures.push('Cleanup could remove an unsaved background image.');
await page.evaluate(() => pendingSettingsAttachments.clear());
await page.locator('#retryCleanupBtn').click();
await page.waitForFunction(() => document.getElementById('cleanupStatus').textContent.includes('could not be removed'));
await page.locator('#retryCleanupBtn').click();
await page.waitForFunction(() => document.getElementById('cleanupStatus').textContent.includes('No cleanup failure'));
await page.locator('#shortcutRecordBtn').click();
await page.keyboard.press('Enter');
if (await page.evaluate(() => isRecording)) failures.push('Recorder Cancel could not be activated by keyboard.');
await page.locator('#shortcutRecordBtn').click();
await page.keyboard.press('Escape');
if (!await page.locator('#settingsOverlay').evaluate(element => element.classList.contains('active'))) failures.push('Recorder Escape unexpectedly closed Settings.');
await page.evaluate(() => {
    settingsDraft = { ...appSettings, surface_opacity: 0.75 };
    setSettingsDirty(true);
    window.auditAppearanceSave = saveSettingsChanges();
});
await page.waitForFunction(() => !!window.auditRejectAppearance);
if (!await page.locator('#surfaceGlassSlider').isDisabled() || !await page.locator('#settingsClose').isDisabled()) failures.push('Appearance fields remained editable while saving.');
await page.evaluate(async () => { await closeSettingsPanel(); await saveSettingsChanges(); });
if (!await page.locator('#settingsOverlay').evaluate(element => element.classList.contains('active'))) failures.push('Appearance save allowed its panel to close early.');
await page.evaluate(async () => { window.auditRejectAppearance('Disk busy fixture'); await window.auditAppearanceSave; });
if (!await page.evaluate(() => settingsDirty && !settingsOperationBusy && window.auditAppearanceWrites === 1 && settingsSaveState.textContent.includes('Save failed'))) failures.push('Failed appearance save lost the draft, error, or submission guard.');
if (await page.locator('#surfaceGlassSlider').isDisabled()) failures.push('Appearance save failure did not restore inputs.');
await page.evaluate(() => startSettingsDraft());
await page.locator('#settingsOverlay .operations-help summary').click();
const reportButton = page.locator('#settingsOverlay .review-support-btn');
console.log('Opening support report.');
await reportButton.click();
await page.locator('#supportSaveBtn:enabled').waitFor();
if (!(await page.locator('#supportReportPreview').inputValue()).includes('prompt-library-support')) failures.push('Support preview was not populated.');
for (const theme of ['light', 'dark']) {
    const appearance = await page.evaluate(theme => {
        document.documentElement.setAttribute('data-theme', theme);
        const style = getComputedStyle(document.getElementById('supportReportPreview'));
        const luminance = color => {
            const values = color.match(/[\d.]+/g).slice(0, 3).map(Number).map(value => {
                const normalized = value / 255;
                return normalized <= 0.04045 ? normalized / 12.92 : ((normalized + 0.055) / 1.055) ** 2.4;
            });
            return values[0] * 0.2126 + values[1] * 0.7152 + values[2] * 0.0722;
        };
        const foreground = luminance(style.color);
        const background = luminance(style.backgroundColor);
        const buttonContrasts = [...document.querySelectorAll('.support-action')].map(button => {
            const buttonStyle = getComputedStyle(button);
            const text = luminance(buttonStyle.color);
            const surface = luminance(buttonStyle.backgroundColor);
            return (Math.max(text, surface) + 0.05) / (Math.min(text, surface) + 0.05);
        });
        const box = document.querySelector('.support-card').getBoundingClientRect();
        return { contrast: (Math.max(foreground, background) + 0.05) / (Math.min(foreground, background) + 0.05),
            top: box.top, bottom: box.bottom, background: style.backgroundColor, buttonContrasts };
    }, theme);
    if (appearance.contrast < 4.5 || appearance.background === 'rgba(0, 0, 0, 0)') failures.push(`${theme}: support report text is difficult to read.`);
    if (appearance.buttonContrasts.some(contrast => contrast < 4.5)) failures.push(`${theme}: support action text is difficult to read.`);
    if (appearance.top < 0 || appearance.bottom > 550) failures.push(`${theme}: support report exceeds minimum window height.`);
    await page.screenshot({ path: `docs/readiness/evidence/support-report-${EVIDENCE_PREFIX}-${theme}.png` });
}
await page.locator('#supportSaveBtn').focus();
await page.keyboard.press('Tab');
if (await page.evaluate(() => document.activeElement.id) !== 'supportReportPreview') failures.push('Support report focus escaped its dialog.');
await page.locator('#supportSaveBtn').click();
await page.waitForFunction(() => document.getElementById('supportReportStatus').textContent.startsWith('Cancelled.'));
await page.evaluate(() => { window.auditSaveResult = 'error'; });
await page.locator('#supportSaveBtn').click();
await page.waitForFunction(() => document.getElementById('supportReportStatus').textContent.includes('Report could not be saved'));
await page.evaluate(() => { window.auditSaveResult = 'success'; });
await page.locator('#supportSaveBtn').click();
await page.waitForFunction(() => !document.getElementById('supportOverlay').classList.contains('active'));
if (!await reportButton.evaluate(button => button === document.activeElement)) failures.push('Support report did not restore focus.');
if (!await page.evaluate(() => window.auditSupportSaves.length === 3 && window.auditSupportSaves.every(args => Object.keys(args).join() === 'token' && args.token === 'support-fixture'))) failures.push('Support save accepted content or lost its preview token.');
if (!await page.evaluate(() => window.auditSupportCancelled.includes('support-fixture'))) failures.push('Support report preview was not released.');
await page.locator('#settingsCancelBtn').focus();
await page.keyboard.press('Tab');
// Save Changes is disabled for this unchanged draft, so the cycle returns to Close.
if (await page.evaluate(() => document.activeElement.id) !== 'settingsClose') failures.push('Settings focus escaped its dialog.');
await page.keyboard.press('Escape');
await page.waitForFunction(() => !document.getElementById('settingsOverlay').classList.contains('active'));
if (await page.evaluate(() => document.activeElement.id) !== 'operationsSettingsBtn') failures.push('Settings did not restore focus.');

// If resolving the last warning hides the opening button, restore focus to the
// permanent Settings button instead of leaving it inside the hidden dialog.
await page.locator('#operationsSettingsBtn').click();
await page.evaluate(async () => {
    window.auditRuntime.automatic_backup_warning = false;
    window.auditRuntime.shortcut_state = 'active';
    await refreshRuntimeStatus();
});
await page.keyboard.press('Escape');
await page.waitForFunction(() => !document.getElementById('settingsOverlay').classList.contains('active'));
if (await page.evaluate(() => document.activeElement.id) !== 'settingsBtn') failures.push('Resolving a warning left focus in hidden Settings.');

// Closing while a report is still being prepared must discard the late token.
await page.evaluate(() => {
    window.auditPreviousInvoke = window.__TAURI__.core.invoke;
    window.__TAURI__.core.invoke = (command, args) => command === 'prepare_support_report'
        ? new Promise(resolve => { window.auditResolveReport = resolve; })
        : window.auditPreviousInvoke(command, args);
    window.auditOpenReport = openSupportReport();
});
await page.locator('#supportCancelBtn').click();
await page.evaluate(async () => {
    window.auditResolveReport({ token: 'late-report', report: {} });
    await window.auditOpenReport;
});
if (!await page.evaluate(() => window.auditSupportCancelled.includes('late-report'))) failures.push('Late support preview was retained after cancellation.');

console.log('Support flows checked; checking recovery.');

// A backend rollback failure must reveal recovery, rather than leave the user
// retrying writes against an uncertain library after a transient toast.
await page.evaluate(() => {
    window.__TAURI__.core.invoke = async command => {
        if (command === 'get_library_status') return {
            ready: false, problem: 'Interrupted restore fixture', automatic_backup_available: false,
        };
        throw new Error(`Unexpected recovery check command: ${command}`);
    };
    window.dispatchEvent(new CustomEvent('app-error', { detail: 'Restore could not be completed' }));
});
await page.locator('#recoveryOverlay.active').waitFor();
if (!await page.locator('#recoveryDetail').textContent().then(text => text.includes('Interrupted restore fixture'))) {
    failures.push('Rollback failure did not display the recovery state.');
}

await page.evaluate(() => {
    window.auditRuntime.library_ready = false;
    window.__TAURI__.core.invoke = window.auditPreviousInvoke;
});
await page.locator('#recoveryOverlay .operations-help summary').click();
await page.locator('#recoveryOverlay .review-support-btn').click();
await page.locator('#supportSaveBtn:enabled').waitFor();
if (!await page.locator('#supportReportPreview').inputValue().then(value => JSON.parse(value).library_ready === false)) failures.push('Recovery support report was unavailable.');
await page.keyboard.press('Escape');
if (!await page.locator('#recoveryOverlay .review-support-btn').evaluate(button => button === document.activeElement)) failures.push('Recovery support dialog lost focus.');
await page.keyboard.press('Control+n');
if (await page.locator('#modalOverlay').evaluate(element => element.classList.contains('active'))) failures.push('Recovery allowed the new prompt shortcut.');
console.log('Operational warnings, cleanup retry, help, support preview/save/cancel and modal focus checked.');

// Inventory operations use IDs/tokens and share the validated restore path.
await page.evaluate(() => {
    window.auditInventoryFallback = window.__TAURI__.core.invoke;
    window.auditInventoryPreviews = [];
    window.auditRemovalTokens = [];
    window.auditRemovalCalls = 0;
    window.auditListFailure = false;
    window.auditReviewFailure = true;
    window.auditRemoveFailure = false;
    window.auditCopies = [
        { id: 'portable', name: 'before-clear-<img src=x onerror=alert(1)>.promptlibrary.zip', origin: 'Before clearing', kind: 'portable', can_remove: true, size_bytes: 2048, modified_seconds: 1700000000 },
        { id: 'database', name: 'library-preserved-fixture.sqlite3', origin: 'Preserved database', kind: 'database', can_remove: true, size_bytes: 1024, modified_seconds: null },
        { id: 'images', name: 'attachments-preserved-fixture', origin: 'Preserved images', kind: 'images', can_remove: true, size_bytes: 512, modified_seconds: 1700000000 },
        { id: 'automatic', name: 'backup-fixture.promptlibrary.zip', origin: 'Automatic backup', kind: 'portable', can_remove: false, size_bytes: 256, modified_seconds: 1700000000 },
    ];
    window.__TAURI__.core.invoke = async (command, args) => {
        if (command === 'get_library_status') return { ready: window.auditRuntime.library_ready };
        if (command === 'get_folders') return [{ id: 'restored', name: 'Restored fixture', color: '', prompts: [0, 1].map(index => ({
            id: `restored-${index}`, name: `Restored ${index}`, text: 'Restored text', tags: [], images: [], created_at: '', updated_at: '', favorite: false,
        })) }];
        if (command === 'restore_library') {
            if (args.token !== 'preview-automatic' || args.allowIncomplete !== false) throw new Error('Unexpected restore token');
            window.auditRuntime.library_ready = true;
            window.auditRuntime.shortcut_state = 'active';
            return { folder_count: 1, prompt_count: 2, attachment_count: 3, missing_attachment_count: 0 };
        }
        if (command === 'keep_current_recovery_copy') {
            window.auditCopies.push({ id: 'kept', name: 'kept-fixture.promptlibrary.zip', origin: 'Saved recovery copy', kind: 'portable', can_remove: true, size_bytes: 2048, modified_seconds: 1700000001 });
            return null;
        }
        if (command === 'list_retained_copies') {
            if (window.auditListFailure) throw new Error('Incomplete directory scan fixture');
            return { entries: window.auditCopies, known_size_bytes: 3840, unrecognized_entries: 1 };
        }
        if (command === 'preview_retained_copy') {
            window.auditInventoryPreviews.push(args);
            return { token: `preview-${args.id}`, summary: { path: 'selected-copy.zip', folder_count: 1,
                prompt_count: 2, attachment_count: 3, missing_attachment_count: args.id === 'portable' ? 1 : 0 } };
        }
        if (command === 'cancel_backup_restore') { window.auditRemovalTokens.push(args.token); return null; }
        if (command === 'review_retained_removal') {
            if (window.auditReviewFailure) throw new Error('Keep at least one complete recovery backup');
            return { token: 'remove-reviewed', name: 'library-preserved-fixture.sqlite3', size_bytes: 1024 };
        }
        if (command === 'cancel_retained_removal') { window.auditRemovalTokens.push(args.token); return null; }
        if (command === 'remove_retained_copy') {
            if (args.token !== 'remove-reviewed' || Object.keys(args).length !== 1) throw new Error('Unreviewed removal');
            window.auditRemovalCalls++;
            if (window.auditRemoveFailure) throw new Error('Copy changed after review');
            window.auditCopies = window.auditCopies.filter(entry => entry.id !== 'database');
            return 1024;
        }
        return window.auditInventoryFallback(command, args);
    };
});
const inventoryOpener = page.locator('#recoveryOverlay .retained-open-btn');
await inventoryOpener.click();
await page.waitForFunction(() => document.querySelectorAll('.retained-copy').length === 4);
await page.keyboard.press('Shift+Tab');
if (await page.evaluate(() => document.activeElement.id) !== 'retainedCloseBtn') failures.push('Backward focus escaped the inventory heading.');
await page.locator('#retainedTitle').focus();
if (await page.locator('.retained-copy img').count() !== 0) failures.push('Retained filename was rendered as HTML.');
if (await page.locator('.retained-remove').count() !== 3) failures.push('Automatic copies had manual removal controls.');
if (!(await page.locator('#retainedStatus').textContent()).includes('excluded')) failures.push('Unknown retained material was presented as fully counted.');
for (const theme of ['dark', 'light']) {
    await page.evaluate(theme => document.documentElement.setAttribute('data-theme', theme), theme);
    const titleBounds = await page.locator('#retainedTitle').boundingBox();
    if (titleBounds.y < 0 || titleBounds.y + titleBounds.height > 550) failures.push(`${theme}: inventory heading was scrolled away during loading.`);
    const closeBounds = await page.locator('#retainedCloseBtn').boundingBox();
    if (closeBounds.y < 0 || closeBounds.y + closeBounds.height > 550) failures.push(`${theme}: inventory Close is outside the minimum window.`);
    const bounds = await page.locator('.retained-card').boundingBox();
    if (bounds.y < 0 || bounds.y + bounds.height > 550) failures.push(`${theme}: recovery inventory exceeds minimum height.`);
    await page.screenshot({ path: `docs/readiness/evidence/retained-copies-${EVIDENCE_PREFIX}-${theme}.png` });
}
await page.locator('.retained-copy').nth(0).locator('.retained-preview').click();
await page.locator('#confirmOverlay.active').waitFor();
if (!(await page.locator('#confirmTitle').textContent()).includes('incomplete')) failures.push('Inventory omitted missing-image restore confirmation.');
await page.locator('#confirmCancel').click();
await page.waitForFunction(() => !retainedBusy);
if (!await page.evaluate(() => window.auditRemovalTokens.includes('preview-portable'))) failures.push('Inventory restore cancellation retained its private selection.');
await page.locator('.retained-copy').nth(1).locator('.retained-preview').click();
if (!await page.evaluate(() => window.auditInventoryPreviews.length === 1)) failures.push('Raw recovery guessed an image pairing.');
await page.locator('.retained-copy').nth(1).locator('select').selectOption('images');
await page.locator('.retained-copy').nth(1).locator('.retained-preview').click();
await page.locator('#confirmOverlay.active').waitFor();
await page.keyboard.press('Escape');
await page.waitForFunction(() => !retainedBusy);
if (!await page.evaluate(() => window.auditInventoryPreviews[1].imageSourceId === 'images')) failures.push('Explicit preserved-image choice was not sent by ID.');
await page.locator('.retained-copy').nth(1).locator('.retained-remove').click();
await page.waitForFunction(() => document.getElementById('retainedStatus').textContent.includes('Keep at least one'));
if (!await page.evaluate(() => document.getElementById('retainedOverlay').contains(document.activeElement))) failures.push('A recovery error moved focus behind the inventory.');
await page.evaluate(() => { window.auditReviewFailure = false; });
await page.locator('.retained-copy').nth(1).locator('.retained-remove').click();
await page.locator('#confirmOverlay.active').waitFor();
await page.locator('#confirmCancel').click();
await page.waitForFunction(() => !retainedBusy);
if (!await page.evaluate(() => window.auditRemovalCalls === 0 && window.auditRemovalTokens.includes('remove-reviewed'))) failures.push('Cancelled retention removal changed files or kept its preview.');
await page.evaluate(() => { window.auditRemoveFailure = true; });
await page.locator('.retained-copy').nth(1).locator('.retained-remove').click();
await page.locator('#confirmOverlay.active').waitFor();
await page.locator('#confirmOk').click();
await page.waitForFunction(() => !retainedBusy);
if (!(await page.locator('#retainedStatus').textContent()).includes('changed after review')) failures.push('Retention failure was not actionable.');
await page.evaluate(() => { window.auditRemoveFailure = false; });
await page.locator('.retained-copy').nth(1).locator('.retained-remove').click();
await page.locator('#confirmOverlay.active').waitFor();
await page.locator('#confirmOk').click();
await page.waitForFunction(() => !retainedBusy && document.querySelectorAll('.retained-copy').length === 3);
await page.evaluate(() => { window.auditListFailure = true; });
await page.locator('#retainedRefreshBtn').click();
await page.waitForFunction(() => !retainedLoading);
if (await page.locator('.retained-copy').count() !== 0) failures.push('Failed inventory refresh left stale actions enabled.');
if (!(await page.locator('#retainedStatus').textContent()).includes('No files were changed')) failures.push('Incomplete inventory failed silently.');
await page.locator('#retainedCloseBtn').focus();
await page.keyboard.press('Tab');
if (await page.evaluate(() => document.activeElement.id) !== 'retainedRefreshBtn') failures.push('Inventory focus escaped.');
await page.keyboard.press('Escape');
if (!await inventoryOpener.evaluate(button => button === document.activeElement)) failures.push('Inventory did not restore recovery focus.');
// A confirmed inventory restore must refresh the workspace and close recovery.
await page.evaluate(() => { window.auditListFailure = false; });
await inventoryOpener.click();
await page.waitForFunction(() => document.querySelectorAll('.retained-copy').length === 3);
if (!await page.locator('#retainedKeepBtn').isDisabled()) failures.push('Recovery offered to snapshot placeholder data.');
await page.getByRole('button', { name: 'Preview Restore: backup-fixture.promptlibrary.zip', exact: true }).click();
await page.locator('#confirmOverlay.active').waitFor();
await page.locator('#confirmOk').click();
await page.waitForFunction(() => !retainedBusy && !document.getElementById('retainedOverlay').classList.contains('active'));
if (await page.locator('.prompt-card').count() !== 2 || await page.locator('#recoveryOverlay').evaluate(element => element.classList.contains('active'))) failures.push('Inventory restore did not reopen the restored workspace.');
await page.evaluate(() => openRetainedCopies());
await page.locator('#retainedKeepBtn:enabled').waitFor();
await page.locator('#retainedKeepBtn').click();
await page.waitForFunction(() => !retainedBusy && document.querySelectorAll('.retained-copy').length === 4);
if (!(await page.locator('#retainedStatus').textContent()).includes('complete current copy was kept')) failures.push('Keep Current Copy did not refresh the retained inventory.');
await page.locator('#retainedCloseBtn').click();
console.log('Retained inventory, explicit image pairing, incomplete restore preview, safe removal/cancel/failure and minimum-height focus checked.');

await browser.close();

if (failures.length > 0) {
    console.error(`\nLayout check failed (${failures.length}):`);
    for (const failure of failures) console.error(`  ${failure}`);
    process.exit(1);
}

console.log(`\nLayout OK at every width: ${WIDTHS.join(', ')}.`);
