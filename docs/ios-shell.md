# iOS app shell (Capacitor → sideloadable IPA)

(moved from CLAUDE.md §2, 2026-09-11)

`ios/` wraps the SAME single file in a WKWebView (Capacitor 8, CocoaPods). Pieces:
- `build-ios.sh` stages `chromasmith-22.html → www/index.html` + `vendor/` (never point webDir
  at the repo root — tools/calib/ would ship). `www/`, `node_modules/` are gitignored; `ios/` is
  committed (its own .gitignore covers Pods/build/public).
- `.github/workflows/ios-ipa.yml` builds an **unsigned `Chromasmith.ipa`** on a macOS runner on
  every push touching the app (this Mac has no Xcode — CI is the only build path). The user
  downloads the artifact and signs via **Flarestore**.
- `patches/@capacitor+ios*.patch` (applied by patch-package on `npm ci`) adds COOP/COEP headers
  in `WebViewAssetHandler` so `crossOriginIsolated`/SharedArrayBuffer (RW2 decode) can work in
  the shell. ⚠️ This is why the iOS platform uses **CocoaPods, not SPM** — SPM pulls Capacitor
  from a remote package that can't be patched; CocoaPods builds from `node_modules`. Whether
  WKWebView honors it is probed at startup (log line "SAB/RAW yes/no"); RW2 fails gracefully.
- In-app native hooks are ALL gated on `window.Capacitor` (`capNative()`), so browser/Pages
  behavior is untouched: `capShareFiles()` writes exports to the app cache (Filesystem plugin)
  and opens the NATIVE share sheet (Share plugin) — no user-activation limits, so the
  multi-photo "Tap to save" fallback never fires natively. `Info.plist` carries
  `NSPhotoLibraryAddUsageDescription` (share-sheet "Save Image" runs in-process and needs it).

## Phone gallery + Photos album (both shells)
`mobile/mobile-library.js` (staged into `www/mobile/`, full phone flow when `capNative()` or
`?mlib=1`; browsers too, see "Gallery in browsers" below) is the phone counterpart of the desktop Library: originals kept untouched in IndexedDB
`chromasmith-mlib`, recipes auto-saved through `chromasmithOnEdit`, export history through
`chromasmithRecordExport`/`chromasmithGetExportHistory`, named versions, revert/open-original.
The app launches into it; Back on the editor's home state returns to it. Exported images go to a
"Chromasmith" album via `@capacitor-community/media` (`capAlbumId()`), share sheet as fallback.

### Gallery in browsers
`mobile-library.js` also loads on the website (not in the desktop app, `?libtest=1` or `?mlib=0`). There it runs in `WEB` mode:
- Opening files works as before (filmstrip, batches, video); originals are then copied to `chromasmith-mlib` in the background. Videos are not stored.
- `sessionStorage['cs-web-open']` = what this tab has open, so a refresh reopens it. A new visit starts on the home screen with "Continue last photo".
- Opening a stored file again restores its edit. In a batch every recipe carries `batch` (key, own sections/adjust, shared values); only photos with the same key reopen together. A photo reused in a different batch starts fresh and keeps its old edit as the version "Before batch edit".
- "Keep my photos in this browser" (gallery settings) turns storing off.
- `?mlib=1` runs the phone-app flow in a browser instead (what `mobile_ux` / `mobile_edge_cases` test). Browser flow: `npm run web:gallery`.

## Share sheet (iOS Share Extension / Android SEND)
- iOS: `ios/App/ShareExt/` is a Share Extension target (bundle `com.tareq.chromasmith.share`, embedded in the app's PlugIns). It copies shared images (RAW preferred) into the app group `group.com.tareq.chromasmith` (`shared/`), then opens `chromasmith://shared`; `PhotoPairPlugin.takeShared` moves them to temp and the web layer (`checkShared` in `mobile/mobile-library.js`) imports them. No app group (some sideload signers can't provide one) → it opens `chromasmith://import`, which launches the in-app Photos picker. Both targets carry `*.entitlements` with the group; the unsigned CI build ignores them, the signer decides. Not compiled on the dev Mac (no Xcode there) — CI is the first compile.
- Photos source-edit slice (iOS): `PhotoPairPlugin.pick` now returns the Photos `localIdentifier` with each imported resource. The Gallery stores it with the imported photo; “Save edit to source in Photos” stages one rendered still-image export and calls `saveAdjustment`, which writes a versioned `PHAdjustmentData` recipe plus rendered content through `PHContentEditingOutput`. `readAdjustment` restores only this app’s supported recipe version on re-open. The original remains recoverable through Photos’ Revert to Original. This path currently rejects Live Photos and RAW/RAW+JPEG assets and has no download progress/cancel UI; iCloud-only waiting, multi-asset edits, macOS Photos, and real-device testing remain open.
- Android: `SEND`/`SEND_MULTIPLE` intent filters on `MainActivity`; `SharedImportPlugin` copies streams to cache and the same `PhotoPair.takeShared` JS call drains them.

## Running on the iOS Simulator
- Needs Xcode's iOS platform installed (Settings → Components) and `./build-ios.sh && npx cap sync ios` first (`cap sync` rewrites `ios/App/Podfile` — `git checkout` it afterwards; delete the generated `Podfile.lock`). Use `LANG=en_US.UTF-8` or CocoaPods crashes.
- ⚠️ Build **ad-hoc signed**, not with `CODE_SIGNING_ALLOWED=NO`: an unsigned simulator build installs and launches but the web view never loads (blank dark screen, no console output). Working command (from `ios/App`):
  `xcodebuild -workspace App.xcworkspace -scheme App -configuration Debug -sdk iphonesimulator -destination 'generic/platform=iOS Simulator' -derivedDataPath /tmp/csbuild CODE_SIGN_IDENTITY=- CODE_SIGNING_REQUIRED=YES CODE_SIGNING_ALLOWED=YES CODE_SIGN_STYLE=Manual DEVELOPMENT_TEAM= build`, then `xcrun simctl install booted <App.app>` and `xcrun simctl launch booted com.tareq.chromasmith`.
- The CI IPA build stays unsigned (the signer re-signs it).
