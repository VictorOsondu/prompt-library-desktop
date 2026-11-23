(function exposeDrafts(root) {
    function promptSnapshot(prompt) {
        return prompt ? { ...prompt, tags: [...(prompt.tags || [])], images: [...(prompt.images || [])] } : null;
    }
    function folderSnapshot(folder) {
        return folder ? { id: folder.id, name: folder.name, promptIds: folder.prompts.map(prompt => prompt.id) } : null;
    }
    const api = { promptSnapshot, folderSnapshot };
    if (typeof module !== 'undefined' && module.exports) module.exports = api;
    if (root) root.PromptLibraryDrafts = api;
})(typeof window !== 'undefined' ? window : globalThis);
