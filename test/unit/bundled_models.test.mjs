// Every model the desktop app loads must be packed into the app. A missing one still works on the machine that built
// it (resolve_vendor falls back to the source tree), so nothing but this check notices until the app is used elsewhere.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const root = new URL('../../desktop/src-tauri/', import.meta.url);
const packed = JSON.parse(readFileSync(new URL('tauri.conf.json', root), 'utf8')).bundle.resources;
const used = new Set([...readFileSync(new URL('src/main.rs', root), 'utf8').matchAll(/resolve_vendor\(\s*"([^"]+)"/g)].map(m => m[1]));
// Not shipped on purpose: matte.rs treats it as optional.
const optional = new Set(['vendor/matte/isnet.onnx']);
// A folder rule ("dir/*": "dir/") packs whatever is there, so the build also works without a model that is optional.
const isPacked = p => { const dir = p.slice(0, p.lastIndexOf('/') + 1); return packed[p] === p || packed[dir + '*'] === dir; };

test('every model the desktop app loads is packed into it', () => {
  assert.ok(used.size > 10, 'found the resolve_vendor calls');
  const missing = [...used].filter(p => !optional.has(p) && !isPacked(p));
  assert.deepEqual(missing, []);
});
