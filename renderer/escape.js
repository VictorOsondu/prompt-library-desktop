(function exposePromptLibraryEscape(root) {
    // Safe in both text and attribute contexts.
    //
    // The obvious DOM implementation -- assign to textContent, read back
    // innerHTML -- follows the HTML serialization rules for text nodes, which
    // escape only & < > and never quotes. Any value escaped that way and then
    // interpolated into an attribute can still close the attribute and inject
    // markup, so this escapes quotes and backticks explicitly.
    function escapeHtml(value) {
        return String(value ?? '')
            .replace(/&/g, '&amp;')
            .replace(/</g, '&lt;')
            .replace(/>/g, '&gt;')
            .replace(/"/g, '&quot;')
            .replace(/'/g, '&#39;')
            .replace(/`/g, '&#96;');
    }

    const api = { escapeHtml };
    root.PromptLibraryEscape = api;
    if (typeof module !== 'undefined' && module.exports) {
        module.exports = api;
    }
})(typeof window !== 'undefined' ? window : globalThis);
