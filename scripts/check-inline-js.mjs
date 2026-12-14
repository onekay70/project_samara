#!/usr/bin/env node
// Extract every inline <script> body from HTML templates and from Rust
// source files, and check its JavaScript syntax with `new vm.Script`
// (same failure class as a browser SyntaxError, e.g. a stray `});`
// at the end of a function).
//
// Covers:
//   crates/samara_core/templates/**.html   (rendered app templates)
//   apps/samara/templates/**.html
//   _templates/**.html                     (scaffold kit copied into new apps)
//   crates/samara_core/src/**/*.rs         (pages embedded as Rust strings)
//   apps/samara/src/**/*.rs
//   apps/demo/src/**/*.rs                  (demo app; also the source
//                                           samara-cli copies for `new`)
// So a broken inline script in a Rust page string (hello.rs) fails CI
// even though `node --check` only sees real .js files.
// Inline scripts with a `src` attribute are skipped (those files are
// checked directly by `node --check` elsewhere). Non-JS script types
// (JSON, templates) are skipped — currently none exist; all inline
// scripts are plain JavaScript with no attributes.
// Test payload strings inside Rust unit tests (e.g. csp.rs) also match
// the regex; they are valid JS (`alert(1)`) or skipped (src=). Doc
// comments that merely mention `<script>` are masked out before
// scanning (see stripRustComments). Test *files* under tests/ are not
// scanned — served pages are, which is the risk that matters.
//
// Templates use Tera syntax ({{ ... }}, {% ... %}). If an inline script
// ever gains template expressions, the raw text will not parse. The
// check then still fails loudly — add a sanitiser for that file rather
// than dropping it from coverage. As of this writing every inline
// script body is template-free and parses as plain JS.
import { readFileSync, readdirSync, existsSync } from 'node:fs';
import { join } from 'node:path';
import { Script } from 'node:vm';

const HTML_ROOTS = [
  'crates/samara_core/templates',
  'apps/samara/templates',
  '_templates',
];
const RUST_ROOTS = [
  'crates/samara_core/src',
  'apps/samara/src',
  'apps/demo/src',
];
const SCRIPT_RE = /<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi;

function filesUnder(dir, ext) {
  if (!existsSync(dir)) return [];
  const out = [];
  for (const ent of readdirSync(dir, { withFileTypes: true })) {
    const p = join(dir, ent.name);
    if (ent.isDirectory()) out.push(...filesUnder(p, ext));
    else if (ent.isFile() && ent.name.endsWith(ext)) out.push(p);
  }
  return out.sort();
}

// Rust doc comments (`//!`, `///`) can mention `<script>` in prose and
// would otherwise pair with a later real tag, producing garbage JS.
// Blank those comment lines (keeping newlines so reported line numbers
// stay accurate). Raw strings (r#"..."#) are left untouched — served
// page strings live there; `//` inside them is HTML/JS, not a comment.
function stripRustComments(text) {
  const lines = text.split('\n');
  let inRaw = false; // inside r#" ... "# (hash count 1 covers this codebase)
  return lines
    .map((line) => {
      if (!inRaw && /^\s*\/\//.test(line)) return '';
      if (line.includes('r#"')) inRaw = true;
      else if (inRaw && line.includes('"#')) inRaw = false;
      return line;
    })
    .join('\n');
}

let fail = 0;
let count = 0;
const targets = [
  ...HTML_ROOTS.flatMap((r) => filesUnder(r, '.html')),
  ...RUST_ROOTS.flatMap((r) => filesUnder(r, '.rs')),
];
for (const file of targets) {
  const raw = readFileSync(file, 'utf8');
  const text = file.endsWith('.rs') ? stripRustComments(raw) : raw;
  for (const m of text.matchAll(SCRIPT_RE)) {
    const attrs = m[1] || '';
    if (/\bsrc\s*=/i.test(attrs)) continue; // external file, checked separately
    const type = attrs.match(/\btype\s*=\s*["']?([^"'\s>]+)/i);
    if (type && !/^(text|application)\/(java|ecma)script$/i.test(type[1].trim())) {
      continue; // non-JS payload (e.g. application/json) — not JS syntax
    }
    const body = m[2];
    const line = text.slice(0, m.index).split('\n').length;
    count++;
    try {
      new Script(body, { filename: `${file}:${line}` });
    } catch (err) {
      fail = 1;
      console.error(`FAIL ${file}:${line} (inline script #${count})`);
      console.error(String(err && err.message ? err.message : err));
    }
    if (fail === 0) console.log(`ok ${file}:${line}`);
  }
}
console.log(`checked ${count} inline script(s)`);
if (count === 0) {
  // Zero coverage must never pass silently: a moved template folder or a
  // broken regex would otherwise report success while checking nothing.
  console.error('FAIL no inline scripts found — check roots/regex have not drifted');
  process.exit(1);
}
process.exit(fail);
