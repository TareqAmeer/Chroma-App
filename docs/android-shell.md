# Android app shell (Capacitor → sideloadable APK)

`android/` wraps the same single file in the Android WebView (Capacitor 8), mirroring `ios/`
(docs/ios-shell.md). Not on Play — distributed as an APK.

- Staging reuses `build-ios.sh` (`www/`), then `npx cap sync android`.
- `.github/workflows/android-apk.yml` builds a debug-signed `Chromasmith.apk` on every app push
  (workflow artifact) and attaches it plus a `build-<BUILD>.txt` marker to `v*` releases. This
  Mac has no Android SDK — CI is the only build path.
- `patches/@capacitor+android*.patch` adds COOP/COEP in `WebViewLocalServer` for RW2 decode
  (same intent as the iOS patch; startup log "SAB/RAW yes/no" says whether it took).
- Manifest: `largeHeap` for full-res export / AI masks. `SystemBars.insetsHandling:"css"` keeps
  `env(safe-area-inset-*)` correct edge-to-edge.
- Android-only JS (gated by `capAndroid()`): exports write to `Documents/Chromasmith/` (share
  sheet fallback).
- Update notices (all installed apps, `csUpdateLaunch()`): off until the user says yes, then one request a day to
  GitHub's latest-release address, comparing its version with `APP_VERSION`. Installs up to v1.2.11 instead check on
  every launch and compare the `build-<BUILD>.txt` marker.
- The same app ID as iOS (`com.tareq.chromasmith`) — newer APKs install over older ones and keep
  data, as long as they share a signing key (below).

## Pixel tester checklist
1. Download `Chromasmith.apk` from the latest GitHub release, open it, allow "install unknown
   apps" for your browser/Files when asked.
2. Open a JPEG from the gallery, apply a look + grain; sliders should feel smooth.
3. Open a RAW (.RW2/.DNG). Note whether it opens or shows an error.
4. Export at full resolution; check the photo appears in Files → Documents/Chromasmith (and in
   Google Photos → Library → device folders).
5. Try an AI mask (subject / skin). Note crashes or the app restarting.
6. Rotate the phone; on a Pixel Fold, use both screens. Check nothing hides under the camera
   cutout or the gesture bar.
7. Report: phone model, Android version, what broke, a screenshot.

## Signing key

Every APK must be signed with the same key or Android refuses to install it over the old one. The key is in the
`ANDROID_KEYSTORE_BASE64` and `ANDROID_KEYSTORE_PASSWORD` Actions secrets, created once with
`tools/scripts/android-signing-setup.sh`. Release builds fail without it; other builds warn and use a throwaway key.
The workflow also checks the APK's certificate fingerprint against the permanent key's.

Up to v1.2.11 the workflow cached a debug key at a path the runner never wrote, so every release had a different key
(checked on v1.2.5 to v1.2.11). Those installs must be backed up, uninstalled and reinstalled once.
