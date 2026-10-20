#!/usr/bin/env node
// Asserts the main window chrome fits its own column at every supported width.
//
// The static conflict check catches the usual cause (two rules fighting over one
// layout property). This catches the symptom whatever the cause: a wider button,
// a longer label, a new toolbar item. Both are needed -- the header action row
// overflowed by 35px at the default window size and every check in the repo
// passed, because nothing rendered the page.
//
// Playwright is deliberately not a dependency of this project. CI installs it
// for this job only, so building and running the app stays dependency-free:
//
//   npm install --no-save playwright && npx playwright install --with-deps chromium
//   node scripts/check-layout.mjs

import { pathToFileURL } from 'node:url';
import { resolve } from 'node:path';

const PAGE = pathToFileURL(resolve('renderer/index.html')).href;

// 800 is the minWidth enforced in src-tauri/tauri.conf.json; 1100 is the
// configured default. The rest bracket the responsive breakpoints.
const WIDTHS = [800, 900, 1000, 1100, 1280, 1440, 1920];

const { chromium } = await import('playwright');
const browser = await chromium.launch();
const page = await browser.newPage();

const failures = [];

for (const width of WIDTHS) {
    await page.setViewportSize({ width, height: 750 });
    await page.goto(PAGE);

    const measured = await page.evaluate(() => {
        const box = selector => {
            const element = document.querySelector(selector);
            if (!element) return null;
            const rect = element.getBoundingClientRect();
            return { right: Math.round(rect.right), width: Math.round(rect.width) };
        };
        const header = document.querySelector('.main-header');
        return {
            viewport: window.innerWidth,
            headerOverflow: header ? header.scrollWidth - header.clientWidth : null,
            documentOverflow:
                document.documentElement.scrollWidth - document.documentElement.clientWidth,
            addPrompt: box('#addPromptBtn'),
            search: box('.search-box'),
        };
    });

    if (measured.headerOverflow === null || measured.addPrompt === null) {
        failures.push(`${width}px: header or action button missing from the page`);
        continue;
    }
    if (measured.headerOverflow > 0) {
        failures.push(
            `${width}px: header content overflows its column by ${measured.headerOverflow}px`
        );
    }
    if (measured.documentOverflow > 0) {
        failures.push(`${width}px: page scrolls horizontally by ${measured.documentOverflow}px`);
    }
    if (measured.addPrompt.right > measured.viewport) {
        failures.push(
            `${width}px: "New Prompt" is clipped -- right edge at ` +
            `${measured.addPrompt.right}px, window is ${measured.viewport}px`
        );
    }
    if (measured.addPrompt.width < 100) {
        failures.push(
            `${width}px: "New Prompt" squeezed to ${measured.addPrompt.width}px, ` +
            'its label will not fit'
        );
    }

    const status = failures.length === 0 ? 'ok' : 'see failures';
    console.log(
        `  ${String(width).padStart(4)}px  header overflow ${measured.headerOverflow}px  ` +
        `search ${measured.search?.width ?? '?'}px  button ${measured.addPrompt.width}px  ${status}`
    );
}

// Exercise the two UI paths most affected by the readiness work: the
// confirmation focus cycle and bounded rendering of a large folder.
await page.locator('body.app-ready').waitFor();
await page.evaluate(() => {
    folders = [{
        id: 'layout-check-folder',
        name: 'Layout check',
        color: '',
        prompts: Array.from({ length: 250 }, (_, index) => ({
            id: `layout-check-${index}`,
            name: `Prompt ${index}`,
            text: 'A short prompt for layout verification.',
            tags: [],
            images: [],
            created_at: '2026-01-01T00:00:00Z',
            updated_at: '2026-01-01T00:00:00Z',
            favorite: false,
        })),
    }];
    activeFolderId = 'layout-check-folder';
    renderPrompts();
});
if (await page.locator('.prompt-card').count() !== 100) {
    failures.push('Large folder did not stop at the first 100 cards.');
}
await page.locator('.show-more-prompts').click();
if (await page.locator('.prompt-card').count() !== 200) {
    failures.push('Show more did not reveal the next 100 cards.');
}
if (!await page.locator('.prompt-card').nth(100).locator('.copy-btn').evaluate(
    element => element === document.activeElement
)) {
    failures.push('Show more did not move keyboard focus to the new cards.');
}

await page.locator('#addPromptBtn').focus();
await page.evaluate(() => { window.layoutConfirmation = showConfirm('Check focus', 'Check dialog navigation'); });
if (!await page.locator('#confirmCancel').evaluate(element => element === document.activeElement)) {
    failures.push('Confirmation did not focus Cancel.');
}
await page.keyboard.press('Shift+Tab');
if (!await page.locator('#confirmOk').evaluate(element => element === document.activeElement)) {
    failures.push('Confirmation did not trap backward keyboard focus.');
}
await page.keyboard.press('Escape');
if (!await page.locator('#addPromptBtn').evaluate(element => element === document.activeElement)) {
    failures.push('Confirmation did not restore keyboard focus.');
}
if (await page.evaluate(() => document.querySelector('#confirmOverlay').classList.contains('active'))) {
    failures.push('Escape did not close the confirmation dialog.');
}

await browser.close();

if (failures.length > 0) {
    console.error(`\nLayout check failed (${failures.length}):`);
    for (const failure of failures) console.error(`  ${failure}`);
    process.exit(1);
}

console.log(`\nLayout OK at every width: ${WIDTHS.join(', ')}.`);
