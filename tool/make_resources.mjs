// Builds rust/assets/resources.json (docs/09 §3.1, ADR-15): uBlock Origin's scriptlets and
// redirect resources in the format `adblock::resources::Resource` deserializes.
//
//   curl -sSL https://codeload.github.com/gorhill/uBlock/tar.gz/refs/tags/<tag> | tar -xz -C <dir> --strip-components=1
//   npm i --prefix <tools> terser@5
//   node tool/make_resources.mjs <dir> <tag> <tools>/node_modules/terser > rust/assets/resources.json
//
// This imports uBO's own scriptlet modules from <dir>, so <dir> must be an untouched release
// tarball of gorhill/uBlock. Callable scriptlets (`*.js`) become `application/javascript`
// resources and helper functions (`*.fn`) `fn/javascript` ones, the split adblock-rust expects:
// only the former can be injected by a filter, only the latter cannot be a redirect. Both keep
// their dependencies; `requiresTrust` ones get permission bit 1, which FilterService grants to uBO's
// own lists only (uBO does the same). Scriptlets uBO runs in an isolated world run in the page's
// main world here, as adblock-rust injects everything there. Dependencies may be classes
// (`jsonpath.fn`); only a scriptlet that a filter calls by name has to be a `function`.
// Scriptlet sources are minified with terser (whitespace, local names, dead code; top-level
// function and class names kept, as dependencies call each other by name): about half the
// bytes in libct_core.so and in the engine's memory. Scriptlets are stored as plain `text`
// (base64 hides their repetition from the APK's compression); resources.rs encodes them.

import { readFileSync } from 'node:fs';
import { extname, join } from 'node:path';
import { pathToFileURL } from 'node:url';

const [dir, tag, terserDir] = process.argv.slice(2);
if (!dir || !tag || !terserDir) {
    console.error('usage: node tool/make_resources.mjs <ubo-source-dir> <tag> <terser-package-dir>');
    process.exit(2);
}
const { minify } = await import(pathToFileURL(join(terserDir, 'main.js')));
const TERSER = { ecma: 2020, compress: { passes: 2 }, mangle: true, keep_fnames: true, keep_classnames: true };

const TRUSTED = 1;
const MIME = {
    '.js': 'application/javascript',
    '.css': 'text/css',
    '.gif': 'image/gif',
    '.html': 'text/html',
    '.json': 'application/json',
    '.mp3': 'audio/mp3',
    '.mp4': 'video/mp4',
    '.png': 'image/png',
    '.txt': 'text/plain',
    '.xml': 'text/xml',
    '': 'text/plain',
};

const b64 = (s) => Buffer.from(s).toString('base64');
const out = [];
const names = new Set();
const skipped = [];

const { builtinScriptlets } = await import(pathToFileURL(join(dir, 'src/js/resources/scriptlets.js')));
for (const s of builtinScriptlets) {
    const source = (await minify(s.fn.toString(), TERSER)).code;
    if (s.name.endsWith('.js') && !source.startsWith('function ')) {
        skipped.push(`${s.name} (callable scriptlet is not a function)`);
        continue;
    }
    const aliases = (s.aliases ?? []).filter((a) => !names.has(a));
    out.push({
        name: s.name,
        aliases,
        kind: { mime: s.name.endsWith('.js') ? 'application/javascript' : 'fn/javascript' },
        text: source,
        dependencies: (s.dependencies ?? []).map((d) => (typeof d === 'function' ? d.details?.name ?? d.name : d)),
        ...(s.requiresTrust ? { permission: TRUSTED } : {}),
    });
    names.add(s.name);
    aliases.forEach((a) => names.add(a));
}

const { default: redirects } = await import(pathToFileURL(join(dir, 'src/js/redirect-resources.js')));
for (const [name, details] of redirects) {
    if (names.has(name)) {
        skipped.push(`${name} (redirect, name taken by a scriptlet)`);
        continue;
    }
    const mime = MIME[extname(name)];
    if (!mime) {
        skipped.push(`${name} (unknown type)`);
        continue;
    }
    const bytes = readFileSync(join(dir, 'src/web_accessible_resources', name));
    const aliases = [details.alias ?? []].flat().filter((a) => !names.has(a));
    out.push({ name, aliases, kind: { mime }, content: bytes.toString('base64') });
    names.add(name);
    aliases.forEach((a) => names.add(a));
}

console.error(`uBO ${tag}: ${out.length} resources; skipped: ${skipped.join(', ') || 'none'}`);
process.stdout.write(JSON.stringify(out) + '\n');
