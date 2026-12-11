(function exposeQuickCopyModel(root) {
    function collectPrompts(folders) {
        const byId = new Map();
        for (const folder of Array.isArray(folders) ? folders : []) {
            for (const prompt of Array.isArray(folder?.prompts) ? folder.prompts : []) {
                if (prompt && typeof prompt.id === 'string' && !byId.has(prompt.id)) {
                    byId.set(prompt.id, prompt);
                }
            }
        }
        return [...byId.values()].sort((a, b) =>
            (Number(!!b.favorite) - Number(!!a.favorite))
            || String(b.updated_at || '').localeCompare(String(a.updated_at || ''))
            || String(a.name || '').localeCompare(String(b.name || '')));
    }

    function matchRank(prompt, needle) {
        if (String(prompt.name || '').toLowerCase().includes(needle)) return 0;
        const tags = Array.isArray(prompt.tags) ? prompt.tags : [];
        if (tags.some(tag => String(tag).toLowerCase().includes(needle))) return 1;
        if (String(prompt.text || '').toLowerCase().includes(needle)) return 2;
        return -1;
    }

    function filterPrompts(prompts, query) {
        const list = Array.isArray(prompts) ? prompts : [];
        const needle = String(query || '').trim().toLowerCase();
        if (!needle) return list.slice();
        return list
            .map((prompt, index) => ({ prompt, index, rank: matchRank(prompt, needle) }))
            .filter(row => row.rank >= 0)
            .sort((a, b) => a.rank - b.rank || a.index - b.index)
            .map(row => row.prompt);
    }

    function moveSelection(current, delta, length) {
        if (!(length > 0)) return -1;
        if (!(current >= 0 && current < length)) return delta < 0 ? length - 1 : 0;
        return ((current + delta) % length + length) % length;
    }

    const api = { collectPrompts, filterPrompts, moveSelection };
    root.PromptLibraryQuickCopy = api;
    if (typeof module !== 'undefined' && module.exports) {
        module.exports = api;
    }
})(typeof window !== 'undefined' ? window : globalThis);
