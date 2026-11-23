(function exposeRecovery(root) {
    function copyModel(entry) {
        if (entry.kind === 'legacy' && entry.origin === 'Original migration source') return { action: 'Prepare Restore', needsImages: true, note: 'Original older-library file. Choose its images explicitly. Preparing keeps a portable copy and leaves this protected source unchanged.' };
        switch (entry.kind) {
            case 'portable': return { action: 'Preview Restore', needsImages: false, note: 'Not checked yet. Preview verifies the backup and shows its contents before replacement.' };
            case 'database': return { action: 'Prepare Restore', needsImages: true, note: 'Preserved original; may be damaged. Choose its images explicitly. Preparing creates a portable copy and leaves the original unchanged.' };
            case 'legacy': return { action: 'Prepare Restore', needsImages: true, note: 'Older backup without embedded images. Choose its images. Preparing keeps a portable copy even if you cancel replacement.' };
            default: return { action: null, needsImages: false, note: 'Images only. Choose a preserved database or older backup above and select this image folder with it.' };
        }
    }
    function checkedSummary(summary) {
        const counts = `${summary.folder_count} folders · ${summary.prompt_count} prompts · ${summary.attachment_count} images`;
        return summary.missing_attachment_count > 0
            ? `Incomplete: ${counts}. ${summary.missing_attachment_count} referenced images are missing.`
            : `Verified complete: ${counts}.`;
    }
    const api = { copyModel, checkedSummary };
    root.PromptLibraryRecovery = api;
    if (typeof module !== 'undefined' && module.exports) module.exports = api;
})(typeof window !== 'undefined' ? window : globalThis);
