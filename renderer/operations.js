(function exposeOperations(root) {
    function shortcutMessage(status) {
        switch (status.shortcut_state) {
            case 'active': return { warning: false, text: `Quick Save is available with ${status.active_shortcut || 'your saved shortcut'}.` };
            case 'fallback': return { warning: true, text: `Your saved shortcut could not be activated. Quick Save currently uses ${status.active_shortcut || 'another shortcut'}. Choose a different shortcut or restart after closing any conflicting app.` };
            case 'needs_attention': return { warning: true, text: 'Shortcut registration could not be confirmed. Restart the app before changing it again. Your library is safe; you can still save prompts in the main window.' };
            default: return { warning: true, text: 'Quick Save is unavailable. Choose another shortcut, or restart after closing any conflicting app. You can still save prompts in the main window.' };
        }
    }

    function quickCopyShortcutMessage(status, preference) {
        const off = !String(preference || '').trim();
        switch (status.quickcopy_state) {
            case 'active': return { warning: false, text: `Quick Copy is available with ${status.quickcopy_shortcut || 'your saved shortcut'}.` };
            case 'fallback': return { warning: true, text: `Your saved shortcut could not be activated. Quick Copy currently uses ${status.quickcopy_shortcut || 'another shortcut'}. Choose a different shortcut or restart after closing any conflicting app.` };
            case 'needs_attention': return { warning: true, text: 'Shortcut registration could not be confirmed. Restart the app before changing it again. Your library is safe; you can still copy prompts in the main window.' };
            case 'unavailable':
                if (off) return { warning: false, text: 'Off' };
                return { warning: true, text: 'This shortcut is already in use, by another app or by Quick Save. Choose a different one.' };
            default: return { warning: true, text: 'Quick Copy shortcut status is unknown. Restart the app if it does not respond. You can still copy prompts in the main window.' };
        }
    }

    function healthMessage(health, sizeLabel) {
        const missing = health.missing_attachment_count || 0;
        const unusable = health.unusable_attachment_count || 0;
        const warning = !health.database_ok || missing > 0 || unusable > 0 || !!health.backup_warning;
        const parts = [`${warning ? 'Needs attention' : 'Healthy'} · ${health.prompt_count} prompts · ${health.attachment_count} images · ${sizeLabel} · ${health.automatic_backup_count} automatic backups.`];
        if (!health.database_ok) parts.push('The library could not be verified. Keep your backups and use recovery before making changes.');
        if (missing || unusable) parts.push(`${missing} missing images; ${unusable} damaged or unreadable images. This check did not change your files. Reattach original images or restore a complete backup.`);
        if (health.backup_warning) parts.push('An automatic backup needs attention. Try Back Up Library and keep a copy in another safe location.');
        return { warning, text: parts.join(' ') };
    }
    const api = { shortcutMessage, quickCopyShortcutMessage, healthMessage };
    root.PromptLibraryOperations = api;
    if (typeof module !== 'undefined' && module.exports) module.exports = api;
})(typeof window !== 'undefined' ? window : globalThis);
