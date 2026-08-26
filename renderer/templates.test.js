const test = require('node:test');
const assert = require('node:assert/strict');
const {
    extractTemplateVariables,
    fillTemplate,
    formatVariableLabel,
} = require('./templates.js');

test('extracts unique variables in reading order', () => {
    const variables = extractTemplateVariables(
        'Write for {{ Client Name }} in {{tone}}. Mention {{client   name}} and {{café}}.'
    );
    assert.deepEqual(variables, [
        { key: 'client name', name: 'Client Name' },
        { key: 'tone', name: 'tone' },
        { key: 'café', name: 'café' },
    ]);
});

test('fills every occurrence while preserving unrecognized brace syntax', () => {
    const values = new Map([
        ['client name', 'Northwind'],
        ['tone', 'warm and concise'],
    ]);
    const result = fillTemplate(
        'Email {{Client Name}} in a {{ tone }} tone. Sign for {{client name}}. Keep {other} and {{tone|formal}}.',
        values
    );
    assert.equal(
        result,
        'Email Northwind in a warm and concise tone. Sign for Northwind. Keep {other} and {{tone|formal}}.'
    );
});

test('formats technical-looking variable names as readable labels', () => {
    assert.equal(formatVariableLabel('client_company-name'), 'Client company name');
});
