(function exposePromptLibraryTags(root) {
    // Adds typed text to a tag list. Commas still split, so pasting
    // "writing, research" adds two tags. Repeats are ignored, ignoring case.
    function addTags(tags, input) {
        const next = [...tags];
        for (const part of String(input ?? '').split(',')) {
            const tag = part.trim();
            if (tag && !next.some(existing => existing.toLowerCase() === tag.toLowerCase())) next.push(tag);
        }
        return next;
    }

    const api = { addTags };
    root.PromptLibraryTags = api;
    if (typeof module !== 'undefined' && module.exports) {
        module.exports = api;
    }
})(typeof window !== 'undefined' ? window : globalThis);
