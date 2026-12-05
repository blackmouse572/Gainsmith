// Turns Doop's Tailwind token export into resources/css/tokens.css.
// Usage: node scripts/sync-tokens.mjs <export.css | https://doop.design/api/canvases/hLoXT4d5pl/tokens?format=tailwind>
import { readFile, writeFile } from 'node:fs/promises';

const source = process.argv[2];

if (!source) {
    console.error('Pass the Doop Tailwind export as a file path or URL.');
    process.exit(1);
}

const exported = source.startsWith('http') ? await (await fetch(source)).text() : await readFile(source, 'utf8');

const light = block(exported, '@theme');
const dark = block(exported, '[data-doop-theme="dark"]');
const darkOnly = onlyChanged(dark, light);

const css = `/* Generated from the Doop canvas "Gym Tracker" (hLoXT4d5pl) by scripts/sync-tokens.mjs. Do not edit by hand. */

@theme static {
${indent(light)}
}

/* Dark follows the device unless the Member picked Light or Dark in Settings (data-theme on <html>). */
@media (prefers-color-scheme: dark) {
    :root:not([data-theme='light']) {
${indent(darkOnly, 8)}
    }
}

:root[data-theme='dark'] {
${indent(darkOnly)}
}
`;

await writeFile(new URL('../resources/css/tokens.css', import.meta.url), css);
console.log(`tokens.css written: ${light.length} tokens, ${darkOnly.length} dark overrides.`);

function block(text, selector) {
    const start = text.indexOf(selector);
    if (start === -1) throw new Error(`No ${selector} block in the export.`);
    const open = text.indexOf('{', start);
    const close = text.indexOf('}', open);
    return text
        .slice(open + 1, close)
        .split(';')
        .map((line) => line.trim())
        .filter(Boolean);
}

function onlyChanged(theme, base) {
    const values = new Set(base);
    return theme.filter((declaration) => !values.has(declaration));
}

function indent(declarations, spaces = 4) {
    return declarations.map((declaration) => `${' '.repeat(spaces)}${declaration};`).join('\n');
}
