import test from 'node:test';
import assert from 'node:assert/strict';
import { load } from './extract.mjs';

const A = load(['ADOBE_RGB_ICC', 'jpegMetaSegs', 'jpegExifView', 'isIccSeg', 'jpegIsUnprofiledAdobeRgb', 'colorTaggedFile', 'imageCarriesProfile', 'neutralizeExifOrientation',
  'exifSegToSrgb', 'injectMetadataJPEG', 'pngMetaChunks'], { String, Uint8Array, TextEncoder, TextDecoder, Blob, Set, atob });

// SOI + APP1/Exif (ColorSpace, optional Interop index) + optional ICC APP2 + a stub SOS/EOI
function jpeg({ le = true, space = 0xFFFF, index = 'R03', icc = false } = {}) {
  const t = new DataView(new ArrayBuffer(100)), w16 = (o, v) => t.setUint16(o, v, le), w32 = (o, v) => t.setUint32(o, v, le);
  const entry = (o, tag, type, n, v) => { w16(o, tag); w16(o + 2, type); w32(o + 4, n); if (type === 3) w16(o + 8, v); else if (type === 4) w32(o + 8, v); else [...v].forEach((c, i) => t.setUint8(o + 8 + i, c.charCodeAt(0))); };
  t.setUint8(0, le ? 0x49 : 0x4D); t.setUint8(1, le ? 0x49 : 0x4D); w16(2, 42); w32(4, 8);
  w16(8, 1); entry(10, 0x8769, 4, 1, 26);
  w16(26, 2); entry(28, 0xA001, 3, 1, space); entry(40, 0xA005, 4, 1, 60);
  w16(60, index ? 1 : 0); if (index) entry(62, 0x0001, 2, 4, index + '\0');
  const seg = (m, body) => [0xFF, m, (body.length + 2) >> 8, (body.length + 2) & 255, ...body], str = s => [...s].map(c => c.charCodeAt(0));
  return Uint8Array.from([0xFF, 0xD8, ...seg(0xE1, [...str('Exif\0\0'), ...new Uint8Array(t.buffer)]),
    ...(icc ? seg(0xE2, [...str('ICC_PROFILE\0'), 1, 1, 9, 9, 9]) : []), 0xFF, 0xDA, 0, 2, 0xFF, 0xD9]);
}

test('only an unprofiled Adobe RGB marker is recognised', () => {
  for (const le of [true, false]) assert.equal(A.jpegIsUnprofiledAdobeRgb(jpeg({ le })), true);
  assert.equal(A.jpegIsUnprofiledAdobeRgb(jpeg({ space: 2, index: '' })), true);
  assert.equal(A.jpegIsUnprofiledAdobeRgb(jpeg({ space: 1, index: 'R98' })), false);
  assert.equal(A.jpegIsUnprofiledAdobeRgb(jpeg({ index: '' })), false, 'plain "uncalibrated" says nothing about which space');
  assert.equal(A.jpegIsUnprofiledAdobeRgb(jpeg({ icc: true })), false, 'an embedded profile always wins');
  assert.equal(A.jpegIsUnprofiledAdobeRgb(new Uint8Array([0x89, 0x50, 0x4E, 0x47])), false);
});

test('the decode copy gains one valid ICC segment and is otherwise byte-identical', async () => {
  const src = jpeg(), out = new Uint8Array(await (await A.colorTaggedFile(new Blob([src]))).arrayBuffer());
  const icc = A.jpegMetaSegs(out).filter(A.isIccSeg);
  assert.equal(icc.length, 1);
  assert.equal(new DataView(icc[0].slice(18).buffer).getUint32(0), icc[0].length - 18, 'ICC header size matches');
  const at = icc[0].byteOffset;
  assert.deepEqual([...out.slice(0, at), ...out.slice(at + icc[0].length)], [...src]);
  const plain = new Blob([jpeg({ space: 1, index: 'R98' })]);
  assert.equal(await A.colorTaggedFile(plain), plain);
});

test('images with a colour profile of their own are recognised', () => {
  const str = s => [...s].map(c => c.charCodeAt(0)), icc = name => { const b = [...str('ICC_PROFILE\0'), 1, 1, ...name]; return Uint8Array.from([0xFF, 0xD8, 0xFF, 0xE2, 0, b.length + 2, ...b, 0xFF, 0xDA, 0, 2, 0xFF, 0xD9]); };
  const utf16 = s => str(s).flatMap(c => [0, c]), chunk = (t, n) => [0, 0, 0, n, ...str(t), ...Array(n + 4).fill(0)];
  const png = (...c) => Uint8Array.from([0x89, ...str('PNG\r\n\x1a\n'), ...chunk('IHDR', 13), ...c.flat()]);
  assert.equal(A.imageCarriesProfile(icc(utf16('Display P3'))), true);
  assert.equal(A.imageCarriesProfile(icc(utf16('sRGB IEC61966-2.1'))), false);
  assert.equal(A.imageCarriesProfile(icc(str('sRGB built-in'))), false);
  assert.equal(A.imageCarriesProfile(jpeg({ space: 1, index: 'R98' })), false);
  assert.equal(A.imageCarriesProfile(Uint8Array.from([0, 0, 0, 24, ...str('ftypheic'), 0, 0, 0, 0])), true);
  assert.equal(A.imageCarriesProfile(png(chunk('iCCP', 5), chunk('IDAT', 1))), true);
  assert.equal(A.imageCarriesProfile(png(chunk('sRGB', 1), chunk('IDAT', 1))), false);
  assert.equal(A.imageCarriesProfile(png([0, 0])), false, 'a cut-off file ends the search');
});

test('an sRGB export never inherits the source colour description', () => {
  const enc = Uint8Array.from([0xFF, 0xD8, 0xFF, 0xDA, 0, 2, 0xFF, 0xD9]);
  for (const le of [true, false]) {
    const out = A.injectMetadataJPEG(enc, jpeg({ le, icc: true })), segs = A.jpegMetaSegs(out);
    assert.equal(segs.length, 1, 'Exif kept, ICC dropped');
    const x = A.jpegExifView(segs[0]);
    assert.equal(x.u16(x.space), 1);
    assert.equal(String.fromCharCode(...segs[0].slice(x.index, x.index + 3)), 'R98');
  }
});
