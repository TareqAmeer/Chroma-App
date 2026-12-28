// A RAW from a camera without a colour profile: High NR and the export cleanup must draw finished pixels, not linear sensor data.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';

const native = readFileSync(new URL('../../desktop/desktop-native.js', import.meta.url), 'utf8');
const cut = start => { const a = native.indexOf(start), b = native.indexOf('\n  };\n', a); assert.ok(a >= 0 && b > a, start); return native.slice(a, b + 6); };
const line = native.match(/^ {2}const shownMode = .*$/m)[0];

for (const [name, start, args] of [
  ['High noise reduction', '  window.chromasmithDenoiseHigh = async function', it => [it]],
  ['export cleanup', '  window.chromasmithApplyFullCleanup = async function', it => [it]],
]) test(`${name} without a colour profile asks for finished pixels`, async () => {
  let resolved = 'linear16', drawn = null; const asked = [];
  const window = { __TAURI__: {} };
  const context = vm.createContext({ window, performance, console, ArrayBuffer, Uint8Array, Uint16Array, Uint32Array, Uint8ClampedArray, Float32Array, Math, Date,
    ImageData: class { constructor(data) { this.data = data; } }, rawProfile: () => 'Standard', fxDevHigh: () => 0, fxDevArea: () => null, log() {}, parseWorkTrailer: () => null,
    resolveRawLut: async () => ({ mode: resolved, lutKey: resolved === 'lut' ? 'k' : '' }),
    framedInvoke: async (cmd, req) => { asked.push(req.mode); const buf = new ArrayBuffer(24 + 2 * (req.mode === 'linear16' ? 6 : 4)); new Uint32Array(buf, 0, 6).set([2, 1, 100, req.mode === 'lut' ? 1 : 0, 0, 0]); new Uint8Array(buf, 24).fill(96); return buf; } });
  vm.runInContext(line + '\n' + cut(start), context);
  const run = window[start.match(/window\.(\w+)/)[1]];
  const item = () => ({ img: { width: 2, height: 1, getContext: () => ({ putImageData: d => { drawn = d.data; } }) }, rawFile: { arrayBuffer: async () => new ArrayBuffer(4) }, exif: { make: 'Panasonic', model: 'DMC-TZ60' } });
  await run(...args(item()));
  assert.equal(asked[0], 'srgb'); assert.equal(drawn[0], 96);
  resolved = 'lut'; await run(...args(item()));
  assert.equal(asked[1], 'lut', 'a camera with a profile is developed as before');
});

test('Rust names the same cameras with a colour profile as the editor', () => {
  const read = f => readFileSync(new URL('../../' + f, import.meta.url), 'utf8');
  const rust = [...read('desktop/src-tauri/src/library.rs').match(/PROFILED_MODELS: .*= \[(.*)\]/)[1].matchAll(/"([^"]+)"/g)].map(m => m[1]);
  const editor = [...read('chromasmith-22.html').match(/const CAMERA_DCP_PREFIXES=\[[\s\S]*?\];/)[0].matchAll(/model:\/([^/]+)\//g)].map(m => m[1]);
  assert.deepEqual(rust, editor);
});
