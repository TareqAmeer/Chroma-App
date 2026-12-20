// Regression: photos added to the library (card import, Finder copy, launch on a restored view)
// must be indexed by the quick changed-folders pass and the shown view refreshed.
import fs from 'node:fs';
const src = fs.readFileSync(new URL('../desktop/library-ui.js', import.meta.url), 'utf8');
const need = (re, m) => { if (!re.test(src)) { console.error('FAIL: ' + m); process.exit(1); } };
need(/if \(res\.copied > 0\) await catalogQuickIndex\([^\n]*\n\s*await importDroppedFolder\(dest\)/, 'card import does not quick-index before reopening');
need(/listen\('tauri:\/\/focus', onAppFocus\)/, 'window focus does not quick-index (Finder copies)');
need(/if \(!window\._lastCatalogRegisterPromise\) \{[\s\S]{0,900}?catalogQuickIndex\(\)/, 'launch on a restored view does not index');
need(/listen\('catalog-changed'/, 'view is not refreshed after metadata for new photos');
need(/data-catalog="added"[\s\S]{0,300}Recently added/, 'no Recently added row next to Recents');
need(/recentlyAdded: scope === 'added'/, 'Recently added scope not sent to the catalog');
console.log('PASS');
