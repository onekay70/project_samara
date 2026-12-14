#!/usr/bin/env node
// Extract every inline <script> body from HTML templates and check its
// JavaScript syntax with `new vm.Script` (same failure class as a browser
// SyntaxError, e.g. a stray `});` at the end of a function).
//
// Covers the rendered app templates only:
//   crates/samara_core/templates/**.html
//   apps/samara/templates/**.html
// Inline scripts with a `src` attribute are skipped (those files are
// checked directly by `node --check` elsewhere). Non-JS script types
// (JSON, templates) are skipped — currently none exist; all inline
// scripts are plain JavaScript with no attributes.
//
// Templates use Tera syntax ({{ ... }}, {% ... %}). If an inline script
// ever gains template expressions, the raw text will not parse. The
// check then still fails loudly — add a sanitiser for that file rather
// than dropping it from coverage. As of this writing every inline
// script body is template-free and parses as plain JS.
import { readFileSync, readdirSync, existsSync } from 'node:fs';
import { join } from 'node:path';
import { Script } from 'node:vm';

const ROOTS = ['crates/samara_core/templates', 'apps/samara/templates'];
const SCRIPT_RE = /<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi;

function htmlFiles(dir) {
  if (!existsSync(dir)) return [];
  const out = [];
  for (const ent of readdirSync(dir, { withFileTypes: true })) {
    const p = join(dir, ent.name);
    if (ent.isDirectory()) out.push(...htmlFiles(p));
    else if (ent.isFile() && ent.name.endsWith('.html')) out.push(p);
  }
  return out.sort();
}

let fail = 0;
let count = 0;
for (const root of ROOTS) {
  for (const file of htmlFiles(root)) {
    const text = readFileSync(file, 'utf8');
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
}
console.log(`checked ${count} inline script(s)`);
process.exit(fail);
