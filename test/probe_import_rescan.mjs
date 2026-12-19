// Regression: after a card import copies new files into an already-scanned library root, the
// Library must force a real catalog scan. catalogRegisterFolder scans each root once per session
// (_catalogScannedRoots), so without the force flag today's imported photos never reach the catalog.
import fs from 'node:fs';
const src = fs.readFileSync(new URL('../desktop/library-ui.js', import.meta.url), 'utf8');
const fail = (m) => { console.error('FAIL: ' + m); process.exit(1); };
const reg = src.match(/function catalogRegisterFolder\(path\) \{[\s\S]*?needsScan = ([^;]+);/);
if (!reg) fail('catalogRegisterFolder/needsScan not found');
if (!/_catalogRescanNext/.test(reg[1])) fail('needsScan ignores the post-import rescan flag: ' + reg[1]);
const imp = src.match(/cleanup\(\);\s*\n([^\n]*\n)?\s*await importDroppedFolder\(dest\);/);
if (!imp || !/_catalogRescanNext = true/.test(imp[0])) fail('card import does not request a rescan before reopening the destination');
console.log('PASS import forces a catalog rescan');
// Launch that restores a catalog view (no openFolder) must still scan the library roots.
const boot = src.match(/if \(!window\._lastCatalogRegisterPromise\) \{[\s\S]{0,900}?catalogRunBackgroundPhases/);
if (!boot || !/invoke\('catalog_scan'/.test(boot[0])) fail('launch without openFolder never calls catalog_scan');
console.log('PASS launch scan for restored catalog views');
