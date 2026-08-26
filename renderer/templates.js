(function exposePromptTemplates(root) {
    const VARIABLE_PATTERN = /\{\{\s*([\p{L}\p{N}][\p{L}\p{N} _.-]{0,79})\s*\}\}/gu;

    function normalizeVariableName(name) {
        return String(name || '').trim().replace(/\s+/g, ' ').toLowerCase();
    }

    function extractTemplateVariables(text) {
        const variables = [];
        const seen = new Set();
        for (const match of String(text || '').matchAll(VARIABLE_PATTERN)) {
            const name = match[1].trim().replace(/\s+/g, ' ');
            const key = normalizeVariableName(name);
            if (!seen.has(key)) {
                seen.add(key);
                variables.push({ key, name });
            }
        }
        return variables;
    }

    function fillTemplate(text, values) {
        return String(text || '').replace(VARIABLE_PATTERN, (token, rawName) => {
            const key = normalizeVariableName(rawName);
            return values instanceof Map && values.has(key) ? String(values.get(key)) : token;
        });
    }

    function formatVariableLabel(name) {
        const words = String(name || '').trim().replace(/[_.-]+/g, ' ').replace(/\s+/g, ' ');
        return words ? words.charAt(0).toLocaleUpperCase() + words.slice(1) : 'Value';
    }

    const api = { extractTemplateVariables, fillTemplate, formatVariableLabel, normalizeVariableName };
    root.PromptLibraryTemplates = api;
    if (typeof module !== 'undefined' && module.exports) {
        module.exports = api;
    }
})(typeof window !== 'undefined' ? window : globalThis);
