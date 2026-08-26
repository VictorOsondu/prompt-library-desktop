#!/usr/bin/env node
// Flags layout properties declared more than once for the same selector in the
// same media context.
//
// This exists because of a real bug: `.search-box` carried `width: 230px`, then
// `width: clamp(260px, 29vw, 330px) !important`, then `width: 412px !important`,
// all unconditional. The last one won, the header action row overflowed its
// column, and the "New Prompt" button was clipped at the default window size.
// Nothing in the repo could catch that -- `npm run check` never reads CSS.
//
// Overriding a base rule from inside a media query is normal and is not
// reported. Declaring the same layout property twice in the same context is
// the smell, because then only source order decides the winner.

import { readFileSync, writeFileSync } from 'node:fs';

const STYLESHEET = 'renderer/styles.css';

// Properties where a silent duplicate changes layout rather than appearance.
const WATCHED = new Set([
    'width', 'min-width', 'max-width',
    'height', 'min-height', 'max-height',
    'flex', 'flex-basis', 'flex-grow', 'flex-shrink',
    'order', 'position', 'display', 'overflow', 'overflow-x', 'overflow-y',
]);

function stripComments(css) {
    // Keep newlines so reported line numbers stay accurate.
    return css.replace(/\/\*[\s\S]*?\*\//g, match => match.replace(/[^\n]/g, ' '));
}

function parse(css) {
    const declarations = [];
    const contextStack = [];
    let buffer = '';
    let line = 1;
    let blockStartLine = 1;

    for (let i = 0; i < css.length; i += 1) {
        const character = css[i];
        if (character === '\n') line += 1;

        if (character === '{') {
            const prelude = buffer.trim().replace(/\s+/g, ' ');
            contextStack.push(prelude);
            buffer = '';
            blockStartLine = line;
            continue;
        }

        if (character === '}') {
            const current = contextStack[contextStack.length - 1] || '';
            // An at-rule prelude (@media, @supports, ...) is a context, not a
            // selector, so its body holds nested rules rather than declarations.
            if (current && !current.startsWith('@')) {
                const media = contextStack.filter(entry => entry.startsWith('@')).join(' && ');
                for (const selector of current.split(',')) {
                    recordBlock(declarations, selector.trim(), media, buffer, blockStartLine);
                }
            }
            contextStack.pop();
            buffer = '';
            continue;
        }

        buffer += character;
    }

    return declarations;
}

function recordBlock(declarations, selector, media, body, blockStartLine) {
    if (!selector) return;
    let offset = 0;
    for (const piece of body.split(';')) {
        const startLine = blockStartLine + (body.slice(0, offset).match(/\n/g) || []).length;
        offset += piece.length + 1;

        const colon = piece.indexOf(':');
        if (colon === -1) continue;
        const property = piece.slice(0, colon).trim().toLowerCase();
        if (!WATCHED.has(property)) continue;

        const value = piece.slice(colon + 1).trim();
        declarations.push({
            selector,
            media,
            property,
            value: value.replace(/!important/gi, '').trim().replace(/\s+/g, ' '),
            important: /!important/i.test(value),
            line: startLine + (piece.match(/^\n*/)?.[0].length || 0),
        });
    }
}

const source = readFileSync(STYLESHEET, 'utf8');
const declarations = parse(stripComments(source));

const groups = new Map();
for (const declaration of declarations) {
    const key = `${declaration.media}|${declaration.selector}|${declaration.property}`;
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key).push(declaration);
}

const conflicts = [...groups.values()].filter(entries => {
    if (entries.length < 2) return false;
    // Identical repeated declarations are redundant but cannot change the
    // outcome. Importance counts: the same value gains priority with it.
    return new Set(entries.map(entry => `${entry.value}|${entry.important}`)).size > 1;
});

// The stylesheet already carried a long tail of these when the check was
// written, and rewriting all of them at once would be a riskier change than the
// bugs it would prevent. The baseline freezes the known set so the check fails
// only on newly introduced conflicts. Shrinking it is always welcome; run with
// --update-baseline after removing some.
const BASELINE = 'renderer/styles.conflicts.json';

const identify = entries => `${entries[0].media}|${entries[0].selector}|${entries[0].property}`;
const current = conflicts.map(identify).sort();

if (process.argv.includes('--update-baseline')) {
    writeFileSync(BASELINE, `${JSON.stringify(current, null, 2)}\n`);
    console.log(`Baseline updated: ${current.length} known conflicts in ${STYLESHEET}.`);
    process.exit(0);
}

let baseline = [];
try {
    baseline = JSON.parse(readFileSync(BASELINE, 'utf8'));
} catch {
    console.error(`Missing ${BASELINE}. Run: node ${process.argv[1]} --update-baseline`);
    process.exit(1);
}

const known = new Set(baseline);
const added = conflicts.filter(entries => !known.has(identify(entries)));
const currentSet = new Set(current);
const fixed = baseline.filter(key => !currentSet.has(key));

if (added.length === 0) {
    const trailer = fixed.length > 0
        ? ` ${fixed.length} fewer than the baseline -- run --update-baseline to lock that in.`
        : '';
    console.log(`No new layout conflicts in ${STYLESHEET} (${current.length} known).${trailer}`);
    process.exit(0);
}

console.error(
    `New conflicting layout declarations in ${STYLESHEET} ` +
    `(${added.length} ${added.length === 1 ? 'selector' : 'selectors'}).\n` +
    'Only source order decides which of these wins, which is how the header\n' +
    'action row silently overflowed its column. Merge them into one\n' +
    'declaration, or scope the override to a media query so the intent is\n' +
    'explicit.\n'
);

for (const entries of added.sort((a, b) => a[0].line - b[0].line)) {
    const { selector, media, property } = entries[0];
    console.error(`  ${selector} { ${property} }${media ? `  in ${media}` : ''}`);
    for (const entry of entries) {
        console.error(
            `    ${STYLESHEET}:${entry.line}  ${entry.value}` +
            `${entry.important ? ' !important' : ''}`
        );
    }
    console.error('');
}

process.exit(1);
