(function exposeOnboarding(root) {
    function getEmptyStateModel({ folderPromptCount, totalPromptCount, query }) {
        if (totalPromptCount === 0) {
            return {
                mode: 'first-run',
                eyebrow: 'Welcome',
                title: 'Build your prompt library',
                description: 'Save instructions you reuse so they are always easy to find and copy.',
                primaryLabel: 'Create Your First Prompt',
                showRestore: true,
                showPrivacy: true,
                // Offered only here. The library ships empty, so adding the
                // starter pack is always something the user chose.
                showStarter: true,
            };
        }
        if (query && folderPromptCount === 0) {
            return {
                mode: 'search',
                eyebrow: 'No matches',
                title: 'Try a different search',
                description: 'No prompt in this folder matches your search.',
                primaryLabel: 'Clear Search',
                showRestore: false,
                showPrivacy: false,
                showStarter: false,
            };
        }
        return {
            mode: 'folder',
            eyebrow: 'Empty folder',
            title: 'Add a prompt here',
            description: 'Keep related prompts together so they are easier to find later.',
            primaryLabel: 'Create a Prompt',
            showRestore: false,
            showPrivacy: false,
            showStarter: false,
        };
    }

    function getPromptEditorCopy({ editing, firstPrompt }) {
        if (editing) {
            return {
                title: 'Edit Prompt',
                subtitle: 'Update the instructions or optional details.',
                saveLabel: 'Save Changes',
            };
        }
        if (firstPrompt) {
            return {
                title: 'Create your first prompt',
                subtitle: 'Give it a clear name, then add the instructions you want to reuse.',
                saveLabel: 'Create First Prompt',
            };
        }
        return {
            title: 'New Prompt',
            subtitle: 'Save instructions you want to reuse.',
            saveLabel: 'Create Prompt',
        };
    }

    const api = { getEmptyStateModel, getPromptEditorCopy };
    root.PromptLibraryOnboarding = api;
    if (typeof module !== 'undefined' && module.exports) {
        module.exports = api;
    }
})(typeof window !== 'undefined' ? window : globalThis);
