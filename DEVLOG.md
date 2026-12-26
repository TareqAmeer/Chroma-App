### 2026-12-25 — iOS: save RAW and Live Photo edits back to Apple Photos (PR 20)
- "Save edit to original in Photos" in the mobile Export sheet writes a revertible edit onto the asset: RAW and RAW+JPEG as a full-size JPEG, Live Photos with the look, crop and grain rendered into the clip too (Tareq's choice). Files: `ios/App/App/PhotosEditSaver.swift`, `PhotoPairPlugin.swift`, `mobile/mobile-export.js`, `mobile/mobile-library.js`, `fxRenderLivePhotoClip`.
- Tests: `npm run photos:test` (Chromium, native side replaced) and `test/ios-photokit` (CI, a simulator's real photo library, real DNG and RW2 files). Not run on a real iPhone.
- The simulator exposed a WebKit bug that also hits normal video export on macOS 27: H.264 High never outputs. `h264HighStalls()` probes once and falls back to Baseline. See docs/ios-shell.md.




### 2026-10-10 — CHR-247 inference provenance slice
- Added optional schema-versioned `aiProvenance` for successful prompted inference, recording the actual native command, prompt schema, Sky seed algorithm and a path-only source location when available. Unknown source content identity, model revision and artifact digest stay null; legacy or malformed provenance normalizes to unknown. Sky regeneration clears stale backend claims before producing a new heuristic raster. Files: `chromasmith-22.html`, `test/mask_ai_provenance.mjs`, `test/mask_portable_copy_ui.mjs`, `test/mask_style_presets.mjs`, `docs/masking-roadmap.md`, `DEVLOG.md`; issue CHR-247.
- Focused CPU checks pass for EdgeSAM/SAM 2.1 command selection, success-only writes, stale/failure preservation, legacy/malformed values, deep snapshot/restore, Sky regeneration invalidation and preset retention. Existing mask portable-copy checks pass 12/12 and preset checks pass 14/14. Playwright copy/undo and sidecar-snapshot flow passes with target provenance. The preset browser flow reaches and passes the provenance assertions, then fails a separate empty-mask history-index assertion (`1` vs `2`); `mask_refinement_math.mjs` also stops in depth-preview sync with `window is not defined`. Editor HTML validity passes. No real model inference, source-content fingerprint or photographic-quality claim is included.


### 2026-10-10 — CHR-247 inference provenance publication
- Published feature commit `f3cf4be9628d0d8cb7e877a66e7175a0d53fac56` on clean integration main as `a7c86a47f24ae2ed9f6ebbaea8ae2df1d701f3cf`, fast-forwarded from `0aa3fd86a745f5bf624e0194146dd7c5b405c4e8`; remote `origin/main` matched the integration hash after push. Files: `chromasmith-22.html`, provenance and portable/preset tests, `docs/masking-roadmap.md`, and `DEVLOG.md`; issue CHR-247.
- Integrated checks pass: provenance CPU regression; portable-copy unit 12/12 and browser copy/undo sidecar provenance; preset preparation 14/14; editor HTML validity and `git diff --check`. The preset browser history assertion (`1` vs `2`) and depth-preview `window is not defined` failure were reproduced unchanged on base `0aa3fd86`; neither is attributed to this change. CHR-247 is In Review; no real SAM inference or photographic quality claim is made.


### 2026-10-10 — CHR-247 baseline test fixture corrections
- Added the missing `window` stub to the isolated refinement-math VM fixture and a bounded wait for the expected history index after the empty-target preset apply. The existing exact one-step history assertion remains intact. Files: `test/mask_refinement_math.mjs`, `test/mask_style_presets_ui.mjs`, `DEVLOG.md`; issue CHR-247.
- The two affected checks pass on current main after these fixture-only changes; `git diff --check` passes. No production behavior changed.


### 2026-10-10 — CHR-247 verification fixture publication
- Published fixture-fix commit `3f124514d8a5dbb0c513f1c3ca7236abfe730b46` in integration commit `15368be06bd6ea9773a5f8fce69256e6ef7dba66`, fast-forwarded from `f80a4274fffda6ceca9a5e91f61562b6e2c3974c`; `git ls-remote origin main` matched `15368be0` after push. Files: `test/mask_refinement_math.mjs`, `test/mask_style_presets_ui.mjs`, and `DEVLOG.md`; issue CHR-247.
- The refinement-math fixture passes 28 checks. The preset browser flow passes Append, ID remap, internal references, field isolation, and the exact one-step Undo assertion after a bounded history wait. `git diff --check` passes. CHR-247 remains In Review; no production behavior changed.


### 2026-10-10 — CHR-247 per-mask Dehaze slice
- Added signed -100..100 local Dehaze control backed by the existing `mskK.w` lane. It reuses Basic Adjustments' bright/desaturated heuristic and contrast/black-point/saturation stages, scales through effective mask coverage, and skips all transformations when the strength, haze gate or coverage yields zero. Files: `chromasmith-22.html`, `test/mask_local_dehaze.mjs`, `test/mask_style_presets.mjs`, `docs/masking-roadmap.md`, `DEVLOG.md`.
- Focused GPU/UI checks pass 11/11; preset preparation 13/13. Positive/negative gray-haze probes shift −11/+11 levels, while saturated foreground, dark tones, uncovered pixels, muted/Amount-zero masks, and omitted-vs-zero remain exact. Production `processToCanvas` direct/two-tile full-buffer checks pass for radial and brush masks (max delta 1; zero pixels over delta 1). Export harness passes 35/35; all 23 decoded goldens are exact. This tests the shader/export engine, not photographic dehaze quality or live-preview parity.
- `npm run ui:test` reports the broad TOKEN/TAP/CONTRAST/PARITY-MISSING findings detailed in the task report. The single `npm run editor:gates` run stalled after wireframe-diff attempt 1 failed/retried and was interrupted after >2 minutes; no full-gates pass is claimed. CHR-247 remains In Review.

### 2026-10-10 — CHR-247 per-mask Whites/Blacks slice
- Added signed per-mask Whites and Blacks controls (-100..100 in the Adjust panel), packed through existing free mask scalar lanes. The zero path skips added shader math to preserve legacy output; nonzero values use the global luminance windows/gains and effective selection weight after local Highlights/Shadows. Files: `chromasmith-22.html`, `test/mask_local_tones.mjs`, `test/mask_style_presets.mjs`, `docs/masking-roadmap.md`, and `DEVLOG.md`.
- Focused GPU/UI coverage checks directions, uncovered pixels, Amount/mute, zero-WB Highlights/Shadows byte identity, undo/snapshot/duplicate/copy, and actual mask-preset preparation. The 35-case export harness passes without shader compile errors; full-buffer two-tile output through production `processToCanvas` has max channel delta 0–1 and zero pixels over delta 1 across no-mask, radial and patterned-brush neutral/Hi-Sh/WB/combined cases. This is shader/export-engine coverage, not a claim of live editor preview parity or photographic quality.
- `npm run ui:test` reports broad TOKEN, TAP, CONTRAST and PARITY-MISSING findings (including `desktop/library-ui.js:6931`). `npm run editor:gates` did not complete after `editor:wireframe-diff` attempt 1 failed and its automatic retry stayed silent for >2 minutes, so the single run was interrupted. No publication claim is made.

### CHR-247 Whites/Blacks publication record (2026-10-10)

- Feature commit `522e37584872aac6ee5d722fb751a407c4e3aaa3` was fast-forwarded from clean `origin/main` base `ccb8388abc340e03891c54c9ad707434c15885ea` and published without force. Remote verification and final pushed tip are recorded in the Linear update.

- Integration verification: local-tone GPU/UI checks pass (15/15), preset checks pass (13/13), and editor HTML validity plus `git diff --check` pass. The 35-render export harness passed on the feature commit; all 23 decoded golden PNGs were exact. Two-tile full-buffer checks through production `processToCanvas` had max delta ≤1 and zero pixels over delta 1.
- `npm run ui:test` reports broad TOKEN/TAP/CONTRAST/PARITY-MISSING findings, and `npm run editor:gates` remained incomplete at the wireframe-diff retry; neither is claimed as a pass. CHR-247 remains In Review for user testing.

### 2026-10-10 — CHR-267 independent colour labels
- Restored Red/Yellow/Green/Blue/Purple labels as metadata separate from Pick/Reject, star rating and favorite; added an app-specific `chromasmith:ColorLabel` XMP value, indexed catalog filtering before pagination, and a persisted shared Settings option that hides labels, filters, cull controls, Editor picker and colour shortcuts while retaining stored values. Files: `desktop/library-ui.js`, `chromasmith-22.html`, `desktop/src-tauri/src/catalog.rs`, `desktop/src-tauri/src/library.rs`, `desktop/src-tauri/src/main.rs`, `test/library_color_labels.mjs`, `test/shortcut_registry.mjs` and `DEVLOG.md`; issue CHR-267.
- Focused browser flow passes for default-visible Settings discovery, label persistence, metadata independence, live hidden shortcut rows, hidden-key blocking, undo including failed-write recovery, cull persistence/auto-advance, and the Editor picker on an open photo. `test/shortcut_registry.mjs` passes; focused native catalog filter/pagination and sidecar round-trip tests pass 2/2, and the v22→23 color migration passes 1/1. The UI audit finds four existing issues also present in the cull-refit-only audit: undefined `--bg2`, 3px narrow Library panel overflow, the 24x27 phone Looks target, and 3.56:1 phone Info contrast; other audited layout/parity categories pass. The one Editor-gates run did not fully verify browser jobs (headless-shell launch failures, catalog-visual runner setup error, and wireframe-diff retry failure); several static checks pass, but no full-gates pass is claimed.
- XMP interoperability is limited to this app's custom namespace; native Adobe color-label interoperability is not claimed. CHR-267 remains In Progress while the separate real-RAW performance and in-app Trash undo criteria remain active.

### CHR-267 colour-label publication verification (2026-10-10)
- Published feature commit `a7cc6e2d` as remote `origin/main` commit `a7cc6e2ddff29b84947fa532adf27486d829bddd`, fast-forwarded from `885446be` without force. `git ls-remote` matched the integration tip and the feature commit is an ancestor of remote main.
- Integration verification: focused color-label browser flow and shortcut registry pass; native sidecar round-trip, catalog filter/pagination and v22→23 migration tests pass 3/3; JS syntax and `git diff --check` pass. Broad UI findings and incomplete Editor-gates coverage are recorded above. CHR-267 remains In Progress for the remaining ticket criteria.

### 2026-10-07 — Review of the Codex photo-editing tickets (corrections)
- CORRECTION: the CHR-195 "publication verification" entries above claimed feature commit `210d85d7` was contained in origin/main. It was not: only the test and a BUILD bump had landed, so `onboarding_first_edit` timed out. The feature is now integrated (`9493535c`) and the test passes.
- Real bugs found by live measurement (static string-match tests had hidden them): CHR-261 wavelet uniforms were divided by 100 twice (sliders ~100x too weak; wavelet goldens regenerated); CHR-245 red-eye Darken doubled as correction strength; CHR-270 divider anchored to the whole stage instead of the photo; CHR-249 Sharpen Detail 0-49 inert; CHR-272 hidden slider rows still visible; CHR-277 selective paste/strength and missing fields; CHR-117/255/169 mobile fixes; CHR-137/160/175 Library fixes; CHR-229 browser stand-ins.
- Gaps closed after the review: CHR-246 spot list/handles/dust overlay/brush strokes + straighten mapping; CHR-262 Film Negative panel (GLSL, eyedropper, auto balance, roll apply); CHR-214/215/217/218 collage; CHR-213 reduced-motion grid; CHR-178 match button; CHR-219/221/222 colour match; CHR-201/202 export collision/retry; CHR-172/179/184/267/268 Library; CHR-264/196 focus mode, palette bindings, shortcut conflicts.
- Still open: object-removal inpainting and sensor-dust sync (CHR-246), CHR-261 beyond wavelets, CHR-216 freeform collage, CHR-221 batch apply, native-only paths (Tauri/iOS/Android) unverified here, and the 10 baseline design-drift editor gates.
### 2026-10-06 — CHR-255 web curve touch slice
- Added a visible one-finger hint and touch press-and-hold deletion for interior tone-curve points. Any pointer movement cancels deletion and continues the existing captured drag; endpoint protection, mouse double-click deletion, and the existing off-curve panel scroll path are preserved. The hold produces one `curveChanged()` update.
- Files: `chromasmith-22.html`, `test/chr255_curve_touch.mjs`. The change reuses the app's Pointer Events model and follows platform `touch-action`/pointer guidance ([MDN touch-action](https://developer.mozilla.org/en-US/docs/Web/CSS/touch-action), [MDN Pointer Events](https://developer.mozilla.org/en-US/docs/Web/API/Pointer_events), [WebKit Pointer Events support](https://webkit.org/blog/9674/new-webkit-features-in-safari-13/)).
- Verification: focused Chromium browser regression passes for press-and-hold deletion, drag cancellation, and off-curve panel scrolling; `node --check test/chr255_curve_touch.mjs`, `node test/editor_html_validity_check.mjs`, and `git diff --check` pass. The browser regression dispatches synthetic touch-typed Pointer Events and stubs pointer capture, so hardware capture, loupe precision, real iPhone/iPad behavior, Pencil, system gestures, widgets, and Shortcuts remain unverified/outstanding; CHR-255 is not complete.

### 2026-10-06 — CHR-173 export soft-proof preview (first implementation slice)
- Added a sampled still-photo preview in the desktop export sheet with original/edited toggle, selected format/quality/resize/sharpening, dimensions, and a clearly approximate sample-based size estimate. It uses a private FXR snapshot, debounces recipe/photo changes, discards stale renders, and releases its WebGL context after closing.
- Added a browser-free focused contract/math test; verified `node test/export_soft_proof.mjs`, `node --check test/export_soft_proof.mjs`, editor HTML nesting validation, and `git diff --check`. Browser parity, quality/content estimate-error matrix, large RAW memory behavior, and native WebView remain for follow-up.
- Files: `chromasmith-22.html`, `test/export_soft_proof.mjs`, `DEVLOG.md`. This is a bounded first implementation slice; CHR-173 stays In Progress until the requested broader acceptance is verified.

### 2026-10-06 — CHR-176 watched-folder stability foundation
- Added an ingest-owned helper that promotes a media candidate only after size and mtime match across observations separated by a caller-selected settling interval, plus a canonical-path/size/mtime identity to distinguish reused camera filenames. It introduces no second queue and does not yet run a watcher.
- Verification: `git diff --check` passed. The focused Rust test was attempted twice, including a serial retry, but both builds stopped in dependency `onig_sys` when Windows `lib.exe` failed with LNK1114 (code 5); the generated worktree `target/` was removed afterward. No native watcher lifecycle test has been possible in this foundation slice. The full CHR-176 path remains staged behind CHR-200 durable job/checkpoint integration. Files: `desktop/src-tauri/src/ingest.rs`, `DEVLOG.md`.
- Researched [Tauri's filesystem watch docs](https://v2.tauri.app/plugin/file-system/) and [Rust `notify` docs](https://docs.rs/notify/latest/notify/): watch events require reconciliation against current filesystem state, and event coverage can vary by platform/filesystem. Event backpressure, durable completed-file identity, and camera timing remain for the integrated watcher slice. CHR-176 remains In Progress.

### 2026-10-06 — CHR-264 slider target and keyboard precision slice
- Increased the full editor range-input hit area to the existing 24px spacing token. The native track/thumb remains visible inside that target; existing mobile sizing still wins. Added Alt+Arrow for a hundredth-point adjustment while preserving Arrow and Shift+Arrow steps.
- Added `test/editor_slider_hit_target.mjs` to measure standard/gradient sliders across 820, 1280, 1440, and 1920px in light/dark themes and mobile mode, and exercise pointer, focus, and modifier behavior. Before the change, the desktop input measured 11px; the preview canvas area was 95,266px² at 820 and 159,252px² at the wider viewports; these areas remained unchanged after the CSS change.
- Verification: focused Playwright regression passes using the existing cached Chromium. Measured visible photo area stayed at the pre-change baseline (95,266px² at 820px; 159,252px² at 1280/1440/1920px, 900px viewport height). The ticket's 10% area gain is still unverified and not achieved by this controls-only slice; focus/fullscreen and persistent panel resizing also remain open. Files: `chromasmith-22.html`, `test/editor_slider_hit_target.mjs`, `DEVLOG.md` (CHR-264).


### 2026-10-06 — CHR-206 guided relinking safety/design slice
- Traced volume marker identity, last-seen mount paths, root/photo-relative paths, walk snapshots, ID-keyed edit queues/faces, and separate user path stores in albums, collection registries, export history, and adjacent XMP sidecars.
- Documented why a root/photo-only SQLite rewrite can strand user data, plus staged preview/apply guardrails: distinguish offline from missing/permission errors, require one-to-one content evidence, and keep ambiguous candidates in review. Files: `docs/library-guided-relink.md`, `DEVLOG.md`.
- Researched Lightroom's explicit Locate + optional nearby-photo flow and digiKam's collection-root Update Path. This is a sourced design slice only; no path changes or reconnection behavior are implemented until JSON/XMP state can be rewritten recoverably. CHR-206 remains In Progress.


### 2026-10-06 — CHR-242 local-only sync decision (documentation slice)
- Recorded a provisional no-hosted-sync/no-iCloud/no-shared-catalog-replication boundary; documented local source, sidecar, catalog, people/pets, cache/model, and preference categories and clarified that this slice adds no transport or request.
- Added a provider re-entry checklist for data format, queues/conflicts, originals versus previews, affirmative opt-in and zero-network proof, sharing, recovery, and a platform/fixture matrix. Files: `docs/sync-privacy-decision.md`, `DEVLOG.md`.
- Compared the decision with primary darktable, Apple CloudKit/Core Data, Syncthing, and Nextcloud documentation. This records a product decision only; no sync architecture or provider was implemented.
- Publication verification: CHR-242 feature commits `4a46c3dc0ef3ae675b834360b012f00724bf84d5` and `9fd0d2efacc616f13ebb626072d8b4b0303b27b2` are contained in `origin/main` at `0a04be06f1e4264eb9eeada63095f7b29749c2bc`; `git ls-remote origin refs/heads/main` matched after push. The issue remains In Review pending any future provider implementation and user testing.

### 2026-10-05 — CHR-274 / CHR-247 mask refinement slice
- Added non-destructive Feather and signed Edge settings for AI subject/skin/coat rasters, with a cached effective selection in the shared preview/tiled-export mask texture path and exact source reset; new SAM selections clear prior settings.
- Added the visible eight-mask capacity and blocks opening the Add Mask menu at renderer capacity. Files: `chromasmith-22.html`, `package.json`, `test/mask_refinement_math.mjs`.
- Verified refinement math, editor HTML validity, and mask raster round-trip. Remaining CHR-274 work: sky/depth, compact layout and labelled quality fixtures. Remaining CHR-247 work: broader mask capabilities/composition and quality gates.

### 2026-10-05 — CHR-280 Gallery scroll anchoring
- Re-anchored the first visible photo through virtual-grid refreshes and made restoration use the current grid geometry, preventing metadata refreshes and catalog paging from jumping the gallery.
- Changed virtual-grid resize detection to observe the grid itself and remeasure missed initial column/row changes. Files: `chromasmith-22.html`, `desktop/library-ui.js`, `package.json`, `test/library_scroll_anchor.mjs`.
- Added a Chromium regression for a 719-photo gallery; verified column metrics and the same photo/viewport offset across a full grid refresh.
## 2026-10-05 — CHR-276 unified Library + Editor view (layout slice)

- Added an optional, persisted Library + Editor workspace with an adjustable near-50/50 divider; Standard view remains the default, and opening a Library photo keeps both panes visible.
- Added the Settings toggle, keyboard-operable divider, saved pane width, and a Chromium regression covering default mode, pane coexistence, photo selection, resizing, and reload restoration. Files: `chromasmith-22.html`, `desktop/library-ui.js`, `package.json`, `test/library_unified_view.mjs` (CHR-276).
- Verification: desktop bundle build and targeted Chromium test pass. Existing `ui:test` retains two known audit failures (tap target and contrast); `editor:gates` and `lib:test` are blocked by Playwright resolution in the isolated worktree, with other existing baseline gate failures. Full R16 acceptance remains in progress.

## 2026-10-05 — CHR-267 thumbnail prefetch handoff

- Coalesced boot-prefetch and mounted-card thumbnail requests by path/mtime. If boot stops waiting on a slow native IPC, it stops dispatching additional background work while the visible card can reuse the original in-flight decode.
- Added a delayed-request browser regression proving the thumbnail eventually paints from one native request. Files: `desktop/library-ui.js`, `test/library_perf.mjs` (CHR-267).
- Verification: desktop build and syntax/whitespace checks pass; hung-request and handoff browser scenarios pass. Existing Library performance suite still fails three DOM-node budget cases (8,176 > 8,000 and 6,093 > 6,000 twice); remaining cull UI, reject/grouping, warm-RAW latency targets, and 50k performance criteria remain in progress.

## 2026-10-06 — CHR-277 granular copy, styles, and preview

- Added remembered per-control and group selections for selective paste, style save, and apply; v2 manifests remain compatible with older category-based styles, and RAW decode fields re-open the current RAW when an applied recipe changes decode-time settings.
- Added searchable styles, Favorites and Recent filters, favorites and folder grouping, hover/focus preview with Escape restore and no history/recipe mutation, plus field-aware 0–100 strength blending. Crop and retouch remain opt-in when saving.
- Files: `chromasmith-22.html`, `test/editor_snap_lists_check.mjs`, `test/editor_wireframe_behaviour.mjs`, `test/selective_styles.mjs`. Verification: selective fields/legacy manifests/strength unit test; editor snapshot and HTML gates; Chromium style picker and batch paste tests pass. Library performance audit retains the existing DOM-node budget failures (8,176/8,000 at 200 photos and 6,093/6,000 at 1,000/5,000); export throughput and relaunch scope checks pass.

## 2026-10-06 — CHR-175 / CHR-233

- Added Lightroom/darktable/digiKam-informed batch rename previews and apply, including RAW+JPEG pairs, sidecars, and album path updates. Files: `desktop/library-ui.js`, `desktop/src-tauri/src/catalog.rs`, `desktop/src-tauri/src/ingest.rs`, `desktop/src-tauri/src/library.rs`, `desktop/src-tauri/src/main.rs` (CHR-175).
- Removed 19 unused Tauri command registrations after reviewing current `origin/main`; retained the OAuth callback fallback used for cold-launch handling. Audit: `docs/native-command-audit.md` (CHR-233).
- Verification: source review only; no tests or build run.

## 2026-10-06 — CHR-245 Red-eye and pet-eye correction

- Added non-destructive manual human/pet eye corrections with movable/resizable regions, per-eye selection and toggles, Lightroom-style pupil/darken controls, undo/history, session restore, selective copy/paste, preview/loupe and still export support.
- Added reviewable human eye proposals from the existing SCRFD landmarks; used the GEGL red-eye operation for human pixels and darktable's documented local channel-mixer approach for pet reflection modes. Files: `chromasmith-22.html`, `test/editor_snap_lists_check.mjs`.
- Verification: `git diff --check`, editor HTML check, and WebKit smoke passed. Chromium-dependent editor gates could not run because the Playwright Chromium executable is missing; human/pet flash fixture verification remains outstanding.


### 2026-10-06 — Publish missing app worktree changes
- Integrated CHR-245 red-eye/pet-eye and its native detector, the CHR-267 Quick Look cache/prefetch slice, applicable CHR-113/115/116/117 mobile fixes, and unpublished Windows QA fixes; preserved newer main behavior and original local work.
- Modified chromasmith-22.html, desktop/library-ui.js, desktop/src-tauri/src/{main,platform/windows,winvideothumb}.rs, design/surfaces.json and focused tests; recorded the 16-worktree audit in docs/worktree-integration-2026-10-06.md and corrected the Windows export-harness launch backend.
- Verified Windows native compilation, 30 byte-identical baseline exports, focused feature/state/drag tests, unified layout, scroll anchoring and shortcut registry; broad gates retain baseline failures and real native/flash-photo acceptance remains for user review. Promo, homepage and packaging stays local.


### 2026-10-06 — Prevent stranded feature worktrees
- Updated AGENTS.md to permit task-owned feature-branch commits and require verified publication through a clean main integration checkout, with current-main conflict resolution and relevant checks.
- Added remote-publication confirmation, explicit blocked-publication reports, and separation of unrelated drafts/promo assets; preserved the local checkout's existing instruction edits.
- Verified both instruction copies and git diff whitespace; Linear issue ID unresolved because the targeted worktree search returned unrelated tickets, so no issue was guessed or updated. Documentation-only change.

## 2026-10-06 — CHR-275 temporary brush erase

- Added Lightroom Classic-style Alt/Option-drag erasing during mask brush painting, with live eraser cursor feedback; persistent Erase mode remains available.
- Scoped the modifier to brush painting so AI scribble exclusion and color-range sampling retain their existing Alt behavior. Files: `chromasmith-22.html`, `test/mask_raster.mjs`.
- Added raster regression checks for temporary erase and persistent Erase mode. `node --check test/mask_raster.mjs`, editor HTML validity, and `git diff --check` pass; browser raster test is blocked because the Playwright Chromium executable is missing.
- Published in integration commit `243829061138566e0b0f499e225ac44fab676fdc`; `git ls-remote origin refs/heads/main` confirmed the same hash. Re-ran `node test/mask_raster.mjs` on main (24/24 PASS).

## 2026-10-06 — CHR-278 Recursive folder view

- Migrated the old global Include Subfolders preference into a legacy default plus per-volume/folder overrides; folder navigation now applies its saved recursive scope before querying the catalog.
- Added visible recursive status/count wording and `test/library_recursive_folders.mjs`; files: `desktop/library-ui.js`, `test/library_recursive_folders.mjs`, `DEVLOG.md`.
- Verified JavaScript syntax, focused Chromium preference/query/status flow, and `git diff --check`; 50k catalog performance remains covered by catalog paging and needs a dedicated large-fixture measurement before claiming that criterion.
- Published in integration commit `243829061138566e0b0f499e225ac44fab676fdc`; `git ls-remote origin refs/heads/main` confirmed the same hash. Focused Chromium regression and Library content lint passed on main.

- CHR-275 follow-up: published interrupted-stroke cleanup in `51bacef4` (feature commit `b51f55bb`); clears held erase/cursor state on blur, visibility changes, paint-mode exit and pointer cancellation. Modifier rebinding remains open because the shortcut registry lacks modifier-only hold actions; Chromium run remains unavailable.
- CHR-250: published the source-derived format and profile inventory in `d0f2ea9c`; `git ls-remote origin refs/heads/main` confirmed publication. `npm run lint:formats` passes; camera sample decoding remains explicitly unknown, and focused Rust decoder-table execution is blocked by missing Windows build assets/locked Cargo artifacts.

## 2026-10-06 — CHR-205 verified catalog snapshot primitive

- Added a versioned catalog snapshot directory using rusqlite's SQLite Online Backup API, with manifest version/schema/photo count, BLAKE3 checksum, integrity and foreign-key verification, staging, and atomic same-parent publication.
- Scope explicitly excludes originals and regenerated caches; this is catalog-only and does not capture sidecars, preferences, other stores, or implement restore/activation. Files: `desktop/src-tauri/src/catalog_backup.rs`, `desktop/src-tauri/src/main.rs`, `desktop/src-tauri/Cargo.toml`.
- Added focused WAL snapshot, verification, destination-collision, and corruption tests (`cargo test --manifest-path desktop/src-tauri/Cargo.toml --bin chromasmith catalog_backup::tests`: 2 passed). Lightroom's documented catalog-only backup policy and SQLite's official online backup API inform the design; full backup/restore acceptance remains outstanding.
- CHR-205 snapshot primitive integrated as `234080d5`; feature commit `1e53e1c6` remains task-scoped. The branch's focused tests passed 2/2; on the integrated checkout, rerun was blocked by the existing Windows `onig_sys` C toolchain build failure. Focused `rustfmt --check desktop/src-tauri/src/catalog_backup.rs` and `git diff --check` pass.
- Remote verification hashes: CHR-275 and CHR-250 are contained in `origin/main` commit `21a11eea030847bae332199df431f22d666a765b`; CHR-205 is contained in `origin/main` commit `7515a979fa1aed05037410bd30ec454c1f44189a`.
- CHR-268 Survey slice published in integration commit `ffd7a9d7d04b8ce2f6bc57403a48a7b75af68d8a` after rebasing over concurrent People/Pets commits; focused Survey browser regression, source/test syntax, Library content lint, and whitespace checks pass on the integrated tree. `git ls-remote origin refs/heads/main` confirmed the same hash.
### 2026-10-06 — CHR-208 saved import metadata recipes (first slice)
- Added named local recipes for the existing folder/name/sequence options plus creator, copyright, caption, job/project ID, and keywords. Ingest applies only non-empty IPTC/XMP fields, merges recipe keywords with the copied sidecar, preserves unknown XMP, and carries matching sidecars into both the primary and optional second copy; duplicate skipping and selected-file filtering remain in the same ingest path.
- Updated `desktop/library-ui.js`, `desktop/src-tauri/src/ingest.rs`, `desktop/src-tauri/src/library.rs`, and added `test/import_recipes.mjs`; Rust fixture coverage checks escaped fields, existing keywords, an unknown Camera Raw field, the second copy, and duplicate skipping.
- Verified `node --check desktop/library-ui.js`, `node test/import_recipes.mjs`, and `cargo test import_recipe_metadata_merges_xmp_and_keeps_duplicate_and_backup_rules`. Follows Lightroom's Apply During Import metadata-preset pattern and Photo Mechanic's optional IPTC ingest template ([Lightroom](https://helpx.adobe.com/in/lightroom-classic/desktop/import-photos/photo-video-import-options.html), [Photo Mechanic](https://camerabits.freshdesk.com/support/solutions/articles/48000207409-ingesting-photos)); Job ID maps to IPTC Core's `photoshop:TransmissionReference` ([IPTC](https://www.iptc.org/std/photometadata/specification/IPTC-PhotoMetadata-2023.1.html)). Remaining CHR-208 work: starting editor-recipe application, a metadata/naming preflight summary, selectable location export policy, and mixed-format export round-trip validation.
- CHR-208 integrated as `26d7d60e`; focused recipe browser regression, Library content lint, JavaScript checks, whitespace checks, and the integrated Rust ingest regression (1/1) pass. Remote verification: `origin/main` at `26d7d60eb3eb3f3215ef34bffa2ebec69ebeeeff` contains feature commit `c15a2e72`. Rust `cargo fmt --check` remains noisy from pre-existing formatting differences across the touched Rust files; no broad reformat was applied.

## 2026-10-06 — CHR-265 Compact and Comfortable density (first slice)
- Added token-source semantic gaps for Comfortable (8px control stack / 20px panel sections) and Compact (4px / 12px), regenerated HTML tokens, and wired a persisted shared Appearance choice into Editor spacing plus Library filter/sidebar spacing. Compact retains a 28px minimum Library tree target. Capture One's documented “Icons Only (Compact)” tool-tab option informed the compact-versus-comfortable choice; values remain app tokens rather than copied product measurements.
- Files: design/tokens.json, tools/scripts/token-layout.json, generated chromasmith-22.html, desktop/library-ui.js, test/editor_density_check.mjs. Focused browser density/persistence test, token gates, JS syntax, and whitespace checks pass. Comfortable was selected as default after reviewing same-size two-mode screenshots of the Editor Look panel only.
- Gate status: npm run editor:gates has the same 10 baseline failures after changes (inventory, responsive, wireframe-diff, token-check, icon-check, motion-token-check, hover-focus-matrix, surface-coverage, components-check, catalog-visual); forced-colors check passes. UI audit findings observed: MENU 2→0, TAP 5→1, CONTRAST remains 1, PARITY 5→0 (count change is recorded without attributing unrelated categories to spacing edits). Library flows pass; responsive QA reports 5 search-floor/export-clip findings. Remaining: all-panel screenshots attached to Linear, full theme × density × breakpoint coverage, and complete Library side-panel rollout/review.
- Publication verification: CHR-265 feature commit `f3b4b1c1b7da3373d18e22596c4c40aee0fea39f` is contained in `origin/main` at `64c7e09706fd38276f74d0f364724f923c31a65e`; `git ls-remote origin refs/heads/main` matched after push. Integrated token gates, Library flows, JS syntax, and whitespace checks pass. Integrated browser runs could not launch because this checkout lacks the Playwright Chromium executable; the named feature worktree's focused browser test passed. HTML validation helper invocation was unavailable at the attempted path.
## 2026-10-06 — CHR-209 desktop install and release foundations
- Added streamed SHA-256 checksum sidecars to the macOS DMG and Windows x64 installer artifacts; release uploads publish both files and GitHub-generated change notes accompany the platform installation guidance.
- Added a desktop install, manual-update, local-model disk-space, checksum, and recovery guide; linked it from the Windows and Mac download rows and removed the unmeasured installer-size claim. Files: .github/workflows/desktop-release.yml, README.md, docs/desktop-install-and-update.md, tools/scripts/write-sha256.mjs.
- Verified helper syntax and checksum output against Windows Get-FileHash, parsed the release workflow YAML, and passed git diff --check. Signing/notarization, Apple Silicon-native packaging, in-app updates, clean-machine upgrade fixtures, and exact installed-size measurements remain incomplete pending credentials and native validation.

### 2026-10-07 — CHR-209 checksum regression
- Added `test/write_sha256.mjs` to verify the release checksum helper against Node's SHA-256 implementation for binary data and an artifact filename containing spaces, plus its missing-argument exit code.
- Verification: `node --check test/write_sha256.mjs`, `node test/write_sha256.mjs`, and `node --check tools/scripts/write-sha256.mjs` pass. Native signing/notarization, Apple Silicon packaging, and clean-machine upgrade validation remain blocked by signing credentials and machine access.
- Publication verified: integration `8b654808b2776d2fa399ed489fbbfe244d1a8863` is contained in freshly fetched `origin/main`; `git ls-remote` matched and the shipped `test/write_sha256.mjs` contains the binary/filename-with-spaces case. CHR-209 remains In Progress.
- Publication verification: feature commit `02e7f87a0e28085db8c3d60c15cf18694f648a2b` is contained in `origin/main` at `19da0f7e8c987374fc649e015e6dc39b090aa3f9`; `git ls-remote origin refs/heads/main` matched after push. Publication record is committed separately after verification; Linear remains In Review for signing, native packaging, auto-update, and clean-machine upgrade validation.
### 2026-10-06 — CHR-195 actionable first edit
- Replaced the passive welcome tour with actions for opening a local photo, browsing the existing desktop Gallery, and loading the bundled sample. The guide advances on successful photo load, applied look, visible original compare, and successful export; it is skippable/replayable, describes Google Photos as optional, and exposes advanced tools by explicit choice instead of export.
- Reused the existing picker, Gallery empty-state folder action, and export reveal pill; followed digiKam’s credited first-run welcome-image pattern ([source](https://www.digikam.org/contribute/splashscreens/)). Kept the sample credit (“Photo by Tareq Ameer”) visible and documented that the bundled WebP has no separate image-license metadata; no broader license is claimed. Files: `chromasmith-22.html`, `docs/onboarding-sample.md`, `test/onboarding_first_edit.mjs`.
- Focused Playwright onboarding coverage passes for open/folder/sample routes, edit-step progression, advanced-tab visibility, export reveal, sample-source immutability, and dark/light laptop dialog fit. `npm run editor:fast-check`, `node --check test/onboarding_first_edit.mjs`, and `git diff --check` pass. Native Tauri picker/export reveal remain unverified in this browser harness; broader first-run native/profile validation remains open.
- Publication verification: CHR-195 feature commit `210d85d782e5bd1c0be325e13756c15a1e500996` is contained in `origin/main` at `5084e9ef0b8b564cc070ceebc73d60a33b5a9f98`; `git ls-remote origin refs/heads/main` matched after push. Integrated JS syntax and whitespace checks pass; browser/Editor fast checks could not launch because the clean integration checkout lacks Playwright Chromium (the feature-worktree focused tests passed).

## 2026-10-06 — CHR-269 face close-up review (bounded slice)
- Added a dedicated single-photo Faces close-ups contact sheet in the Library, reusing the existing catalog face boxes and cached 360px face crops; the existing People editor retains its stack-wide tagging behavior. The new panel is manual review only and explicitly says eye openness and face sharpness are not scored.
- Files: `desktop/library-ui.js`, `test/library_assisted_culling.mjs`. The focused browser regression verifies every mock face appears, the photo query is scoped with `stack:false`, and the People editor still uses `stack:true`.
- Focused Playwright regression, `node --check desktop/library-ui.js`, `npm run lint:library-content`, `node test/library_flows.mjs`, and `git diff --check` pass. Product patterns reviewed in [RapidRAW's culling documentation](https://www.getrapidraw.com/docs/interface/library-view) and [Adobe's Lightroom Classic release notes](https://helpx.adobe.com/ie/lightroom-classic/desktop/introduction-to-lightroom-classic/release-notes.html); no RapidRAW source code was copied (its repository is AGPL-3.0). Closed-eye/expression inference, blur-quality validation, culling ranking, durable jobs, labeled precision/recall, and bulk confirmation remain incomplete pending suitable model/data and broader work.
- Publication verification: CHR-269 feature commit `7527d254abdd18f421ca671ac00a13aba54a6da7` is contained in `origin/main` at `fbbb8af83179d00f233541b0927abced5da54d59`; `git ls-remote origin refs/heads/main` matched after push. Integrated Library syntax/content lint and whitespace checks pass; the feature worktree's face-panel and four Library flow browser regressions pass. Integrated browser rerun was unavailable because the clean checkout lacks Playwright Chromium.
## 2026-10-06 — CHR-246 Heal/Clone determinism (first slice)
- Preserved a Feather value of 0 in new retouch recipes and render it as a crisp circular spot mask; preview and export continue through the same `healApply` → `geomCanvas` path.
- Resolve automatic donor sampling into the existing normalized per-spot source fields on first render, so preview-size changes and export reuse the same location. Used GIMP's documented source/destination Heal model and darktable's per-shape opacity/retouch conventions as behavior references ([GIMP Heal](https://developer.gimp.org/api/3.0/libgimp/func.heal.html), [darktable retouch](https://github.com/darktable-org/dtdocs/blob/master/content/module-reference/processing-modules/retouch.md)). Files: `chromasmith-22.html`, `test/heal_recipe_regression.mjs`.
- Focused browser regression verifies zero Feather, hard-edge cloning, normalized donor locking across raster sizes, recipe snapshot and session serialization; existing heal quality and undo/redo/geometry probes pass. Editor HTML validity and `git diff --check` pass. Snapshot-list browser gate could not run because this fresh worktree has no generated `desktop/dist/index.html`; AI inpainting, editable operation lists/handles, brush-drawn spots, reviewed sensor-dust sync, and 100% real-image acceptance remain open.
- Publication verification: CHR-246 feature commit `2b722ab8fbe045649be9948b21f09c090281af2a` is contained in `origin/main` at `70108b9a61d14dc056ad0c810b326a05b43fbc3f`; `git ls-remote origin refs/heads/main` matched after push. Integrated HTML validity, test syntax, and whitespace checks pass; focused Playwright rerun could not launch because the clean checkout lacks Chromium (feature-worktree regression passed).
## 2026-10-06 — CHR-263 inpainting model decision (research slice)
- Recorded a provisional hold on remote generation, bundling/distributing models, and in-app generative inpainting until a prompt-capable artifact, locality/privacy, hardware/storage, and candidate-persistence contract are reviewed.
- Added sourced distinctions between erase and diffusion model families, a re-entry checklist, and a non-legal-summary note in `docs/ai-inpainting-model-decision.md` and `LICENSES-MODELS.md`.
- Verification: reviewed all six cited primary project/model pages and ran `git diff --check`; model selection, legal review, implementation, and product acceptance remain open.
- Publication verification: CHR-263 documentation commits `982fbee8ea88eae32d1a28dbac471411ad989708` and `985b28a076fcc51adc160174126c8767878cccfe` are contained in `origin/main` at `e47520ba0943ddc35424bfac0fda64094e65faa6`; `git ls-remote origin refs/heads/main` matched after push. No model weights or runtime code were added.

## 2026-10-06 — CHR-234 live preview during still export
- Routed still and tiled exports through a dedicated second `FXR`, snapshotting look/print/HSL/curve/stock textures and each photo's depth map and masks before export yields. Live edits now repaint the main preview; video retains the main renderer with a video-only texture update lock. Files: `chromasmith-22.html`, `test/export_live_preview.mjs`.
- `npm run export:test` passed 30 fixture/recipe renders; decoded pixel comparisons match all 18 available export goldens. The focused tiled race regression passes: preview pixels changed during the export while export pixels stayed identical. `node --check test/export_live_preview.mjs` and `git diff --check` pass.
- `npm run video:test` passes video demux/seek/export checks but its documented photo byte-stream assertion still differs from the golden (5531 vs 5365 bytes); decoded 512×384 pixels are identical. Real WKWebView repeated-export memory and WebGL-context testing remains outstanding.
- Publication verification: CHR-234 feature commit `9ff46b5f4d0de4f6dbf6c9656ebaa3eaf194a520` is contained in `origin/main` at `d2fb6a5f1a4947fa90191f9942da637653030af0`; `git ls-remote origin refs/heads/main` matched after push. Integrated HTML validity, syntax, and whitespace checks pass; integrated browser launch is unavailable because Chromium is absent from the clean checkout (feature-worktree render/race checks passed).

## 2026-10-06 — CHR-204 rule-based smart albums (bounded first slice)
- Added separate named smart albums backed by a versioned, allow-listed rule AST and explicit catalog-root scope. All/Any grouping supports indexed rating, edited, favorite, capture year, camera, and media kind; fields/operators compile from enums and all values/root IDs bind as SQLite parameters. Live catalog queries apply saved rules, while album rows explain sources/rules and refresh matching counts.
- Files: `desktop/library-ui.js`, `desktop/src-tauri/src/catalog.rs`, `desktop/src-tauri/src/main.rs`, `desktop/src-tauri/src/smart_albums.rs`, `test/library_smart_albums.mjs`. Pattern informed by Lightroom Smart Collections' All/Any matching and automatic catalog membership, plus PhotoPrism's composable filters. Exported state is excluded because current export history is not an indexed photo fact.
- Verified focused Rust tests (2 passed), smart-album Playwright harness, `node --check desktop/library-ui.js`, `npm run lint:library-content`, `rustfmt --check` for the new module, and `git diff --check`. `npm run editor:gates` stalled retrying the existing `editor:wireframe-diff` E7 setup and was stopped. This slice does not yet author arbitrary nested groups in the UI, offer an export-state rule, or complete every source-scope/automatic-refresh scenario in the native app.
- Publication verification: CHR-204 feature commit `cc3066664564d44002fc1a8ad6b321a871dc837f` is contained in `origin/main` at `80e23735a8c23574b94d40a2008ff597d28326ff`; `git ls-remote origin refs/heads/main` matched after push. Integrated JS syntax, Library content lint, focused-module rustfmt, and whitespace checks pass. Integrated Playwright could not start (Chromium missing). The crate-wide `cargo fmt --check` reports extensive pre-existing formatting differences across unrelated files; the new module itself passes rustfmt. Focused feature-worktree browser and 2 Rust unit tests passed.
## 2026-10-06 — CHR-181 second-display photo window (bounded slice)
- Added a display-only Tauri window for the selected still photo, positioned on the next monitor using Tauri's monitor and logical-pixel APIs. It receives independent renderer output as the photo/recipe changes; its own capability grants only event listen/emit and close. Files: `chromasmith-22.html`, `desktop/desktop-native.js`, `desktop/second-display.html`, `desktop/second-display.js`, `desktop/src-tauri/capabilities/second-display.json`, `tools/scripts/build-desktop.mjs`, `test/second_display_receiver.mjs`, `package.json`.
- Reused CHR-234's snapshot-copy `FXR` pattern in a dedicated display renderer, with a 16-megapixel output ceiling and bounded preview refresh. `npm run second-display:test`, JS syntax checks, desktop staging, and `git diff --check` pass.
- Multi-monitor/DPI placement, detached-monitor recovery, selection/close lifecycle on native platforms, full-size performance, and a second-window grid remain unverified or out of this first slice; issue remains In Review for user validation.
- Publication verification: CHR-181 feature commit `a9b3cb59063decb448b4499a7afc38c7e5ad6a94` is contained in `origin/main` at `dbf870c4a6b3d3ee85988a11481c23c4e9612726`; `git ls-remote origin refs/heads/main` matched after push. Integrated second-display receiver tests, JS syntax, HTML validity, and whitespace checks pass. Feature-side desktop staging passed. Native multi-monitor/DPI/disconnect behavior remains unverified.

### CHR-244 — panorama 3+ feasibility slice (2026-10-06)

- Preserved the existing two-photo similarity panorama and added a regression test that 3-photo requests fail before decode; no multi-frame support is claimed.
- Repo finding: `desktop/src-tauri/Cargo.toml` has no OpenCV dependency/runtime integration. Upstream reference: [OpenCV detailed stitching sample](https://docs.opencv.org/4.10.0/d9/dd8/samples_2cpp_2stitching_detailed_8cpp-example.html) documents feature matching/camera estimation, bundle adjustment, warping, exposure compensation, seam finding, and blending. Evaluate this established route before implementing an N-way stitcher.
- License finding: [OpenCV license](https://opencv.org/license/) states 4.5+ is Apache-2.0 and 4.4 or older is BSD-3-Clause. Future adoption must pin/audit version and include notices. Remaining CHR-244 acceptance is unimplemented: 3–20 photos, projections, boundary warp/fill, deghosting, high-bit-depth RAW, cancellable preview/job, catalog stacking, and real/synthetic validation.
- Verification: `git diff --check` passes. The focused Rust test could not run because `onig_sys` needs a native C compiler and `cl.exe` is not on PATH in this environment; existing two-photo Rust panorama coverage is also unexecuted here.
- Publication verification: CHR-244 feature commit `ba9f03767a288386e786444caeabdf1ca511b4fa` is contained in `origin/main` at `785b5541ee8f302734166d7a2da4170de788160c`; `git ls-remote origin refs/heads/main` matched after push. Integrated `git diff --check` passes. The focused Cargo test remains unverified because dependency compilation exhausted disk; the fresh worktree's generated `target` was removed.
- Publication verification: CHR-206 feature commit `27582ca38b092208e8d5f864f2a87e4880288d0d` is contained in `origin/main` at `ba076af6d4384ad0459aba066090ef22e1a621dc`; `git ls-remote origin refs/heads/main` matched after push. Integrated `git diff --check` passes. This is a docs/guardrails slice only; no relink command or runtime behavior was implemented.
## 2026-10-06 — CHR-222 paired colour sampling (first slice)

- Added source-then-reference point capture to Color Copy's live preview, storing 5×5 averaged swatches and normalized image coordinates for the currently loaded photo pair. Pairs can be removed individually or cleared; changing either image starts a fresh pair set. Files: `chromasmith-22.html`, `test/color_match_point_pairs.mjs`.
- Preserved the existing per-channel histogram/CDF LUT byte-for-byte: point pairs are visibly marked as session capture only until their influence on the LUT is implemented and validated. darktable documents its LUT control points as Lab-space source/target nodes with spline interpolation, while its area mapping targets Lch/chromatic adaptation; neither provides a drop-in RGB point-pair interpolator for this app's current LUT pipeline. References: https://darktable-org.github.io/dtdocs/en/module-reference/processing-modules/color-look-up-table/ and https://docs.darktable.org/usermanual/4.6/en/module-reference/processing-modules/color-calibration/.
- Verification: `node test/color_match_point_pairs.mjs`, `node test/editor_html_validity_check.mjs`, `node --check test/color_match_point_pairs.mjs`, and `git diff --check` pass. Remaining CHR-222 work: select and validate sparse paired-point interpolation, apply it consistently to preview and LUT/XMP outputs, and add quality/outlier fixtures.
- Publication verification: CHR-222 feature commit `8b38c1029118eed0111aa95c62588fb8bcbae698` is contained in `origin/main` at `2f0705096693e23d3ea539c918a4c3a10250dcc7`; `git ls-remote origin refs/heads/main` matched after push. Integrated paired-sampling test, HTML validity, test syntax, and whitespace checks pass. Remaining preview/LUT/XMP integration and sparse-point math are not implemented.

## 2026-10-06 — CHR-270 comparison divider (bounded interaction slice)
- Reused the existing split renderer and source picker while adding vertical/horizontal divider direction, pointer-captured dragging, orientation-aware keyboard nudges (including Shift, Home, and End), and double-click recentering. Divider presentation state remains outside `getUISnapshot()` and recipe persistence.
- Files: `chromasmith-22.html`, `test/before_after_divider.mjs`. Behavior follows Lightroom Classic's synchronized Before/After split views ([Adobe Develop module tools](https://helpx.adobe.com/lightroom-classic/desktop/process-and-develop-photos/develop-module-tools.html)) and the requested movable divider pattern ([Adobe community idea](https://community.adobe.com/t5/lightroom-classic-ideas/p-split-screen-divider-with-movement-capabilities-for-comparing-before-and-after/idi-p/13445538)).
- `node --check test/before_after_divider.mjs`, `node test/editor_html_validity_check.mjs`, the Playwright divider regression against the installed Chrome executable, and `git diff --check` pass. Browser coverage verifies keyboard movement, limits, recentering, orientation, split clipping and recipe isolation. Theme/1:1 behavior, before-slider values, previous-step hold, and export parity remain outside this bounded slice.

### 2026-10-06 — CHR-279 crop-grid cycle shortcut
- Added a remappable `Shift+G` action to the shared shortcut editor that cycles the existing thirds, 4×4, 9×9, golden-ratio, and off crop-grid modes. Cycling updates the current crop control and saved preference; the grid remains a view overlay and does not enter the edit recipe or export renderer. The existing `O` mask-overlay cycle was already registered, so this change preserves it without duplicating the binding.
- Verification: `node test/chr279_crop_grid_cycle.mjs`, `node test/shortcut_registry.mjs`, `node --check test/chr279_crop_grid_cycle.mjs`, and `git diff --check` passed. This bounded slice covers cycling the currently implemented grid modes; spiral, diagonals, centre-cross, and custom-grid geometry remain outside it. Files: `chromasmith-22.html`, `test/chr279_crop_grid_cycle.mjs`, `DEVLOG.md`.
- Replicated the crop-grid cycling interaction pattern documented by [Adobe Lightroom Classic](https://helpx.adobe.com/fi/lightroom-classic/desktop/introduction-to-lightroom-classic/keyboard-shortcuts.html); chose `Shift+G` here because this app already assigns `O` to mask-overlay cycling.
## 2026-10-06 — CHR-188 native drag-out foundation (bounded slice)
- Added CrabNebula's Tauri v2 file-drag plugin registration, Rust/JS dependencies, lock entries, and the narrow `drag:default` capability. This exposes the established OS file-drag API for a caller that already has a closed local export; it does not invent a drag protocol or start an export itself.
- Files: `desktop/src-tauri/Cargo.toml`, `desktop/src-tauri/Cargo.lock`, `desktop/src-tauri/src/main.rs`, `desktop/src-tauri/capabilities/default.json`, `desktop/package.json`, `desktop/package-lock.json`, `docs/native-drag-out.md`, `test/native_drag_plugin_contract.mjs`. Research compares the plugin with macOS-only `tauri-plugin-dragout`; exporter snapshot/render, gesture wiring, temporary-file retention, and CHR-201 result/error reporting remain for follow-on implementation.
- Verified `cargo metadata` lock resolution and `node --test test/native_drag_plugin_contract.mjs`, `node --check test/native_drag_plugin_contract.mjs`, and `git diff --check`. Full desktop compilation and Finder/Mail/Messages validation were not run: the current host is Windows and the parent task asked to avoid large builds while C: space is low.
## 2026-10-06 — Backlog publication verification

- CHR-173 export soft-proof preview (`ccb0730dbc63345b0973d6bf4377af35500b2471`), CHR-176 watched-file stability foundation (`32c7b7d466437f69a269801926bafe0b94096b8e`), and CHR-264 slider target/precision (`7aa3cf0fc014276fdf7f2a23c86ca6b9b93fcf89`) are integrated on `origin/main` at their respective verified code commits `9bb2bd006d5b7feb971452995a665594ece58660`, `9bb2bd006d5b7feb971452995a665594ece58660`, and `40b0d796c340a360ae986df17f97dfdf102f2caf`. Each remote hash was checked with fetch and `git ls-remote`; focused export preview/slider checks and Rust parsing/whitespace checks passed, with outstanding platform/performance/acceptance limits recorded on each Linear issue.
- CHR-270 divider behavior from feature commit `cac90ab2604c91f79db190681d3f38563bc94dba` is already published through equivalent commit `87759845f5650f68ceb069c8116324b78ce56deb`; the equivalent commit is an ancestor of fetched `origin/main`. The browser harness follow-up on `codex/chr270-before-after` commit `822723598d966a3a92f8c36bf6702198661c0901` now uses an existing Playwright module and installed Chrome. Its regression passes against the current integration checkout; broader comparison baselines remain in Linear.
- CHR-279 crop-grid shortcut (`f1b1aa5ea06d521ee54b4c5d232260a93027d2ec`) is integrated at `ff9322ccaf58c1db832ec2a6724d4124789aee69`; crop-grid, shortcut-registry, editor HTML validity, and whitespace checks passed. CHR-188 native drag plugin foundation (`cdfbdb5f2051acdbd90f63cd2263ee3c39e3bd10`) is integrated at `5ff959fa8f4c4aba6888eee50a975339475da127`; plugin contract, JS syntax, Rust parsing, and whitespace checks passed, while native receivers and app compilation remain unverified. All listed code commits were confirmed at `refs/heads/main` after push; remaining acceptance limitations are on their Linear issues.
- CHR-240 ICC integration architecture (`b9e121e6453f029432c8c603a0eb4b9616b55512`) is integrated at `beb72c69093fcc40c8dbdd61b047684848f00d68`; `git diff --check` passed and fetched `origin/main` plus `git ls-remote` matched after push. The note chooses a sourced LittleCMS path, flags the source-profile metadata hazard, and explicitly leaves pixel conversion and proof UI unimplemented.
- CHR-239 static-gallery builder (`cd8ec4c152dee66617698856873ddeeef27de522`) is integrated at `bd0ca9067e44e8cc1ddf53f175398eb7c21e93ed`; focused gallery-builder, JS syntax, and whitespace checks passed, and fetched `origin/main` plus `git ls-remote` matched after push. Library wiring, graded-photo export, presets, incremental updates, and FTP/SFTP remain open.
- CHR-259 Point Color smoothness (`961235fe259ea186aaff81a7a354d09da9b4af4a`) is integrated at `f86ea87a51380ffda52bf7088f93e887c5e9c670`; legacy-parity/falloff tests, editor HTML validity, control-unit labels, JS syntax, and whitespace checks passed. The ticket's multi-range editor, skin-tone tab, mask/layer support, and reference-shot parity remain open.
- CHR-248 manual geometry control grouping (`6c62ffa5f0c660c9251e8d26d024630d14e76a35`) is integrated at `2ff83cf3796a1a49571aabf432c72bfdf7d6e6b0`; the focused browser placement/recipe-handoff test, HTML validity, JS syntax, and whitespace checks passed. This does not claim pixel/chart accuracy; remaining geometry, Upright, lens and CA criteria remain on the Linear issue.
- CHR-258 pixel-layer architecture note (`da79edcccc4c6f70af534cf6246543aaba08d057`) is integrated at `956e7a5c97669ddf1b78618c689ebafc061264a4`; documentation whitespace and editor HTML validity checks passed. The export harness could not launch without Chromium, and no renderer or shader code changed. Full layer executor and performance requirements remain open.
- CHR-260 X-Trans Markesteijn backend (`f4b752c7c5dda583c38740dbdec9d8db48f44f2d`) is integrated at `d864c45ea31ffee849f1ddbaac1866e154bc746a`; Rust parser/whitespace checks and the direct exact-crate 64×64 harness for both methods passed. Full Cargo unit tests remain blocked by `onig_sys` LNK1114; UI/recipe selection and pixel-shift merge remain unimplemented.

## 2026-10-06 — CHR-258 pixel layers (architecture/test foundation)
- Inspected the existing eight-slot `FXR` mask shader, packed raster textures, mask snapshot/history path, global `getFXParams()` recipe and shared preview/tiled export renderer. Recorded why this fused local-mask pass is not a stack of independently scoped recipes, identified the schema/migration/render-graph boundary, and outlined migration, state, parity, compositing and 45 MP performance gates. No app or shader behavior changed.
- Added `docs/pixel-layers-architecture.md`. Product interaction was compared with Capture One's official layer/opacity/type documentation; open-source architecture references are Krita's non-destructive layer/filter-mask stack and darktable's ordered pixel pipeline/raster blend masks. Capture One documents up to 16 layers, which conflicts with CHR-258's literal “unlimited” criterion and needs a product decision.
- Remote `origin/main` was verified as `8d4dec91c2bd20669476d609ef0fa228b6e2409c`; branch `codex/chr258-pixel-layers` starts there in `.worktrees/chr258-pixel-layers`. Baseline `node test/export_harness.mjs` could not launch because this worktree has no Playwright Chromium executable. No browser download was made. Full acceptance (layer schema/UI, executor, legacy migration, edit operations, preview/export parity and 45 MP benchmark) remains open.

## 2026-10-06 — CHR-240 ICC integration architecture (research slice)
- Recorded a LittleCMS 2 + `lcms2` Rust binding decision, identified the browser TIFF/DCP/render/export seams, and documented the JPEG APP2 / PNG iCCP source-profile retention hazard plus required profile-metadata tests. No app code, native dependency, bundled profiles, or large build was added.
- Files: `docs/icc-color-management-architecture.md`, `DEVLOG.md`. Sources: [lcms2 crate](https://docs.rs/lcms2/latest/lcms2/), [Profile API](https://docs.rs/lcms2/latest/lcms2/struct.Profile.html), [Transform API](https://docs.rs/lcms2/latest/lcms2/struct.Transform.html), [crate metadata](https://docs.rs/crate/lcms2/latest), [LittleCMS API manual](https://www.littlecms.com/LittleCMS2.16%20API.pdf). Remaining CHR-240 acceptance includes platform build/link/package validation, source ICC conversion, correctly tagged JPEG/PNG exports, actual LittleCMS soft proof/gamut checking, and preview/export/performance validation.

## 2026-10-06 — CHR-239 static gallery builder (first slice)
- Added a dependency-free HTML builder for grid, filmstrip, and minimal static galleries from caller-provided relative image assets. The generated page includes responsive styles, optional site/collection/contact text, captions, and an accessible native-dialog photo viewer; gallery text is escaped and asset paths reject absolute paths, traversal, and URL schemes.
- Files: `desktop/static-gallery.mjs`, `test/static_gallery_builder.mjs`, `DEVLOG.md`. Follows Lightroom's local HTML-plus-image gallery output pattern ([Adobe: creating web galleries](https://helpx.adobe.com/lightroom-classic/desktop/web-galleries/creating-web-galleries-basic-workflow.html)); uses browser-native dialog behavior ([MDN: dialog element](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Elements/dialog)).
- `node test/static_gallery_builder.mjs`, syntax checks for the builder and test, and `git diff --check` pass. Remaining: Library selection/UI, sharing the generated document with the in-app preview and folder writer, graded/resized assets, full settings/watermark/metadata, persisted presets, incremental re-export/stale-file review, file-system/static-host smoke tests, and FTP/SFTP presets.

## 2026-10-06 — CHR-259 Advanced Color Editor (smoothness slice)
- Added a Smoothness control to the existing Point Color tool. It reshapes the current CPU LUT selection falloff while keeping the picked-color center and range boundary fixed; the default 50 reproduces the prior weighting exactly, including older saved point records that omit the field. Files: `chromasmith-22.html`, `test/point_color_smoothness.mjs`.
- Follows Capture One's documented selected-color transition control and darktable's established image-picker-to-color-band interaction ([Capture One Color Editor overview](https://support.captureone.com/hc/en-us/articles/360002601358-The-Color-Editor-overview), [darktable Color Equalizer manual](https://docs.darktable.org/usermanual/development/en/module-reference/processing-modules/color-equalizer/)). This extends the shared existing point-color operator; no parallel grading pipeline or shader stage was added.
- Verified `node test/point_color_smoothness.mjs`, `node test/editor_html_validity_check.mjs`, `node test/control_unit_labels.mjs`, `node --check test/point_color_smoothness.mjs`, and `git diff --check`. Remaining CHR-259 work includes Advanced/Basic views, independent hue/saturation/lightness selection bounds and mask preview, named/enabled/copyable per-photo ranges, Skin Tone uniformity UI, masks/layers, and reference-shot/posterization parity validation.

## 2026-10-06 — CHR-248 manual perspective controls (readiness slice)
- Moved the existing Vertical, Horizontal, Rotate, and Scale perspective controls into the editor's Transform panel and renamed its section label. Existing slider IDs/handlers and recipe mapping are preserved; preview and export continue to use the same renderer path.
- Files: `chromasmith-22.html`, `test/geometry_controls.mjs`, `DEVLOG.md`. Control grouping follows Adobe Lightroom Classic's documented Transform panel and slider set: [Adobe Upright perspective correction](https://helpx.adobe.com/lightroom-classic/desktop/process-and-develop-photos/guided-upright-perspective-correction.html).
- `node test/geometry_controls.mjs` (local browser; passed), `node test/editor_html_validity_check.mjs`, `node --check test/geometry_controls.mjs`, and `git diff --check` pass. This is a bounded UI/recipe readiness slice: Aspect/X/Y offset and Constrain Crop are absent; Auto/Level/Vertical/Full Upright solvers, Guided guides, cross-platform lens profiles/manual distortion-vignette/CA/defringe, and chart round-trip accuracy remain unimplemented and unverified. No shader or uniform was changed.
## 2026-10-06 — CHR-260 X-Trans demosaic backend slice

- Exposed the already-locked `demosaic` 0.3.0 crate's X-Trans Markesteijn 1-pass and 3-pass methods through the native `demosaicAlgo` decoder parameter. The bridge now maps rawler's concrete 6×6 CFA color indices; Bayer AHD/VNG/MHC and default rawler PPG remain as before. Added native unit tests for allowed/unsupported method names, CFA mapping, and finite 64×64 output for both Markesteijn methods (the pinned implementation rejects inputs smaller than 64×64). Files: `desktop/src-tauri/src/raw_decode.rs`, `desktop/src-tauri/src/main.rs`.
- Feasibility references: [RawPedia's demosaicing guide](https://rawpedia.rawtherapee.com/Demosaicing) documents Markesteijn as the X-Trans 3-pass method and separate Bayer/X-Trans choices; [the pinned crate upstream](https://github.com/naorunaoru/demosaic) provides Markesteijn 1/3-pass and [MIT OR Apache-2.0 licensing](https://github.com/naorunaoru/demosaic/blob/main/Cargo.toml). RawPedia describes pixel shift as a multi-frame merge with motion masking, while this app's current rawler bridge decodes one CFA buffer; 4/16-frame alignment/merge is therefore not included. AMaZE/RCD/DCB/LMMSE/VNG4, false-color iteration controls, per-sensor defaults, preview UI, recipe choice controls, cancellation/performance budgets, and Siemens-star/real-sample image comparisons remain open.
- Verification: `git diff --check` and `rustfmt --emit stdout` parser checks pass. A temporary direct-`rustc` harness against the exact cached `demosaic` 0.3.0 source passed for both methods at 64×64; temporary files were removed. The three app unit tests were not executed because running the Tauri crate test would rebuild native dependencies; recent focused builds in this repository failed in Windows `onig_sys` linking before the crate compiled. No Cargo build/cache was created for this slice. CHR-260 remains In Progress; full acceptance is not claimed.

## 2026-10-06 — CHR-251 Lightroom XMP preset preview slice
- Added read-only Camera Raw XMP preset parsing and an explicit per-property mapped/approximated/unsupported report. The existing Style import flow can preview the report and save the supported slider subset as a Style only after confirmation; unsupported properties are listed. Legacy `.lrtemplate` files are recognized and refused without evaluation in this slice.
- Files: `desktop/src-tauri/src/lightroom_preset_import.rs`, `desktop/src-tauri/src/main.rs`, `desktop/src-tauri/Cargo.toml`, `desktop/src-tauri/Cargo.lock`, `chromasmith-22.html`, `DEVLOG.md`. Mapping reference: [Adobe Camera Raw namespace](https://github.com/adobe/xmp-docs/blob/master/XMPNamespaces/crs.md); XMP/RDF format reference: [Adobe XMP specifications](https://developer.adobe.com/xmp/docs/xmp-specifications/); parser choice: pure-Rust [`roxmltree`](https://crates.io/crates/roxmltree), already present in the lockfile, instead of Adobe's C++ SDK bridge. Related open-source preset handling research: [Lightroom Preset Extractor](https://github.com/cdomdo/lr-preset-extractor).
- Verification: `cargo metadata --no-deps --locked --offline`, `rustfmt --check` on the new module, and `git diff --check` pass. Added focused Rust unit cases for common mapped fields, alternate namespace prefixes, unsupported curve/WB properties, malformed XML, and the size cap; they were not executed to avoid a native build/cache while C: space is constrained. No full Lightroom fidelity, legacy template parsing, catalog import, or publication is claimed; CHR-251 remains In Progress.

## 2026-10-06 — CHR-255 and CHR-251 publication verification
- CHR-255 feature commit `d926ba03748f6a74e534eb5104e1d5bf72122351` integrated as `db6ff092` (`Add touch delete for tone curve points`). CHR-251 feature commit `e3a4bd7c9a2630f38614285a1510690b285d59f2` integrated as `a5a6f5e0` (`Add Lightroom XMP preset preview`). Both commits were based on the fetched `origin/main` `f59d6f73415920df2d51e674c9ad64bac5e04109`, cherry-picked into the clean `.integration-main` checkout, and pushed together as a fast-forward.
- Verified push output `f59d6f73..a5a6f5e0 main -> main`; `git ls-remote origin refs/heads/main` returned `a5a6f5e0a63f4f6521b7adfaacc0afc9ab6419d8`. Focused touch regression, editor HTML validity, JS syntax, offline Cargo metadata, Rust formatting, and whitespace checks passed. Native Rust tests were not run to avoid a multi-gigabyte Windows build cache; both issues remain open for user review/validation and their wider acceptance criteria.

## 2026-10-06 — CHR-252 publication verification
- CHR-252 feature commit `c1ea50bf` integrated into clean `main` as `da8b3b6d` (`Add non-destructive Photos edit bridge`), fetched from the then-current `origin/main` `dfeb0758617cb35ef61dccd3a1fd8cd060c2616f` and pushed as a fast-forward.
- Verified push output `dfeb0758..da8b3b6d main -> main`; `git ls-remote origin refs/heads/main` returned `da8b3b6d69f6145ed25d7a4b9a96ffb4123fd94b`. Mobile JS syntax, plist XML, and commit whitespace checks passed. Existing browser tests could not launch without Chromium; Swift/Xcode and Apple device validation are unavailable on this Windows host. CHR-252 remains open for the wider acceptance and user validation.
## 2026-10-06 — CHR-252 PhotoKit source-adjustment slice
- Kept each Photos `localIdentifier` with imported iOS assets and added a “Save edit to source in Photos” action for supported still images. The native bridge writes rendered output through `PHContentEditingOutput`, stores the versioned app recipe in `PHAdjustmentData`, and restores only that matching format/version on reopen. RAW/RAW+JPEG and Live Photos are explicitly excluded from saveback; the original is preserved by Photos' non-destructive edit model.
- Files: `ios/App/App/PhotoPairPlugin.swift`, `ios/App/App/Info.plist`, `mobile/mobile-library.js`, `mobile/mobile-export.js`, `docs/ios-shell.md`, `DEVLOG.md`. Follows Apple's [PHContentEditingOutput workflow](https://developer.apple.com/documentation/photos/phcontenteditingoutput), [PHAdjustmentData format/version contract](https://developer.apple.com/documentation/photos/phadjustmentdata), and [compatibility callback](https://developer.apple.com/documentation/photos/phcontenteditinginputrequestoptions/canhandleadjustmentdata). The built-in Photos UI behavior parallels the non-destructive adjustment workflow used by Apple Photos editing extensions; no third-party runtime was added.
- Verification: `node --check` for both changed mobile JS files and XML parsing for `Info.plist` pass. Existing `test/mobile_ux.mjs` and `test/mobile_edge_cases.mjs` could not launch because this checkout has no installed Playwright Chromium; no browser download was made. Swift compilation/device testing is unavailable on this Windows host (no Swift/Xcode); iCloud download progress/cancel, 50k paging, macOS, foreign-adjustment conflict behavior, batch, RAW/Live Photo and real-device tests remain open. This is a native integration slice, not full CHR-252 completion.

## 2026-10-06 — CHR-272 workspace customization foundation
- Added a workspace customizer for tool/section order and visibility plus stable-ID control-row order and visibility. It moves and hides existing DOM nodes in place, preserving handlers and values; named layouts now capture this state, and the existing command palette can find and restore hidden sections/controls. Search/reveal is based on current control labels. The current model keeps phone quick-bar/grid touch ordering in its existing per-container store.
- Files: `chromasmith-22.html`, `test/workspace_controls.mjs`. The control-row design follows the Lightroom request for reordering and grouping related sliders, and reuses this app's existing `cs_layouts` and touch-order storage patterns: [Adobe Lightroom granular customization request](https://community.adobe.com/feature-requests-676/p-granular-customization-of-tools-and-sliders-in-the-develop-panels-665439).
- Verification: `node test/editor_html_validity_check.mjs`, `node --check test/workspace_controls.mjs`, inline-script parse (18 blocks), `git diff --check`, and focused local Playwright browser test pass. The focused test verifies node identity/listeners and live values across hide/reorder, recipe snapshots, selective copy/paste, section hide/recovery through the command palette, and persisted layout after reload. It suppresses the app's first-run welcome tour via its existing localStorage flag so the tour does not replace the test modal. Workspace export/import, preset workspaces, complete hidden-control palette coverage, responsive QA, and a full control completeness scan remain open; CHR-272 stays In Progress.

## 2026-10-08 — CHR-272 workspace file exchange slice
- Added versioned JSON export/import for named layouts through the existing Layout menu. Imports enforce format/version, names, count/size limits and the current layout-setting allowlist; same-name layouts are replaced while other local layouts remain, and invalid files leave saved layouts untouched.
- Files: `chromasmith-22.html`, `test/workspace_layout_files.mjs`, `DEVLOG.md`. Focused Playwright checks passed at 1280×800 dark and 1440×900 light: download contents, file chooser import, merge/replace behavior, invalid-file atomicity, plus existing `test/workspace_controls.mjs`; editor HTML validity and `git diff --check` passed. Browser-based local-file validation only; no current Tauri app build/smoke was performed.
- CHR-272 remains In Progress. Significant remaining criteria: Film look/Colour grade/Quick edit default workspaces, verified search recovery for every hidden control, live-app control-completeness gate, responsive QA for panel/view extremes, and Tauri validation of workspace file selection/download behavior.

### 2026-10-06 — CHR-238 slideshow playback controls
- Extended the existing Library slideshow preview with configurable 3/5.5/8/12-second slide length, 0/0.5/1/1.5-second crossfade, and an accessible repeat toggle. Playback now stops at the end unless repeat is enabled; keyboard navigation and the existing image/edit rendering path remain in use.
- Added a dependency-free playback sequence regression. `node test/slideshow_playback.mjs`, `node --check desktop/library-ui.js`, `node --check test/slideshow_playback.mjs`, and `git diff --check` pass. Files: `desktop/library-ui.js`, `test/slideshow_playback.mjs`, `DEVLOG.md`.
- Lightroom parity still requires reorderable saved presentations, layout/overlay templates, intro/ending screens, music timing, multi-display playback, and MP4/PDF export. Browser/native validation was not run for this slice.

## 2026-10-06 — CHR-272 and CHR-238 publication verification
- CHR-272 feature commit `38c8ec15467cfc2601af32c39830960c69839c60` integrated as `b84f25c71b96bb1a93c82196b78a31848568d446` (`Add workspace control customization`). CHR-238 feature commit `e491a022495b94aad711eb62b75c563a598ad7d9` integrated as `aab34fddafa3520f9d55186744d48afb55f88f5a` (`Add slideshow playback controls for CHR-238`). Both were integrated from fetched `origin/main` `d411e9ea4231a3dc2557b31400d89117d12e9264` in the clean `.integration-main` checkout and pushed together as a fast-forward.
- Verified push output `d411e9ea..aab34fdd main -> main`; post-push `git ls-remote origin refs/heads/main` and fetch both returned `aab34fddafa3520f9d55186744d48afb55f88f5a`, which contains both integration commits. CHR-272 focused browser regression, editor HTML validity, JS syntax, all 18 inline-script parses, slideshow playback regression, and diff whitespace checks pass. Browser/native validation was not run for the slideshow slice.
- Both issues remain In Review for user validation. CHR-272 still needs workspace export/import, preset layouts, full hidden-control coverage and responsive QA. CHR-238 still needs saved/reorderable presentations, layout/overlay templates, music, multi-display playback and MP4/PDF export.

## 2026-10-06 — CHR-249 sharpening Detail slice
- Added a Lightroom-style Sharpen Detail control (0–100) that blends the existing radius-1 edge signal with the editor's radius-3 high-frequency signal. The default 50 preserves current output; values below emphasize edges, values above add texture. The control is carried by per-photo adjustment state, undo/copy snapshots, session restore, reset, and search/unit registries. Files: `chromasmith-22.html`, `test/sharpen_detail_math.mjs`, `DEVLOG.md`.
- Follows Adobe Lightroom's [sharpening controls](https://helpx.adobe.com/lightroom-classic/desktop/process-and-develop-photos/retouch-photos.html): Detail balances edge definition and high-frequency information. Reuses the existing GPU high-pass signals; it adds no model, dependency, or default-path sampling cost.
- Verification: focused detail math, `npm run editor:html-check`, `npm run control:units-test`, `git diff --check`, and the real GLSL/export harness pass. Forty fixture/recipe renders completed on installed Chrome, including edge-only (Sharpen Detail 0) and texture-biased (100) cases. The harness exposed and I fixed a float-uniform comparison (`mskAnyClarity < 0.5`) and removed an unnecessary high-pass trigger when sharpening is off. The separate desktop snapshot-list gate could not run because this source checkout lacks generated `desktop/dist/index.html`; 100% reference-image review and the wider CHR-249 acceptance remain open.

## 2026-10-06 — CHR-249 publication verification
- CHR-249 feature commit `459216fb1b31c285ea3f7a7afd0be64fbaaf0f6a` and shader fix `953d9c5a6c938b6ca22d4c114c459b7b37477691` were integrated into clean `main` as `d71aa291922f7ec8d4b2bfa1bec04b8838905629` and `03ff9ca62af866594abcd2f84b8cb51b65aef6ed`. The fast-forward started at fetched `origin/main` `bdc8bc59e48607a1542894e1bf9a2632ab7fa4ca`.
- Verified push output `bdc8bc59..03ff9ca6 main -> main`; post-push fetch and `git ls-remote origin refs/heads/main` both returned `03ff9ca62af866594abcd2f84b8cb51b65aef6ed`, which contains both integration commits. Sharpen-detail math, HTML validity, control unit labels, whitespace checks, and 40 fixture/recipe shader renders (including Detail 0 and 100) pass. The desktop snapshot-list gate was unavailable because generated `desktop/dist/index.html` is absent; no build/download was run.
- CHR-249 remains In Review for user validation. The broad Lightroom request still includes AI Denoise, Super Resolution, Dehaze, masking behavior, and 100% reference-image review.

## 2026-10-06 — CHR-243 offline hard-drive publish foundation
- Added a versioned app-data registry for named folder collections and stable catalog-photo IDs. Current BLAKE3 state includes recipe, metadata, and export settings; sync classifies New, Modified, Published, and Deleted-pending. Rendered output is staged beside the destination and replaces atomically; the published recipe fingerprint and output ownership hash advance only after a successful file replacement. Existing unowned, externally changed, or symlinked files are refused, and deleted-pending output requires explicit confirmation plus an ownership-hash match.
- Added five native commands and Rust fixture tests in `desktop/src-tauri/src/publish.rs` / registration in `desktop/src-tauri/src/main.rs`. Behavior follows Adobe's hard-drive Publish Service queues and delayed-removal model ([Adobe guide](https://helpx.adobe.com/au/lightroom-classic/desktop/export-photos/export-hard-drive-using-publish.html)); Windows replacement follows the app's `library.rs` MoveFileExW replace/write-through pattern. Rust standard-library rename platform semantics were checked against [official Rust docs](https://doc.rust-lang.org/std/fs/fn.rename.html).
- Rust module formatting/parser checks and `git diff --check` pass. Cargo tests were intentionally not run to preserve disk space. This is a backend foundation only: Library UI/folder picker, existing export renderer hookup, per-photo progress/retry/job UI, comments/ratings, online providers/OAuth, filename-change migration, and native Windows integration remain open; no network behavior was added.
### 2026-10-06 — CHR-177 graded Library contact sheet
- Added an Export-menu contact sheet for up to 12 selected Library photos, in visible view order, on a fixed A4-ratio 2480×3508 PNG page with safe margins, mixed-orientation contain-fit cells, filenames and star ratings. Saved recipes are rendered one-by-one through the existing graded renderer using a freshly decoded per-photo snapshot; the Studio Collage layout/editor remains unchanged.
- Reused Lightroom’s contact-sheet page-grid/margin/cell model and digiKam Print Creator’s direct image/PDF export pattern; this bounded slice uses the app’s existing `saveFiles` path for PNG. Adobe: https://helpx.adobe.com/lightroom-classic/desktop/print-photos/print-module-layouts-templates.html ; digiKam: https://docs.digikam.org/fr/post_processing/print_creator.html
- Verification: `node test/contact_sheet_layout.mjs`, syntax checks for the changed Library JS and test, and `git diff --check` pass. Files: `desktop/library-ui.js`, `test/contact_sheet_layout.mjs`, `DEVLOG.md`. PDF output, print profiles/sharpening, saved templates, pagination beyond 12, and native print behavior remain for CHR-236 / follow-up work; pixel parity and physical printer output still need desktop acceptance.

## 2026-10-06 — CHR-177 and CHR-243 publication verification
- CHR-243 feature commit `00e278b8b3e851b8f58c4c69eb222ea800d97c59` was integrated as `f33503a5` (`Add offline publish collection backend`). CHR-177 feature commit `b21805c51ac6981a61761da2296185f179541c15` was integrated as `93284228` (`Add graded Library contact sheets for CHR-177`); DEVLOG conflict resolution preserved both ticket records.
- Pushed `bd5b7c35..93284228 main -> main`. Post-push fetch, `git ls-remote origin refs/heads/main`, and local `origin/main` all confirmed `9328422821480521a8414b713b20af3a2fac8389`. Feature source/test blobs match the published tree. CHR-177 focused layout test and JS checks pass; CHR-243 rustfmt checks pass, but Cargo/native tests were not run.
- Both issues remain In Progress for further work: CHR-177 needs PDF/ICC/template/print-device behavior; CHR-243 needs Library UI/folder picker and graded-render caller, durable progress/retry, plus native Windows verification.

### 2026-10-06 — CHR-256 portable Style bundle slice
- Added versioned JSON bundles for multiple Styles, retaining folder paths, favorites, creation time, source version, and custom metadata. Bundle import validates before writes, previews conflicts/unsupported settings/LUT references, and imports conflict copies without overwriting existing Styles.
- Verification: `node test/portable_style_bundle.mjs`, `node test/selective_styles.mjs`, `node test/editor_html_validity_check.mjs`, `node --check test/portable_style_bundle.mjs`, and `git diff --check` pass. Research follows Adobe Lightroom Classic preset group export/ZIP import and darktable `.dtstyle` multi-style export patterns ([Adobe](https://helpx.adobe.com/uk/lightroom-classic/desktop/process-and-develop-photos/apply-presets.html), [darktable style API](https://github.com/darktable-org/darktable/blob/master/tools/lua_doc/content.lua)). LUT binaries remain separate because the app stores them outside Style recipes; embedded LUT assets, arbitrary future recipe-key interpretation, cloud sync, and native-platform validation remain outside this offline bundle slice. Files: `chromasmith-22.html`, `test/portable_style_bundle.mjs`, `DEVLOG.md`.

## 2026-10-06 — CHR-256 publication verification
- CHR-256 feature commit `e82d2a3781b000144959582dddd27201be41129f` integrated from fetched `origin/main` `9ab8d2fc` as `a5876e0c` (`Add portable Style bundle import and export`).
- Pushed `9ab8d2fc..a5876e0c main -> main`; post-push fetch, `git ls-remote origin refs/heads/main`, and local `origin/main` verified `a5876e0c40c0a49ce60a2dcfc915b3ff70954258`. Source and regression-test blobs match the feature commit.
- Bundle round-trip/conflict/metadata/invalid-input, selective-style, editor HTML validity, JS syntax, and whitespace checks pass. CHR-256 remains In Progress for embedded LUT assets, cross-platform visual/native validation, and richer unsupported-setting reports; cloud sync is intentionally excluded by CHR-242.
### 2026-10-06 — CHR-257 portable Session foundation
- Added a desktop Library Recent-menu action that creates a new named Session folder with `Capture`, `Selects`, `Output`, `Trash`, and a versioned `session.json` manifest. The manifest defines stable asset IDs and relative source/recipe paths, ratings, and reversible select/trash state; this first slice creates no asset records and never moves or deletes photographs.
- Reused the repo’s serde JSON catalog-backup manifest pattern. Capture One documents these four physical Session folders; darktable documents basename-associated XMP sidecars as portable edit history. References: https://support.captureone.com/hc/en-us/articles/360003115137-The-Complete-Guide-to-Sessions-in-Capture-One ; https://support.captureone.com/hc/en-us/articles/360002525898-Folders-in-Sessions ; https://github.com/darktable-org/dtdocs/blob/master/content/overview/sidecar-files/sidecar-import.md
- Verification: standard-library Rust path tests pass for nested/missing paths and traversal rejection; rustfmt check for new Rust modules, `node --check desktop/library-ui.js`, and `git diff --check` pass. Scaffold/manifest round-trip tests are included in `session.rs` but the Cargo/native build was intentionally not run. Tether arrival, capture naming, catalog mounting, Selects/Trash file operations, multi-export, and LAN viewing remain open.
- Follow-up: Session names now explicitly reject a trailing space, covered by the standalone validator test, and the UI uses the existing `askTextModal` in-page dialog rather than JavaScript `prompt()` (which is unsupported by the Tauri/WKWebView shell).

## 2026-10-06 — CHR-257 publication verification
- CHR-257 feature commits `b154ffcf8fca217e8831da81ae0f6047eea13de3` and `b2488cd25d9772d2a93d2cd55a0e4365c53ab438` were integrated as `eca9758a` and `e2f90034`, based on fetched `origin/main` `36e952c0`.
- Pushed `36e952c0..e2f90034 main -> main`; post-push fetch, `git ls-remote origin refs/heads/main`, and local `origin/main` verified `e2f900345ba447ed47ad26d49b52f3849e837dc7`. Session source blobs match the feature commits.
- Three standalone path/name safety tests, rustfmt checks for all new Rust modules, Library JS syntax, and whitespace checks pass. Cargo/native integration tests were not run. CHR-257 remains In Progress for session/catalog mounting, file-backed selects/trash, tether/import naming, multi-recipe output, portability fixture on a clean second machine, and LAN view.

# 2026-10-06 — CHR-271 safe history checkpoint workflow

- Clarified the existing non-destructive Versions workflow: save a named recipe checkpoint, continue on the new version, compare it against the current edit, or restore it as current. Added a focused regression proving a saved recipe with crop, curves, and mask raster data reaches the existing split-compare pin without replacing live edits.
- Files: `chromasmith-22.html`, `test/history_named_snapshot.mjs`. Pattern follows Lightroom's named snapshot and history-step-before model ([Lightroom Develop tools](https://helpx.adobe.com/lightroom-classic/desktop/process-and-develop-photos/develop-module-tools.html)); the original forum request was resolved by setting a history step/snapshot as Before ([Adobe forum thread](https://community.adobe.com/questions-675/lightroom-flatten-merge-history-for-snapshot-to-continue-editing-with-baseline-982036)).
- Verification: focused Node regression, Node syntax check, and `git diff --check` pass. Destructive history flattening remains unimplemented: current undo entries own transient raster data, and the app has no atomic persisted undo-boundary/migration primitive. The original source and recipe remain unchanged by this safe workflow; CHR-271 stays In Progress for that larger acceptance criterion.

## 2026-10-06 — CHR-199 bounded multi-photo culling
- Added a Cull action for selected Library photos, reviewing the visible-sort selection in four-photo pages. Pick/Reject keyboard actions reuse the existing label flags and advance through the batch; Survey behavior stays unchanged, and culling exits cleanly at the final page.
- Files: `desktop/library-ui.js`, `test/library_culling.mjs`. Workflow follows Lightroom's Survey selection and Shift+P/Shift+X flag-and-advance behavior; compared with RapidRAW's multi-image culling pattern (https://helpx.adobe.com/ca/lightroom-classic/desktop/viewing-photos/browse-compare-photos.html, https://helpx.adobe.com/lightroom-classic/desktop/organize-photos-in-lightroom-classic/flag-label-rate-photos.html, https://github.com/CyberTimon/RapidRAW/releases/tag/v1.6.0).
- Verification: focused Chrome browser regression, `node --check desktop/library-ui.js`, `node --check test/library_culling.mjs`, `node test/editor_html_validity_check.mjs`, and `git diff --check` pass. Native 1:1 loupe focus/interaction remains for follow-up; CHR-199 remains In Progress pending full product validation.

## 2026-10-06 — CHR-271 integration and publication verification
- Integrated CHR-271 feature commit `161f857b415e3af815bf9650d6fd5aea5a06a6bc` onto fetched `origin/main` `b104b0129f52d39296c485568b4cd74664553b6c` as `40516f66` (`Clarify named history checkpoints`). DEVLOG conflict resolution retained the already-published CHR-257 foundation and publication records.
- On the integrated tree, `node test/history_named_snapshot.mjs`, `node test/editor_html_validity_check.mjs`, `node --check test/history_named_snapshot.mjs`, and `git show --check HEAD` pass. Native desktop verification remains unperformed; destructive history flatten stays deferred pending safe persisted undo-boundary semantics.

### CHR-271 remote publication confirmation (2026-10-06)
- Post-push `git fetch origin main` and GitHub branch API both confirmed `origin/main` at `9688388eb49ccbbf6055313f1185ac1922e85f55`; this published history contains the CHR-271 integration commit `40516f66` and verification record `9688388e`.

## 2026-10-06 — CHR-199 integration verification
- Integrated CHR-199 feature commits `115cbc4f`, `3a1e7701`, and `3dd45dd7` onto fetched `origin/main` `8e33fe64` as `b0ea86ae`, `273124cb`, and `ebca193e`; the clean integration checkout preserved the existing main history.
- Integrated verification passed: `node test/library_culling.mjs` (Chrome browser), `node --check desktop/library-ui.js`, `node --check test/library_culling.mjs`, `node test/editor_html_validity_check.mjs`, and `git show --check HEAD`. Native 1:1 loupe behavior remains for follow-up.

## 2026-10-06 — CHR-237 bounded multi-page Book slice

- Added a Collage-based Book preview that paginates assigned photos into 1, 2, or 4-photo pages, reuses existing layout, crop, frame, title, and caption behavior, permits page reordering, and prepares exact-aspect multi-page print sheets for browser Print → Save as PDF. Pagination follows the static browser flow in [Spacerat/photobook](https://github.com/Spacerat/photobook).
- Files: `chromasmith-22.html`, `test/book_print.mjs`, and this log. Chrome regression verifies a 9-photo/4-per-page book makes three real preview images, page order changes, and the print document contains three loaded sheets with the expected 6.4 × 8 inch page box; `node --check test/book_print.mjs`, `node test/editor_html_validity_check.mjs`, and `git diff --check` pass.
- Remaining CHR-237 acceptance includes catalog save/reopen with linked-photo refresh, per-page custom layouts and manual cell editing, bleed/safe-area and print color management, a standalone JPEG-page bundle, and print-dialog/native WebView validation. This slice stores its Book only in memory; it does not claim press-ready output.

## 2026-10-06 — CHR-261 multiscale detail contrast slice
- Added four zero-default controls for fine, small, medium, and residual contrast. Three detail bands use adjacent cross low-pass scales at 1, 2, and 4 source-texture pixels; the residual control adjusts the low-frequency image around the renderer working-value midpoint (0.5). `setImage()` feeds either ordinary 8-bit display-oriented image data or extended-range scene-linear RAW floats, so the control does not claim a fixed linear-light midpoint. Controls persist through per-photo adjustment state, undo/recipes, styles, selective copy, and sessions. The shared FX shader supplies preview, 1:1 crop/loupe, and export; neutral values gate all added samples.
- Research references: RawTherapee upstream [`rtengine/ipwavelet.cc`](https://github.com/RawTherapee/RawTherapee/blob/dev/rtengine/ipwavelet.cc) and RawPedia's [Contrast by Detail Levels](https://rawpedia.pixls.us/contrast_by_detail_levels/) and [Wavelet Levels](https://rawpedia.pixls.us/wavelet_levels/). RawTherapee is GPLv3; this implementation copies no upstream code and is explicitly a custom multiscale band approximation, not the Haar CbDL / Daubechies Wavelet Levels algorithm or a parity claim.
- Verification: `node test/wavelet_detail_levels.mjs`, `node test/editor_html_validity_check.mjs`, syntax checks for both changed test scripts, and Chrome `node test/export_harness.mjs` plus `--golden` pass. All 18 pre-existing export baselines remain byte-identical; all five new recipe renders differ from identity. The editor snapshot-list browser test could not launch because Playwright's bundled Chromium is absent; static recipe wiring is covered by the new test. Five repo fixtures do not constitute the ticket's required five-photo RawTherapee comparison; other CHR-261 tools and full parity validation remain open. Feature branch: `codex/chr261-wavelet-levels`; main integration/publication verification is pending.

### Publication and combined integration verification (2026-10-06)
- Integrated CHR-237 as `1b106ab3` + `8ca062d8`; CHR-261 as `816eea47` + `d4c49a58` on clean `main` checkout `.integration-main`, based on fetched `origin/main` `beb90edd`. Resolved the CHR-261 follow-up build marker against the newer main sequence. The duplicate CHR-237 log correction was already present and was skipped as an empty cherry-pick.
- Combined verification: wavelet regression, HTML validity, Book Chrome regression, and standard 35-render Chrome export harness pass; `git diff --check` passes. Golden feature-branch check had passed, but combined main golden rerun was incomplete after repeated shell time limits on orientation fixtures. Editor gate selection: HTML/self-reschedule/native-gate/coverage passed; browser-dependent gates could not resolve bare Playwright, component registry was stale, and icon audit reported existing non-preset sizes. Generated `test/output` removed.
- Publication remains blocked at push: Windows sandbox ACL requires an external permission grant for shared Git worktree metadata. Integration HEAD before final publication-log commit: `d4c49a58`; remote main verification/push pending. Feature branches: `codex/chr237-photo-book`, `codex/chr261-wavelet-levels`.

## 2026-10-06 — CHR-236 print page setup slice

- Extended the existing Collage/Book print path with Photo (8-inch long edge), A4, US Letter, and Square paper presets plus borderless, 0.25-inch, and 0.5-inch margins. Preview pages show the chosen physical paper ratio and margin; printed pages use fixed CSS page dimensions and matching image insets while preserving existing Collage-rendered page artwork.
- Reused CSS Paged Media `@page` size and standard browser Print → Save PDF instead of adding a second layout/PDF engine; this follows the W3C [CSS Paged Media Level 3](https://www.w3.org/TR/css-page-3/) page size and page box model. No ICC/profile behavior is claimed; CHR-240 remains a prerequisite for managed proof/print.
- Verification: Chrome regression confirms preview selection, three-page PDF output, US Letter MediaBox (612×792 pt), matching margins, page breaks, and reordered pages; `node test/editor_html_validity_check.mjs`, `node --check test/book_print.mjs`, and `git diff --check` pass. Remaining CHR-236 acceptance includes contact/package layouts, saved templates, overlays, print sharpening/bit depth, ICC management, JPEG output, and native printer parity. Branch: `codex/chr236-print-setup`; publication pending.

### CHR-236 integration verification (2026-10-06)
- Feature commit `033244ab` was cherry-picked to clean main as `2eb8a81c`, based on fetched `origin/main` `01de3c58`. Integrated source retains the newer main build marker.
- On the integrated tree, Chrome created a three-page PDF with US Letter MediaBox and the selected 0.5-inch margins; Book page setup, wavelet detail regression, HTML validity, test syntax, and `git diff --check` passed. The PDF was inspected in-memory by checking its page objects and MediaBox.
- Publication verified: feature commit `2eb8a81c` is contained in fetched `origin/main` at `a0664cc05a1a425b8a20cd66944897b817be0b41`; `git ls-remote origin refs/heads/main` matched. This DEVLOG correction is committed and pushed afterward. Feature branch `codex/chr236-print-setup`; remaining CHR-236 acceptance is tracked above and no ICC/press-ready claim is made.

## 2026-10-06 — CHR-253 embedded auxiliary extraction slice
- Added a macOS Core Image reader for embedded depth, disparity, portrait-effects, skin, sky, hair, glasses, and teeth maps, plus a Tauri command that returns normalized grayscale PNG maps. Reused Apple's documented `CIImageOption` auxiliary keys and the repository's existing Core Image/float-rendering approach.
- Files: `desktop/src-tauri/src/auxiliary.rs`, `desktop/src-tauri/src/main.rs`. `rustfmt --check`, `git diff --check`, and integration diff checks pass. The focused Cargo test is blocked by `onig_sys` MSVC linking (LNK1114 / access denied); macOS ImageIO runtime verification and the iOS/UI mask controls are not implemented in this slice.
- Feature commit `19f64900` is integrated and published through `origin/main` at `b9d6d735bca28ed3038f895c301d0228efdf5f9b`. Only the two owned source files were integrated; CHR-253 remains In Review with the remaining acceptance work open.

## 2026-10-06 — CHR-254 Live Photo paired-media import slice
- The iOS Photos picker now retrieves a Live Photo's `.pairedVideo` resource, carries the Photos asset identifier alongside its still, stores the MOV bytes with the gallery photo, and exposes `MobileLibrary.getPairedVideo(id)`. Saved one original iPhone 13 Pro 240 fps sample MOV locally under ignored `test/output/linear-samples/chr254`; it is not committed.
- Files: `ios/App/App/PhotoPairPlugin.swift`, `mobile/mobile-library.js`. Node syntax and diff checks pass. The Playwright mobile test cannot start because `@playwright/test` is absent, and Swift/Xcode/device verification is unavailable on this Windows host. Playback, key-frame selection, trimming, saveback, and slow-motion editing remain open.
- Feature commit `19f3b750` is integrated and published through `origin/main` at `b9d6d735bca28ed3038f895c301d0228efdf5f9b`. Only the two owned source files were integrated; CHR-254 remains In Review with remaining acceptance work open.

## 2026-10-06 — CHR-196 Windows native menu restoration

- Enabled the existing File, Edit, Photo, View, and Help native menus and event routing on Windows; placed Exit under File, Settings under Edit, and About under Help while preserving macOS-only Application/Window roles.
- Files: `desktop/src-tauri/src/main.rs`, `docs/windows-port.md`; tracked against CHR-196’s Windows command/menu requirement. Other acceptance criteria remain outside this fix.
- Verification: Windows `cargo check --bin chromasmith --offline`, frontend staging, and `git diff --check` pass. Native menu interaction and macOS runtime testing remain unverified. Publication commit recorded below after remote verification.

### CHR-196 publication and native verification

- Published menu restoration at `a78e682707f65eaa584583cca2426c8bf715c6b3`; fetched remote main and confirmed commit ancestry plus identical menu-source/documentation content to the verified feature checkout.
- Windows `cargo build --bin chromasmith --offline` passes. Launched rebuilt debug executable and queried its real HWND menu through Win32: File, Edit, Photo, View, Help and populated submenus verified. Screenshot capture failed; click-through and macOS runtime checks remain unverified. The commit hook also updated only the frontend BUILD marker in `chromasmith-22.html`.
- Short native diagnostics reported zero freezes and unrelated missing `hq_offline`/`offline_edit_queue` tables; no clean-diagnostics claim. CHR-196 remains In Review.

## 2026-10-06 — CHR-196 Windows titlebar menus

- Replaced the separate Windows native menu/frame with File/Edit/Photo/View/Help beside minimize/maximize/close in one titlebar. Added existing folder, settings, photo, viewing, and help routes with contextual disabling and keyboard navigation; compared task groupings with Affinity Photo and Lightroom Classic.
- Files: `desktop/header-menus.js`, `desktop/desktop-native.js`, `desktop/library-ui.js`, Windows Tauri config/capabilities and `main.rs`, frontend build staging, `test/header_menus.mjs`, and Windows menu documentation. Windows state restoration excludes decorations to prevent duplicate titlebars.
- Verification: Windows Cargo build and focused Edge checks pass (40 dropdown routes, handlers, Gallery/Studio layout, themes, widths, keyboard and dismissal). Native Settings/Help, minimize, maximize/restore, fullscreen and Exit verified; real window screenshot confirms placement. Full editor gates are blocked by missing test dependencies; every image operation was not end-to-end tested. CHR-196 remains In Review; publication recorded after remote verification.

### CHR-196 titlebar publication

- Published task commit `e4e75057` through clean integration at `629fa3ceab1eaa538c4c370b1f0e0249a8af66dc`; fetched `origin/main` and confirmed the exact remote commit and ancestry. Newer main changes were preserved, and menu source files match the verified feature checkout.
- Frontend staging, diff checks, and complete focused Edge menu checks pass on the integrated version. The commit hook additionally updates only the frontend BUILD marker. Native debug verification and full-suite limitations are recorded above; CHR-196 stays In Review for user testing.

## 2026-10-07 — CHR-284 portable Android export

- Read only tile centers; restore full JPEG pixels when low-memory WebView reduces the source, using bounded native rows, binary/base64 capability fallbacks and cleanup. Files: `chromasmith-22.html`, Android `MainActivity.java` / `JpegDecodePlugin.java`.
- Added pixel/protocol/native orientation tests and portable benchmark harnesses/report. Android 35 confirmation: 4.875 → 4.201 s; actual 1 GB Android 29 full-resolution control: 15.240 → 6.525 s. Twelve consecutive final 24 MP exports completed with byte-identical output. No physical-device timing guarantee.
- Focused export regressions pass. Publication and current-main integration verification are recorded below when complete; CHR-284 remains for user review.

### CHR-284 — current-main integration verification

- Integrated task commits onto main `5c5062c1` in the dedicated portable integration checkout, preserving newer shader/editor work. All 35 fixture PNGs match unmodified main exactly; existing five wavelet golden mismatches remain unchanged (18/23 exact). Focused tile, pixel, worker, protocol and live-preview regressions pass.
- Ordinary BUILD 1.1007A APK builds with normal dependency paths. Native EXIF/ICC/transport/error checks pass on Android 10 and 15; four full 24 MP acceptance saves per OS verified exact within-device repeat bytes (6.489 s / 3.322 s warm medians). Archived/reset an unreadable Android 15 emulator database before that acceptance run; cause undetermined.

### CHR-284 — publication verified

- Published implementation `22ae96f4` and native parity record `b944c10f`; integrated verification commit **7c31e76223f9dfcef2d5e83cc61f2fe7a41e4deb** was fast-forward pushed to `origin/main`. `git ls-remote origin refs/heads/main` matched that exact hash, and a fresh fetch/ancestry check confirms main contains the implementation.
- Verification: ordinary Android APK build; Android 29/35 full 24 MP native saves and native JPEG safeguards; 35/35 fixture exports byte-identical to unmodified current main; focused export regressions pass. Capability/memory fallback limits and the archived Android 35 database failure are documented. CHR-284 stays In Review for user acceptance; publication does not require a physical Pixel.

### 2026-10-07 — CHR-285 preserve Android exports after uninstall

- Replaced app-owned export folders with shared MediaStore Pictures/Movies in PublicPhotoStore.java and PhotoExportPlugin.java; routed binary JPEG and staged mobile/HTML fallback saves through the persistent store. Verified migration before deleting originals, with recoverable failure and duplicate preservation.
- Added native uninstall/reinstall fixtures and tests, updated mobile bridge and benchmark receipt tests, and recorded evidence in docs/android-photo-persistence.md and docs/benchmarks/android-photo-persistence-2026-10-07.json. Android 10/15 retained all 16 media files byte-exact; 12 full 24MP JPEG checks and mobile protocol/transport/preview/edge/UX tests passed. Legacy API 24–28 native behavior remains untested.
- CHR-285 remains In Progress until verified integration is published, then In Review for user testing.

CHR-285 integration verification: safely integrated onto aa87c3a7 as 17b98648; rebuilt ordinary APK and repeated full Android 10 migration/save/uninstall/reinstall checks (eight additional media files byte-identical), plus all five mobile regression suites. Raw integration evidence and APK SHA-256 recorded in the persistence benchmark report.

CHR-285 publication verified: implementation 17b98648 and integration evidence are published on origin/main at ff12e9930fe3ce2cb5a374d7c28c80260d4fd2cb; git ls-remote matched after the fast-forward push. Ordinary integrated APK and native uninstall/reinstall checks passed; CHR-285 moves to In Review for user acceptance.

### 2026-10-07 — CHR-285 release v1.2.9 preparation

- User authorized a tagged release of the published photo-persistence fix. Bumped package versions to 1.2.9 and Android/iOS native versions to 1.2.9 build 12; added docs/releases/v1.2.9.md upgrade/migration notes.
- Source and prior native evidence remain unchanged; JSON/native version consistency verified. Tag v1.2.9 will trigger the repository release builds; attachment status is checked separately before claiming an available APK.
### 2026-10-07 — photo-ticket recovery: Windows splash probe

- Fixed `test/probe_splash_reveal.mjs` to resolve Windows file URLs with `fileURLToPath`; reproduced the old malformed root and 30-second reveal timeout. Corrected the native startup mock and asserted unexpected commands/page errors instead of ignoring them. No uniquely matching Linear cleanup issue was found; no unrelated issue was updated.
- Real Chromium verification: both normal and rejecting window-call modes report splash=false, hold=false, lastIgnore=false after 2,500 ms with frozen animation frames; zero page errors or unexpected native calls. The two mobile tests already use safe HTTP paths and were unchanged. Publication is pending verified main integration.

Splash probe publication verified: integrated commit 03ff10275bf06f76c7e62f0105cecbb2ac37a5e7 is contained in freshly fetched origin/main; git ls-remote matched that hash. Shipped probe contains fileURLToPath and page-error/native-command assertions. Integrated Chromium rerun passed both frozen-rAF modes with zero page errors. Full Editor gates ran in this session: 23 pass and the same 10 design-drift gates listed in the recovery task fail; no overall-pass claim.


CHR-285 release publication verified: v1.2.9 (build 12, web BUILD 1.1007C) targets 4b2803cc608a03138745e75a33e05d232acaf2a0; remote annotated tag dereferenced to that commit. Android tag workflow 37610976418 completed successfully. GitHub release is published (not draft/prerelease) at https://github.com/TareqAmeer/Chroma-App/releases/tag/v1.2.9 with Chromasmith.apk (45,623,164 bytes) and build-1.1007C.txt (8 bytes). iOS tag workflow 37610976447 failed at Build Release app; desktop builds were still running when Android attachment was verified. Issue remains In Review.

### 2026-10-07 — CHR-292 iOS release compatibility fix

- Diagnosed v1.2.9 job 112757883398: two iOS 17-only Photos editing-output APIs were unguarded while deployment target is iOS 15. Added a version guard in ios/App/App/PhotoPairPlugin.swift, preserving modern validation and using the documented JPEG-only output on iOS 15–16 before any Photos commit.
- Prepared patch release v1.2.10 build 13 in package/lock and Android/iOS version files; docs/releases/v1.2.10.md records cause and compatibility. Availability guard/version consistency and diff checks passed. Actual Xcode Release compilation and IPA packaging are pending CI; no device Photos-write claim yet.
### 2026-10-07 — CHR-201 / CHR-202 native export collision verification; CHR-260 CFA fixture

- Extracted the existing raw export file writer in `desktop/src-tauri/src/main.rs` and added native byte/file tests for suffix, skip, overwrite, unknown-policy fallback and reported sizes (2/2 pass, 0.04 s). Corrected the mismatched X-Trans expected CFA fixture in `raw_decode.rs` using distinct row-major rows; production mapping unchanged (CHR-260: 3/3 pass, 0.03 s).
- Windows MSVC Cargo check passes (9.92 s); CHR-251 preset parser 3/3 and CHR-176 watched identity/stability 1/1 pass. Bundling resources were overridden only for compile/testing. A fresh debug executable linked, but Cargo could not replace the running app's locked executable (OS error 5). Latest-build WebView/IPC verification and publication remain pending; these test results do not complete the broader native tickets.

### 2026-10-07 — CHR-246 reviewed sensor-dust sync (partial ticket)

- Added a separate opt-in flow in `desktop/library-ui.js`: select circular dust spots, review original-photo positions per target, exclude known camera/day mismatches, invalidate stale approvals, append spots without changing other retouch/settings, and reuse CHR-273 batch results/whole-batch undo. CHR-246 remains In Progress; local ONNX inpainting/three candidates and natural dust/wire/person 100% quality review remain unmet.
- Real dusty-scan Chromium test: 1536x1024, 8,559 changed color channels confined to repair region, center brightness 0 to 207, untouched target max pixel difference 0; preview/full export, native-resolution loupe and 24 tiled exports agree exactly (max difference 0). Approval, mismatch, selective preservation and batch Undo checks pass with zero console/page errors. Added `test/dust_sync_ui.mjs`, corrected Windows geometry-probe path (10 checks pass) and batch UI platform modifiers (7 batch tests and both themes pass). Full Editor gates retain the 10 baseline design failures; standalone zoom rerun and token regeneration check pass.
- Split CHR-261 remainder into Backlog children CHR-286 through CHR-291 for RAW corrections, capture sharpening, highlight reconstruction, Retinex/DRC, Lab/CIECAM and channel mixer/toning. Parent stays In Progress; ticket organization is not algorithm implementation. Publication of this dust-sync change is pending verified main integration.

### 2026-10-07 — verified photo-ticket recovery publication

- Fast-forward published native verification integration `2b5ffd8b` and reviewed dust-sync integration `b65e401c7e2fcf0c124f42037072093e874c20bd`. Fresh fetch/ancestry and shipped `libSyncDust` content checks confirm remote main contains both; `git ls-remote` matched b65e401c after push. Native source files match the freshly linked/tested executable source exactly; latest package/release metadata is newer.
- Integrated real-photo Chromium rerun: 1536x1024, 8,559 channels repaired, zero outside changes, max preview/loupe/full/24-tile difference 0, untouched target identity 0 (7.313 s). Integrated batch tests 7/7 (5,000 target merges 91.95 ms; bounded-worker fixture 296.93 ms), dark/light batch UI and all 10 geometry checks pass. Real WebView2 IPC verified 8-byte first save, 6-byte suffix, skip retaining original bytes, and 5-byte overwrite. CHR-246 stays In Progress for licensed inpainting/candidates and natural 100% quality reviews; broader native-ticket acceptance is not claimed complete.

### 2026-10-07 — CHR-246 canonical dust recipe correction

- Corrected desktop/library-ui.js to read/write the canonical recipe `heal` field; `_heal` belongs only to session storage. Earlier published dust-sync pixel evidence bypassed applyUISnapshot and therefore overstated recipe integration; this entry supersedes that claim.
- Strengthened test/dust_sync_ui.mjs to consume the synced recipe through applyUISnapshot and verify snapshot roundtrip. The old shipped library fails this regression; corrected production flow passes in 6.68 s: 8,559 repaired channels, outside-region difference 0, disabled identity 0, preview/loupe/24 tiled exports difference 0, zero page errors. Natural defect quality and inpainting remain separate unfinished CHR-246 criteria.
- Full Editor gate rerun passes 23 gates and retains exactly the 10 established design failures; zoom and generated-token checks pass. Publication pending main integration and remote verification.
### 2026-10-07 — CHR-293 repair missing offline edit queue

- Reproduced `list_offline_queue: no such table: offline_edit_queue` through real Windows WebView2 IPC on an isolated read-only-source backup of an affected schema-21 catalog. `desktop/src-tauri/src/catalog.rs` now migrates to schema 22 and idempotently creates the missing queue while preserving an existing queue.
- New native regression failed before repair, then both migration tests passed (2/2, 0.34 s); eight existing schema/offline-queue tests passed (0.02–0.05 s each). The fixed native app returned an empty queue successfully; all existing rows/columns in 17 source tables remained identical, including 57,655 photos, 1 volume, 1 root and 15 keywords. The original database SHA-256 remained unchanged.
- Windows debug build passed (1 min 32 s) with a process-local resource-bundling override; packaging/model inference were not tested. Actual native export IPC also verified suffix, skip and overwrite (8/6/0/5 reported bytes; 2 output files). Feature implementation and verification complete; publication awaits clean main integration.
### 2026-10-07 — CHR-262 native camera-linear film negative integration

- Connected versioned camera-linear16-v1 calibration and original-coordinate native RAW sampling through desktop-native.js, main.rs, raw_decode.rs and film_negative.rs. Native conversion runs before the display transform; film decodes bypass sensor clip whitening in separate caches. Stable source/profile signatures reject incompatible calibration; legacy display-domain recipes retain their behavior and native recipes skip shader inversion.
- Updated chromasmith-22.html for persisted per-photo domain/source calibration, reload and stale-result guards, preview/tile routing, and isolated export canvases using frozen recipes; added test/film_negative_native.mjs and film_negative_native_tests.rs. Browser checks cover exact disabled identity, no double inversion, tile delta 0, legacy migration, stale async work, and export/editor isolation. Native tests use a temporary CC0 Panasonic DMC-LX7 RAW from raw.pixls.us (SHA256 d142a23aca836053ed53e9ce3cb3ed2d434541d734d71a94a6eefadcd08bd31b); this is stage/API evidence, not a negative-film quality oracle. No downloaded asset is committed.
- Native film tests: 11 pass with the real RAW; legacy conversion and 35-render export harness pass. CHR-262 remains In Progress: native desktop calibration currently requires manual ratios (auto-balance and roll copy explicitly refuse incompatible native calibration), iOS verification and real color/B&W negative comparisons against known-good positives remain outstanding. Publication awaits parent integration and verification; this local change is not a ticket-completion claim.

### 2026-10-07 — verified correction and native film publication

- Published integration c5f94dfe563b74f3a7c29fbf8f31b626b5b6efc8 after transient GitHub server failures. Fresh fetch confirms ancestry and shipped canonical source.heal, schema22 repair, and native sampleFilmBase content. Includes ec28318f (CHR-246 correction),253c10fb (CHR-293),c5f94dfe (CHR-262). Earlier dust evidence is superseded by the canonical recipe correction entry above.
- Integrated real dusty-photo test passes6.034s with1536x1024 source,8559channels repaired, outside/disabled/preview/loupe/24-tile differences0. Integrated native film11tests pass18.62s against real1368x1368 CC0 RAW,841sample pixels,stageerror0/disableddelta0; concurrent build load makes elapsed time unsuitable as a performance benchmark. Connected frontend checks pass frozen export,editor isolation,stale guards,and legacy domain routing. Full gates running; film quality oracle/iOS/autobalance/rollcopy and inpainting are not completed.

### 2026-10-07 — final integrated gates and CHR-293 fresh-catalog validation

- Integrated CHR-262 Editor gates completed:23pass and exactly10 existing design failures, with no additional failures. Prior running-gate note above is superseded; gate evidence is Chromium validation, not native film quality acceptance.
- CHR-293 all acceptance criteria verified after publication: actual fixed WebView2 fresh catalog schema22/photos0/queue0 returns an empty queue, and graceful same-profile restart succeeds again. Queue preservation/idempotence tests preserve IDs,recipes,timestamps. Published253c10fbab60 source matches tested artifact; verified ancestry under origin/main efc56810287. Linear CHR-293 moved to In Review for user testing,never Done.
### 2026-10-07 — CHR-268 native source-detail Compare/Survey slice

- Replaced fitted-canvas CSS magnification in desktop/library-ui.js with a private FXR rendering viewport crops from each photo's full source, with original-coordinate UVs and per-photo recipes. Added Fit/100%, normalized linked pan, unlink and exposure/ISO/focus metadata toggle to Compare and Survey. Detail rendering preserves Editor selection, uses generation guards, keeps old pixels until replacements are ready, and pre-renders one candidate into a four-entry viewport cache; crop scratch canvases cap at 2MP and outputs at 1MP each.
- Added test/library_detail_native.mjs using production native file IPC and temporary licensed real-photo copies. Initial real WebView2 run with only library-ui.js overridden confirms native 578x470/578x644 ROIs at one source pixel per CSS pixel, linked pan/unlink, metadata, eight mixed-size Survey cells at 1440px, and Original-vs-source pixel MAE 0.0375/255, maximum 1, zero page errors. Existing capped Survey browser/removal/reflow/action test passes. The second Survey row extends below the initial viewport at 1440px; the Library main area scrolls, and the test now scrolls to the last cell and verifies it is fully reachable. No reference photos are committed.
- CHR-268 remains In Progress pending parent built-artifact verification and large-RAW throughput/peak-memory criteria: initial openPathsInEditor still eagerly loads the selected Compare batch, so bounded source decoding/CHR-267 prefetch is not complete. This slice bounds detail render/prefetch buffers, not all decoded sources. Duplicate full Editor gates were stopped to avoid contention; parent current-main gates report 23 passes and the same 10 documented baseline failures, and must rerun after integration. Local commit is not publication evidence.
### 2026-10-07 — CHR-246 local MI-GAN erase implementation (partial)

- Added the MIT-licensed, SHA-pinned 28,079,181-byte MI-GAN 512 Places2 CPU model install; native ONNX UINT8 inference, source-bound accepted RGBA patch assets, three mask-context candidates, cancellation/progress, Hide/Remove, restart hydration, repair history and explicit portable source/sidecar/assets-folder export. Model weights remain an optional local download. Reused no remote image service.
- Native Rust/ORT real-photo probe produced three distinct candidates in 12.06s at 1280x756; changes were confined exactly to the binary mask. Focused editor test on that real photo: 26,880 changed channels, outside-mask difference0, disabled identity, snapshot/undo restore and geometry replay difference0, recipe209 bytes, no page errors. Its IPC is mocked; full Tauri command/UI smoke is still pending.
- Quality remains open: independent CPU trials removed a small pole with visible tree-fill artifacts; a broad tower mask failed and hallucinated a pole. Dust/wire/person 100% human review and repeat-pattern/colour-shift approval remain unmet. Ticket CHR-246 stays In Progress; this is not a quality-completion claim.

### 2026-10-07 — native integration merge repair

- Fixed the literal newline left while resolving the CHR-262 film recipe migration and CHR-246 async inpainting snapshot merge. All 18 inline scripts now parse. Rebuilt the Windows Tauri debug app in 16.04s with the existing native dependency cache.
- Against that compiled app, real WebView2 Compare/Survey test with temporary photo copies measured 578×470 and 578×644 source-pixel ROIs, linked pan and unlink, metadata, 8 mixed-size cells at 1440px, Original/source pixel MAE 0.0375/255 (max1), and no page errors. The eighth cell is fully reachable after scrolling to scrollTop131 (cell bottom856, main bottom872). The focused inpainting editor harness is now self-contained and passes its source/undo/disabled/missing-asset checks; Tauri invocation remains mocked in that harness. The native Rust/ORT probe separately measured three distinct real-photo candidates at 12.06s with exact outside-mask identity.
- CHR-268 remains In Progress for eager source-batch loading and the 50k-photo performance gate. CHR-246 remains In Progress for live native command/UI smoke in a temporary model profile and real 100% dust/wire/person repeat-pattern and colour-shift review. Full Editor gates were not rerun after these last slices.
### 2026-10-07 — reproducible CHR-246 editor regression

- Made `test/inpaint_ui.mjs` self-contained with the repository chart fixture and deterministic transparent overlay variants. It no longer depends on downloaded photos or native-probe output files. The focused check passes: 5,670 changed channels, outside difference0, disabled identity true, recipe restore difference0, zero console errors. Native ONNX quality remains covered only by the separate real-photo probe; the editor test mocks Tauri.

### 2026-10-07 — verified main publication of CHR-246 and CHR-268 partials

- Fast-forward published the inpainting implementation, self-contained regression and Compare/Survey source-detail slice in `origin/main` commit `06df445a4c06b1b3396873769498af728ad921dc`. Fresh fetch confirms ancestry plus `applyUISnapshot` repair hydration, the MI-GAN candidate UI, and `detailRender` in the shipped library. The Windows debug executable was built with a process-local `bundle.resources=[]` override and exercised from a separate temporary profile.
- CHR-246 and CHR-268 remain In Progress. The partial implementations and measured evidence above are published; object-removal quality/real native job UI, natural-defect review, CHR-268 eager full-batch loading/50k scale, and final Editor full-gate rerun remain open. No ticket is marked Done.

### 2026-10-07 — CHR-246 native storage test follow-up

- After publication, ran the focused integrated Windows Rust filter `inpaint::tests`: 3/3 pass in 0.04s (mask dilation edges, malformed mask/cancel rejection before runtime load, source-bound accepted assets and portable-copy/integrity errors). The test uses no downloaded model/photo files. It does not close the native UI job/Keep/export or photo-quality gates above.

### 2026-10-07 — CHR-249 sharpening-mask slice (partial)

- Added a per-photo 0–100 Sharpen Mask control with edge-aware protection and hold-Alt grayscale preview. The zero default preserves the old shader path; recipe snapshots, restore, reset and slider value labels include the control. Files: `chromasmith-22.html`, `test/sharpen_mask_ui.mjs`.
- Focused browser pixel test passed on both the local CC0 Wikimedia street photo (temporary download deleted) and the checked-in chart fallback: on the real photo, sharpening changed 618,845 RGB channel samples; mask reduced total absolute delta 1,127,822→454,142, zero amount differed by 0, Alt preview was grayscale 0–255, and Alt release/recipe restore both had max pixel difference 0. `node test/export_harness.mjs` passed all 35 renders with no GLSL compile errors.
- `npm run ui:test` is red on both unchanged main and this feature checkout (same token, narrow-panel fragment, touch-target and contrast findings; a first feature run's five missing topbar selectors did not recur). `npm run editor:gates` was stopped after its wireframe-diff retry produced no further output. CHR-249 stays In Progress; other Detail acceptance criteria, five-image Lightroom review, loupe/tile parity and full gate completion remain open.
- Published as `0fa9145e35ae36530b5c615d02a03d162562ec2c`; after-push fetch and `git ls-remote` both reported this exact `origin/main` SHA, ancestry passed, and the remote HTML contains `sl-adj-sharp-mask`.

### 2026-10-07 — CHR-249 independent sharpening-radius follow-up (partial)

- Added a distinct 0.5–3.0 source-pixel radius slider (default 1.0 preserves existing output), independent radius taps for sharpening, and per-photo snapshot/reset coverage. Sharpen Detail continues to blend fine and broad response; Clarity retains its existing radius.
- The focused WebGL pixel test passed on a temporary local CC0 Wikimedia photo and on the checked-in chart: on the real photo radius 1→3 changed 754,477 RGB channel samples (total absolute delta 1,954,012; max 25); zero sharpening stayed byte-identical across radius values; masking reduced sharpening delta 1,127,822→454,142; preview and recipe restore differences remained 0. Export harness passed all 35 renders after this shader change. The downloaded photo and generated PNGs were deleted.
- `npm run ui:test` still has the same four categories as unchanged main (token, narrow-panel fragment, touch target, contrast); no radius-row issue appeared. The aggregate editor gates remain incomplete after the earlier wireframe-diff retry stalled. CHR-249 remains In Progress; model work, full Detail controls, batch, loupe/tile parity, five-image Lightroom sign-off and full-gate completion are open.
- Published radius feature commit `657215dfadf7adb2750f35755fefe8b4910971b1`; after-push fetch and `git ls-remote` matched that SHA, ancestry passed, and remote HTML contains `sl-adj-sharp-radius`.

### 2026-10-07 — CHR-267 capture-time grouping slice (partial)

- Added capture timestamps to catalog query results and a cull group picker with adjustable 15-second to 10-minute adjacency thresholds, an explicit unknown-time group, collapsed expandable groups, paging, selection, and capture-time ordering. Files: `desktop/src-tauri/src/catalog.rs`, `desktop/library-ui.js`, `test/library_culling.mjs`.
- Focused Chrome behavior test passed: 60-second threshold produced 2 groups; 15-second threshold produced 5; unknown timestamps stayed separate; expand/collapse and threshold regrouping worked; 10 selected photos reviewed in four-photo pages in capture order with Pick/Reject keyboard advance and clean exit. Test waits for review cells after asynchronous load before sending keys.
- CHR-267 remains In Progress: native catalog unit test and latest Tauri app validation are outstanding, along with the 50k-photo budget, prefetch timing, EXIF strip, duplicate ranking, blur score and closed-eyes model acceptance. The browser harness reports one resource 404 and a module MIME console error, which remain test-environment issues before full console/app sign-off.

- Publication follow-up: integration commit `983e91d49d4d4c838de5bf3fd2d42df75474a1e4` contains feature commit `967a90269ab7d6100c32480bae05e12a4395d290`; after push, `git fetch origin main` returned the same SHA, `git merge-base --is-ancestor 983e91d4 origin/main` passed, and `node test/library_culling.mjs` passed from the clean integration checkout. Ticket remains In Progress because remaining acceptance criteria are listed above.

### 2026-10-07 — CHR-267 large-preview cull presentation (partial)

- Styled the cull viewer as one large focused preview with the other three already-loaded photos in a bounded thumbnail strip and added a Full screen / Exit full screen toggle. The current four-photo paging and keyboard flag/advance logic remain intact. Files: `desktop/library-ui.js`, `test/library_culling.mjs`.
- Chrome behavior test passed with no page or console errors. At 1440×900, focused preview measured 496 px high and filmstrip items 78 px; fullscreen entry/exit worked. Capture grouping remained 60 s→2 groups and 15 s→5 groups, missing-time isolation/collapse/live regroup passed, and all 10 photos remained capture-ordered through four-photo pages and Pick/Reject advance.
- The earlier CHR-267 grouping entry's console limitation was in the harness: its server lacked the worker/favicon routes and `.mjs` MIME mapping. Those fixture issues are fixed in this change and the strict console-error assertion now passes. Native catalog test, actual Tauri app, 45 MP timing, 50k-photo budget, undo, and other ticket criteria remain open; CHR-267 stays In Progress.
- Publication verification: integration commit `0b6acb58c51fd78ba581ced3ae0c5d85a854090f` contains the cull presentation slice. `node test/library_culling.mjs` passed from the clean integration checkout immediately before push; after push, fresh fetch matched the commit SHA and `git merge-base --is-ancestor 0b6acb58 origin/main` passed.

### 2026-10-07 — CHR-262 persistent per-frame base review (partial)

- Roll-base apply now persists a `__needsBaseReview` marker for every overridden frame whose previous base differs by more than 8%; the filmstrip shows a titled warning badge, the active-frame status restores the warning on photo switch, and a successful display-domain or native base pick clears it. Section-scope saves preserve this per-frame metadata. Files: `chromasmith-22.html`, `test/film_negative_conversion.mjs`.
- `node test/film_negative_conversion.mjs` passed the full WebGL behavior suite: disabled/no-base identities max diff 0; positive reconstruction MAE 3.32/255; neutral-ramp shader/model spread 21/20.9 levels; orange-base input 219/133/77 converted to 5/5/5; tiled/export max diff 0; auto-balance cast 122.6→4.1; rebate sample recovered 0.859/0.522/0.302 under four geometries. New two-frame roll test verified persistent flag/badge, active warning after switch, and clear-on-repick.
- `node test/film_negative_native.mjs` passed against Chrome: 6 mocked native bridge operations, source-domain route restored, latest async result exposure 2, and double conversion/tile/disabled diffs 0. This is not actual Rust IPC or native app evidence. CHR-262 stays In Progress pending known-good colour/B&W positive comparisons, real native Tauri RAW verification and iOS.
- Publication verification: integration commit `f8208c5224f4491ab5bb93fbd88e501341566314` contains feature commit `5c8dfb251ac07fddde2dd01bce5c42761d589a00`. Both focused Chrome checks passed in the clean integration checkout before push; fresh post-push fetch matched `f8208c5224f4491ab5bb93fbd88e501341566314`, ancestry passed, and shipped `chromasmith-22.html` contains the per-frame warning state and badge.

### 2026-10-08 — CHR-267 50k capture-group scale gate (partial)

- Added `test/library_cull_50k.mjs` to exercise 50,000 synthetic catalog rows through the Library cull/grid and capture-time group picker. Rebuilt integration staging and Chromium measured initial open 2,357.3 ms, 112 of 240 cards mounted, 2,537 grid nodes, 189 cards after 50,000 px scroll, select-all 84.5 ms, 16,668 groups regrouped in 16.2 ms with 50 visible, and next-page paint in 97.9 ms; zero page/console errors.
- This validates bounded DOM and browser interaction against synthetic catalog data only; native SQLite throughput, real-photo decode, prefetch latency on 45 MP RAW, and Tauri app behavior remain unverified. CHR-267 stays In Progress.
- Feature commit `f0f9fe6651ed6dd1e5347fddfb195a80ab0ce789` is integrated by `1f80356cbaaa890789460c5e1281e4b057fb3c06`. A fresh `git fetch origin main` and `git ls-remote origin refs/heads/main` both returned that SHA; ancestry checks passed and the remote test file contains the 50,000-row fixture. CHR-267 remains In Progress.

### 2026-10-08 — CHR-246 current-main behavior checks (partial)

- Made the focused Playwright tests honor `PLAYWRIGHT_EXECUTABLE_PATH`; fixed the dust-sync test server's favicon response/MIME mapping. On current integration source, `node test/inpaint_ui.mjs` passed with 5,670 changed channels, zero outside-mask difference, hidden identity, snapshot restore difference 0, 208-byte recipe, and no console errors. The Tauri bridge is mocked.
- `node test/dust_sync_ui.mjs` passed on the checked-in 512×384 chart: 1,178 changed channels confined to the spot, outside/untouched identity difference 0, preview/loupe/four-tile differences 0, and reviewed two-photo sync, stale-approval invalidation, and whole-batch undo passed with no browser errors.
- CHR-246 stays In Progress: a fresh native build still fails in `onig_sys` with MSVC LNK1114 (cannot overwrite generated `libonig.a`, error 5), preventing current Tauri job/accept/export smoke. Natural pole/tower trials show visible fill artifacts; real 100% dust/wire/person repeat-pattern and colour-shift acceptance is not met. No model quality completion claim.
- Publication verified: test/DEVLOG integration `cb2fb40aa7c5dfef1a9bea69c485ec1d6c9496c2` is contained in freshly fetched `origin/main`; `git ls-remote` matched it and the shipped dust-sync favicon route and inpaint browser path are present. Existing CHR-246 dust-sync (`b65e401c`) and MI-GAN (`1eca56b2`) feature commits were already ancestors of main; this publication adds reproducible current-main browser checks, not new feature code.

### 2026-10-08 — CHR-267 culling keyboard harness correction (partial)

- Updated `test/library_culling.mjs` to focus the active survey cell after exiting fullscreen before asserting Enter-key culling behavior; the fullscreen button correctly retained browser focus, which had made the prior test assertion target the wrong element.
- `node test/library_culling.mjs` passed in Chrome: 60s→2 capture groups, 15s→5, unknown-time isolation, fullscreen enter/exit, ten-photo capture order across four-photo pages, Pick/Reject advance, and clean exit; no page or console errors.
- This corrects test focus only. Native SQLite/Tauri validation, real 45 MP timing, undo, and remaining CHR-267 acceptance criteria stay open. Publication was verified on 2026-10-08: feature integration `96871f36e1e1c03ab5abda59d022aadc17754af3` is in `origin/main`; fresh fetch and `git ls-remote` matched that commit at verification time and ancestry/content checks passed.
### 2026-10-08 — CHR-183 export completion notification (partial)

- Wired successful desktop photo exports to the Tauri notification plugin on macOS. Permission is requested when export starts; the completion notice names the destination folder and clicking it invokes the existing Finder reveal command. The existing in-app “Show in Finder” action remains available. The production still/video export callbacks already feed the unified Library activity queue; terminal activity now immediately refreshes the Recent jobs popover after its history entry is recorded. Files: `chromasmith-22.html`, `desktop/desktop-native.js`, `desktop/library-ui.js`, Tauri dependencies/capabilities/schemas, and `test/export_job_notification.mjs`.
- `node test/export_job_notification.mjs` passed in Chromium: the real Library activity UI showed 2/4 progress and a Completed history row; the notification permission flow, completion payload, notification click-to-reveal IPC, and in-app Finder action all passed with zero page/console errors. Tauri permission, `Notification`, and native IPC were mocked; macOS Notification Center delivery/click behavior is not verified.
- `node test/library_job_history.mjs` passed 5/5 and JS syntax checks plus `cargo metadata --no-deps` passed. `cargo check` resolved and compiled `tauri-plugin-notification` v2.4.0 but Tauri build configuration stops because this clean worktree lacks the ignored `desktop/src-tauri/vendor/sam2/encoder.onnx`; a real native app build/run and macOS permission/notification validation remain outstanding. CHR-183 stays In Progress.

### 2026-10-08 — CHR-183 keep export destination in Recent jobs

- Completed still-export jobs now retain their first successful output path in Recent jobs and offer a persistent Show action that calls the existing `reveal_in_finder` IPC, including after the transient export pill is dismissed. Only the destination path is added to the existing local job-history record.
- On current `origin/main` (`a23863d2`), the focused Chromium test passed with the real Library jobs panel and mocked reveal IPC: export progress 2/4, Completed history row, exact output path sent on Show, and the existing notification permission/click route. `node test/library_job_history.mjs` passed 5/5; desktop renderer build, JS syntax checks, and Cargo metadata passed.
- The notification’s actual macOS OS delivery/click remains unverified; the fresh worktree still lacks ignored `desktop/src-tauri/vendor/sam2/encoder.onnx`, preventing a native build here. CHR-183 stays In Progress.

#### Publication verification — CHR-183

- Integration commit `173065aad867b41fce6b6c22c557303d20aaa40f` was pushed by fast-forward after fetching `origin/main`; fresh fetch and `git ls-remote` both returned the same SHA, and `git merge-base --is-ancestor HEAD origin/main` passed. The published tree contains the notification bridge, Tauri permission/dependency, activity-history refresh, and focused test.
### 2026-10-08 — CHR-205 library backup/restore (partial)

- Added a staged, versioned, hash-verified library backup bundle for the SQLite catalog, selected app data and preferences, catalogued XMP sidecars, smart-collection registries, and export history. Original media and regenerable caches are explicitly excluded; Library settings can create, verify, and copy a verified bundle to a new destination, with last-success status.
- Added `docs/library-backup.md` and focused dark/light Playwright coverage plus native Rust bundle tests. Validation: four `catalog_backup` Rust tests and the two-theme browser harness passed.
- CHR-205 remains In Progress: restore is a safe copy and does not activate the library or relink source roots; cross-store snapshot consistency and several IndexedDB/editor collections are not captured, and no clean-install cross-machine fixture or live Tauri UI run is verified.

- Integration follow-up: resolving the feature commit against newer `origin/main` had retained a stale second `BUILD` declaration, which prevented the desktop editor/Library scripts from initializing. Removed the stale declaration and aligned the backup UI harness with the supported Library fixture/server (mock catalog folder, worker/favicon routes); rebuilt and reran it successfully in dark and light themes at 1366×768. The test covers backup creation, preference credential exclusion, verify-before-restore, separate restore destination, and uncaught UI errors. This remains browser-side IPC-mocked evidence, not native activation or portability proof.

#### Publication verification — CHR-205

- Feature integration `9493f5c8` and test/build follow-up `ee57930decaad574dcb4cd2434eb7a364cb7236b` are on `origin/main`. Fresh `git fetch origin main` and `git ls-remote origin refs/heads/main` both returned `ee57930decaad574dcb4cd2434eb7a364cb7236b`; ancestry verification passed. Shipped tree contains backup bundle/verify/restore-copy commands, Library controls, scoped preferences, documentation and the corrected two-theme harness.

#### CHR-205 native verification follow-up — 2026-10-08

- Temporarily supplied the ignored SAM2 model and ONNX Runtime DLL from the local primary checkout, ran `cargo test catalog_backup`, and removed the copies afterward. The native test build reaches `onig_sys` and fails at the existing MSVC `libonig.a` archive step (LNK1114, error 5) before the Rust tests can run in this clean integration checkout. The earlier four-test pass used temporary test runtime assets and does not remove this current native-build blocker.

#### Publication verification — CHR-272

- Integration `bd5d90975b3a1e7ffabc18f47427644046aee6a9` containing feature `5d790aab3c0504d0cbc0b9a5428bce7e00b68862` was pushed by fast-forward after fetching `origin/main`. Fresh fetch and `git ls-remote` matched `bd5d90975b3a1e7ffabc18f47427644046aee6a9`, ancestry passed, and shipped source contains the workspace file exchange handlers.

### 2026-10-08 — CHR-208 import preview and starting edit (partial)

- Added an optional copied edit snapshot to saved import recipes and the ingest/XMP path; the import sheet previews populated IPTC metadata and starting-edit intent. Files: desktop/library-ui.js, desktop/src-tauri/src/library.rs, desktop/src-tauri/src/ingest.rs, and test/import_recipes.mjs.
- node test/import_recipes.mjs passed in Chromium: recipe save/reload and IPC payload retained the starting edit; IPTC preview reflected creator/keywords; naming preview produced P106504.RW2 → 2026-08-13_0007.RW2 after duplicate filtering and warned that colliding names would receive unique suffixes. JavaScript syntax checks passed.
- CHR-208 remains In Progress: the explicit GPS export policy and mixed-format exported-file round trip are still open. The focused Rust ingest test compiled through Rust code generation but could not link/run: link.exe failed with LNK1106, “invalid file or disk full: cannot seek to 0x6CDB002.” Temporary ignored model/runtime copies used to reach that stage were removed; native app behavior remains unverified.

#### Publication verification — CHR-208

- Feature commit `9372c908fea945d26c1876e114e234e966260986` is integrated by `c6f449cbe9b02f09a0ae82f3f30b18d96db7e16c`. Fresh fetch and `git ls-remote origin refs/heads/main` matched the integration SHA and ancestry passed. The focused `node test/import_recipes.mjs` rerun passed on current integration staging.

### 2026-10-08 — CHR-208 GPS export policy follow-up (partial)

- Added a remembered “Keep location (GPS)” option for Save to Lightroom TIFF exports (default: keep); the raw and base64 IPC paths pass the same choice to the metadata splice. GPS removal omits the source GPS IFD and any GPS pointer in rendered IFD0 while retaining unrelated EXIF/XMP/IPTC. Added a focused Rust regression for keep/remove and unrelated EXIF preservation.
- `node test/import_recipes.mjs` passed (filename collision preview, IPTC metadata preview, recipe save/reload, starting-edit IPC, duplicate-skip and independent-copy settings). `node --check desktop/library-ui.js`, editor HTML validity, Rust source parsing via `rustfmt --emit stdout`, and `git diff --check` passed. `node test/native_contract.mjs` remains red on the unrelated pre-existing `album_remove` frontend command registration mismatch.
- Still open: the GPS Rust unit test and actual Lightroom save were not run in-app because native linking is blocked by the previously recorded MSVC LNK1106 failure; the browser fixture mixes RAW and video but does not execute a true mixed-format import → native export round trip or prove exported XMP survives that transaction. Do not mark CHR-208 complete until that round trip is validated.

#### Publication verification — CHR-208 GPS policy

- Integrated GPS export policy commit `bf4155511243a87bf5b3be36c90d13fb2770e42f` into `origin/main`; fresh `git ls-remote` matched the published main SHA, and ancestry/content checks confirmed the GPS policy is present in `desktop/src-tauri/src/main.rs` and `tiff_meta.rs`.
- On this host `node test/import_recipes.mjs` could not launch Chromium (`spawn UNKNOWN`); the focused worker run passed the recipe/browser checks. Local `node --check`, Rust source parsing, and `git diff --check` passed. Native Rust and mixed-format import-to-export validation remain open; CHR-208 stays In Progress.

### 2026-10-08 — CHR-246 accepted repair export regression (partial)

- Extended `test/inpaint_ui.mjs` to prove an accepted local inpaint repair reaches tiled export. Focused Chrome run measured 5,670 changed channels in the repair and 0 changed channels outside the mask; JS syntax and `git diff --check` passed. Integrated feature commit: `e9e88a00394b5636dbfc45f5f62a1c557ec1e1f1`.
- The fixture validates patch persistence/export with mocked accepted repair pixels; it does not validate model quality for person/wire/tower removals, three distinct inference candidates, sensor-dust batch review, 100% real-photo repeat-pattern/color-shift fixtures, or live Tauri behavior. CHR-246 remains In Progress.
### 2026-10-08 — CHR-249 luminance NR Contrast slice (partial)

- Added a per-photo luminance-noise Contrast control that restores local luminance residual as its amount rises; default zero preserves existing output. Wired it through reset, session and undo/recipe snapshots, and the Detail panel's noise-reduction gate. Files: `chromasmith-22.html`, `test/noise_contrast_ui.mjs`.
- The real Chrome test on `test/fixtures/portrait.png` measured a 4,304 absolute RGB delta from source at 90% luminance NR / 0% Contrast, 2,388 at 50%, and exact source pixels at 100%; snapshot restore was pixel-identical and reset returned Contrast to zero. `node test/export_harness.mjs` rendered all 35 fixture/recipe pairs without GLSL compile/link errors, and `npm run editor:html-check` passed.
- CHR-249 remains In Progress: other Lightroom Detail/Noise controls, Super Resolution and Raw Details model/license validation, batch apply, masked-control parity, five-photo 100% review, native app behavior and full editor gates remain open.

#### Publication verification — CHR-249 luminance NR Contrast

- Feature commit `750f8ae93eddba84d39aa6740deffe207f2cf2f3` is published to `origin/main`; it preserves the CHR-208 GPS UI and uses build `1.1008U`. The focused feature tests ran in its task worktree; the merged-checkout `node test/export_harness.mjs` rerun was blocked before rendering because Chromium reports `spawn UNKNOWN` in this host. The standalone HTML validity and JS syntax checks passed.
- The change remains a partial slice; see the CHR-249 entry above for measured pixels and remaining criteria. Do not move CHR-249 to In Review.

### 2026-10-08 — CHR-201/202 per-recipe destinations (partial)

- Saved export recipes now retain their destination folder; multi-recipe review lists each folder, routes every recipe to its own native destination, then restores the folder that was active before the batch. Files: `chromasmith-22.html` and `test/export_collision_retry.mjs`.
- Focused Chromium test exported two real fixture photos for Archive and Proof, observed two writes in each distinct destination with recipe-tagged names, confirmed the prior destination was restored, and retained collision/retry/total-count checks. CHR-201 still lacks metadata/offline/collision-policy review and persistent failed-output recovery; CHR-202 still lacks independent failure reporting across 20×3 and retry-without-duplicate proof against native output.

#### Publication verification — CHR-201/202 per-recipe destinations

- Feature commit `35ae44f7f111f16c4700c33e32f014490d36638a` is on `origin/main`; its destination routing is present in the shipped export flow. The worker’s focused Chromium test exported 2 photos × 2 recipes to two distinct folders and restored the previous destination; merged source JS/HTML checks passed.
- Native 20×3 output/failure/retry behavior and full preflight/result-retention criteria remain open. Both Linear issues stay In Progress.

### 2026-10-08 — CHR-272 named workspace flow verification (partial)

- Added `test/workspace_named_flow.mjs` to exercise naming/saving, switching away, applying the saved workspace through the confirmation dialog, deleting it, and verifying exposure remains in the session and recipe snapshot after reload.
- Focused Chromium flow passed on latest `origin/main` at 1366×768. Remaining blocker: no live app completeness check cross-references all default and hidden/dynamic controls to search recovery; the existing `control_sweep` only crawls its configured visible surfaces/depth, and does not run across workspace profiles. Native Tauri workspace/file workflow also remains unverified; prior clean integration native test build stopped at MSVC `onig_sys` archive error LNK1114 before Rust tests.

### 2026-10-08 — CHR-287 sensor-stage capture sharpening (blocked before implementation)

- Inspected the current native RAW pipeline: `decode_and_demosaic` scales and white-balances the CFA buffer, then demosaics; the reusable `DemosaicOut` cache and public `DecodedRaw` expose only interleaved RGB16. There is no downstream sensor-stage hook or UI/recipe operator contract to attach Richardson–Lucy to. A post-demosaic RGB implementation would contradict CHR-287 and is intentionally not substituted.
- No operator code or parity claim was made. CHR-287 requires target Windows/macOS latency, memory and frame budgets before coding, five licensed full-resolution references with pinned RawTherapee version/settings/PP3 and reproducible crops, plus CFA/boundary/demosaic ownership. Those evidence assets/budgets are not present in this checkout; dependencies CHR-286 and CHR-260 are open. No RawTherapee outputs were synthesized.
- CHR-287 stays In Progress. Next prerequisites: complete CHR-260/286 sensor-stage contracts, supply licensed reference RAWs and provenance, and measure target-hardware budgets; then design the CFA-aware operator and pixel-path tests. No behavioral pixel test or native/app validation is claimed for this blocker assessment.

#### Publication verification — CHR-287 blocker record

- Blocker documentation commit `18c6655924bd81e47ff1908757ce6ac7839305a7` is published to `origin/main`; fresh fetch and `git ls-remote` matched, and the commit contains the CFA/RGB16 pipeline findings above. No source behavior changed; CHR-287 remains In Progress pending upstream references, performance budgets, and sensor-stage contracts.

### 2026-10-08 — CHR-272 starter workspace presets (partial)

- Added built-in Film look, Colour grade, and Quick edit workspace actions using the existing persisted section visibility/order store. Applying a starter profile resets layout-only control hiding/order while keeping photo edit values and snapshots intact. Files: `chromasmith-22.html`, `test/workspace_presets.mjs`.
- The focused Chromium test passed at 1280×800 dark and 1440×900 light: all three menu actions applied, persisted after reload, exposed controls, and retained the exposure value in the live recipe snapshot. CHR-272 still needs full control-reachability/completeness scans, responsive extrema, and native workflow validation.

#### Publication verification — CHR-272 starter workspaces

- Feature commit `a99c40f2ace581d781c18c77f4dbe8417ecd839b` is published on `origin/main`; `git ls-remote` and ancestry verification matched. Focused worker Chromium checks covered all three profiles, persistence across reload, and unchanged exposure values; merged-source syntax/HTML checks passed.
- CHR-272 stays In Progress for complete hidden-control reachability, responsive extremes, full default-workspace scan, and native file/workspace workflow validation.

#### Publication verification — CHR-272 named workspace flow

- Integration commit `95e7fbff82055c58c8c7336ebc7d187e22214f46` is published to `origin/main`; post-push fetch and `git ls-remote` matched, and the commit is an ancestor of the remote tip. It contains `test/workspace_named_flow.mjs` and the partial result above.
- The focused named-workspace flow passed on the integrated source: save/name, switch, confirm and restore with exposure preserved in session and recipe snapshot, delete, and no page errors. CHR-272 remains In Progress for complete control reachability, responsive extremes, and native Tauri workflow validation.

### 2026-10-08 — Windows browser-test path cleanup (repo-level maintenance)

- Resolve the project root for `test/mobile_ux.mjs` and `test/mobile_edge_cases.mjs` from the test module URL through shared `test/lib/repo-paths.mjs`; make fixture, screenshot, and output paths absolute and separator-safe. `test/probe_splash_reveal.mjs` now uses the same helper. No unique Linear ticket matches this test-harness portability cleanup.
- From `C:\Windows\Temp`, the file-URL root regression passed; the full focused Chromium mobile UX and edge-case suites passed, and the splash probe passed both native-call success/rejection states. JS syntax/diff checks passed; generated screenshots were deleted.

#### Publication verification — Windows mobile test paths

- Integration commit `e99c1ce00cda015eb7bf371cb15aa86388d2c54e` is published to `origin/main`; fresh `git ls-remote` matched and the commit is the remote tip at verification. It contains the path helper and updated mobile/probe harnesses.
- Focused browser suites were run from `C:\Windows\Temp` with Chromium: mobile UX and mobile edge cases passed; the splash probe passed success and native-call rejection cases. The generated screenshot directory was removed. No Linear issue is linked to this repo-level test portability cleanup.

### 2026-10-08 — CHR-183 and CHR-205 focused integration verification (partial)

- CHR-183 merged source retains the completed export reveal action in job history; CHR-205 adds a restore preflight before destination selection. Focused Chrome tests passed: export notification flow (native OS delivery mocked), 5/5 job-history tests, and CHR-205 dark-theme 1366×768 backup UI flow. Files include `chromasmith-22.html`, `desktop/library-ui.js`, `docs/library-backup.md`, and focused tests `test/export_job_notification.mjs`, `test/library_job_history.mjs`, `test/library_backup_ui.mjs`.
- CHR-183 remains In Progress pending native macOS notification delivery. CHR-205 remains In Progress pending root relinking/activation rollback, clean-install cross-machine coverage, and native recovery validation.

### 2026-10-08 — CHR-201 export metadata preflight (partial)

- The Output preflight now states that photo metadata is preserved, with the live policy control selecting whether GPS location is preserved or removed. Toggling the existing GPS policy immediately refreshes the visible summary. Files: `chromasmith-22.html`, `test/export_collision_retry.mjs`.
- The focused real-photo Chromium test passed at 1366×768 in dark and light themes: 2 loaded photos (512×384 current preview) showed the correct policy text in both states; collision handling, failed-only retry, 2-photo × 2-recipe routing and destination restoration also passed. `node --check` and `git diff --check` passed. `npm run editor:gates`: 22 passed, 12 baseline design-drift gates failed (inventory, responsive, wireframe-diff, snap-check, token-check, axe, icon, motion, hover/focus, surface coverage, components and catalog visual).
- CHR-201 remains In Progress for native Tauri validation and any additional destination/result edge cases in its acceptance criteria.

#### Publication verification — CHR-201 export metadata preflight

- Integration commit `6abab717ba5e6f586f5e771ce9f15d5d2a40395b` is published on `origin/main`; a fresh fetch and `git ls-remote` matched the remote tip, ancestry was verified, and the shipped HTML contains the metadata-policy line.
- The focused real-photo Chromium export regression passed again on integrated source at 1366×768, covering policy toggle visibility and dark/light styling plus collision, failed-only retry, two-recipe output routing and destination restoration. CHR-201 remains In Progress for native Tauri validation and outstanding acceptance edges.

### 2026-10-08 — CHR-202 60-output recipe validation (partial)

- Fixed retry routing so failed outputs are retried in their original recipe destination and the user's prior destination is restored. Added `test/export_60_output_recipes.mjs` to exercise 20 photos × 3 recipes, 60 unique PNG/JPG/WebP outputs, dimensions/naming, a single injected failed output, retry, and zero page errors.
- Browser test passed on real app UI: all 60 outputs were verified and the failed output landed in its intended recipe folder after retry. CHR-202 remains In Progress for per-recipe metadata policy independence and native filesystem validation.

#### Publication verification — CHR-202 60-output recipe retry

- Integration commit `2133a06d` is ready for publication. It contains the task-owned export retry fix, 60-output browser test, and root DEVLOG summary; run verification passed on integrated source after cherry-pick.
- CHR-202 remains In Progress: per-recipe metadata policy and native filesystem validation are still outstanding acceptance criteria.

### 2026-10-08 — CHR-221 batch Color Copy (partial)

- Added Library multi-selection → Colour Copy batch handoff and a visible apply action. The generated look is stored once and selectively merged into each target recipe through the journalled batch path, preserving each photo’s unrelated settings. Files: `chromasmith-22.html`, `desktop/library-ui.js`, `test/color_copy_batch.mjs`.
- Real-photo Chromium UI test passed dark and light at 1366×768: zero-strength pixel identity (max RGB delta 0), histogram CDF distance 0.0818 → 0.0026, 3/3 selected recipes updated, grain/print settings preserved, unselected photo unchanged, and zero page errors. Existing recipe-batch retry/undo test also passed both themes.
- CHR-221 remains In Progress pending verification through the native Tauri/WebView runtime; this browser test exercises the staged desktop UI with the recipe-batch bridge in test mode.
#### Publication verification — CHR-221 Color Copy batch apply

- Integrated commit `e14bc27c1955484a7dd9ac8b25a5f81aae9ba2a5` was pushed to `origin/main`; `git ls-remote` matched the fetched remote tip and `git merge-base --is-ancestor` verified it is published. Shipped symbols for the Library selection action and Color Copy batch handler are present in `desktop/library-ui.js` and `chromasmith-22.html`.
- Integrated-source verification passed: `node test/color_copy_batch.mjs` (dark/light, CDF 0.0818 → 0.0026, max zero-strength RGB delta 0, 3 selected sidecars applied, unrelated fields preserved, 0 page errors), `node test/recipe_batch_ui.mjs` (dark/light retry and undo), JS syntax and `git diff --check`. Selected structural gates: 5 pass, 7 fail on existing design drift; the full 33-gate run was not attempted because C: had ~285 MB free while prior runs generated ~435 MB of results. Native Tauri/WebView execution remains unverified due the known MSVC `onig_sys` linker failure recorded on related tickets. CHR-221 stays In Progress pending native verification.
### 2026-10-08 — CHR-201 export review and CHR-216 freeform collage (local integration)
- CHR-201: Added concrete mixed-source export review, visible selected recipes, durable per-file results and retry/location recovery. Focused Playwright collision/retry check passed; 20 photos × 3 recipes produced 60 unique PNG/JPG/WebP outputs (2048×1536, 1600×1200, 1080×810), with one failed target retried into its recipe folder and zero page errors.
- CHR-216: Added freeform scrapbook placement, overlap, resize, rotate and layer order while retaining saved-grid behavior. Playwright verified a 1080×1080 PNG pixel match, existing collage edit regressions, and zero runtime errors.
- Feature commits `8b559061` (CHR-201) and `fff6da89` (CHR-216) are included in published `origin/main`. Native Tauri UI verification remains open; the earlier full editor-gate run had 21 passes and 12 failures, largely pre-existing design drift. Native Rust test binary: 327 passed, 4 failed, 7 ignored; failures were model-fixture setup, an album expectation, publish sync Option unwrap and Windows filesystem access denial.

- CHR-202 validation follow-up: `test/export_60_output_recipes.mjs` passed against the integrated app: 20 photos × 3 recipes produced 60 unique PNG/JPG/WebP outputs (2048×1536, 1600×1200, 1080×810); retry recovered one failed target under its recipe destination without repeating successful outputs. Chromium behavior is verified; native Tauri execution remains open alongside CHR-201.

- CHR-201 follow-up: reran `node test/export_collision_retry.mjs` successfully against current main. Also ran `cargo test --locked --bin chromasmith -j1 collision_policies_write_reported_bytes_and_preserve_skipped_output` on the Windows MSVC target (1/1 passed), covering the native Rust writer's suffix/skip/overwrite policy and byte counts. Temporary ignored model/runtime build assets were removed. CHR-201 remains In Progress because the actual Tauri/WebView2 invocation and native destination/result path were not exercised.

#### Publication verification — CHR-201 native writer test evidence

- The browser/Rust validation record above is included in `6b168c6ff9b05c16e2b364e582c5fbf1c9d905d3`, which is an ancestor of `origin/main`; `git ls-remote` confirmed that SHA as the remote tip immediately after integration. CHR-201 remains In Progress for actual Tauri/WebView2 invocation and filesystem behavior.

- CHR-267 follow-up: added a persisted Cull auto-advance preference, kept Ctrl+Z available in Cull, and synchronized visible flag state after undo. Browser verification passed for opt-out/opt-in, successful and failed sidecar writes, undo, exit/re-entry persistence, and capture-ordered culling. The 50k synthetic gate remained within budget (open 2,154.6ms; select 93.6ms; regroup 16.8ms; next-page 97.8ms; 189 mounted rows; 0 errors). The full editor gates completed with 22 passes and 12 known design-drift failures; focused snap-list gate confirms the existing `inpaint-size` and `exp-gps` omissions. CHR-267 remains In Progress pending native SQLite/WebView2 behavior and real 45MP latency measurements.

#### Publication verification — CHR-267 cull auto-advance and undo

- Integration commit `6b168c6ff9b05c16e2b364e582c5fbf1c9d905d3` is published to `origin/main`; `git fetch`, `git ls-remote`, and `git merge-base --is-ancestor` verified the commit and exact remote tip. Integrated-source cull behavior and 50k scale gates passed. CHR-267 stays In Progress pending native SQLite/WebView2 behavior and real 45MP timing evidence.

### 2026-10-08 — CHR-272 workspace flow validation follow-up
- Verified Film look, Colour grade and Quick edit workspace presets in both themes; named save/switch/delete survives browser reload without losing the active edit; file export/import merges by name, rejects unsupported keys atomically, and runs at laptop widths in dark/light themes.
- Updated `test/workspace_layout_files.mjs` to serve the app over localhost (Chrome cancels Blob downloads from the prior `file://` harness) and clean its temporary download directory. The three focused workspace Playwright checks, JavaScript syntax and `git diff --check` pass.
- Full CHR-272 remains In Progress: the live-control inventory still has broad baseline drift and has not proven every hidden control remains searchable/reachable or that hidden values are copied across all tool types; the full responsive workspace/resizer matrix remains outstanding.

### 2026-10-08 — CHR-208 destination-aware import naming preview (partial)

- Added a native ingest preview command that uses the same filename-template expansion as import, previews the actual primary and optional second-copy destinations, reserves in-batch names, and displays existing-file suffixes plus duplicate skips. Duplicate indexing is cached per selected destination so typing and recipe edits do not repeatedly walk the destination tree; stale async previews are discarded.
- Updated `desktop/library-ui.js`, `desktop/src-tauri/src/ingest.rs`, `desktop/src-tauri/src/main.rs`, and `test/import_recipes.mjs`. Focused Chromium import-recipe test passes with pre-existing primary/backup collisions and repeated edits; JS syntax and `git diff --check` pass. A Rust regression covers real existing-file/in-batch allocation but was not compiled or run because C: had about 80 MB free; the full editor gates and native Tauri test were not rerun under that disk limit.
- CHR-208 remains In Progress pending native Rust/Tauri verification and a mixed-format import-to-export round trip proving metadata survives the actual filesystem path.

#### Publication verification — CHR-208 destination-aware import preview

- Feature commit `e9bf8d1f19442529a2a471cde3715e2bcce71d13` was integrated as `5a082d996838f034f2f10c3236d19175bb08ae8c` and pushed to `origin/main`; a fresh fetch and `git ls-remote` matched the exact remote tip, and ancestry verification passed.
- Integrated-source `node test/import_recipes.mjs` passed with actual primary/backup suffixes, duplicate-skip visibility, one cached scan per changed destination, metadata recipe preview/save/reload, and starting-edit IPC. Full `npm run editor:gates` completed: 22 passed, 12 known baseline design-drift failures (inventory, responsive, wireframe-diff, snap-check, token-check, axe, icon, motion-token, hover/focus, surface coverage, components, catalog visual).
- CHR-208 remains In Progress: native Rust/Tauri compilation and the mixed-format import-to-export filesystem round trip are outstanding. The Rust destination-collision regression is added but was not run in this low-space Windows environment.

### 2026-10-08 — CHR-208 native import-preview verification follow-up
- CHR-208: The real Windows Rust test `preview_reserves_existing_and_in_batch_names_for_both_destinations` passed (1/1), and `cargo build --locked --bin chromasmith -j1` completed successfully from the cached target with incremental compilation disabled.
- Launched the rebuilt Tauri app with isolated catalog/cache/WebView2 data and called `ingest_preview` through the running WebView2 IPC. Real filesystem fixtures confirmed primary `frame (2)/(3)` and backup `frame (3)/(4)` allocation for existing plus in-batch collisions; the test app was closed after the run.
- The mixed-format import-to-export metadata round trip remains outstanding, so CHR-208 stays In Progress. Evidence covers the Rust allocator and native IPC preview, not a full ingest/export.

### 2026-10-08 — CHR-181 second-display grid mode
- Added an explicit Show grid / Show photo mode to the read-only second-display window. Grid mode displays the loaded Editor batch with stable per-entry IDs and filenames; an empty batch clears old tiles and reports that no photos are selected. It never changes the active Editor photo or selection.
- Rendering continues through the dedicated display WebGL context. Each JPEG tile is capped at 1MP and the frame at 16 tiles (16MP aggregate); single-photo mode retains its existing 16MP maximum. Updated `chromasmith-22.html`, `desktop/second-display.html`, `desktop/second-display.js`, and `test/second_display_receiver.mjs`.
- `npm run second-display:test`, receiver and test JavaScript syntax checks, and `git diff --check` pass. Native multi-monitor/DPI, display disconnect/reconnect, and live WebView2 interaction still require hardware/app validation; grid frames intentionally show the first 16 photos when a larger batch is open.

### 2026-10-08 — CHR-246 native MI-GAN review and CHR-181 publication verification

- CHR-246 native WebView2 IPC on a temporary 1280×1920 Unsplash street photo passed model install/status, inference, 3 distinct candidates, accept, and portable patch resolution. Candidate 0 left vertical architecture smears; candidates 1 and 2 left obvious rectangular geometry seams at review size. The native workflow works, but visual acceptance fails on this scene. The temporary photo, accepted sidecar, model/license, job outputs, and WebView profile were removed after review.
- CHR-246 remains In Progress: resolve the visible candidate quality failure and complete the required 100% dust, wire/pole, and person reviews with repeat-pattern/color-shift checks; sensor-dust reviewed batch sync remains outstanding.
- CHR-181 publication: integration commit `1fe2d7506fe0e31c0849058af5f7bf37c2cd9936` contains grid mode, is the current `origin/main` tip, and passed `npm run second-display:test`, JS syntax checks, and `git diff --check`. Native second-monitor, DPI, and disconnect/reconnect validation remains outstanding.

### 2026-10-08 — CHR-246 bounded inpaint edge feather (partial)

- `desktop/src-tauri/src/inpaint.rs` now creates each of the three mask-context candidates with a smooth alpha transition in a bounded dilated halo; the accepted center remains fully opaque and distant pixels remain transparent. The pure alpha routine is in `desktop/src-tauri/src/inpaint_alpha.rs`, wired by `desktop/src-tauri/src/main.rs`. `test/inpaint_ui.mjs` checks that halo and uses the production `FXExport` renderer for its export pixel comparison.
- Focused Chromium pixel test passed: 512×384 fixture, 6,528 changed editor pixels including 858 in the feather halo, 0 pixels changed beyond the halo; export changed the same 6,528 pixels, 0 beyond the halo; hide/reset/restore and geometry passed; two saved-patch resolves and no inference replay; no browser errors. The bridge and candidate patch are simulated in this browser test.
- The standalone Rust alpha unit test passed 1/1 via `rustc --test`. The full Tauri test binary and `cargo check --tests` could not complete because Windows ran out of disk while writing PDB/object outputs. The rebuilt native MI-GAN candidate review is still outstanding; semantic architecture smears/ghosts and the required dust/wire/person quality review remain unresolved. CHR-246 stays In Progress.

#### Publication verification — CHR-246 bounded inpaint edge feather

- Integration commit `c1716fff158fbc00ceb2556a3ded1ac03fa83479` was pushed to `origin/main`; a fresh fetch and `git ls-remote` matched exactly, and ancestry verification passed.
- On integrated source, focused Chromium export/editor pixels passed (6,528 changed, 858 feather-edge pixels, 0 outside the halo), and the standalone Rust alpha test passed 1/1. The browser test uses synthetic candidate pixels and a mocked native bridge. Full Tauri binary linking and native post-feather image review remain outstanding; CHR-246 stays In Progress.

### 2026-10-08 — CHR-200 durable job history recovery slice (partial)

- Persistent activity history now retains up to 20 bounded failed-item names per job and the durable numeric SQLite batch ID. Historical recipe batches expose a Results / resume action that opens the existing journal-backed dialog; retry still uses the journal to skip already-applied items. Generic history does not claim restart-safe resume for job types without durable inputs.
- `node --test test/library_job_history.mjs` passes (5/5), including failed-item and batch-ID persistence. `node test/recipe_batch_ui.mjs` passes in dark and light themes, including an injected failed item, safe resume of that item, undo, and no repeat of successful work. JavaScript syntax and `git diff --check` pass.
- CHR-200 remains In Progress: the app UI path was validated in the browser harness, but native Tauri/WebView2 restart recovery, broad import/index/export resumability, and foreground editing responsiveness have not yet been established.

#### Publication verification — CHR-200 durable job history recovery slice

- Commit `9f17dc0d0061e878dd21ee2ca90e76c00f1b0b45` was published to `origin/main`. A fresh remote ref check matched that SHA, and ancestry verification passed. Browser history and recipe-batch UI checks passed as recorded above; CHR-200 remains In Progress pending native recovery, wider job-type restartability, and responsiveness evidence.

### 2026-10-08 — CHR-267 cull-delete test follows capture-time group picker

- Updated `test/library_cull_delete.mjs` to confirm the selected capture-time groups before asserting the cull-only delete control. This aligns the test with the current UI's explicit group-review step; no production behavior changed.
- `node test/library_cull_delete.mjs` passes: Survey count/cap header, group confirmation, Reject without deletion, cancel leaves rejects flagged, and confirmed delete sends only the rejected photo to `trash_file`. Current-main `library_culling.mjs` and `library_cull_50k.mjs` also pass; synthetic 50k next-page paint 98.5ms, regroup 17.3ms, 189 mounted cards after 50,000px scroll, zero errors.
- CHR-267 stays In Progress pending the native SQLite/WebView2 path and real 45MP RAW warm-preview/100% latency targets.

#### Publication verification — CHR-267 cull-delete picker test

- Feature/test commit `5b3aba26836761f95d9f076901319a0eca3b36d9` was published to `origin/main`; the freshly fetched remote ref matched and the commit is an ancestor of remote main. CHR-267 stays In Progress for native SQLite/WebView2 and actual 45MP warm-preview/100% latency evidence.

### 2026-10-08 — CHR-208 round-trip acceptance audit

- Re-ran `node test/import_recipes.mjs` on integrated source: collision-aware naming, IPTC preview, recipe save/reload, starting-edit IPC, and second-copy options passed. The attempted isolated mixed-format round-trip slice added no test because the available browser import/export harnesses mock both native filesystem boundaries; combining them would not prove the ticket's actual ingest-to-export requirement.
- Current integration checkout has no runnable `chromasmith.exe` or live Tauri process, and C: has about 1.09 GB free. A full native link is not feasible at this headroom (earlier Tauri links exhausted disk); no native build was attempted in this audit. Prior CHR-208 native `ingest_preview` evidence remains valid but does not cover export.
- CHR-208 remains In Progress until a mixed-format fixture is imported and exported through a current native app and the saved recipe metadata plus unrelated sidecar fields are checked on disk; also re-run the native GPS keep/remove test.

### 2026-10-08 — CHR-208 native GPS export-policy follow-up

- Extended the real Windows WebView2 import/export fixture with source GPS coordinates. Actual JPEG export with “Keep location” enabled retained GPS; actual PNG export with it disabled removed GPS while preserving creator, copyright, caption, job, keywords, and unrelated XMP. Native primary/secondary metadata equality and duplicate skip also passed.
- `test/import_recipes.mjs` passed in installed Chrome: naming collision preview, metadata preview, saved recipe save/reload, starting-edit IPC, and independent second-copy settings. `test/import_metadata_native.mjs` passed through native IPC/filesystem; `node --check` and `git diff --check` passed.
- This first follow-up still used direct ingest options for its native fixture. The saved-recipe/native UI gap was closed in the subsequent end-to-end validation below. Files: `test/import_metadata_native.mjs`, `DEVLOG.md`.

### 2026-10-08 — CHR-208 saved-job recipe native end-to-end

- Extended the WebView2 test harness to expose the real import-panel function from current `desktop/library-ui.js`, then saved and reselected “CHR208 Native Job” in that panel. JPEG and PNG were imported through the UI/native ingest path; both were skipped on repeat, and the saved starting-edit recipe was present in each imported sidecar.
- Exported both imported files to JPEG with GPS enabled and PNG with GPS disabled. On-disk checks confirmed the saved edit recipe, creator/copyright/caption/job/keyword metadata, unrelated XMP, GPS keep/remove behavior, and exact primary/secondary sidecar equality. Four output files were verified.
- CHR-208 AC5 is now demonstrated alongside the prior four criteria; `test/import_metadata_native.mjs`, `node --check`, installed-Chrome `test/import_recipes.mjs`, and `git diff --check` pass. Files: `test/import_metadata_native.mjs`, `DEVLOG.md`.

#### Publication verification — CHR-208 saved-recipe native round trip

- Feature commit `5404528d6025088383682ed76a0f74be65243fca` was pushed as a fast-forward to `origin/main`. At verification `git ls-remote` returned the same hash, and ancestry confirmed the feature commit is contained in remote main.
- Integrated-source installed-Chrome recipe UI test and the WebView2 import-panel → native ingest → JPEG/PNG export fixture passed. Linear AC5 is checked; CHR-208 remains In Review for user testing, not Done.

#### Publication verification — CHR-208 GPS export-policy follow-up

- Feature/test commit `47a961085e17acd80ab63ea19bb1094f65592da9` was pushed as a fast-forward. At verification, `git ls-remote origin refs/heads/main` returned the same hash and ancestry confirmed the feature commit is contained in remote main.
- Integrated-source Chrome recipe-preview/save/reload passed, and the focused WebView2/filesystem fixture passed with four JPEG/PNG outputs, GPS retained in JPEG and removed in PNG, metadata preserved, primary/backup XMP identical, and two duplicates skipped. CHR-208 remains In Progress; AC5 stays open for a single native saved-recipe-to-export journey.

### 2026-10-08 — CHR-272 live control reachability sweep

- `test/workspace_controls.mjs` now derives its editor control set from the live DOM and drives the actual Ctrl+K palette search plus Enter for every hidden row. Current source exposed 124 unique controls across 33 sections; every result restored its original row and section. Sweep time was 9,211 ms. The existing preset, named-workspace and JSON file-flow checks also passed in Chromium.
- `npm run editor:gates -- --skip=editor:catalog-visual` selected 32/33 gates: 21 passed and 11 failed (`inventory`, `responsive`, `wireframe-diff`, `snap-check`, `token-check`, `axe-check`, `icon-check`, `motion-token-check`, `hover-focus-matrix`, `surface-coverage`, `components-check`). Inventory reported 900 persistent structural findings, matching the preceding baseline report. `catalog-visual` was skipped because the documented Windows `npx` spawn issue prevents that gate from launching.
- CHR-272 remains In Progress: search recovery is now covered for the 124 controls present in the live DOM, while dynamic-state completeness, responsive extremes and native Tauri workspace/file validation remain open. No production UI source changed in this slice.

### 2026-10-08 — Photo-ticket scope reconciliation

- The pasted priority groups identify 37 unique issue IDs; adding the five additional named issues (CHR-245, CHR-270, CHR-195, CHR-200 and CHR-275) gives a practical 42-ID execution scope. Linear history does not prove this is the exact historical set reopened on October 7: only 27 of those 42 have the literal move comment, while the broader audit finds 43 move comments but 32 direct In Review→In Progress transitions; CHR-272 was separately reopened later.
- Continue against the 42 narrative IDs, use each issue's latest comment as its remaining-work spec, and keep any partially verified issue In Progress. Do not infer or report a more precise historical set without supporting records.
#### Publication verification — CHR-272 live control reachability sweep

- Integration commit `03a426e941d5d0c4918a7682b04662634045e165` was pushed to `origin/main`. A fresh fetch, `git ls-remote`, and `git merge-base --is-ancestor` verified the remote SHA and ancestry; `git show origin/main:test/workspace_controls.mjs` confirmed the sweep is shipped. The post-integration Chromium rerun passed with 124 controls across 33 sections in 9,570 ms.
### 2026-10-08 — CHR-262 film-negative behavioral revalidation (partial)

- Re-ran `node test/film_negative_conversion.mjs` in Chromium against the locally served app: all 20 behavioral checks passed, including disabled/no-base identity (0 byte difference), color conversion MAE 3.32/255 (mid-tones 3.27), shader-vs-float model 0.331 levels, tiled-vs-full max difference 0, B&W channel spread 0, orange-mask spread 122.6 to 4.1 after auto-balance, transformed rebate picks, recipe persistence, and per-frame base-review flags. No GLSL compile/link error.
- A temporary natural scan pair probe was not valid: the app rendered a transparent-black canvas (all sampled RGBA bytes 0) despite decoded source dimensions and active Film Negative params. The probe and downloaded assets were deleted; no natural-scan quality claim is made from it.
- CHR-262 remains In Progress. Open: repeat natural known-good colour/B&W scan comparison with a correct browser load path; native RAW camera-linear16 integration/build validation; real multi-frame roll behavior; and iOS/WebView validation. No production source changed in this validation slice. Issue ID: CHR-262.

### 2026-10-08 — CHR-246 natural-removal quality blocker

- Reviewed the latest CHR-246 acceptance gap against the available probe/model artifacts. No runnable `inpaint_probe.exe` or MI-GAN weights are present in the current checkout, and the required fresh Windows native build remains blocked at `onig_sys` MSVC LNK1114 with disk pressure. Existing natural-image trials report visible artifacts on pole/tower removals and seams on all three person-removal candidates; these predate the latest feather change, so no post-change quality conclusion is claimed.
- No code changed. CHR-246 remains In Progress until the current model/probe can be run and dust, wire/pole, and person candidates are reviewed at 100% for smearing, repeat patterns, and color shift.

### 2026-10-08 — CHR-208 native validation attempt (blocked)

- `cargo check --locked --manifest-path desktop/src-tauri/Cargo.toml` stopped inside the MSVC `ring` dependency at `lib.exe`: `LNK1114` / Windows error 5 while overwriting `libring_core_0_17_14_.a`. It emitted no application-crate diagnostics, so it neither confirms nor disproves the native application code. C: free space fell from about 1.14 GB to 196 MB; no process remained, and the build was not retried.
- CHR-208 stays In Progress. Open acceptance includes starting editor recipe, pre-import metadata/name preview and collision resolution, explicit GPS export policy, and mixed-format export round-trip. Native verification remains pending a stable MSVC build environment.

### 2026-10-08 — CHR-275 browser Alt-erase revalidation (partial)

- `node test/mask_raster.mjs` passes 29/29 in Chromium. Alt erase changes the painted sample 200→47 while persistent erase stays off; persistent erase still works; transient stroke and cursor clear on blur, hidden document, leaving paint mode, and pointercancel. Raster round-trip, undo/redo, copy separation, and render identity also pass.
- CHR-275 remains In Progress: native WebView2 menu-bar focus was not testable without a runnable current app; rebinding depends on CHR-266 and healing on CHR-246. Touch/Pencil, same-settings/feather/density, AI Alt isolation, shortcut conflict, and one-undo stroke semantics remain open. Issue ID: CHR-275.

### 2026-10-08 — CHR-270 divider regression and status correction

- `node test/before_after_divider.mjs` passes in Chromium on current main: keyboard movement, limits, recentering, orientation, split clipping, and recipe isolation. This validates only the divider slice.
- Corrected CHR-270 from In Review to In Progress because previous-step hold, named/original baselines, baseline slider values, masks/crop/film at 1:1 in both themes, and export invariance remain unverified or unimplemented. Issue ID: CHR-270.

### 2026-10-08 — CHR-195 onboarding browser revalidation and status correction

- `node test/onboarding_first_edit.mjs` passes in current Chromium: actionable welcome content and sample attribution, existing photo picker action, sample load, look, original compare, explicit advanced-tools choice, and dialog fit in dark 1280×820 and light 980×720 viewports.
- Corrected CHR-195 from In Review to In Progress. The test stubs the desktop platform for export reveal; actual native folder picker and export location/reveal, clean-profile migration, cancel/failure paths, and keyboard/focus remain unverified because no runnable current Tauri app is available. Issue ID: CHR-195.

### 2026-10-08 — CHR-261 wavelet test replaced with live pixel behavior

- Replaced the source-string/standalone-math check in `test/wavelet_detail_levels.mjs` with a Chromium test that loads `test/fixtures/portrait.png`, drives the actual wavelet range inputs, and reads production renderer pixels. All four controls measurably affect the photo: fine 3,072 channels changed (max 45, mean 0.073); small 3,840 (45, 0.080); medium 7,680 (45, 0.159); residual 589,824 (57, 12.276). Zero settings are byte-exact. Per-band live preview and 1:1 loupe match full render exactly; 128px tiled export differs by at most 1 output level (residual).
- `node test/wavelet_detail_levels.mjs`, `node --check`, `git diff --check`, and `npm run editor:gates -- --only=editor:html-check` pass. The full 32-gate browser run was attempted but stopped producing output with no Node/Chromium child processes; it was terminated, so no full-suite result is claimed. This is test-only; no UI/shader source changed.
- CHR-261 remains In Progress. The six planned algorithm children CHR-286–CHR-291, five-photo RawTherapee comparison, pipeline-stage capture sharpening, RAW corrections/reconstruction, and perf/memory budgets remain open as listed in Linear. Issue ID: CHR-261.

### 2026-10-08 — CHR-262 natural-reference probe correction

- Corrected the prior transparent-black probe diagnosis: it used Chromium's generic SwiftShader launch flag on Windows. Re-ran with the known-good ANGLE + SwiftShader flags against temporary natural references. The 1,628×470 Commons colour strip produced 2,295,480 changed RGB channels; the 900×900 B&W tutorial scan produced 2,414,227; both were non-black. Sources: Commons `Negative_Positive-Picture.jpg` and Foto-Kurs's Japanese-temple example. Temporary assets and probe were deleted.
- These are natural-image render checks only, not calibrated output comparisons: the colour image combines a negative, corrected negative, and positive; the B&W example is illustrative. CHR-262 remains In Progress pending numeric known-good colour/B&W pairs, real Tauri RAW runtime/build, actual multi-frame native roll behavior, and iOS. Issue ID: CHR-262.
- Publication: correction committed as `a02e7d86cba4bbc270f60eabf3a18255076202d7`, verified on `origin/main` by fresh fetch, ancestry check, remote SHA, and shipped DEVLOG grep.
### 2026-10-08 — CHR-249 Color Detail and Smoothness controls

- Added per-photo Color Detail and Smoothness controls to the Noise Reduction panel. Both are centered at 50 to preserve the existing renderer; lower Color Detail broadens chroma smoothing, higher values retain chroma edges, and Smoothness controls the spatial radius. Included controls in undo, session, reset, per-photo snapshot, paste, and unit metadata paths.
- `node test/noise_color_controls_ui.mjs` passes in Chromium against `portrait.png`: with NR off, slider movement stays exact identity (0 pixel delta); with Color NR at 90, Color Detail 0/100 changes 22,581/3,120 RGB samples (sum delta 27,061/3,120; max 3/1), Smoothness 0/100 changes 20,300/22,581 (sum 39,604/27,061; max 6/3); reset returns both controls to neutral 50, paste metadata includes both, snapshot restore is exact, 1:1 loupe and full render max difference is 0, and full-vs-160px-tiled output max difference is 0. No JS or GLSL errors.
- `node test/export_harness.mjs` rendered 35/35 fixture/recipe pairs with no GLSL errors. `node test/noise_contrast_ui.mjs` and `node test/sharpen_mask_ui.mjs` pass. `npm run ui:test` reports four existing unrelated Library/phone audit findings (token, narrow Library fragmentation, one small phone button, and phone contrast); the full editor gate run stopped at the wireframe-diff retry with no completion output. Snapshot-list cross-check reports only the two previously existing omissions `inpaint-size` and `exp-gps`; new controls are included.
- CHR-249 remains In Progress: AI denoise requires native model/job review; no verified Super Resolution model or Raw Details backend is present; remaining noise-control breadth, batch, masked parity, five-photo Lightroom 100% review, and native runtime/performance acceptance remain. Feature commit `9def3dbecfac944dd1510bfb064228323181bedb` is published on `origin/main`; fresh fetch, ancestry, remote SHA, and shipped-source grep verified. Issue ID: CHR-249.

#### Publication verification — CHR-249 noise-control gate hint

- Feature commit `8ac4e033` was integrated as `ccc2a2d2` and pushed to `origin/main` as a fast-forward. Focused browser test, `node --check`, `git diff --check`, and `npm run editor:gates -- --only=editor:html-check` passed in the integration checkout. CHR-249 stays In Progress for the broader acceptance gaps above.

### 2026-10-08 — CHR-249 noise-control gate hint

- Updated the zero-NR hint to name all five disabled dependent controls (Detail, Contrast, Color Detail, Smoothness and Highlight Desaturation). The Chromium behavior test now asserts the five rows are gated and every control is named.
- `node test/noise_color_controls_ui.mjs` passes: zero-NR pixel identity max delta 0, all five rows dimmed, snapshot restore max delta 0, and preview/loupe/tiled parity max delta 0. `node --check`, `git diff --check` and `npm run editor:gates -- --only=editor:html-check` pass (1/33 gates selected; this is not a full-gate claim). Issue ID: CHR-249; acceptance remains partial.

### 2026-10-08 — CHR-208 current-main acceptance correction
- Current `origin/main` already implements and the published `test/import_recipes.mjs` covers saved/copy starting edits through the ingest IPC payload, metadata/name preflight, primary/backup collision suffixing, and duplicate-skip behavior. The export UI persists the explicit GPS keep/remove choice and passes it to the shared TIFF metadata writer.
- Rebuilt desktop staging and opened the current-main import sheet in Chromium; the saved-recipe, destination, metadata, naming, starting-edit, and duplicate controls are visible. The current-main Rust GPS metadata regression passed: `tiff_meta::tests::gps_export_policy_preserves_or_removes_location_without_affecting_other_exif` (1/1). JavaScript syntax, Editor HTML validity, and `git diff --check` pass.
- Corrects older stale CHR-208 blocker notes: these three criteria are delivered; the focused Rust test is no longer link-blocked. Still open: real mixed-format ingest-to-native-export with on-disk checks for recipe metadata and unrelated sidecar fields, and live native UI/GPS path validation. Issue stays In Progress. Files: `DEVLOG.md` only; no production code changed.

### 2026-10-08 — CHR-270 previous-step comparison
- Added a rebindable `Compare to previous step` shortcut (default Shift+Space) that freezes the previous history snapshot while held and restores the current render on release, blur, or hidden-document transition. Comparison does not change recipe/history state or export output; made snapshot selector updates idempotent so restoring an unchanged selector does not disrupt the renderer.
- Added `test/before_after_previous.mjs`. Live Chromium validation with a real 512×384 sensor-dust photo changed 196,608 sampled pixels between before/current (MAE 95.80), verified release restoration and unchanged export SHA/recipe/history while held, and reported zero page/console errors. Temporary downloaded photo was removed.
- `node --check test/before_after_previous.mjs`, `node test/editor_html_validity_check.mjs`, and `git diff --check` pass. `npm run editor:gates` was attempted; it completed with 25 of 33 gates failing (including the 10 documented design-drift gates), so full-gate verification is not claimed. CHR-270 remains In Progress: previous-step comparison is checked; divider drag proof, named baseline selection, baseline slider values, tiled-export parity, and mask/crop/film/1:1/both-theme coverage remain open. Feature branch: `codex/chr270-prev-step-test-20261008`.

#### Publication verification — CHR-270 previous-step comparison
- Feature commit `70bf3e3fdbc28da4742f0b6331062daae24c36a3` is on verified `origin/main` at the same SHA. `git merge-base --is-ancestor` passed, and the shipped shortcut registration and compare-render handler were confirmed in `chromasmith-22.html`.
- Integration-checkout Playwright rerun passed with the repository portrait photo: 196,608 sampled pixels changed (MAE 101.86), export SHA `bbbe0ae6eb6f` unchanged while held, recipe/history unchanged, keyup restored the current image, and zero page/console errors. HTML validity, test syntax, and whitespace checks pass. The full 33-gate suite remains red as recorded above. Issue CHR-270 remains In Progress with only the previous-step criterion checked.

### 2026-10-08 — CHR-270 divider pointer-drag regression
- Extended `test/before_after_divider.mjs` to perform real pointer drags on vertical and horizontal split dividers and assert that before/after canvas clipping follows the measured split position. The test loads the repository portrait photo and still verifies keyboard nudges, limits, double-click centering, orientation, and recipe isolation.
- Live Chromium test passed: vertical split moved 0.500→0.694, horizontal split 0.510→0.624; both canvas clips tracked the final divider position. This closes CHR-270 criterion 1 alongside the already validated previous-step hold. The other four criteria remain open; issue stays In Progress.

#### Publication verification — CHR-270 divider pointer-drag
- Feature commit `b96df15c637e7e5cd0f204fd8d648b66f365af8c` is on verified `origin/main` at the same SHA; ancestry check passed.
- Integration-checkout rerun passed: vertical split moved 0.500→0.734, horizontal split 0.510→0.615, and clipping followed both positions. Test syntax, Editor HTML validity, and whitespace checks pass. CHR-270 remains In Progress with criteria 1 and 2 checked; criteria 3–6 remain open.

### 2026-10-08 — CHR-246 heal workload capacity
- Added `test/heal_capacity_ui.mjs`, which loads the repository's real portrait fixture in the editor and creates 128 healing spots through actual pointer input. It verifies 128 visible entries with unique IDs, edits and deletes spot 73, retains the other 127 spots, and records 3,169 ms for the 128 UI clicks with zero browser/page errors.
- The live Chromium capacity check, `node --check test/heal_capacity_ui.mjs`, `node test/editor_html_validity_check.mjs`, and `git diff --check` pass. Full `npm run editor:gates` completed: 21/33 pass and 12 existing design/inventory gates fail; no full-suite pass is claimed. CHR-246 remains In Progress; only the 128-spot workload criterion is newly evidenced here. Image-quality acceptance, tiled-export parity, and 100% review remain open. Files: `test/heal_capacity_ui.mjs`, `DEVLOG.md`.

### 2026-10-08 — CHR-268 real-fixture Survey detail verification
- Added `test/library_detail_real_fixtures.mjs` and a `?libtest=1` per-path image-byte override, using four distinct repository PNG fixtures to exercise eight actual rendered Library cells. At 1440×900 the view shows 8 cells in 4 columns; all four fixture pixel signatures differ. Each cell reaches 100% source scale with a 287×304 source ROI, normalized pan synchronizes across all 8 cells, and unlinking pan leaves the other 7 crop centers unchanged.
- The live Chromium flow also exercised per-cell Pick/Reject/Favorite, a keyboard 5-star rating, all 8 metadata strips on/off, and reported zero browser or console errors. This supports CHR-268’s linked 100% zoom/pan and 8-photo-at-1440 acceptance criteria; the ticket remains In Progress for Compare swap/promote, prefetch/no-flash, and other remaining coverage. Files: `desktop/library-ui.js` (test-only fixture override), `test/library_detail_real_fixtures.mjs`, `DEVLOG.md`.
- Published the CHR-268 evidence test to `origin/main` at `b9f272ded61dd7ad54e2aa629fabca75a7b6d375`; verified the remote ref after push. Syntax checks, Library content lint, focused real-fixture Chromium flow, and `git diff --check` pass. The full Editor gate suite remains 21/33 with 12 unrelated/baseline design, inventory, component, and isolated-worktree Playwright dependency failures. CHR-268 remains In Progress because Compare swap/promote and prefetch/no-flash are still open.

### 2026-10-08 — CHR-246 reviewed dust sync and patch export parity
- Re-ran `test/dust_sync_ui.mjs` on current `origin/main` in Chromium: 512×384 fixture, 1,178 repaired channels, 0 changes outside the selected spot, 0 change to the unapproved photo, exact preview/loupe/four-tile pixel parity, two reviewed approvals plus whole-batch undo, and zero page/console errors (5.594 s). The test identifies the copied source and verifies the target displays its matching `DC-S9` / `2026-07-20` capture metadata. This supplies current behavioral evidence for the reviewed sensor-dust-sync criterion.
- Strengthened `test/inpaint_ui.mjs` to compare the accepted repair through crop+90° rotation, full-resolution live preview, full export, and four 256px tiles. It passed with 6,528 changed pixels, 858 feather-edge pixels, 0 outside-mask changes, 0 recipe restore difference, 276×399 transformed output with 0 pixel difference, 512×384 preview with 0 difference, 4 tiles with 0 difference, and no inference replay or browser errors. The test's native bridge is mocked; native accepted-asset integrity/portability is covered by Rust tests already recorded in the ticket history.
- `npm ci` could not reach registry.npmjs.org (ENOTFOUND); focused Chromium tests used the already-installed Playwright/browser. A fresh `cargo test --locked inpaint::tests -j 1` could not get past `onig_sys`'s MSVC `lib.exe` archive step (LNK1114/error 5) in the shared target, so no new native test pass is claimed. CHR-246 AC5 and AC6 are supported by the focused behavior evidence; AC4 remains unchecked because natural person/pole trials show visible semantic smears, and AC7 remains open for acceptable 100% dust/wire/person quality. Files: `test/inpaint_ui.mjs`, `DEVLOG.md`.
- Published the test change to `origin/main` from a clean integration checkout: feature commit `1813bbf261db5e5a7cbc92cb02cc9e269058e186`, integrated commit `f885d601f1e3109f651749da354235fe1908c111`. Both focused Chromium regressions were rerun against the integrated source; remote ancestry and branch verification followed the push.
- The same-shoot metadata assertion is also published: feature commit `41b121df9cdab2469ff31865eeb54489fe55868e`, integrated commit `09d1ca12307432cbd3d280963f15f3d35a675d3b`. The integration rerun confirmed the matching capture day and camera, with two approved photos, one untouched photo, exact preview/loupe/tiled pixels, and whole-batch undo; origin/main advanced by fast-forward.

### 2026-10-08 — CHR-246 LaMa quality comparison
- Compared the published OpenCV Zoo LaMa ONNX artifact (92,591,623 bytes; SHA-256 `7df918ac3921d3daf0aae1d219776cf0dc4e4935f035af81841b40adcf74fdf2`; Apache-2.0 directory license) to the selected MI-GAN model with standalone ONNX Runtime 1.30 CPU inference on two real-photo masks. Person-removal on a 1024×1024 crop (119,339 selected pixels, 11.38%) took 1.64 s for LaMa vs 0.53 s for MI-GAN; LaMa removed the person but left an obvious soft/pattern-shifted path patch. Pole/crossarm on a 1024×1024 crop (60,278 selected pixels, 5.75%) took 1.61 s vs 0.57 s; LaMa removed most of the pole but left the crossarm/support and faint vertical traces. The comparison composite changed 0 pixels outside the selected mask.
- This was model-level CPU evidence only, not a running Chromasmith/Tauri validation. Temporary Unsplash and USDA public-domain fixtures, downloaded model weights, ONNX Runtime install, scripts and renders were removed. No model switch is justified by these results. CHR-246 stays In Progress: the two natural-quality criteria remain open; accepted-patch preview/export parity and same-shoot sensor-dust sync are already separately measured on main.
- Reference: [OpenCV Zoo LaMa README and license](https://huggingface.co/opencv/inpainting_lama/blob/main/README.md). No application code changed in this comparison.
- Publication verification: feature commit `f44186f3052e8e3f90970800b42a2f8700365e3c` is included in `origin/main` integration commit `7cd86fb79facee7aec7e2061f33116092a183095`; fresh fetch, `git ls-remote`, and `git merge-base --is-ancestor` confirmed the remote ref. `node test/editor_html_validity_check.mjs` and `git diff --check` passed. The Linear CHR-246 comment records the same hashes and keeps the two quality criteria open.

### 2026-10-08 — CHR-275 rebindable held brush erase
- Added an editable held-modifier action to the shared shortcut registry. The shortcut editor accepts modifier-only bindings for held actions; press/release phases handle the active state, and focus loss releases it. Brush cursor feedback and raster samples use the same temporary erase state as persistent Erase and Alt/Option pointer state; existing on-screen Erase remains available for touch/pen. The action appears in the shortcut guide.
- Extended `test/shortcut_registry.mjs` for modifier press/release, rebind to Shift, release while focus is in an input, blur cleanup, invalid binding rules, and coverage of all 56 registered actions. `node test/shortcut_registry.mjs`, `node test/editor_html_validity_check.mjs`, both test syntax checks, and `git diff --check` pass. `test/mask_raster.mjs` could not load in this sandbox because localhost navigation is denied (`ERR_NETWORK_ACCESS_DENIED`); opening the file build through the browser UI was also denied by browser URL policy. No live UI claim is made.
- CHR-275 stays In Progress: brush UI integration and undo behavior require live app verification, and heal/spot tool behavior and unrelated Alt gesture conflicts need further app-level coverage. Feature commit `45645933000b222e6facbe879d2dbb402a0f59ba` was integrated as `f993cb5734c8df7b38bf06b7053897a715dcc7e`; `git ls-remote origin refs/heads/main` matched the integration commit and ancestry verification passed. Focused registry/HTML checks passed on the integration checkout. `npm run editor:gates` reported 7/33 pass and 26 failures, principally unavailable Playwright in the clean checkout; the focused raster browser test was blocked by localhost access policy.

### 2026-10-08 — CHR-249 Detail panel acceptance evidence
- Re-ran `node test/sharpen_mask_ui.mjs`, `node test/noise_contrast_ui.mjs`, and `node test/noise_color_controls_ui.mjs` against current `origin/main` source in Chromium. Sharpen amount changed 32,980 channels (sum 75,539; max 12), mask protected output (20,976 channels; sum 61,795), and radius changed 56,988 channels (sum 195,802; max 17); zero amount/radius/mask identities and recipe restore had max error 0. Alt mask preview was grayscale with range 0–255.
- Luminance NR contrast 0 changed 3,528 channels (sum 4,304), 50 retained less smoothing (2,388 channels; sum 2,388), and 100% restored exact source luminance (max error 0); snapshot parity max error 0. Color Detail and Smoothness changed rendered pixels; zero-NR identity and snapshot restore max error 0. Full, 1:1 loupe, and tiled output matched exactly on 512×384 (max error 0). Each focused browser test reported no page or shader errors.
- CHR-249 AC1 is checked in Linear. AC2–8 remain incomplete. `node test/editor_gates.mjs --only=behavior --jobs=8` started after staging but remained silent and was interrupted; no full-gate pass is claimed. Files: `DEVLOG.md` only; no product change in this evidence update.
- Publication verified: feature commit `1f1756af` was cherry-picked as `ec1742f9fb654b392b221f15720b463bb2ba7065`; fresh `git ls-remote` matched `origin/main`, and `git merge-base --is-ancestor ec1742f9 origin/main` passed. Shipped `chromasmith-22.html` contains build `1.1008D`. `node test/editor_html_validity_check.mjs` passed; full Editor gates were attempted but did not complete with output.

### 2026-10-08 — CHR-269 advisory time-group best-frame review (partial)
- In the CHR-269 isolated feature worktree, capture-time groups now show a deterministic advisory candidate from the catalog focus score, an explanatory reason, and Previous/Next override controls. The chosen candidate is moved to the front of its group only after a counted cull-start confirmation; cancel leaves the group picker open and labels unchanged. Unknown scores remain unranked. Score selection scans each group linearly so a large burst does not sort all candidates.
- Updated the real-browser `test/library_culling.mjs` flow to verify highest-score direction, manual override/reason, explicit count, cancel/no label changes, and keeper-first cull order. PASS: 60s→2 / 15s→5 groups, missing-time isolation, cull preview/filmstrip 496px/78px, fullscreen, auto-advance/undo/failure paths and four-photo paging; 0 browser/console errors. Updated `test/library_cull_50k.mjs` for the current count label and bounded recommendation controls. PASS: 50,000 records; 2→16,668 groups; 50 mounted groups; grid 2,537 nodes; regroup 18.8ms; next-page paint 98.6ms; 0 browser errors. `node --check` for changed JS and `git diff --check` pass.
- `npm run editor:gates` completed 21/33 PASS, 12 pre-existing design/inventory failures: inventory, responsive, wireframe-diff, snap-check, token-check, axe-check, icon-check, motion-token-check, hover-focus-matrix, surface-coverage, components-check, catalog-visual. It did not report a new culling failure. Validation used the served Chromium desktop preview, not native Tauri/WebView2.
- CHR-269 stays In Progress and no whole acceptance criterion is newly checked: near-duplicate joining, blur score filtering, closed-eye/expression model, background jobs, and labelled precision/recall remain unimplemented or unvalidated. Files: `desktop/library-ui.js`, `test/library_culling.mjs`, `test/library_cull_50k.mjs`, `DEVLOG.md`.

#### CHR-269 publication verification
- Feature commit `930c3bde` is integrated on `origin/main` as `36e5b15a3e0b368610c39ff3896e5f08db1baace`. After push, `git fetch origin main` and `git ls-remote origin refs/heads/main` both returned `36e5b15a3e0b368610c39ff3896e5f08db1baace`; `git merge-base --is-ancestor 36e5b15a origin/main` passed and `git grep` found the shipped score-ranking implementation. The two focused browser tests were rebuilt and rerun on the clean integration tree: culling flow passed; 50k gate passed (regroup 18.8ms, page paint 98.3ms, 0 browser errors).

### 2026-10-08 — CHR-267 delete-to-trash regression fixture repair (partial)

- Fixed `test/library_cull_delete.mjs`: load capture-time fixture data, select the group before entering cull view, confirm the cull-start dialog, and compare the rejected file against capture-time cull order. Chromium verification passes for reject-without-delete, count and confirmation text, cancel, and exactly-one `trash_file` IPC call; `node --check` passes.
- The browser harness mocks `trash_file`, so this does not validate the Windows Recycle Bin handler or end-to-end Tauri IPC. CHR-267 acceptance criterion 3 remains unchecked pending native-app verification; no issue criterion was newly completed.

#### Publication verification — CHR-267 cull-delete fixture repair

- Test fix `ed8cee4d` is integrated as `527428258f8e32c646c0c73ece941378e3c4ee24` on `origin/main`. Fresh fetch and `git ls-remote` matched the remote tip; ancestry and source-content checks passed. Focused Chromium regression passes on integrated source. CHR-267 remains In Progress; native WebView2/Windows Recycle Bin proof and all other open criteria remain outstanding.

### 2026-10-08 — CHR-269 join near-duplicate and capture-time cull groups (partial)

- Added an explicit selected-photo near-duplicate scan to cull review. Matching perceptual-hash clusters now join otherwise separate capture-time bursts; the keeper reason includes duplicate evidence, and the existing manual candidate override/confirmation flow remains advisory. Files: `desktop/library-ui.js`, `test/library_culling.mjs` (CHR-269).
- Live Chromium UI regression: 10 selected photos; 60-second grouping 2 groups, 15-second grouping 6 groups; mocked near-duplicate hashes rejoined two captures 120 seconds apart (6→5 groups); highest-focus keeper/reason and manual override passed; large preview/filmstrip measured 496/78 px; no browser/console errors. CHR-267 50k scale gate also passed: regroup 26.4 ms, 50/50 groups mounted, next page 149.1 ms, 0 errors. Existing `library_perf.mjs` hash exactness and 3,000-member worst-case passed (212 ms); unrelated grid DOM budgets failed at 8,554/8,000 and 6,471/6,000.
- CHR-269 AC1 is now supported by the grouped UI flow; the issue remains In Progress. The hash IPC is mocked in the UI regression. Blur scoring/filtering, eye/expression model, durable offline jobs, counted suggestion-apply action, and labelled precision/recall remain open. Full `npm run editor:gates` completed with 20 passes and 13 existing design/catalog failures (inventory, responsive, wireframe-diff, snap-check, token, axe, icon, motion, hover-focus, zoom, surface coverage, components, catalog visual); Chromium gates are not native Tauri verification.

#### Publication verification — CHR-269 near-duplicate cull review

- Feature commit `9ddeb259` is integrated on `origin/main` as `62f37117f151b5eabe1bd642862852d42e601c57`. A fresh fetch and `git ls-remote` matched this tip; ancestry and shipped-source checks passed. Integrated-source Chromium cull test passed with 2→6 capture groups, 120-second near-duplicate join to 5, manual override, 496/78 px preview/filmstrip, and zero browser errors.
- AC1 is checked in Linear; CHR-269 remains In Progress. The UI regression uses mocked perceptual hashes; labelled precision/recall and real-catalog/native Tauri behavior are not claimed.

### 2026-10-08 — CHR-272 always-available reset-to-default (partial)

- Added a separate “Reset default layout” action to the Workspace Customize dialog, with confirmation through the existing full `csLayoutReset()` path; named workspace save also snapshots the current section-collapse map. Reset clears panel width, section collapse, and control layout overrides while retaining photo edits.
- Chromium behavior passed in `test/workspace_named_flow.mjs`: save a named layout, switch/apply after reload, preserve exposure at 27 in both live control and recipe snapshot, delete the layout, expose/click reset, clear the three custom layout keys, and retain exposure at 27. `test/workspace_presets.mjs`, `test/workspace_layout_files.mjs`, Editor HTML validity, syntax and whitespace checks passed.
- `npm run editor:gates` completed 20/33 PASS; the same 13 design/catalog gates fail (inventory, responsive, wireframe-diff, snap-check, token-check, axe-check, icon-check, motion-token-check, hover-focus-matrix, zoom-check, surface-coverage, components-check, catalog-visual). No native Tauri run was made. CHR-272 stays In Progress pending publication and reconciliation of any remaining workspace acceptance evidence.
- Follow-up: served the focused flow over localhost and retained strict page/console error checks; named save/switch/delete/reset plus edit preservation passed.

#### Publication verification — CHR-272 localhost test follow-up

- Follow-up feature commit 8d14be236a279b947490064d62c1e19a56113941 integrated on origin/main as c2ae41cd (pending push). On the integration checkout, localhost Chromium named workspace flow and Editor HTML validity passed; strict browser page/console checks reported no errors.


- Final publication correction: git fetch and git ls-remote origin refs/heads/main both verified 7aed89174a9c59680d16995dbf98e025c6d42883 contains CHR-272 reset feature commit 904b829437449cbbcbcd07e4e1254e2507126cdf and localhost test commit c2ae41cd (squash/abbreviated integration record above). Linear reset criterion checked; issue moved to In Review; not Done.

### 2026-10-08 — CHR-249 Detail/Noise Reduction batch-apply evidence

- Extended `test/recipe_batch_ui.mjs` to exercise the real Library selective-paste UI for three selected photos. Sharpen Radius/Mask and Noise Reduction Luminance/Contrast/Color Detail were applied; each target retained its distinct Grain/Lens values, a fourth photo stayed byte-identical, retry completed the failed target, and batch undo restored each original recipe. Dark and light Chromium runs passed with zero page/console errors and zero failed resource responses; the test uses mocked native IPC.
- `npm run library:batch-test` passed 7/7 journal/unit cases plus the dark/light browser flow. `node test/editor_gates.mjs --jobs=8` completed 21/33 PASS; 12 existing failures: inventory, responsive, wireframe-diff (2 attempts), snap-check, token-check, axe-check, icon-check, motion-token-check, hover-focus-matrix, surface-coverage, components-check and catalog-visual. Zoom-check passed. `node --check test/recipe_batch_ui.mjs` and `git diff --check` passed.
- Issue ID: CHR-249. AC6 batch apply is now demonstrated for Detail and rendered Noise Reduction settings; AI model jobs, licensed Super Resolution, RAW refinement, Lightroom parity references and five-photo review remain open. Status remains In Progress. Files: `test/recipe_batch_ui.mjs`, `DEVLOG.md`.

#### Publication verification — CHR-249 batch-apply slice

- Feature commit `4f247d7c4e08b5ffafb48657d5b3ccdd1558b4dd` was integrated as `999764f8f880062045c4b3ca6eee399a457fc27f`. Fresh fetch and `git ls-remote` both returned `999764f8f880062045c4b3ca6eee399a457fc27f`; the integrated test source contains the Detail/Noise Reduction batch assertions.
- `npm run library:batch-test` passed 7/7 journal unit tests and the integrated dark/light Chromium UI flow. The run recorded exact per-photo recipe preservation, unselected-photo identity, retry, exact undo, and no page/console/resource errors. AC6 is now checked in Linear; CHR-249 remains In Progress for the other open criteria.

### 2026-10-08 — CHR-268 Compare pane acceptance evidence

- Extended `test/library_survey.mjs` to drive a selected three-photo Compare session in Chromium: two rendered canvases, right-pane cycling, Enter promotion swapping pane photos, pane reassignment, and Tab focus switch all passed. Existing Survey capping, ratings, flags, removal, and responsive reflow also passed; browser page/console errors and failed resource responses were zero.
- `node --check test/library_survey.mjs` and `git diff --check` passed; `node tools/scripts/build-desktop.mjs` generated the test bundle. The first full editor-gate run could not resolve Playwright from the feature worktree; rerunning from the integration checkout with dependencies started but returned no gate results for over two minutes and was stopped, so the suite result is incomplete. A Tauri CLI `build --no-bundle` with the VS 2022 x64 environment loaded failed while building `onig_sys`, before application compilation; native Compare, image quality/prefetch, and remaining review acceptance were not verified.
- Issue ID: CHR-268. Compare presentation, selection cycling, swapping/promoting, and focus behavior are now browser-tested; prefetch/no-flash and five-photo quality review remain open, so status remains In Progress. Files: `test/library_survey.mjs`, `DEVLOG.md`.

### 2026-10-08 — CHR-208 native JPEG/PNG sidecar export repair

- Reproduced and fixed metadata loss: ordinary JPEG/PNG exports now read the authoritative Library XMP sidecar through `read_export_sidecar`, merge its RDF descriptions into the export packet, and preserve unknown fields. Invalid/unreadable sidecars and oversized JPEG packets fail explicitly rather than silently dropping imported metadata; sidecar GPS attributes/elements honor the export toggle.
- Real Windows WebView2 IPC fixture passed: JPEG+PNG import, exact primary/backup XMP equality, unrenamed duplicate re-import (0 copied, 2 skipped), and four JPEG/PNG exports retaining creator, copyright, caption, project/job, keyword and unrelated custom XMP. GPS sidecar keep/remove and invalid-XML checks passed. Focused import browser regression, HTML validity, test syntax and whitespace checks passed. Native validation used a temporary AI-resource-free build configuration; generated frontend had to be staged into the binary runtime directory to replace stale files.
- CHR-208 stays In Progress: renamed re-import still creates duplicates, and TIFF/WebP/RAW metadata coverage plus saved-job-recipe native UI end-to-end remain unverified. Files: `chromasmith-22.html`, `desktop/src-tauri/src/main.rs`, `test/import_metadata_native.mjs`, `DEVLOG.md`. No broader native/model acceptance is claimed.

#### Publication verification — CHR-208 sidecar metadata export

- Feature `f7e25397` is published as `8af4b0654bfad103f6a5086ae18bf0364ea89af6`; fresh fetch and `git ls-remote origin refs/heads/main` matched, and ancestry verification passed. Integrated-source native fixture passed again with four metadata-bearing JPEG/PNG outputs, exact backup XMP, and two duplicate skips. CHR-208 remains In Progress; open criteria are not checked from this bounded fixture.

### 2026-10-08 — CHR-201/CHR-202 real native failure/retry acceptance

- Added `test/export_recovery_native.mjs`: actual WebView2 render and Rust filesystem writes for 20 photos x Archive/Proof/Social recipes. A directory at one explicitly-overwrite output filename causes a real write failure; 59 files succeed, the result persists after the completion pill expires, and retry after removing only that directory produces 60 files with exactly 20 per destination.
- SHA-256 checks prove all 59 successful outputs remain byte-identical after failed-only retry; native suffix/skip preserve an existing sentinel, prior destination restoration is confirmed by a subsequent real write, and `reveal_in_finder` succeeds on the recovered file. Two focused native runs passed. No export IPC was mocked; the native validation build excluded unrelated AI resource bundles.
- CHR-202 AC5 is now demonstrated; CHR-201 native recovery/path command blocker is resolved by this bounded test. Keep both In Review, never Done. Files: `test/export_recovery_native.mjs`, `DEVLOG.md`; no product behavior changed in this slice.

#### Publication verification — CHR-201/CHR-202 native recovery

- Feature `48791e42` integrated as `7b396b4898137be88368b643483ead245ea076f7`; fresh fetch and remote ls-remote matched and ancestry passed. Integrated native regression passed with 60 outputs, 59 unchanged hashes, real failed-write retry, destination restoration, suffix/skip and Explorer reveal-command success. CHR-202 AC5 checked; CHR-201 and CHR-202 In Review, not Done.

### 2026-10-08 — CHR-205 native bundle verification and remaining scope

- Focused `cargo test --locked --bin chromasmith --features tauri/custom-protocol -j1 catalog_backup::tests` passed 4/4 with real Windows Rust: live-WAL snapshot/integrity, multi-store staged bundle capture/restore, tamper/path-traversal rejection and existing-destination refusal. Generated desktop frontend and temporary `TAURI_CONFIG` excluding AI bundle resources removed the earlier build blockers; MSVC ran outside the sandbox.
- Source audit confirms albums/subjects, native DCP LUTs, cache registries, supplied browser preferences and reachable photo XMP are captured; the test uses a two-photo catalog with one missing sidecar. It does not establish relationship/version/people/keyword semantic recovery or browser IndexedDB LUT/session asset completeness. The restore command publishes a verified separate folder; it does not activate it into a clean installed app or relink paths across machines.
- Significant remaining work: startup activation/rollback, multi-root relinking across path-bearing stores, browser-asset inventory and a representative clean-install/cross-machine fixture. CHR-205 stays In Progress with AC1/AC4/AC5 open. Files: `DEVLOG.md` only; no additional criteria checked.

#### Publication verification — CHR-205 focused native suite

- Feature evidence `2949964b` is published as `632a2389663db7c013b564cc796bb3149a6575e5`; fresh fetch and remote ls-remote matched. Rust 4/4 passed. Remaining activation/relink and complete-store fixture gaps are documented in Linear; CHR-205 remains In Progress.

### 2026-10-08 — CHR-275 rebound brush erase repair

- Reproduced the actual app-level bug: rebinding temporary erase to Shift changed held state/cursor, but pointer painting still read hard-coded Alt; the old Alt binding continued erasing. Pointer-down/move and cursor now share the registered held state, with hard-coded Alt cursor listeners removed.
- Extended `test/mask_raster.mjs` to exercise shortcut registry -> pointer painting and stationary cursor press/release, retained size/flow, old-binding removal, cleanup, undo/redo and raster round trips. Browser checks passed; real native WebView2 ran 35/35 PASS. Shortcut registry (56 actions), HTML validity, test syntax and whitespace passed. Native test mode explicitly enters Editor before dispatching shortcuts.
- CHR-275 rebinding criterion is now demonstrated; keep In Progress for full feather/density parity, pen/touch acceptance, Heal/Spot erase targeting and full stroke/conflict coverage. Files: `chromasmith-22.html`, `test/mask_raster.mjs`, `DEVLOG.md`. Old CHR-202 checkout removed only after clean-status, exact published-source/test comparison and preservation-branch verification; branch `codex/chr202-metadata-policy` retains `962f6a3d`.

#### Publication verification — CHR-275 rebound erase

- Feature `b0103a2c` integrated as `ea3a56c7d3f9cfebc21c913ead0a2a23aeecb7fc`; fresh fetch/ls-remote matched and ancestry passed. Integrated native WebView2 test passed 35/35. Rebinding AC checked in Linear; remaining criteria stay open and status In Progress.

### 2026-10-08 — CHR-262 native backend blocker correction

- The native test binary built for the focused backup validation passed all 9 `film_negative::tests` (scalar/table identity, channel ratios, reference mapping, range/finite validation and original-coordinate sampler). The same binary passed `import_recipe_metadata_merges_xmp_and_keeps_duplicate_and_backup_rules` 1/1 for CHR-208. These focused tests run actual Rust; no model backend was used.
- Earlier `onig_sys`/missing-resource compilation blockers are superseded for these tests by the unsandboxed MSVC setup and resource-free validation configuration. This is not a RAW/TIFF negative shoot or photographic reference comparison; checked acceptance is unchanged.
- CHR-262 significant remaining validation: real colour and B&W negative RAW/TIFFs paired with accepted known-good conversions and tolerances, normal-grade/export integration on those files, and iOS/WebView testing unavailable on this Windows host. In Progress; no criterion newly checked. Evidence files: `DEVLOG.md` and Linear comments.

### 2026-10-08 — CHR-199/CHR-268 native source-resolution evidence

- Made `test/library_detail_native.mjs` reproducible with deterministic mixed-size local JPEG fixtures and installed-Playwright override; harness now dismisses the first-edit guide and explicitly enters full Library. Both Compare panes are measured against independently decoded original source crops, rather than fitted-canvas enlargement.
- Native WebView2 passed at 1440x900: 1024x768 and 1280x960 sources at scale 1; original crop MAE A=0.3115257/B=0.3120605, max error 1; linked pan, independent unlinked pane, rapid reassignment, metadata strips, Editor-selection preservation and eight Survey cells with bounded native canvases/scrollable layout. No page errors. Fixtures are synthetic, not natural-photo quality sign-off.
- CHR-199 native source-resolution criterion is now demonstrated; In Progress for remaining linked/source/rating/winner and advisory-focus criteria. CHR-268 selection prefetch/no-flash remains open; no checkbox newly checked there. Files: `test/library_detail_native.mjs`, `DEVLOG.md`; no product source changed in this slice.

#### Publication verification — CHR-199/CHR-268 source detail

- Feature `d964d520` integrated as `93c874aaaecf0b8cd84c9afa059ede6037bf605e`; fresh fetch, remote ls-remote and ancestry passed. Integrated test syntax/whitespace checks passed; native product source matches the measured test run apart from BUILD. CHR-199 source-resolution AC checked; CHR-268 prefetch/no-flash remains open. Both In Progress.

### 2026-10-08 — photo-ticket continuation handoff

- Added `docs/photo-ticket-continuation-2026-10-08.md` with verified publication/evidence for CHR-201/202, CHR-208, CHR-275, CHR-199/268, CHR-205 and CHR-262; 201/202 In Review, all other incomplete tickets In Progress, none Done.
- Recorded significant remaining implementation/validation boundaries for CHR-200/205/208/244/246/249/262/267/268/269/271/275/199 in the handoff and matching Linear comments. Missing model/reference/platform evidence is separate from substantial unfinished backend work; earlier general native build blockers are superseded by passing focused native runs.
- Preserved dirty root tracked files, exact-file task commits, clean integration and remote publication verification. Old CHR-202 checkout removed only after publication/preservation checks; new worktrees and ignored evidence retained. Files: `docs/photo-ticket-continuation-2026-10-08.md`, `DEVLOG.md`.

#### Publication verification — consolidated photo-ticket handoff

- Handoff feature `983ac91d` is published as `d07ed5f0c18a54adc12605895a62755c0dfd463c`; fresh fetch and remote ls-remote matched. Ancestry checks confirmed CHR-208 `8af4b065`, CHR-201/202 `7b396b48`, CHR-275 `ea3a56c7` and CHR-199/268 `93c874aa` remain on main. Integration is clean; root tracked dirty state is unchanged. Validation-only app closed; retained worktrees preserve commits and ignored evidence.

### 2026-10-08 — CHR-195 tutorial sample visibility
- Fixed the native welcome/first-edit sample action leaving the full Gallery over a successfully loaded sample. The action now awaits loading, closes the Gallery through its public toggle, and selects Studio.
- Files: chromasmith-22.html and test/onboarding_sample_native.mjs. Real WebView2 validation passes from full Gallery in both themes through sample visibility, look, comparison, and output navigation; failed fetch preserves Gallery/stage and the bundled sample hash stays unchanged.
- Focused HTML validity, test syntax, and whitespace checks pass. Native picker cancellation, actual first-edit export/reveal, migration, and accessibility remain outside this regression; CHR-195 remains In Progress with acceptance boxes unchanged.

### 2026-10-08 — CHR-195 sample fix publication verification
- Published feature 8250148d as 893c568b35de48bcbfc362c8b394e84a5c062ded on origin/main; git ls-remote matched the integration HEAD after the fast-forward push. Integrated native sample regression and HTML validity checks pass.
- Updated the existing debug EXE's adjacent dist with the published frontend; all AI model resources are retained. Diagnostics captured the live Gallery obstruction with no freezes; an unrelated catalog_hq_offline_list missing-table error was also recorded and is not treated as tutorial validation.

### 2026-10-08 — CHR-249 reproducible Lightroom comparison kit
- Added a seeded generator for five 2048×1536 16-bit sRGB TIFF fixtures: edges/frequencies, luminance/chroma noise, fibres/texture, atmospheric veil and colour ramps. Exact TIFF reread assertions, ICC tags, source hashes and a contact sheet make comparisons reproducible.
- Added a 20-export isolated-control protocol and filename matrix covering neutral baselines, sharpening detail/radius/masking, manual NR, Texture/Clarity/Dehaze and two Super Resolution runs. Generated kit is preserved in root test/output/chr249-lightroom-kit and its ZIP.
- Synthetic TIFFs do not establish natural-photo quality, RAW AI denoise or demosaic refinement. Lightroom exports/user review are pending; CHR-249 remains In Progress with acceptance unchanged.

### 2026-10-08 — CHR-208 mixed-format native metadata evidence
- Added a reproducible native regression generating WebP/TIFF sources alongside JPEG/PNG; all four ingest with metadata, paired backup XMP matches, and unchanged re-import skips all four.
- Eight real JPEG/PNG exports retain creator/copyright/caption/job/keywords and an unrelated custom XMP field. Existing GPS merge/removal and invalid-XMP checks pass. Files: test/import_metadata_mixed_native.mjs.
- This is direct native IPC/export evidence, not saved-job UI or sensor RAW coverage; renamed re-import duplicate handling remains open. CHR-208 stays In Progress; no broader acceptance checkbox inferred.

### 2026-10-08 — CHR-249 / CHR-208 publication verification
- CHR-249 fixture generator/protocol published at 7b4bdbd796259dacef07feb21346ae122a908dbc; CHR-208 mixed-format regression published at ccd5a8d9fa20a698e4c089e39091a6700290dc2a. Remote main hash matched after each fast-forward push; integrated generator and mixed-format native regression pass.
- Lightroom kit and reference ZIP remain preserved in root test/output; native fixtures remain ignored in their test worktrees. Neither ticket is Done; Lightroom quality evidence, RAW/saved-recipe coverage and renamed duplicates remain open.

### 2026-10-08 — CHR-208 renamed duplicates and native saved-job acceptance
- Added streaming content matching for same-size/same-extension renamed destinations, retaining the existing name/size fast path and caching destination hashes per scan. Scan, preview and import agree; unrelated same-size bytes and missing destinations are not skipped. Preview wording describes both paths.
- Files: desktop/src-tauri/src/ingest.rs, desktop/library-ui.js, test/import_recipes.mjs, test/import_recipe_ui_native.mjs. Focused Rust ingest suite 14/14 and installed-Chrome recipe regression pass. Real native saved/reselected recipe imports JPEG/PNG/WebP/TIFF under job names, verifies media/XMP backups, skips renamed repeat 4/4 and exports eight metadata-preserving outputs.
- The test supplies the folder chooser result and observes real IPC (including unchanged binary headers); native scan/copy/preview/export are not mocked. CHR-208 AC3/AC5 now supported for this four-format fixture; no sensor RAW breadth inferred. Move to In Review after verified publication, never Done.

### 2026-10-08 — CHR-208 saved-job publication verification
- Renamed-duplicate feature 24637b43 is published as 0e96431b2390ba4e285c1eb7e270743f7e620daf; remote main matched after push. Integrated native saved/reselected mixed-format job test passes with 8 outputs and 4/4 renamed skips.
- Linear AC3/AC5 checked from this evidence and status In Review (not Done). Four-format fixture coverage is explicit; genuine RAW breadth is not claimed. Existing AI-enabled native executable and integrated runtime frontend are preserved.

### 2026-10-08 — CHR-275 shared brush feather and density
- Added independent Feather and Density controls to raster-mask paint; the same falloff and coverage limit apply to temporary erase. Defaults preserve legacy pixels exactly; zero density/flow is inert and lower density does not weaken stronger existing coverage.
- Files: chromasmith-22.html, test/mask_raster.mjs, test/brush_settings_ui_native.mjs. Native raster suite 43/43 passes including non-default modifier release, repeated density bounds, undo/snapshot/render identity. Focused native new-control layout/wiring passes at 1440/1024 in both themes; targets are at least 28px. HTML validity/syntax/whitespace pass; broad Editor gates intentionally omitted per user instruction.
- CHR-275 AC1 now has mouse/native brush evidence; Pencil/touch, Heal/Spot targeting and complete conflict coverage remain open. Keep In Progress and do not infer the device criteria.

### 2026-10-08 — CHR-275 brush-settings publication verification
- Feature babb7a0e published as e32a14ac9a9a9410d769d7207abc61b9ebf37b1a; remote main matched after push. Integrated native raster suite 43/43 and affected-control UI check pass. Conflicts were limited to append-only DEVLOG and BUILD; newer CHR-208 behavior was preserved.
- CHR-275 AC1 checked from mouse/native evidence; device, Heal/Spot and complete modifier conflict criteria remain open. Updated runtime frontend retains native renamed-import fix and full AI resources.

### 2026-10-08 — CHR-275 Heal/Clone erase targeting
- Added temporary rebound-modifier and on-screen repair erase. Source-space gesture intersections remove stored Heal/Clone circles and strokes, retain untouched operations, cancel on blur, and commit one undo snapshot per gesture; donor selection remains available outside erase.
- Files: chromasmith-22.html, test/heal_erase.mjs. Focused Chrome and native WebView2 tests pass 7/7: target/stroke geometry, multi-repair gesture, one undo, rebound Shift, old Alt paint, blur cancellation, rotated/cropped target. Native harness waits for the actual visible editor pointer target after Gallery startup. HTML validity and whitespace pass.
- CHR-275 remains In Progress: physical Pencil/touch and exhaustive mask/context conflict verification remain open. This validates Heal/Clone behavior without inferring those broader criteria.

### 2026-10-08 — CHR-275 repair-erase publication verification
- Feature 2ff427f1 published as 3bbd694e46b1bf8227c8de3e89e35a3fdd2ac420; remote main hash matches and ancestry verified. Integrated native repair test passes 7/7 and HTML validity passes.
- Linear evidence comment records the repair behavior while device/every-mask/exhaustive conflict boxes remain open; issue stays In Progress. Runtime frontend updated without replacing AI resources.

### 2026-10-08 — CHR-268 native prefetch/transition validation
- Extended test/library_detail_native.mjs with explicit observation-only CDP source interception: inspect existing prefetch/cache and pause its queue to demonstrate exact visible pixel retention during three rapid Compare replacements and all eight Survey rerenders. No production viewer behavior changed.
- Native WebView2 synthetic mixed-resolution fixture passes: next-image prefetch, final replacement wins, identical pending pixels/canvas identities, cache 4 entries / 1,488,928 pixels (<4M cap), linked/unlinked detail, source ROI MAE ~0.312/max1 and eight-photo layout; no page errors.
- CHR-268 final prefetch criterion is supported by this evidence. Keep In Review after verified publication, never Done; physical RAW timing and user visual sign-off are not inferred from these synthetic JPEG fixtures.

### 2026-10-08 — CHR-268 transition-test publication verification
- Feature 795ca1be published as ee00338f266a68725000ae66d1eee451d4665cac; remote hash and ancestry verified. Integrated test syntax passes; production viewer unchanged, native transition/source-detail test passed before integration.
- Linear AC5 checked and issue In Review (all 6 criteria), never Done. Feature checkout moved outside the integration checkout with Git worktree move, preserving its native fixture/results and commit.

### 2026-10-08 — CHR-205 reusable user assets and preference inventory
- Added a coherent readonly IndexedDB user-LUT snapshot, portable base64 byte records, native user-assets.json checksum/semantic verification and staged restore preservation; built-in LUT caches stay excluded. Fixed omitted styles, sessions, import/export presets, shortcuts, layout and export preferences while excluding credentials and transient active jobs.
- Files: chromasmith-22.html, desktop/library-ui.js, desktop/src-tauri/src/catalog_backup.rs, test/library_backup_ui.mjs, test/library_backup_assets_native.mjs. Rust backup tests 5/5, two-theme laptop UI, native UI/IPC exact LUT byte identity, manifest verification, staged restore identity and corrupt-file rejection pass. Native test uses an isolated catalog/profile and restores the prior last-backup record. HTML/syntax/whitespace pass.
- CHR-205 stays In Progress with incomplete criteria open: complete cross-store capture/writer fencing, restart-safe activation/rollback, clean-install semantic equivalence and cross-machine root relinking are still unfinished. Recovered disk space only by removing two clean feature worktrees after remote content/ancestry verification and stale generated PDBs; dirty root and AI resources preserved.

### 2026-10-08 — CHR-205 Windows backup long-path correction
- Integrated native verification exposed SQLite snapshot failure only at the longer destination; a shorter controlled path passed. Backup SQLite connections now use Windows verbatim paths, including integrity/checksum/count verification, fixing nested staging paths beyond MAX_PATH.
- Focused Rust backup suite 6/6 passes, including a >300-character snapshot destination. Rebuilt native app passes the originally failing destination: actual UI/IPC creation, exact user LUT bytes, manifest verification, staged restore identity and corruption rejection.
- Commit-hook disk exhaustion truncated only the task HTML; recovered its exact asset helper from a separately copied/hash-verified generated frontend before restoring the base. Remaining task files were likewise preserved/hash-verified. Space recovered from published clean feature checkouts; no dirty root work or AI resources removed. Incomplete CHR-205 activation/relinking criteria remain open.

### 2026-10-08 — CHR-205 assets/path publication verification
- Features a309fd9e + 592ff4f8 published as 4d47492a + be4ebc8e2d9a9133d146ed961fc3c1bfaa5a1254; remote hash/ancestry verified. Integrated native asset backup/restore/corruption test passes at the formerly failing long destination; equivalent rebuilt backend matches integrated Rust source.
- Linear evidence updated without checking unfinished criteria; issue stays In Progress. Latest native executable retains AI resources and runs an isolated validation catalog/profile; incomplete activation/rollback/root mapping remains documented.

### 2026-10-08 — CHR-267 confirmed native Trash evidence
- Added test/library_cull_trash_native.mjs using four generated JPEG fixtures and actual native cull/sidecar/system-trash IPC. Reject preserves originals; undo clears the reject; count/name confirmation cancels without deletion; confirm removes only the rejected photo.
- Native Windows test passes: exact original and XMP SHA-256 bytes found in Windows Recycle Bin via Shell namespace, three survivors unchanged. Observed hidden known-file extensions handled without assuming unsupported OriginalFileName property. Fixtures are disposable and recoverable; no existing photos were targeted.
- Supports CHR-267 AC3; keep In Progress with RAW timing, rebindable auto-advance coverage and every-action/in-app trash undo open. Found rebound Pick/Reject and rating keys bypass the cull advance path; continuing implementation. Colour-label requirement conflicts with current explicitly removed colour UI and awaits user direction.

### 2026-10-08 — CHR-267 native Trash publication verification
- Feature ee8278a9 published as 346ff891e93b6c1a359e072fbe48fe2ac2e42d14; remote hash/ancestry verified. Integration conflicts were append-only DEVLOG/BUILD; newer CHR-205 backup behavior retained.
- Linear AC3 checked from actual Windows Recycle Bin byte evidence; issue remains In Progress for remaining keyboard/RAW/undo scope. Test fixtures stay recoverable and root changes are preserved.

### 2026-10-08 — CHR-267 rebound saved-action auto-advance
- Routed rebound Pick/Reject and star ratings through one saved-write cull advance boundary. Rating writes report success and restore rendered stars on failure; failed or superseded metadata does not advance. Completing a write after navigating/re-entering cull cannot move the newly focused photo.
- Files: desktop/library-ui.js, test/library_culling.mjs, test/library_cull_trash_native.mjs. Focused Chrome cull/group/fullscreen test passes. Native rebound F7/F8/F9, paused advance, old-binding suppression, actual XMP-directory collision rollback and delayed-real-response navigation pass; native Trash byte identity still passes.
- CHR-267 stays In Progress. Colour-key criterion awaits decision because colour UI was explicitly removed; 45MP RAW performance and every-action/in-app Trash undo remain unverified/unfinished. No unchecked aggregate criterion inferred from this keyboard slice.

### 2026-10-08 — CHR-267 saved-action publication verification
- Feature 49d686d7 published as f76e7b085db44ac6c8b5401a5df2e9f367f7cc21; remote hash/ancestry verified. Integrated native rebound/paused/old-binding/real-failed-write/stale-response/Trash checks pass; focused Chrome culling test passed before integration.
- Linear evidence updated with remaining colour-decision, 45MP timing and every-action undo scope; no aggregate checkbox inferred, issue stays In Progress.

### 2026-10-08 — CHR-200 independent progress warnings and cancellation
- Gave active and queued jobs individual event timestamps; promotion retains the queued age, and terminal queued jobs clear restart snapshots. Warning text explicitly avoids a failure claim. Cancelled, Interrupted, Partial and Failed remain distinct across import, recipe batch and export paths.
- Files: desktop/library-ui.js, chromasmith-22.html, test/library_job_history.mjs and test/library_job_watchdog_native.mjs. Seven focused helper/history tests, HTML interaction validity and JavaScript syntax pass; native two-theme laptop coverage exercises independent clocks, promotion and cancellation snapshots.
- CHR-200 remains In Progress: durable import/index/export replay and real foreground responsiveness measurements remain open. Job-specific cancellation copy states completed-work retention and export restart limitations without claiming an export journal.

### 2026-10-08 — CHR-200 progress-warning publication verification
- Feature d8ced7af published as f1388e82b01fc2c9893d6d446940b6e478f092e6; remote main hash and ancestry verified. Integrated seven focused history tests and native independent-warning/promotion/queued-terminal checks pass in actual dark/light laptop themes.
- CHR-200 AC4 is supported by demonstrated warning/cancellation UI evidence; issue remains In Progress for durable adapters, interruption validity across all job types and responsiveness measurements.

### 2026-10-08 — CHR-195 guide opens current native export sheet
- Routed first-edit Show output options to the current desktop export sheet rather than the hidden legacy panel. Refresh native destination visibility when opening the sheet so late bridge initialization does not leave Save to hidden.
- Files: chromasmith-22.html and test/onboarding_sample_native.mjs. Real WebView2 1366×768 dark/light tests use visible sheet controls, save full-size 665×448 PNG files, invoke real Explorer reveal, preserve the bundled sample and restore destination/collision preferences; only the folder-dialog selection is a controlled fixture.
- Actual directory collision at the same export version leaves the guide at export with no success message; failed sample fetch preserves Gallery. HTML interaction validity and test syntax pass. CHR-195 remains In Progress pending native photo/folder entry cancellation, existing-user migration and accessibility checks.

### 2026-10-08 — CHR-195 native guide-export publication verification
- Feature 426c3e61 published as 5207a3d650af00ce96c0dd8505a800baef67011d; remote main hash and ancestry verified. Integrated HTML validity and actual dark/light WebView2 sheet-controls/full-size PNG/failed-write/Explorer-reveal checks pass.
- CHR-195 stays In Progress. Native OS picker interaction, returning-user migration and keyboard/focus accessibility remain open; controlled fixture folder-dialog selection is not claimed as OS picker validation.

### 2026-10-09 — CHR-195 onboarding keyboard access
- Added labeled dialog semantics, primary-action focus, a contained Tab sequence, Escape dismissal, and focus restoration to onboarding dialogs; expanded the first-edit regression for those behaviors. Files: `chromasmith-22.html`, `test/onboarding_first_edit.mjs`.
- All 22 inline script blocks pass `node --check`; the test source passes `node --check`; `git diff --check` passes. Browser E2E could not launch because Playwright's Chromium binary is absent, and the native harness could not connect to the local CDP port. OS picker/cancel, native output, clean-profile migration, and live focus behavior remain open for an app-backed run.

### 2026-10-09 — CHR-195 accessibility publication verification
- Accessibility change `4cd1546ce7ddd406407778bccd18c7267303e2cd` is published to `origin/main`; `git ls-remote` matched and the refreshed `origin/main` ancestry contains the change.
- Static syntax/whitespace checks pass. Browser E2E and native picker, migration, and live keyboard/focus checks remain open; CHR-195 stays In Progress.

### 2026-10-09 — CHR-195 native onboarding completion validation
- Extended `test/onboarding_sample_native.mjs` to cover the three welcome choices, picker-route cancellation without guide advancement, skip/replay, explicit advanced-tools choice, returning-user migration, optional cloud wording, and dialog focus/Escape handlers. Live WebView2 run on build `1.1009B` passes the complete sample → look → compare → native export → Explorer reveal flow in dark and light at 1366×768; real 665×448 PNGs were written, failed writes/fetches preserved guide state, and the bundled sample SHA-256 remained unchanged.
- Files: `test/onboarding_sample_native.mjs`, `DEVLOG.md`; issue CHR-195. Validation commit `b48c3c7cb1b13fabee6303de7d15df3110699250` is published to `origin/main` and the remote hash matched. Picker dialogs were safely stubbed at their existing native entry points, and keyboard containment/Escape were exercised with synthetic DOM key events; OS-level picker cancellation and trusted physical keyboard navigation remain for user review.
### 2026-10-10 — CHR-247 stable mask composition operands

- Added stable IDs to new, duplicated and migrated masks; legacy Subtract/Intersect flags now bind to the prior mask once, while explicit operands survive reordering and snapshots. Missing/duplicate IDs, dangling references and cycles fail closed. The existing operation menu can clear composition after reorder.
- Files: `chromasmith-22.html`, `test/mask_composition.mjs`, `test/mask_raster.mjs`, `docs/masking-roadmap.md`, and `docs/worktree-cleanup-2026-10-09.md`. This slice preserves shape-before-range-gate behavior; Add and complete effective-selection composition remain open.
- Validation: identity/migration tests 18 checks; mask raster suite 64/64, with GPU composition parity explicitly skipped because Chromium reported `CONTEXT_LOST_WEBGL` before the first render; export harness generated 35 nonblank PNGs without shader compile errors; `git diff --check` passed. Feature commit `039b8b06c1d689b33be2a19184acfe954df2604e` is published on `origin/main` (verified with `git ls-remote`; remote tip matched).

### 2026-10-10 — CHR-294 guided manual teeth whitening mask
- Added a discoverable manual Brush workflow with conservative per-mask temperature/saturation defaults, explicit enamel/lip/gum guidance, selected Paint mode, and one-step creation/undo. The action clears a previously active Erase mode; no automatic teeth detection is claimed.
- Files: `chromasmith-22.html`, `test/teeth_whitening.mjs`, `package.json`; issue CHR-294. Focused browser workflow test passes 17/17 including paint-mode reset, packed selection locality, history, persistence and capacity. Pixel appearance was not verified because Chromium lost WebGL before render (`CONTEXT_LOST_WEBGL`). Editor gates could not run in this checkout because Playwright is not installed/resolvable offline; static HTML, syntax and whitespace checks pass.
- Publication verification: feature commit `83e03bf836ee63aaf88c786d79375f714ffab5f5` is on `origin/main`; fetch and `git ls-remote` both matched that hash.

### 2026-10-10 — CHR-274 sky refinement and compact mask layout
- Extended the shared non-destructive Feather/Edge capability to ready sky raster masks. Re-detecting sky resets refinement parameters and invalidates the old source cache before replacing pixels. Added a persisted, accessible compact slider layout preference, kept separate from photo adjustments and applied on each mask-panel rebuild.
- Files: `chromasmith-22.html`, `test/mask_refinement_layout.mjs`, `docs/masking-roadmap.md`; issue CHR-274. Focused layout/source/snapshot checks pass 27/27, existing refinement math passes 5/5, HTML validity and `git diff --check` pass. `npm run editor:gates` and `npm run ui:test` were attempted; browser gates could not launch because the sandbox has no Playwright Chromium binary. The strict token scan still reports its existing advisory backlog (82 findings).
- Remaining acceptance scope: Depth Range is a shapeless depth-texture gate, not a canonical coverage raster, so it still needs depth-to-raster materialization, stable source/version lifecycle through crop/rotation/photo changes, and snapshot/undo behavior before refinement controls can be shown. Preview/export parity and labelled hair, foliage and fine-edge halo measurements are also unverified; no photographic quality result is claimed.

### 2026-10-10 — CHR-274 sky/compact publication verification
- CHR-274 feature commits `0fa02f4f` and `8c9a356a` are published in `origin/main`; remote main was fetched and `git ls-remote` matched `8c9a356a3f2f2a1253686e3bac9c0fb3146a8555`. Follow-up fixes sky re-detect undo ordering and adds a real Chrome check.
- Verification: browser checks pass 13/13 at 1440, 900, 700 and 375px, including standard/compact rowbar geometry, two >=28px targets, source reset/identity, settings and pixel snapshot undo, preference persistence, and adjustment isolation. Layout/source unit checks pass 29/29; math 5/5; HTML validity and `git diff --check` pass. UI audit has one aggregate `.fx-panel` scroll-width finding (703px vs 700px); mask rowbar/control checks show no spill or overlap. Strict token scan reports the existing advisory backlog; broader editor gates had existing Playwright/runtime/network blockers, recorded in the task report.
- CHR-274 remains In Review for user testing. Depth still needs a canonical coverage raster and source/undo lifecycle; preview/export parity and labelled hair, foliage, and fine-edge halo measurements remain open. No pixel parity or photographic quality claim is made.
### 2026-10-10 — CHR-247 effective selection composition
- Added a shared gated-coverage evaluator with dependency-first stable-ID composition for Add, Subtract, and Intersect; missing/cyclic links and unavailable depth data fail closed, while Amount affects only the current adjustment. Range gates use the incoming image consistently for fills and outlines; operation state and migration marker persist through snapshots.
- Files: `chromasmith-22.html`, `test/mask_composition.mjs`, `test/mask_composition_export.mjs`; issue CHR-247. Identity/graph tests pass; isolated GPU pixel checks pass 13/13, including Add/nested ranges, erasers, inverted missing-depth, global-exposure outline stability, reorder and exact tiled parity. Mandatory export harness completes 35 renders with no shader compile errors. No-outline submission timing was 0.09ms ordinary/0.08ms composed on SwiftShader (20-frame sample; indicative only).
- `npm run editor:gates` could not complete browser checks because local-server access was denied in the sandbox; its catalog step also tried an unavailable offline Playwright install, and token/component lint gates reported issues. HTML validity and coverage checks passed. Integration commit `54b2ea04f9918b6bfd38520db65b01b0ea16f561` is on `origin/main`; `git ls-remote` matched and ancestry verified.

### 2026-10-10 — CHR-247 arbitrary composition chooser
- Added an accessible “Compose with…” picker for Add/Subtract/Intersect against any other stable-ID mask. Candidate graphs are validated before mutation; broken operands can be explicitly repaired, cycles are refused with feedback, stale selection cannot redirect an Apply, and set/clear each create one undo step. Previous-mask menu actions remain available.
- Files: `chromasmith-22.html`, `test/mask_composition.mjs`, `test/mask_composition_menu.mjs`, `docs/masking-roadmap.md`, `DEVLOG.md`; issue CHR-247. Graph test and focused browser test pass (18 chooser checks); the screenshot retains the app's welcome overlay. `npm run ui:test` completes with zero panel fragmentation/overlap/order findings, but existing token, phone-target, contrast and missing topbar parity-selector findings remain. `npm run editor:gates` was attempted but did not progress past its wireframe-diff retry, so it was interrupted; HTML validity and `git diff --check` pass.
- Publication verification: feature commit `27f8d95efc112d975b80086eafc430444f141591` is contained in `origin/main` at `4599f4ec30925ed10afb1d253127783153aff737`; `git ls-remote origin refs/heads/main` matched and ancestry was verified. The clean integration checkout passes the graph test, HTML validity check and whitespace check. The issue remains In Review; the repository UI audit has unrelated baseline findings and `npm run editor:gates` did not complete past its wireframe-diff retry.

### 2026-10-10 — CHR-274 depth refinement continuation

- Added per-photo Depth Range coverage materialization through the shared non-destructive Feather/Edge raster engine. Zero refinement stays on the exact native GPU depth gate; reset returns to it. Coverage is versioned by snapshot, dimensions and range; same-object byte changes create a new source. Preview photo changes clear missing-depth snapshots, and crop/rotation are applied once to the photo-local map before preview or captured export.
- Files: `chromasmith-22.html`, `test/mask_refinement_math.mjs`, `test/mask_depth_refinement_gpu.mjs`, `docs/masking-roadmap.md`; issue CHR-274. Unit checks pass 28/28; focused Chrome/WebGL checks pass for native/reset pixel identity, changed refined selection, exact single-pass/multi-tile output parity (more than one tile), and crop+rotation map dimensions (13×19). `node test/export_harness.mjs` completes all 35 renders without shader compile errors. `git diff --check` passes.
- Remaining acceptance scope: labelled hair, foliage and fine-edge halo measurements, zoom-boundary/photo-quality review, and broader platform validation remain open; this synthetic depth fixture is not photographic quality evidence. Depth-only refinement is applied before remaining luminance/colour gates, which retain their current downstream semantics.
- Publication verification: feature commit `594cac70447cf13a5e21d1d8ee67e7202c6c3667` is published on `origin/main`; `git ls-remote` matched and `git merge-base --is-ancestor` passed. On the clean integration checkout, the 28-check math suite, HTML validity, and 2-tile Chrome/WebGL regression pass. `npm run ui:test` reports existing unrelated token, tap-target, contrast, and missing parity-selector findings; `npm run editor:gates` was attempted once but stalled after `editor:wireframe-diff: attempt 1 failed — retrying` and was interrupted. CHR-274 stays In Review; labelled photographic quality criteria remain open.

### 2026-10-10 — CHR-247 portable mask re-evaluation
- Added an explicit copy-and-re-evaluate action for prompted SAM and sky masks; static copy is labeled as-is, unsupported AI intents skip per target, and supported candidates preserve IDs/refinement intent with guarded per-photo undo.
- Files: `chromasmith-22.html`, `desktop/library-ui.js`, `test/mask_portable_copy.mjs`, `test/mask_portable_copy_ui.mjs`, `docs/masking-roadmap.md`, `package.json`; issue CHR-247. Focused CPU fault injection passes 12/12 and the Chromium mock orchestration passes, including save-time concurrent edits and undo focus. Real SAM inference and photographic quality were not tested.
- Publication verification: implementation commit `188d428fb833f05e6f5e1e54c0aedf97f6d57d90` is contained in `origin/main`; `git ls-remote` matched and ancestry was verified. Integrated refinement/depth checks and HTML syntax pass. The required `npm run editor:gates` attempt emitted only runtime loader warnings and no gate result; it was not rerun. CHR-247 remains In Review.

### 2026-10-10 — CHR-253 relative depth preview

- Added a read-only grayscale preview of the current photo's registered model depth map with Farther/Nearer legend and explicit relative-depth provenance. The preview is disabled with an explanation when the photo has no valid map; close, Escape and source/photo/geometry invalidation remove the dialog and release its pixel buffer. Inspection does not change adjustment values, history or export scope.
- Files: `chromasmith-22.html`, `test/mask_depth_preview.mjs`, `docs/masking-roadmap.md`; issue CHR-253. Focused Chrome test passes for real grayscale canvas pixels, focus/keyboard behavior, reopen lifecycle, adjustment/history/export isolation, geometry changes, in-place regeneration through depth texture sync and photo identity. HTML validity, JavaScript syntax and `git diff --check` pass. UI audit has zero mask-panel fragmentation/order/spill/overlap findings but existing unrelated library token, phone target/contrast and topbar selector failures. The one `npm run editor:gates` attempt reached `editor:wireframe-diff: attempt 1 failed — retrying`, then stayed silent for about 65 seconds and was interrupted; it did not pass.
- Remaining CHR-253 acceptance: reading embedded HEIC/ProRAW/DNG portrait auxiliary mattes, semantic matte controls/fallback, persistence and export round-trip, and labelled photographic quality/platform verification are not implemented by this preview slice.
- Publication verification: integration commit `82c9b4b3c1caa51c94803eb16c1a1897b9e08f51` is on `origin/main`; `git ls-remote` matched and `git merge-base --is-ancestor` passed. The clean integration checkout passes the focused Chrome depth-preview flow and editor HTML validity check; the broader UI audit and editor-gates attempt have the unrelated findings/limitation recorded above. CHR-253 remains In Review for user testing; this bounded preview does not complete the issue's auxiliary matte, round-trip, or photographic-quality acceptance.

### 2026-10-10 — CHR-247 configurable selection overlay

- Added Colour overlay (legacy grayscale/red by default), On image, and White on black display modes, plus persistent UI-only overlay colour and always-show preferences. Selection display uses effective coverage; changing preferences only redraws preview and does not create edit-history entries.
- Files: `chromasmith-22.html`, `package.json`, `test/mask_overlay.mjs`, related selection preview/export tests, and `docs/masking-roadmap.md`; issue CHR-247. Focused overlay checks pass 19/19, composition export 13/13, and depth GPU 2-tile parity passes. Actual `processToCanvas` and 4-tile export remain overlay-free (max pixel delta 0); on-image zero-coverage pixels match the graded photo (9,160 pixels, max delta 1).
- Publication verification: integration commit `a3cadfad943926df7c47963ada0e2820f66d2d15` is published on `origin/main`; `git ls-remote origin refs/heads/main` matched and the integration was a fast-forward from `bca2f4ed1f76fefbaa4f8eb9ed3a5fbfcdc54fc0`. Integrated HTML validity, composition identity/graph, JS syntax, and diff checks pass; focused GPU/export checks pass on the feature commit as recorded above. The one `npm run editor:gates` attempt emitted a wireframe-diff retry but no final result and was interrupted after no live Node/Chrome processes remained; it was not rerun. CHR-247 remains In Review for user testing.

### 2026-10-10 — CHR-247 mask presets

- Added a mask-only Style save shortcut and Append/Replace apply choice using the existing Style v2 manifest. Preset masks receive fresh stable IDs with internal composition references remapped; candidate graph/capacity checks are atomic, saved Brush pixels require an explicit option, and prompted SAM/sky selections are regenerated on the target photo before a guarded single-snapshot apply.
- Files: `chromasmith-22.html`, `test/mask_style_presets.mjs`, `test/mask_style_presets_ui.mjs`, `package.json`, `docs/masking-roadmap.md`, `DEVLOG.md`; issue CHR-247. Focused preparation tests pass 12/12. Chrome/WebGL editor flow passes for target Append with muted-toggle preservation, stable-ID/internal-ref remap, unchanged unselected grade, single-step Undo, Save shortcut defaults, and empty-target activation with one history entry. Editor HTML validity passes. `npm run ui:test` finds no fragment/order/spill/overlap/menu/focus issues; it reports existing desktop/library `--bg2` token, phone Looks 24×27 target, Studio contrast, and topbar parity-selector findings. The single `npm run editor:gates` attempt reported `wireframe-diff: attempt 1 failed — retrying`, then remained silent and was interrupted after about 63 seconds; no full-gate pass is claimed.
- Remaining acceptance includes the full selection/model breadth, cross-photo/preset workflow beyond prompted-SAM/sky, configurable overlay modes, labelled photographic quality and preview/export evidence, and platform validation. This is a bounded implementation slice; keep CHR-247 In Review for user testing.
- Publication verification: integration commit `8dafe451a803fce06ba62530156e7362d747d683` is published on `origin/main`; `git ls-remote origin refs/heads/main` matched and the change fast-forwarded from `8f1337c26e1199982ceffc767ded960c383696f2`. Integrated mask-preset unit tests pass 12/12, editor HTML validity and diff checks pass. CHR-247 remains In Review for user testing.
### 2026-10-10 — CHR-200 bounded catalog recovery

- Added versioned catalog recovery inputs to existing job history: full requested phase plan plus root ID, path, volume UUID, and a string-serialized nanosecond registration token. Retry revalidates sources before every marker-backed phase and reruns marker checks even when prior history recorded completion, so later source changes remain detectable. Unsupported requested phases remain explicitly outstanding; interrupted/capped supported phases stay pending.
- Fixed fresh indexing to retain the original complete phase order, while explicit recovery dispatches only supported phases. Hash retries commit readable successes and now fail promptly with unreadable file examples when a batch makes no progress; a removed-file test proves successful hashes remain committed while the failed row stays pending. Remove/re-add with a recycled root ID produces a different registration identity. Normal paused startup still schedules stored-vector AutoTag backfill; History renders the persisted Partial detail with readable phase names. Files: `desktop/library-ui.js`, `desktop/src-tauri/src/catalog.rs`, `test/library_job_history.mjs`, `test/catalog_recovery_orchestration.mjs`.
- Verification: history/helper tests pass 12/12; headless History Retry flow passes with native calls mocked (restart history row, duplicate guard, source mismatch refusal, marker command order, visible partial detail, and in-bounds layout in both themes at 1366×768). Focused Rust hash replay, unreadable-file recovery, and root-generation tests each pass 1/1 on the shared target. Frontend build, JavaScript syntax, Rust compilation through focused Cargo tests, and `git diff --check` pass. The required `npm run editor:gates` attempt with the shared dependency loader reached the wireframe-diff retry but produced no subsequent output, so it was bounded-interrupted and is not a pass. Native responsiveness, actual model inference/availability, import/export restart recovery, real native desktop History UI, and remaining full CHR-200 acceptance are unverified.
- Publication verification: integration commit `6de17d1d4f5dddb960de532346cab98bc452e580` (including recovery implementation commits `bd6281eb`, `f5393447`, and History layout follow-up `6de17d1d`) was pushed fast-forward from `99bdefd5bee8d6903790e9e298655112a1d05e3c`; `git ls-remote origin refs/heads/main` matched `6de17d1d4f5dddb960de532346cab98bc452e580`. Existing history/cancel commit `18cd62e0bacfb00aa3d547add0c262b2a0323e26` was already in main. CHR-200 remains In Review; native responsiveness, inference/model availability, restart-safe import/export, and real native desktop UI remain open.

### 2026-10-10 — CHR-247 local Dehaze publication

- Publication verification: feature commit `1dada28d838be7522e3bfd0f7a0673c260865bca` was fast-forwarded onto clean integration main from `ab276faacba907c8073e0e83c0df9d9972d52cc1`. Integrated local Dehaze Chrome/export check passes 11/11, including radial and brush production-wrapper 2-tile full-buffer comparisons (max delta 1; zero pixels over 1), and preset checks pass 13/13; HTML validity and `git diff --check` pass. The earlier feature verification also passed 35/35 export renders and matched 23/23 existing golden images exactly. UI audit retains known unrelated token/target/contrast/topbar findings; the single editor-gates attempt remained incomplete after wireframe-diff retry. CHR-247 remains In Review.

### 2026-10-10 — CHR-230 control reachability
- Stabilized exhaustive sweep discovery/replay with recorded stateful destinations, deterministic per-fixture localStorage restoration, bounded animation visibility waits, and immediate Enter submission for Library search. Ordinary actions still replay; no controls or inert baselines were suppressed.
- Task-owned files: `test/control_sweep.mjs`, `test/sweep_lib.mjs`, `test/control_sweep_replay.mjs`, `test/control_sweep_paths.mjs`, and `docs/validation/chr230/`; issue CHR-230. Two complete depth-2 Library runs each found 183 controls with 2 unreach; two complete Editor runs each found 193 controls with 0 unreach. All four reports show zero runtime errors and are preserved with SHA256 hashes in the validation README.
- Integrated focused replay and exact queued-path browser tests pass, as does Editor HTML validity and `git diff --check`. The full gate exits 1 only for unaccepted inert findings: Library Rotate right, Flip horizontal, empty History range; Editor `#btn-before`. No accepted-inert baseline change was made. Integration commit `dc16c980241d33bf88c654b0fec28bc60100b588` is published on `origin/main` and its fetched remote hash matched; CHR-230 is In Review for user testing.


### 2026-10-10 — CHR-247 local Vibrance publication

- Added signed per-mask Vibrance using the existing saturation-aware weighting and the free `mskDep.w` slot; omitted/zero values retain identity. The local response runs after local controls in the LUT pass, before global post-print Vibrance in the comp pass.
- Focused integration checks pass: local Vibrance browser/GPU 10/10, presets 13/13, HTML validity, and `git diff --check`. Radial and brush production-wrapper exports each use two tiles with full-buffer max delta 1 and zero pixels over 1. Feature verification also passed 35/35 export renders and 23/23 decoded goldens exactly; UI audit findings and incomplete editor-gates attempt are recorded above in the feature verification.
- Publication verification: integrated feature commit `6164c2c5` onto clean main from `668e9facc214abf1fafc42125434b5138355bff3`, retaining newer main sweep changes and build number. `git ls-remote origin refs/heads/main` matched `b20593cdeb6e320632ec869f026fdf9f401c5088`; the integrated feature commit is an ancestor of remote main. CHR-247 remains In Review.

### 2026-10-10 — CHR-267 native cull performance gate preparation

- Added `test/library_cull_perf_native.mjs` to measure actual native keyboard/click input through source-resolution cull presentation, recording hardware, source commit, cache conditions and the 100 ms / 500 ms targets. Mock IPC and undersized previews cannot satisfy the gate; missing observations fail within a bounded timeout.
- Downloaded and checksum-verified one CC0 Nikon Z 7 RAW (51,279,219 bytes) into the shared ignored fixture directory. `docs/validation/chr267/raw-fixture.md` records provenance and the limitation of two hard-linked paths of one capture; no RAW binary is committed.
- Preparation checks: Node syntax and `git diff --check` pass. Native measurements have not run yet; CHR-267 performance acceptance criteria remain unchecked until recorded native results demonstrate them.

### 2026-10-10 — CHR-267 cull preview refit

- Fixed `surveySyncFocus` in `desktop/library-ui.js`: cull focus changes refit both the enlarged preview and the previous filmstrip canvas after layout, preserving zoom/pan/cache and rejecting stale entry/focus callbacks.
- Added `test/library_cull_fit.mjs`. Before the fix it failed with a 101×76 canvas versus 512×384 expected; afterward both keyboard directions render 512×384 with zero browser errors. Existing eight-photo real-fixture survey rendering, linked/unlinked pan, flags/rating and metadata checks pass; JS syntax and `git diff --check` pass.
- UI audit fails on existing undefined `--bg2`, narrow Library topbar fragmentation, phone Find target, and phone Studio contrast findings. The single Editor gate invocation reached a failed wireframe attempt and retry, then was interrupted without completion; it is not a passing gate. No baseline/golden regeneration was used. Native 45 MP timing proof remains pending the native build.

- CHR-267 integration follow-up: the functional fit fixture initially sampled after a fixed 400 ms and failed during concurrent native/UI work. Replaced that delay with a bounded geometry-completion predicate; feature verification passes both directions at 512×384. This changes no native performance budget and does not count as native timing evidence.

### 2026-10-10 — CHR-267 cull refit publication verification

- Published benchmark preparation and cull focus refit as integration commits `5d36344b`, `9d3ca91d`, and functional-fixture follow-up `24274c62d507b598cf07d77bdb2c2fa192cbb408`. Verified `git ls-remote` and fetched `origin/main` both equal the latter hash, with the refit commit an ancestor.
- Integrated two-direction fit checks pass at 512×384 with zero browser errors; the existing eight-photo survey checks passed unchanged, and native-gate syntax / `git diff --check` pass. Broader audit findings and incomplete Editor gate remain recorded above. Native RAW timings, colour labels, and full Trash undo remain open on CHR-267.
### 2026-10-10 — CHR-267 reproducible timing and usage preparation

- Require the native debug/release profile in `test/library_cull_perf_native.mjs` and wait for two stable fitted frames after warming before measuring input. The 100 ms and 500 ms budgets remain unchanged; actual native measurements remain pending.
- Updated `docs/validation/chr267/raw-fixture.md` and added `docs/codex-usage-plan.md` with bounded Luna delegation, shared caches, serialized builds/publication and evidence-based acceptance updates.
- Node syntax and diff whitespace checks pass. These preparation changes do not complete any outstanding CHR-267 acceptance criterion.
- Publication verified: `b5ede61c710ef8901991ca02d38ce77f7af0bbe5` matches remote main after a fast-forward push; integrated native-gate syntax and diff checks pass. Native application source and BUILD are unchanged by this docs/test-only publication.

### 2026-10-10 — CHR-267 native Trash Undo (in progress)
- Added opaque native-issued exact Trash receipt IDs, receipt-backed Windows/macOS restore adapters, photo-only partial receipts when XMP deletion and photo rollback both fail, and catalog restoration only after the physical restore succeeds.
- Library Undo now scopes row/selection/cull restoration to the originating root, folder and view, filters failed paths, and releases receipts when bounded Undo history evicts them; focused cull browser coverage asserts restore precedes catalog visibility.
- Windows focused Cargo coverage compiles and passes all 3 `trash_undo::tests` (issued-receipt exact restore, occupied-path retry retention, and partial-photo retry). Command: `cargo test --manifest-path desktop/src-tauri/Cargo.toml --bin chromasmith trash_undo::tests -- --nocapture`, with `AR` set to active stable `llvm-ar.exe`, shared `CARGO_TARGET_DIR=desktop/src-tauri/target`, and test-only `TAURI_CONFIG={"bundle":{"resources":null}}`; elevated local filesystem access was needed because sandboxed `MoveFileW` returned Access Denied. A separate elevated repro using MSVC `lib.exe` 14.44.35207 successfully created and appended the real onig object archive, correcting the earlier diagnosis: sandbox file access, not the MSVC librarian, caused LNK1114. Test receipts use real platform identity shapes (`RestoredTemp` on Windows, exact `TrashPath` on macOS). The macOS adapter's collision-safe Trash insertion, exact-collision regression test, and flush cleanup are implemented but remain untested on macOS.
- The focused catalog test `catalog::tests::note_restored_marks_only_existing_indexed_path_present_and_preserves_metadata` also passes 1/1 with the same shared target/`llvm-ar`/test-only Tauri resource override. It checks metadata retention, unindexed-path no-op behavior, and that a subsequently missing path is not marked present.
- `test/library_cull_delete.mjs` passes end-to-end using the shared Node loader and local Chrome: `C:\Users\Tareq\.cache\codex-runtimes\codex-primary-runtime\dependencies\node\bin\node.exe test/library_cull_delete.mjs`, with `CHROMASMITH_SHARED_MODULE_ROOT=C:\Users\Tareq\.cache\codex-runtimes\codex-primary-runtime\dependencies\node\node_modules`, `NODE_OPTIONS=--loader=file:///C:/Users/Tareq/Documents/github/Chroma-App/.worktrees/_shared-test-runtime/deps-loader.mjs`, and `PLAYWRIGHT_EXECUTABLE_PATH=C:\Program Files\Google\Chrome\Application\chrome.exe`. This covers ordinary cull delete/Undo, all-rejected cull exit then Undo refresh, and a delete resolving after navigation without stale row injection. The latter exposed a LIBTEST fixture that hardcoded queried paths to `/test/AllPhotos`; folder-query paths now follow the requested folder while retaining the legacy default for empty-root fixture calls. Node syntax checks for `desktop/library-ui.js` and both owned browser tests plus `git diff --check` pass. Actual packaged Windows Recycle Bin photo/XMP byte-exact Undo remains outstanding.

### CHR-267 native Trash Undo verification (2026-10-10)
- Added a required `CULL_EXPECTED_BUILD` assertion to `test/library_cull_trash_native.mjs`, so stale staged HTML cannot be mistaken for the committed native app; isolated launch now verifies live BUILD `1.1010B` and the Tauri bridge.
- The real Windows Recycle Bin fixture passes against source `b387e705f4748ac19280ca7091aaae3519ccd151` / BUILD `1.1010B` in debug profile, restoring the exact photo and XMP hashes (`f8a752d9…82c68`, `05650912…eaaa`) after in-app Undo. Full receipt paths and hashes: `test/output/cull-native/1791659819567/result.json`. An earlier run served stale shared `target/debug/dist` BUILD `1.1010T` and is diagnostic-only, not acceptance evidence.
- `test/library_color_labels.mjs` also passes against the combined color/Trash Undo dispatcher. The native run command uses `CULL_EXPECTED_BUILD=1.1010B`, shared Node dependencies/loader, and CDP `http://127.0.0.1:9223`; issue CHR-267 remains In Progress pending root's native RAW gate and publication review.

### CHR-267 native Trash Undo publication (2026-10-10)
- Published receipt-backed Library Trash Undo and its required live-build assertion in `be0edcb559b077a603da7ee126ae513c455c2a66` on `origin/main`; the verified remote ref matched this hash. Owned changes cover `desktop/library-ui.js`, native Trash/catalog/platform handling under `desktop/src-tauri`, `test/library_cull_delete.mjs`, `test/library_cull_trash_native.mjs`, BUILD, and this log.
- Windows native verification restored the exact trashed JPEG and XMP bytes in-app; focused integrated cull delete/Undo and colour-label Undo browser checks pass. Existing Pick/Reject and rating Undo coverage plus colour-label and Trash Undo coverage together exercise the cull action types. macOS remains unverified.
- CHR-267 stays In Progress: the separate real-45MP sharp-display and 100% timing criteria remain open. A previous RAW attempt ended at a fixture-grid timeout after cull state was left open; no timing result is claimed.

### 2026-10-10 — CHR-267 native benchmark isolation safeguards

- The native RAW gate now requires recorded catalog/cache override paths and refuses a catalog with unrelated photos. A WebView profile isolates preferences but not native storage; use `CS_CATALOG_DIR` and `CS_CACHE_DIR` at app launch. The setup also exits a prior Cull and uses the native folder-drop handler to establish its Library root.
- Windows app source `b387e705f4748ac19280ca7091aaae3519ccd151`, BUILD `1.1010B`, debug profile decoded both RAW paths at 8256×5504. Attempts failed before timed samples: stale shared-target frontend, closed measurement connection, and subsequent empty-grid setup. No latency pass is claimed; real-RAW criteria remain open.
- Modified `test/library_cull_perf_native.mjs` and `docs/validation/chr267/raw-fixture.md`; Node syntax and diff checks pass. The next run uses a fresh task-owned native catalog/cache, preserving the user's existing storage.
- Publication verified: remote main matched `2f475485add57645adcf83887ef052af4ab2d265` after fast-forward integration; native-gate syntax and diff checks pass. This is a safeguard publication, not a measured performance pass.

### 2026-10-10 — CHR-267 isolated RAW run outcome

- Fresh native launch used task-owned `CS_CATALOG_DIR`, `CS_CACHE_DIR` and WebView profile; initial catalog had zero rows. The fixture reaches both RAW cards and now dismisses the visible first-launch Welcome with its normal Skip for now button.
- The verified BUILD `1.1010B` / debug source `b387e705f4748ac19280ca7091aaae3519ccd151` lost its measured page/context connection during source warming again, before samples. `test/output/chr267-native-perf.json` preserves hardware, RAW provenance, isolated paths and the failure. Both timing criteria remain unchecked; renderer/target lifecycle diagnosis is outstanding.
- The fixture-only welcome handling passes Node syntax and diff checks; no production rendering behavior or timing budget changed.
- Publication verified: remote main matched `3df2621b5c78de9bd29f3c0d7789beaea91e3766` after fast-forward push; integrated syntax and diff checks pass. The isolated failed-run report is retained in `docs/validation/chr267/native-perf-attempt.json`, with zero timing samples.
### 2026-10-11 — CHR-275 first-touch cursor feedback

- Touch and pen can start a brush stroke on `pointerdown` without a preceding `pointermove`, leaving the visible radius ring hidden until motion. `mskPaintMode` now updates the existing ring on contact, including its active erase color.
- Extended `test/mask_raster.mjs` to clear the hover ring, simulate touch contact directly, and require the ring to appear in erase state before pointer-up. This is deterministic synthetic PointerEvent evidence; physical Apple Pencil/touch verification remains open.
- First-contact cursor fix verification: `node --check test/mask_raster.mjs`, `node --check desktop/library-ui.js`, and `git diff --check` pass. `npm run mask:test` passes all CHR-275 touch-contact/erase/cursor assertions; the full script reports 64/65 because of the separate CHR-247 referenced-operand composition assertion. The test run notes a lost WebGL context and no composition-render pass. No Apple Pencil hardware was available, so the CHR-275 physical-device acceptance item remains open.
- Publication verified: integration commit `cdd20071` is on `origin/main`; after the DEVLOG/build-stamp hook, remote main matched `b919ee1218e07ec777081638b4c3e432e6f02568`. Browser raster CHR-275 assertions and integrated HTML-validity/syntax/diff checks pass. CHR-275 remains In Progress pending physical-device verification.

### 2026-10-11 — CHR-249 masked Sharpen slice

- Added an independent signed local Sharpen control for masks, distinct from Texture; it uses the radius-1 edge high-pass weighted by effective mask coverage and Amount. Legacy masks default to zero and the field travels through existing recipe snapshots. Files: `chromasmith-22.html`, `test/mask_raster.mjs`.
- CHR-249 focused assertions pass for visible control, inside-only edge change, zero identity, snapshot render identity, and legacy migration. The export shader harness rendered all 35 fixture/recipe combinations without GLSL errors. Raster suite is 73/75 due to two unrelated CHR-247 composition failures. Editor UI audit reports existing failures in library topbar width, Looks tap target, phone contrast, plus unrelated missing `--bg2` token.
- Broader Lightroom parity, model licensing, AI/Super Resolution/Raw Details, and five-photo visual sign-off remain open; CHR-249 stays In Progress. The complete editor-gates runner did not finish after starting without useful output and was interrupted; individual browser gates were run with the shared runtime where possible.
- Publication verified: CHR-249 feature commit `c1804687290808f51da89bfc03c253ec025a3487` is on `origin/main`; the integration push advanced main fast-forward from `709b56c2b1769abb0a9d6b597e165d13987dd958`, and a post-push fetch plus `git ls-remote` matched the feature commit. Broader ticket status remains In Progress.

### 2026-10-11 — CHR-274 strict refinement capability result

- `mskRefinementSupported()` now returns a strict boolean for unsupported/depth-unavailable selections. The extracted layout test context now stubs the shared AI provenance recorder used by sky re-detection.
- Files: `chromasmith-22.html`, `test/mask_refinement_layout.mjs`; issue CHR-274. Verification: refinement math 28/28, layout 29/29, browser 13/13, depth GPU native/reset and two-tile parity, editor HTML validity, and `git diff --check` pass. All-zoom preview/export verification and labelled halo measurements remain open.

### 2026-10-11 — CHR-274 publication verification

- Published feature commit `03d9739c115c645d3851863bdf167fa628c2795f` to `origin/main` by fast-forward from `a568ab061c9b3cd59a8288ca8e83f9b1c7d3aee1`; remote `git ls-remote` matched the feature commit.

### 2026-10-11 — CHR-247 composition regression evidence

- Updated `test/mask_raster.mjs` to compare preview reorder output within one 8-bit channel value (the WebGL preview varied by at most 1/255; tiled export remains exact) and to verify deleting an operand preserves its stable ID, fails closed with zero coverage, and exposes the repair hint. Issue CHR-247; no production renderer code changed.
- Verification: focused composition browser checks 6/6 and complete mask-raster browser suite 76/76 pass. The broad mask maths, model breadth, and labelled photo-quality acceptance rows remain open.

### 2026-10-11 — CHR-269 local blur-score query regression

- Added `focus_run_flags_generated_soft_image_in_blurry_only_query` to `desktop/src-tauri/src/catalog.rs`. It generates a local low-detail JPEG, indexes it, creates an offline thumbnail, runs focus scoring, then asserts stored score/flag data appears in `blurry_only`. Issue CHR-269.
- Verification: targeted `cargo test --bin chromasmith focus_run_flags_generated_soft_image_in_blurry_only_query -j 1` passes 1/1. Labelled precision/recall and other culling criteria remain open.
- Publication verified: integration commit `70a3334c998906f756f3dc90a003bd31a9aa9dd5` includes the CHR-247 test correction and CHR-269 regression; post-push `git fetch origin main` and `git ls-remote` both confirmed `origin/main` at that hash.

### 2026-10-11 — CHR-267 real-RAW performance gate

- Corrected the native Playwright gate to observe arrow-key actions at window capture before the app’s document shortcut handler, and added a verified same-process warmed-session resume mode. Node syntax validation passes.
- Measured six keyboard-to-sharp frames at 35.295–50.725 ms (median 49.443 ms) and the 1:1 detail view at 404.135 ms on a decoded 8256×5504 CC0 Nikon Z 7 RAW; all samples pass the 100 ms / 500 ms targets. Hardware, debug build, app commit, cache state, fixture limits, and machine-readable results are recorded in `docs/validation/chr267/native-perf-2026-10-11.md` and its JSON report.
- Validation evidence is complete for CHR-267’s two remaining timing criteria; this is warm-cache repeated navigation of two paths to one capture, not cold decode or multi-image-set proof. No production rendering code changed in this measurement slice.

### 2026-10-11 — CHR-267 performance publication verification

- Native timing evidence and the corrected measurement gate were published to `origin/main` in integration commit `3011dca125c112c533504fbf9e812afd24c198b0` (task feature commit `5f8368bb08e9f77d464e5592d6c3f8a133197a77`).
- After push, `git fetch origin main` and `git ls-remote origin refs/heads/main` both confirmed `origin/main` at `3011dca125c112c533504fbf9e812afd24c198b0`; the published integration is an ancestor of the remote branch.

### 2026-10-11 — CHR-247 embedded teeth matte import

- Added an opt-in macOS menu action that imports only a teeth matte embedded in the current source photo as a provenance-tagged, editable Brush mask; manual teeth painting remains available when the matte is absent. Files: `chromasmith-22.html`, `desktop/library-ui.js`, `test/teeth_whitening.mjs`.
- Verification: teeth-whitening browser flow 29/29, composition and refinement math suites, editor HTML validity, native-gate check, syntax checks, and whitespace validation pass. No real embedded-teeth fixture or macOS runtime was available; no automatic teeth inference or matte-quality claim is made. The unrelated baseline `native_contract` fails for existing `album_remove` registration and `read_export_sidecar` mock coverage; this change adds no new native-contract failure.
- Publication verified: integration commit `13762bd23a896e851bdbf8199acd668931e5e2b6` contains the feature; after push, `git fetch origin main` and `git ls-remote origin refs/heads/main` both matched `origin/main` at that commit.

### 2026-10-11 — CHR-269 culling recommendation context

- Preserve each selected group’s suggested-frame reason and manual override state in the active cull review, showing an advisory only when its recommended photo is focused. Files: `desktop/library-ui.js`, `test/library_culling.mjs`.
- Verification: `node test/library_culling.mjs` passes with recommendation reason/override, non-suggested sibling, paging, manual review, and no-label-change assertions; `node test/lint_library_content.mjs` and `git diff --check` pass. Closed-eye inference, labelled quality metrics, and durable background jobs remain open.
- Publication verified: integration commit `9471b420038007b8464e9d94e1ac2eb54dbfb2ef` is present on `origin/main`; post-push fetch, `git ls-remote`, and ancestry check all matched that remote tip.

### 2026-10-11 — CHR-249 local Dehaze regression gate

- Added the focused `test/mask_local_dehaze.mjs` regression to the standard `npm run mask:test` gate and aligned its Playwright/Chrome overrides with the other mask browser tests. Files: `package.json`, `test/mask_local_dehaze.mjs`.
- Verification: the integrated mask gate passes (raster suite 76/76 and local Dehaze 11/11), including signed effect, masked-only coverage, zero identity, undo/snapshot/copy, tiled parity, and shader compilation checks. Lightroom visual parity and five-photo signoff remain open.
- Publication verified: integration commit `a7f2c516fbcf3ee61e0a1866e830ce8146dd4f97` is present on `origin/main`; post-push fetch, `git ls-remote`, and ancestry check all matched that remote tip.

### 2026-10-11 — CHR-244 registration-to-stitch regression

- Added a synthetic partial-overlap panorama test that runs production similarity registration and passes its recovered transform into the pair compositor, checking transform tolerance, bounded canvas expansion, exclusive-frame placement, and overlap content. File: `desktop/src-tauri/src/merge.rs`.
- Verification: `cargo test --offline --bin chromasmith panorama_ -j 1` passes 3/3 panorama tests; `git diff --check` passes. This is synthetic two-photo pipeline coverage; 3–20-photo stitching and real-image seam/ghosting validation remain open.

- CHR-244 publication: integrated the registered partial panorama stitch pipeline test at 1a7f513d; integration verification passed cargo test --offline --bin chromasmith panorama_ -j 1 (3/3).
- Verified origin/main at 1a7f513dbe0ef413619b95b13ce850874a4818e8; full N-way panorama acceptance remains open and the issue stays In Progress.

### 2026-10-11 — CHR-249 mask-local sharpening protection

- Added a zero-default mask-local Sharpen Mask control that reduces sharpening in smooth regions, plus a selected-mask grayscale Alt preview; negative local softening remains unchanged. Files: chromasmith-22.html, 	est/mask_raster.mjs.
- Verification: mask-raster suite 86/86, global sharpening-mask browser regression passes, export shader harness renders 35 fixture/recipe pairs, and 23 existing golden images remain pixel-identical. Editor UI audit reports unrelated library/top-bar and phone-control issues; full editor gates also lack local Playwright packages in this checkout.
- Lightroom reference parity for masked Clarity/Texture/Dehaze, AI Denoise/Super Resolution/Raw Details, licensing/model delivery, and five-photo signoff remain open; CHR-249 stays In Progress.

### 2026-10-11 — CHR-249 mask sharpening publication verification

- Integrated task commit 427c1db9 as ca9af52e9c7ae7acefe1a279296689065c2ae316; integration mask-raster suite passed 86/86 and shader exports matched all 23 existing goldens pixel-for-pixel.
- Post-push git fetch origin main and git ls-remote origin refs/heads/main confirmed origin/main at ca9af52e9c7ae7acefe1a279296689065c2ae316. CHR-249 remains In Progress with the remaining Lightroom parity and AI model acceptance open.

### 2026-10-11 — CHR-260 X-Trans demosaic selection slice

- Exposed decode-time PPG, Bayer AHD/VNG/MHC, and X-Trans Markesteijn 1/3-pass choices in RAW settings; recipe snapshots restore the selector and the selected method continues through native preview/export. Files: `chromasmith-22.html`, `desktop/src-tauri/src/raw_decode.rs`, `test/editor_wireframe_behaviour.mjs`, `test/editor_snap_lists_check.mjs`.
- Native CFA validation recognizes all five Fuji 6×6 X-Trans tiles in the pinned Rawler camera database and rejects arbitrary 6×6 patterns; targeted Cargo tests pass 5/5, editor HTML and JS syntax checks pass, desktop build gate and `git diff --check` pass. Real-camera RAW, image-quality/performance, Bayer method breadth, controls, and pixel-shift criteria remain open; CHR-260 stays In Progress.
- Publication verification will be recorded after the integration push.

### 2026-10-11 — CHR-260 publication verification

- Integrated feature commit `ca041563` as `4c06c643652d665cf2e18a7e5e1acd2896251916`; focused Cargo demosaic tests pass 5/5 in the clean integration checkout.
- Post-push `git ls-remote origin refs/heads/main` confirmed `origin/main` at `4c06c643652d665cf2e18a7e5e1acd2896251916`; the remote main tip contains the CHR-260 UI/CFA changes. Full RawTherapee parity acceptance remains open and the issue remains In Progress.

### 2026-10-11 — CHR-246 inpainting candidate diversity

- Filtered exact and near-duplicate MI-GAN repairs using a bounded 32×32 spatial sample of pixels inside the erase mask, requiring either mean RGB delta ≥4 or a localized high-change signal across at least two sample cells. This keeps comparison memory independent of full image size; fewer than three sufficiently different repairs still fails with an actionable retry message. File: `desktop/src-tauri/src/inpaint.rs`.
- Verification: focused `cargo test --offline --bin chromasmith inpaint::tests` passes 6/6, including near-duplicate, localized variation, isolated-noise, spatial-sampling and existing storage/cancellation cases; `node --check test/inpaint_ui.mjs` and `git diff --check` pass. The Playwright UI test cannot launch because this clean checkout has no Playwright package. Real person/wire/dust image quality remains unverified; CHR-246 AC4 and AC7 stay open.
- Publication verification will be recorded after integration.

### 2026-10-11 — CHR-246 publication verification

- Integrated feature commit 6d67e33b as $published; focused Cargo inpainting tests pass 6/6 in the clean integration checkout.
- Post-push git ls-remote origin refs/heads/main confirmed origin/main at $published, containing the candidate-diversity change. Real person/wire/dust image quality remains unverified; CHR-246 AC4/AC7 stay open.

### 2026-10-11 — CHR-273 selected skipped-item retry

- Fixed Resume so the result-report selection sends the selected batch item indices; native resume makes only selected retryable failures/skips pending, preserves preflight errors, and never resets applied items. Files: `desktop/library-ui.js`, `desktop/src-tauri/src/recipe_batch.rs`.
- Verification: `node --check desktop/library-ui.js` and `node --test test/recipe_batch.mjs` pass (7/7); focused Rust regression `resume_retries_only_selected_skips_and_never_preflight_or_applied_items` passes (1/1). Browser result-flow test could not run because Playwright is not installed in this checkout.
- CHR-273 checklist: keep the per-photo progress/reason, skipped-result browser flow, next-launch recovery, and jobs-panel interaction criteria open until their UI evidence is available; existing 5,000 real-sidecar, selective-settings, and one-step undo evidence remains checked. Publication verification will follow integration.

### 2026-10-11 — CHR-273 publication verification

- Feature commit `361c0aa7` is integrated as `dbda25de4ef490c3aed2f32093156de7ab04a747`; the clean integration checkout passes the seven JS batch tests and the focused skipped-item native regression (1/1).
- A fresh fetch and `git ls-remote origin refs/heads/main` verified `origin/main` at `dbda25de4ef490c3aed2f32093156de7ab04a747`, containing the CHR-273 retry fix. Restart reporting and complete UI acceptance remain open; issue remains In Progress.

### 2026-10-11 — CHR-273 retry and restart browser evidence

- Extended the Library mock to produce a skipped item and expanded `test/recipe_batch_ui.mjs` to verify progress counts, failed/skipped reasons, selecting both retryable outcomes, retry, and exact undo in dark and light themes. Refactored the existing startup recovery path into a callable helper and added `test/recipe_batch_recovery.mjs` to seed a persisted interrupted journal, verify next-launch reporting, and resume pending/failed items. Files: `desktop/library-ui.js`, `test/recipe_batch_ui.mjs`, `test/recipe_batch_recovery.mjs`.
- Verification: startup recovery Playwright scenario passes; existing mixed failed/skipped retry + undo Playwright flow passes in dark/light; `node --test test/recipe_batch.mjs` passes 7/7; JS syntax and `git diff --check` pass. The focused Rust test could not build in this fresh worktree because required ignored asset `desktop/src-tauri/vendor/sam2/encoder.onnx` is absent; no Rust source changed.
- CHR-273 AC1, AC2, and AC4 now have browser and native-journal evidence; AC3, AC7, and other real-catalog performance/restart edge cases remain open. Status stays In Progress pending the remaining end-to-end and responsiveness criteria.

### 2026-10-11 — CHR-253 embedded hair matte

- Added a macOS desktop Hair Matte action and generalized embedded portrait matte import for hair and teeth, including per-photo extraction reuse/locking, editable raster Brush masks, provenance, and photo identity checks after both extraction and PNG decode. Files: `chromasmith-22.html`, `test/teeth_whitening.mjs`, `test/mask_depth_preview.mjs`.
- Verification: embedded/manual matte browser suite 38/38, depth-preview browser test, mask-composition identity test 1/1, composition menu 18 checks, composition pixel/export test 13/13, HTML validity, JS syntax, and `git diff --check` pass. The depth-preview and composition-menu tests now wait for setup history debounce before checking undo behavior.
- CHR-253 AC2 and AC5 have focused code/test evidence; AC1, AC3, AC4, and AC6 remain open. Tests use mocked mattes; real portrait orientation, registration, edge quality, and full model/platform/catalog coverage remain unverified. Issue remains In Progress.

### 2026-10-11 — CHR-253 publication verification

- Feature commit `c64f7d2c132c36fa648f6fdfd6150e19044a5ba7` was integrated as `433e675bef291dd3619b8c983dd3747824c641a6` and pushed to `origin/main` after all focused browser, pixel, HTML, and diff checks passed in the clean integration checkout.
- `git ls-remote origin refs/heads/main` confirmed `origin/main` at `ae8418aeb95138f00a5175fe86a306d290c93ea6`; the tip includes integration commit `433e675bef291dd3619b8c983dd3747824c641a6`. CHR-253 remains In Progress because real-photo matte quality and broader platform/catalog acceptance are still open.

### 2026-10-11 — CHR-273 retry and restart browser evidence

- Feature commit `13d748744da43465cca3ef4517e3d87862edc8ab` was integrated as `1f3b9a9df75e44691f7961eb8bce1d575218b4d8` and pushed to `origin/main`. The new startup recovery browser scenario and expanded dark/light batch UI flow pass; batch JS tests pass 7/7 and the focused Rust selected-skip-resume regression passes 1/1.
- The browser now checks progress totals, failure/skip reasons, selected retry of both outcomes, and one-step undo; the restart scenario checks journal recovery and resuming pending/failed entries. CHR-273 AC1 and AC2 now have end-to-end UI evidence. Startup reporting and resume from a seeded persisted journal are covered, but a real process-kill/quit round trip against the native catalog is not; keep combined AC4 open. Jobs-panel responsiveness (AC7) and broader real-catalog restart/performance verification remain open. Issue stays In Progress.
- `git ls-remote origin refs/heads/main` confirmed `origin/main` at `8233207de77af0d37779b6ac3035f1dbf8ba7627`; the tip contains integration commit `1f3b9a9df75e44691f7961eb8bce1d575218b4d8`.

### 2026-10-11 — CHR-249 local Texture and Clarity publication

- Feature commit `a04cf307` was integrated and pushed to `origin/main` as `a325ba079db95eff73fb93143bd109945999d86f`. A fresh fetch and `git ls-remote` confirmed that exact remote tip, and the refreshed `origin/main` tracking ref contains the integration commit.
- The integrated mask gate passes: raster 86/86, local Dehaze 11/11, and local Texture/Clarity 7/7. The latter verifies signed effects within the mask, outside-mask isolation, neutral identity, snapshot round-trip, and direct/tiled parity (max channel delta 0).
- CHR-249 remains In Progress. Lightroom visual matching, five-photo 100% review, AI Denoise, Super Resolution, Raw Details, and local model delivery remain open.

### 2026-10-11 — CHR-249 local Texture and Clarity regression

- Added `test/mask_local_texture_clarity.mjs` to `npm run mask:test`. It verifies signed local Texture/Clarity changes, mask-boundary isolation, exact zero identity, snapshot round-trip, and direct/tiled output parity on a deterministic GPU fixture. Files: `test/mask_local_texture_clarity.mjs`, `package.json`, `DEVLOG.md`.
- Verification: full mask gate passed (raster 86/86, local Dehaze 11/11, new Texture/Clarity 7/7); focused Texture/Clarity rerun passed, tiled/full output max delta 0; JS syntax and whitespace checks pass. This is regression coverage, not Lightroom visual signoff.
- CHR-249 AC5 and AC8 remain open pending Lightroom reference matching and five-photo 100% review; AI Denoise, Super Resolution, Raw Details, and local model delivery criteria also remain open.

### 2026-10-11 — CHR-274 zoom parity harness progress

- Extended `test/mask_depth_refinement_gpu.mjs` to exercise the real `renderPreview()` fit and settled 200%, 400%, and 800% zoom paths, capture the crop UVs actually used by the renderer, and compare visible preview pixels with the corresponding tiled export region. The test now emits explicit WebGL context-loss diagnostics and leaves parity unchecked when its live preview canvas is unavailable.
- Verification: native/reset GPU output, refined/tiled output, crop/rotation dimensions, and two-tile assertions pass; `node --check` and `git diff --check` pass. In the headless SwiftShader environment the live preview context is lost before comparison, so zoom parity is skipped with trace evidence; no preview/export match is claimed. CHR-274 AC4 and labelled-photo halo AC5 remain open.

### 2026-10-11 — CHR-274 harness progress publication

- Feature commit `d08a42b37636761815045f7fcddcf1df75b80fee` was integrated as `73c2fc0e9f695d44dcf9557c20c747acf70a56eb` and pushed to `origin/main`.
- A fresh `git ls-remote origin refs/heads/main` verified the remote tip at `73c2fc0e9f695d44dcf9557c20c747acf70a56eb`. The clean integration checkout reran the two-tile GPU test; export/reset checks passed and live preview parity explicitly skipped because the visible context is lost under headless SwiftShader. CHR-274 AC4 and labelled-photo AC5 remain open.

### 2026-10-11 — CHR-294 real teeth-mask session reload

- Extended `test/teeth_whitening.mjs` to create the manual Brush workflow, save through the production `saveSession()` path, reload the page, and verify that the restored mask keeps its name, manual provenance, Brush type, temperature/saturation values, raster dimensions, and painted coverage. The test reloads the portrait fixture before continuing the existing undo/redo and embedded-matte workflow checks.
- Verification: `npm run teeth:test` passes the workflow (39/39) and rendered GPU/export checks (10 assertions), including exact direct/tiled parity (max delta 0). Live app preview remains explicitly skipped because its WebGL context is already lost in headless SwiftShader; CHR-294 AC4 stays unchecked until preview parity is measured on a healthy live context.

### 2026-10-11 — CHR-294 session-reload test publication

- Feature commit `6c9490d833fcfa6bf9c56c5a64d3f0ee352db5db` was integrated as `daa818adfffc2215d50822d289c646daf97bdcc6` and pushed to `origin/main`.
- A fresh `git ls-remote origin refs/heads/main` verified that exact remote tip. The clean integration checkout passed `npm run teeth:test`: workflow 39/39; rendered correction and export checks pass, including direct/tiled max delta 0. Live preview parity is still skipped because the headless SwiftShader app context is lost before readback; CHR-294 remains In Progress with its combined preview criterion open.

### 2026-10-11 — CHR-253 embedded semantic matte action coverage

- Added macOS menu actions for embedded Skin, Glasses, and Sky semantic mattes, reusing the source-photo auxiliary extraction and editable Brush import path. Imported masks retain their kind/path/dimensions, and only Teeth receives whitening defaults. The expanded + Mask menu is height-bounded, scrollable, and repositioned to stay within the viewport.
- Verification: embedded/manual matte browser workflow 49/49, including all five semantic matte types, no-matte safety, unsupported-platform gating, provenance, and menu viewport bounds; rendered teeth correction/export checks pass with direct/tiled max delta 0; HTML validity, JS syntax, and `git diff --check` pass. Live preview remains skipped for the already-lost headless SwiftShader context. The full Editor gates did not complete: the wireframe-diff retry stalled and was interrupted; component registry check is stale on this checkout. CHR-253 AC1/3/4/6 and real-photo edge-quality evidence remain open.

### 2026-10-11 — CHR-253 semantic-matte action publication

- Feature commits `78f3df310d7e33936993d276e7ccd219a51346ce` and `2810c22e542909b620c1f7082e70bd174cf0dba2` were integrated as `8eb3347634584f1a63da7efd8bdd17d2e4a70913` and pushed to `origin/main`.
- A fresh `git ls-remote origin refs/heads/main` verified the exact remote tip. The clean integration checkout passed the 49/49 matte workflow, rendered correction/export checks (direct/tiled max delta 0), HTML validity, and whitespace checks. Full Editor gates remain unverified after the wireframe-diff retry stalled; the focused menu test confirmed scroll containment. CHR-253 remains In Progress with its broader extraction/platform/fallback/real-photo criteria open.

### 2026-10-11 — CHR-273 native process recovery

- Added a subprocess regression that abruptly exits after the first recipe-batch item is applied, then reopens the file-backed SQLite journal, verifies the interrupted running state and item progress, and resumes the remaining item. Feature commit: `94b3f2b3fa5ff01ea684d8215d9c43b26d02806d`. File: `desktop/src-tauri/src/recipe_batch.rs`.
- Verification: the focused subprocess test passes; all recipe-batch Rust tests pass (9 passed, 1 ignored); recipe-batch JavaScript unit tests pass 7/7. The browser recovery UI test was not rerun in this checkout because Playwright is absent; its prior passing result is documented above.
- Process-boundary persistence plus the existing startup-reporting UI test covers interrupted-job reporting and resume. The tests exercise native persistence and UI orchestration separately; no single Tauri GUI/native-catalog relaunch test was run.
- Published as integration commit `d4388704f8fdc23f6d09278bf4970c749a1c96f5`; a fresh `git ls-remote origin refs/heads/main` confirmed that exact commit on the remote. The feature commit is contained in the published history.

### 2026-10-11 — CHR-246 natural-photo fixture publication

- The attributed power-line fixture and quality review record were integrated as `9e7d41db` and `9a05447a`, then fast-forwarded to `origin/main`.
- A fresh `git ls-remote origin refs/heads/main` confirmed `9a05447aa6ce792779e1c6f7131385e62af4a29e`. The fixture SHA-256 matches its README and the MI-GAN quality failure is documented in Linear; CHR-246 remains In Progress with AC4 and AC7 open.

### 2026-10-11 — CHR-246 real-photo MI-GAN quality check

- Added a reusable, attributed 4000×3000 Wikimedia Commons power-line photograph at `test/fixtures/chr246-real/power-lines.jpg` (Nicholas Frisardi, CC BY-SA 3.0; SHA-256 `da0e90b0ff663dd8ab543414a44e6c4e068fd005b4e87e96c2d6204286449510`).
- Correction: the initially reported “tower-removal stroke” used widely spaced 56 px circular dabs, not a continuous brush stroke, and is superseded. A corrected continuous 28 px cable stroke produced two reviewable full-resolution composites; both show conspicuous local smearing near tree branches. The third output artifact was empty, so this is a negative quality signal rather than a complete three-candidate review. AC4 and AC7 remain open; this fixture does not cover a person or sensor-dust spot.

### 2026-10-11 — CHR-249 mask Sharpen copy and history regression

- Extended `test/mask_raster.mjs` to verify non-neutral mask Sharpen and Sharpen Mask values, visible output, undo/redo restoration, copy-to-all persistence, and exact target-photo rendering after switching. Made `test/mask_local_texture_clarity.mjs` accept the same optional Playwright module path as the other mask gates so the clean checkout can run the aggregate suite without a junction.
- Verification: `npm run mask:test` passes the raster suite 93/93, Dehaze 11/11, and Texture/Clarity 7/7 using the installed Chrome GPU path. The test still makes no Lightroom visual-parity claim.
- Issue: CHR-249. Files: `test/mask_raster.mjs`, `test/mask_local_texture_clarity.mjs`, `DEVLOG.md`.

### 2026-10-11 — CHR-294 healthy-context preview verification

- Added `npm run teeth:preview`, which launches installed Chrome in headed mode without forcing SwiftShader, then samples the editor’s live FX canvas before creating an isolated renderer. This keeps the default headless deterministic test intact while providing a repeatable healthy-context gate.
- Verification: manual teeth workflow 49/49; `npm run teeth:preview` passes 11/11 renderer checks. Live app preview is nonblank, has a healthy WebGL context, and matches direct production rendering exactly (max RGB delta 0; range 157). Save/reopen, editable reset, detail retention, embedded-mask confinement, and two-tile output also pass (tile max delta 0). CHR-294’s last acceptance criterion is satisfied.

### 2026-10-11 — CHR-294 preview verification publication

- Files: `package.json`, `test/teeth_whitening_render.mjs`, and `DEVLOG.md`. Feature commit `12a100f6df2e1b2489d0be696ac35570c899f236` was integrated as `29111d7c5f7ea06c5d5e6786f914470c4765d962` and fast-forwarded to `origin/main`.
- The clean integration checkout passed the manual workflow (49/49), headed Chrome preview/render/export suite (11/11; preview max delta 0), JavaScript syntax, and whitespace checks. After the fast-forward, `git ls-remote origin refs/heads/main` returned `29111d7c5f7ea06c5d5e6786f914470c4765d962`, which contains the feature commit; this record is the publication follow-up.

### 2026-10-11 — CHR-274 depth refinement zoom parity

- Added `npm run mask:depth-preview` to run the depth-mask preview/export gate in headed Chrome with its normal GPU path. A lost WebGL context now fails this live-preview mode instead of silently counting as a pass; the existing headless SwiftShader mode remains available for deterministic export checks.
- Expanded `test/mask_depth_refinement_gpu.mjs` to compare fit, 28/50/75/100% fit-buffer zooms, the full-resolution transition at 112%, and 125/150/200/300/400/600/800% crop previews against tiled export. Panned checks cover both horizontal/vertical directions at 150/200/400/800%.
- Verification: headed GPU depth/refinement/export suite passes fit plus all 15 zoom/pan probes (max channel difference 22; mean below 0.06); two-tile output is byte-identical to direct output, reset preserves native depth identity, and crop/rotation dimensions are correct. Refinement math passes 28/28; JS syntax and `git diff --check` pass. Labelled photographic hair/foliage/fine-edge halo measurements remain open for CHR-274.

### 2026-10-11 — CHR-274 zoom-parity gate publication

- Files: `package.json`, `test/mask_depth_refinement_gpu.mjs`, and `DEVLOG.md`. Feature commit `23bae268dce50508f6aa03b33169042dbc0f6475` was integrated as `fe0ebedd87247b92cfd2f82f774c463dda4da8c4` and fast-forwarded to `origin/main`.
- The clean integration checkout reran the headed live-preview gate and 28/28 refinement math checks. After pushing the implementation, `git ls-remote origin refs/heads/main` matched `fe0ebedd87247b92cfd2f82f774c463dda4da8c4`. Labelled photo edge-quality/halo verification remains open; CHR-274 stays In Progress.

### 2026-10-11 — CHR-249 mask sharpening regression publication

- CHR-249 feature commit `d2094414` is published in integration commit `7fdc452b3672d2a37c402c03d17bae844408aeda`; `git ls-remote origin refs/heads/main` confirmed that exact remote tip after the fast-forward push.
- The clean integration checkout passed `npm run mask:test`: raster 93/93, local Dehaze 11/11, and local Texture/Clarity 7/7. Feature files: `test/mask_raster.mjs` and `test/mask_local_texture_clarity.mjs`; broader CHR-249 Lightroom/model/reference criteria remain open.

### 2026-10-11 — CHR-269 catalog focus lock slice

- Focus scoring now loads a bounded keyset page under the catalog mutex, scores thumbnails with no catalog lock held, then reacquires the mutex to persist only rows still present with the same mtime and thumbnail flag. The cursor advances across unreadable candidates and offline-only pages so they cannot starve later online photos.
- Added deterministic tests proving writes can proceed during the injected scoring phase, that an unscorable batch does not starve later rows, and that an offline-only page does not hide later candidates. Modified `desktop/src-tauri/src/catalog.rs`.
- Verification: `cargo check --offline --bin chromasmith --tests -j 1` passed; both new focused Rust tests passed. The broader `focus_` subset passed 7/8; the pre-existing generated-soft-image test could not write its offline thumbnail in this environment (`disk write failed`). Closed-eye inference, durable Jobs-panel scheduling, and labeled precision/recall criteria remain open.

### 2026-10-11 — CHR-269 focus-lock publication

- Published integration commit `1f5ce12f` to `origin/main`; the fast-forward contained feature commit `43c54018`.
- `git push origin HEAD:main` succeeded. `git ls-remote origin refs/heads/main` returned `926e7cba7d1ce7f695914474afc67d94cf75ad33`; that verified remote tip descends from `1f5ce12f` and contains feature commit `43c54018`.

### 2026-10-11 — CHR-194 save-state race

- Prevented an older autosave completion from replacing a newer pending edit with “Saved” or a stale-write error. Added a deterministic delayed-sidecar control to the LIBTEST mock and a regression test that holds the first write while queuing a second edit.
- Files: `desktop/library-ui.js`, `test/library_save_state_race.mjs`, and `package.json`.
- Verification: `npm run save-state:test` passes; JavaScript syntax and `git diff --check` pass. The full Editor gates started but stopped advancing during the catalog visual matrix, so no full-gate result is claimed. Source-availability/render-tier UI and remaining CHR-194 recovery scenarios are open.

### 2026-10-11 — CHR-194 save-state race publication

- Integration commit `b71d060f535185be790e409e6a0ad87298266822` fast-forwarded the feature commit to `origin/main`.
- The clean integration checkout passed `npm run save-state:test`; `git ls-remote origin refs/heads/main` matched the published hash. The broader Editor gates stopped advancing in the catalog visual matrix and are not claimed as passing.

### 2026-10-11 — CHR-193 editor scope-status slice

- Added a persistent deskbar status showing loaded-photo position/count, Basic Adjustment shared/independent mode, and the active export target; its accessible description distinguishes per-photo masks/geometry from shared batch values.
- Added a focused Editor interaction test for photo switching, adjustment scope, and export scope. `npm run behaviour:test -- --grep "desktop scope status"`, `node --check test/editor_wireframe_behaviour.mjs`, `git diff --check`, and the desktop build pass. The full `npm run editor:gates` visual matrix stalled without producing results and remains unverified.
- CHR-193 remains In Progress: batch recipe preview/undo, broader scope predictability, and partial batch outcome reporting are still open.

### 2026-10-11 — CHR-193 publication

- Integration commit `56f7d6cf25c55d7206d336c098a9dd9a272ea0c9` includes feature commit `0221f0fe` and preserves CHR-194 updates on main.
- `git ls-remote origin refs/heads/main` confirmed `56f7d6cf25c55d7206d336c098a9dd9a272ea0c9`. The feature-branch focused browser test passed; the isolated integration checkout lacked `@playwright/test`, and the full visual gates remained stalled, so no broader gate pass is claimed.

### 2026-10-11 — CHR-192 Masks discoverability slice

- Promoted Masks from the Texture group into its own labelled stage-rail destination; the existing per-photo mask controls and selection state are unchanged.
- Added an Editor browser regression covering Gallery-to-Studio navigation, direct Masks rail access, active controls, and photo-selection preservation. The targeted test, JavaScript syntax check, `git diff --check`, and desktop build pass. The broader rail grep stopped at a generic rail test because the full Library overlay intercepted its click; no broader rail-suite pass is claimed.
- CHR-192 remains In Progress: single photo identity/zoom, Gallery return path, all requested tools discoverable, resize/reset discoverability, and CHR-166 coordination remain broader acceptance work.

### 2026-10-11 — CHR-192 Masks rail publication

- Feature commit `49e8fd9f` integrated as `a199ca2b358df00335f9032b4003e1cc15164729` and fast-forwarded to `origin/main`.
- The integration checkout passed the focused Masks rail interaction test, desktop build, JavaScript syntax check, and `git diff --check`. `git ls-remote origin refs/heads/main` matched `a199ca2b358df00335f9032b4003e1cc15164729`.

### 2026-10-11 — CHR-194 source and render status slice

- Added a persistent top-area indicator for original availability, full-quality offline cache, reduced offline preview, and preview/full-resolution render state. Reduced offline thumbnails remain explicitly not full-quality-ready; added LIBTEST offline-source simulation and a focused browser test.
- Files: `chromasmith-22.html`, `desktop/library-ui.js`, `test/library_source_render_status.mjs`, and `package.json`. The focused source/render browser test, desktop build, HTML validity, JavaScript syntax, and whitespace checks pass. CHR-194 remains In Progress: actionable persistence-failure and delayed-render recovery tests, full-resolution-cache validation, and CHR-166 placement coordination remain open.

### 2026-10-11 — CHR-194 source and render status publication

- Integration commit `b5cff7d61e8389dbeb9af4eed1e873f84e569ccf` was fast-forwarded to `origin/main` after the focused source/render browser test, desktop build, HTML validity, JavaScript syntax, and whitespace checks passed on the integration checkout.
- `git ls-remote origin refs/heads/main` confirmed `b5cff7d61e8389dbeb9af4eed1e873f84e569ccf` immediately after publication. CHR-194 stays In Progress because its persistence-failure, delayed-render recovery, full-quality-cache, and status-placement criteria are not complete.

### 2026-10-11 — CHR-246 person fixture and mask-driven probe

- Added an attributed high-resolution person-removal photo and a normalized polygon evaluation mask covering the subject and cast shadow. The native probe now accepts that polygon JSON as input while retaining its rectangle mode; a fixture test checks covered subject/shadow points and untouched surrounding background.
- Files: `desktop/src-tauri/examples/inpaint_probe.rs`, `test/fixtures/chr246-real/README.md`, `test/fixtures/chr246-real/woman-crossing.jpg`, `test/fixtures/chr246-real/woman-crossing-mask.json`, `test/chr246_person_mask.mjs`, and `package.json`. Fixture geometry test, probe formatting, and whitespace checks pass. Native inference could not run: the pinned model and ONNX Runtime are absent locally, and free disk space is below the model’s 28 MB download size. AC4/AC7 remain unchecked pending real candidate output and 100% visual review.

### 2026-10-11 — CHR-246 person fixture publication

- Feature commit `08cf509d89f3859a86f44c0036a904db51b4cff8` was fast-forwarded to `origin/main` after the fixture geometry test, native probe formatting, and whitespace checks passed in the integration checkout.
- `git ls-remote origin refs/heads/main` confirmed `08cf509d89f3859a86f44c0036a904db51b4cff8` immediately after publication. This adds the missing person fixture and repeatable mask input; it does not claim passing person-removal quality.

### 2026-10-11 — CHR-193 batch target review

- Added a pre-apply target review for ordinary and selective recipe paste. It shows deduplicated target names, readiness, exact counts, and lets users cancel before any batch journal or recipe write is created.
- Files: `desktop/library-ui.js` and `test/recipe_batch_ui.mjs`. The batch data-model, dark/light UI, cancellation/no-journal, partial outcome/retry, exact undo, and 5,000-item responsiveness checks pass. CHR-193 remains In Progress; persistent single/selected scope language and tone/crop/export predictability still need direct implementation and validation.
- Feature commit `76395fbf3e532c67b9282806001ef66a1ef51e4b` was integrated after the focused batch suite passed on the integration checkout and fast-forwarded to `origin/main`.
- `git ls-remote origin refs/heads/main` confirmed `76395fbf3e532c67b9282806001ef66a1ef51e4b` immediately after publication.

### 2026-10-11 — CHR-246 fixture diagnostics

- Extended the native inpaint fixture probe with per-candidate mask coverage, masked-region RGB change, one-pixel unmasked halo RGB change, and outside-mask identity diagnostics. The report explicitly states these are diagnostics, not a quality score; inference and mask behavior are unchanged.
- Files: `desktop/src-tauri/examples/inpaint_probe.rs`. The two deterministic metric tests, person-mask fixture test, Rust formatting check, and whitespace check pass. Native inference was not run because the pinned model and Windows ONNX Runtime are unavailable here; CHR-246 AC4/AC7 remain unchecked.
- Feature commit `6017307e118cbbc7222352478bd1c57b75ec8031` was fast-forwarded to `origin/main` after the person-mask fixture, Rust formatting, and whitespace checks passed in the integration checkout.
- `git ls-remote origin refs/heads/main` confirmed `6017307e118cbbc7222352478bd1c57b75ec8031` immediately after publication. Native candidate review remains necessary before checking AC4/AC7.

### 2026-10-11 — CHR-253 explicit embedded-matte fallback

- Missing embedded hair, skin, or glasses mattes now offer an explicit Face Parse fallback after the user scribbles around a face; missing sky data offers the existing Sky+SAM flow. The prompt also offers a manual Brush path and Cancel. Teeth remain manual because the bundled parser has no enamel class; face-parse output is applied only if the original photo is still active.
- Files: `chromasmith-22.html`, `test/teeth_whitening.mjs`, `test/mask_embedded_fallback.mjs`, `package.json`, and `docs/masking-roadmap.md`. The deterministic fallback test (9 checks), AI provenance test, editor HTML validity, JS syntax, package JSON and whitespace checks pass. Browser interaction/model inference remains unverified: Chrome denied the test’s loopback server (`ERR_NETWORK_ACCESS_DENIED`); no live model run was claimed. CHR-253 AC4 remains unchecked until all matte types and supported platforms have truthful fallback behavior.
- Feature commit `bfd3359a` was published as `47220d9abbed7d1cfd14c6d7ae3bf7593bdff067`; a fresh fetch and `git ls-remote` confirmed that hash at `origin/main`. CHR-253 remains In Progress with AC4 unchecked.

### 2026-10-11 — CHR-247 EdgeSAM rectangle prompts

- Added a saved rectangle-selection mode for AI masks. It sends normalized top-left/bottom-right prompts with EdgeSAM labels 2/3 through a dedicated `sam_box` command; scribble selection is unchanged, SAM2 is not used for rectangle prompts, and stale-photo/cancel paths preserve the previous selection.
- Files: `chromasmith-22.html`, `desktop/src-tauri/src/main.rs`, `desktop/src-tauri/src/sam.rs`, `desktop/src-tauri/vendor/sam/README.md`, `test/mask_box_prompt_ui.mjs`, `package.json`, `docs/masking-roadmap.md`. UI/provenance/HTML checks pass; the real EdgeSAM ONNX test on a generated object fixture passes with 1.000 inside coverage and 0.000 outside, including reversed drag corners. This does not satisfy the labelled photographic quality gate or full CHR-247 parity.
- Added the shared per-user Cargo target wrapper and repository guidance to prevent each checkout from generating another large in-repository target directory. Full parity criteria remain open; CHR-247 stays In Progress.
- Feature commit `f0a9bc07` was integrated as `11f8a7dc035de420f811159dc0aa87a0b05858b4`; after a fresh fetch, `git ls-remote origin refs/heads/main` returned the same `11f8a7dc035de420f811159dc0aa87a0b05858b4` hash.

### 2026-10-11 — CHR-246 native probe repair and wire review

- Fixed the standalone native probe's missing `inpaint_alpha` / `trash_undo` module imports and CLI argument assertion. Its composite now blends the model's feathered RGBA output correctly and reports outside-mask/halo changes rather than rejecting valid feathering as a hard-mask violation.
- Ran the exact pinned local MI-GAN model through native CPU inference for person and power-line fixtures, producing three 4896×3264 person candidates and three 4000×3000 wire candidates. Visual inspection found severe duplicated/smeared person texture and visible color smears at the wire/tree/tower edge; the targeted cable also remains partly visible. This fails the natural-image quality bar. AC4 and AC7 remain unchecked.
- Focused person-mask fixture and probe-only Rust formatting checks pass; `git diff --check` passes. A cold Cargo rebuild in the writable task cache failed while building `onig_sys` because the sandbox lacks the required MSVC build setup; native inference used the already-built probe executable from the shared cache. The generated full-resolution validation images and mask were kept under the Codex task cache, outside the repository.
- Publication: feature commit `232e4956d4d324d7898379699d01249372fd22f0` was integrated as `7a77bc0483ff1b96e02f4613a574f9d4f510bfb0`; `git ls-remote origin refs/heads/main` confirmed that exact `origin/main` hash. The remote build-stamp record follows separately.

### 2026-10-11 — CHR-247 Select Background

- Added a distinct Select Subject / Select Background menu choice. Background stores its intent alongside the saved AI prompt and complements the successful soft subject raster; empty or full-frame subject results fail closed without replacing the mask raster or provenance. Target-photo re-evaluation keeps the same mode through the existing mask snapshot path.
- Files: `chromasmith-22.html`, `test/mask_ai_provenance.mjs`, `docs/masking-roadmap.md`. The AI provenance test passes the normal backend/provenance cases plus background soft-complement, empty/full-mask preservation, menu-action configuration and failure paths. Editor HTML validity and `git diff --check` pass. The existing GPU preview/tiled-export browser gate could not navigate to its local server (`ERR_NETWORK_ACCESS_DENIED`); no live SAM photo test or independent background model is claimed.
- This is a derived complement of Subject selection, not independent background segmentation. CHR-247 stays In Progress with its broad selection, quality and export acceptance criteria unchecked.
- Publication: feature commit `29284322` was integrated as `333e23848cdc381060fd863cccb40f3676d7615c`; `git ls-remote origin refs/heads/main` confirmed that hash. The build-stamp record follows separately.

### 2026-10-11 — CHR-193 active-section scope status

- Extended the persistent editor scope status to follow the active tool and current photo, distinguishing shared edits, photo overrides, always-per-photo masks/geometry, and export target. Added a user-facing What's New entry and bumped build `1.1011N`.
- Extended the focused Editor behavior test for shared Grain scope and per-photo Crop scope. `node --check test/editor_wireframe_behaviour.mjs`, `node test/editor_html_validity_check.mjs`, and `git diff --check` pass. Playwright could not navigate to its local server (`ERR_NETWORK_ACCESS_DENIED`), so the new browser assertions remain unverified here.
- CHR-193 remains In Progress. Explicit selected-subset counts and user prediction across tone, paste, crop, and export still require broader validation.
- Publication: feature commit `7fd38495` was integrated as `2217ad1b2ac51a55d5452e31a2e51ab68a99172e` and pushed to `origin/main` as a fast-forward. `git ls-remote origin refs/heads/main` confirmed `c44e40be7c0bf2d1c27232e44cac2b0b024b335c`, which contains the integration commit.

### 2026-10-11 — CHR-247 Select Background export regression

- Extended the production-FXR composition/export harness with soft subject-complement coverage, empty/full fail-closed cases, composed range-gate output, and a rotated/cropped tiled-export check. Added file-URL execution for sandbox environments that deny loopback; known file-origin LUT fetch and service-worker errors are filtered, while shader/page errors remain failures.
- Verification: `test/mask_composition_export.mjs` passes 19/19 pixel checks with installed Chrome; `test/mask_ai_provenance.mjs`, mask composition, editor HTML validity, JavaScript syntax, and whitespace checks pass. The single complement brush matched direct and tiled output exactly, max delta 0. The harness now fails if either WebGL renderer loses its context, preventing inconclusive pixel runs from appearing successful.
- The composed complement + range-gated Brush diagnostic still differs by max channel delta 32 at 77×96. CHR-247 remains In Progress; composed preview/tiled parity and labelled-photo mask quality remain open.

- Publication: feature commits `f95b1649` and `2916c905` were integrated as `9df09a38` and `f2de8f6f`; the verified pre-record `origin/main` tip was `f2de8f6fcfdb7fa82af3d6c20fce3de79be01aae`. The integration preserves the composed-mask discrepancy as an open criterion and does not claim full CHR-247 completion.

### 2026-10-11 — CHR-246 candidate boundary-edit diagnostic

- Added a feather-alpha-weighted mean RGB source-to-repair delta for masked boundary pixels to native candidate metadata, and displayed it as a diagnostic cue on candidate review cards. The label explains that it does not measure semantic correctness or texture quality; candidates remain user-reviewed at full resolution.
- Verification: all 7 `inpaint::tests` pass through the shared per-user Cargo target, including bounded delta, empty-boundary, invalid-input and hard-change fixtures. `test/inpaint_ui.mjs` passes for preview/geometry/recipe/export parity (four tiles, 0 delta) and the diagnostic label/limitation; editor HTML validity, JS syntax and `git diff --check` pass. Browser/native model inference was mocked; no natural-photo quality inference was repeated. Rustfmt check still flags pre-existing formatting drift elsewhere in `inpaint.rs`.
- CHR-246 remains In Progress; the seam cue does not establish good object removal. AC4 and AC7 remain open pending acceptable human-reviewed person, wire and dust results.
- Publication: feature commit `849f5c9d` was integrated as `25bdadb9` and fast-forwarded to `origin/main`; the verified pre-record remote tip was `25bdadb9ed6a9a46792a5cafe9e563ab9a4ddc09`.
### 2026-10-11 — CHR-274 labelled refinement quality gate

- CHR-274 files: `test/mask_refinement_quality.mjs`, `test/fixtures/mask-quality/README.md`, `package.json`, `docs/masking-roadmap.md`. Added a manifest-driven evaluator for source/refined mask exports against labelled alpha mattes. It reports alpha MAE, boundary-band MAE, hard-background false positives, and black/white composite error, while requiring provenance, category coverage and predeclared thresholds. Added fixture handling guidance without bundling unreviewed images.
- Verification: evaluator synthetic self-test, refinement math (28/28), editor HTML validity and `git diff --check` pass. The headed depth GPU browser gate could not navigate to its loopback server (`ERR_NETWORK_ACCESS_DENIED`) in this sandbox; no photographic result is claimed. CHR-274 remains In Progress until licensed hair, foliage and fine-edge fixtures are measured and visually reviewed.
- Research: the [official AIM repository](https://github.com/JizhiziLi/AIM) asks users to read and agree to its release agreement before downloading; the agreement includes additional obligations. The evaluator is ready for a reviewed source, but this change does not download or redistribute that dataset.
- Publication: feature commit `d2c9ee0f` is integrated as `e5ad45be8d235efc6367018a421a5049e476fef2`; `git ls-remote origin refs/heads/main` verified that exact commit on 2026-10-11. The open labelled-photo quality criterion remains In Progress.
### 2026-10-11 — CHR-246 human candidate review report

- CHR-246 files: `test/inpaint_quality_review.mjs`, `test/fixtures/chr246-real/README.md`, `package.json`, `DEVLOG.md`. Added an optional standalone 100% review page for native probe outputs. It requires source/license and mask provenance, the model SHA/runtime, exactly three nonduplicate outputs, and records human findings for wire remnants, smearing, repeat patterns, and colour shifts.
- Verification: report self-test checks provenance, review controls, inline-script syntax, and duplicate-candidate rejection; `test/chr246_person_mask.mjs`, package JSON parse, JS syntax and `git diff --check` pass. No model or ONNX runtime was found in the shared app cache, so no fresh candidate images were generated and no human quality result is claimed.
- CHR-246 AC4/AC7 remain open pending real dust/wire/person outputs and human acceptance at 100%; no automatic perceptual score is introduced.
- Publication: feature commit `3b078525` is integrated as `702ce72fbf0b205b035ae2941d7d144c1e8e5cfa`; matching stable patch IDs and `git ls-remote` verified the implementation on `origin/main`. The final DEVLOG/build-stamp record is pending this record commit.
### 2026-10-11 — CHR-193 explicit affected-photo scope

- CHR-193 files: `chromasmith-22.html`, `test/editor_wireframe_behaviour.mjs`, `DEVLOG.md`. The persistent Editor status now names the active section’s concrete target (“all N open photos”, “this photo (override)”, or “this photo only”) while keeping the export target distinct; its accessible description explains inherited basic adjustments, per-photo overrides, and the always-per-photo mask/geometry rules.
- Verification: focused Playwright scope-state test passes for shared Light, per-photo override, crop, and current/all export states; Editor HTML validity, test syntax, and `git diff --check` pass. Editor scope applies to the open-photo set; there is no selected-subset scope control in this slice.
- This evidence covers the inheritance/override explanation only. Selected-subset scope and end-to-end predictability across tone, crop, paste and export remain open; CHR-193 stays In Progress.
- Publication: feature commit `452aa0e31086c24726ed5a52493bcb6eaefbe0e0` was integrated as `598a891424cb615c30c745204e17abd9180cfb59`, pushed to `origin/main`, and confirmed with `git ls-remote` at that exact hash.
### 2026-10-11 — CHR-194 persistence recovery regression coverage

- CHR-194 files: `chromasmith-22.html`, `test/library_save_state_race.mjs`, `test/library_source_render_status.mjs`, `DEVLOG.md`. The successful sidecar state now reads “Saved locally.” Browser coverage forces a mocked sidecar-write failure, asserts the visible Retry action and no false Saved state, then verifies successful retry persists; source/render checks hold the loading state before promotion and distinguish original from reduced offline-preview status.
- Verification: both focused Chrome browser suites pass; source behavior remains explicitly simulated in the browser harness, with no claim of native volume/cache verification.
- CHR-194 remains In Progress: full-quality offline-cache selection, native delayed promotion, and CHR-166 placement alignment still need confirmation. Existing persistence-success and original/offline-preview behavior is covered; this slice adds failure recovery evidence. Feature commit `f51b05536a52118490df0f3fb0c5160d09752cc8` was integrated as `89b35a18267e1a0c2066c4ed1d467ff949a79b0a`, pushed to `origin/main`, and confirmed with `git ls-remote` at that exact hash.

### 2026-10-11 — CHR-192 Gallery-to-Studio return regression

- CHR-192 file: `test/editor_wireframe_behaviour.mjs`. Added a Gallery ↔ Studio interaction regression that checks the current photo index and object identity survive the round trip, then confirms the Masks rail is visible and opens its controls without changing selection.
- Verification: focused Playwright case, JavaScript syntax check, Editor HTML validity check, and `git diff --check` pass. This covers preserving the active photo through view changes; restoring a browsed folder/selection and the other navigation/layout acceptance criteria remain open.
- Publication: feature commit `106a81e7cb39ba063a69990e5ba74e0c381d13bd` was integrated as `2957560d755d33744093c84ba2da83f080aa65c8`, pushed to `origin/main`, and confirmed with `git ls-remote` at that exact hash.

### 2026-10-11 — CHR-247 secondary mask texture upload state

- CHR-247 files: `chromasmith-22.html`, `test/mask_texture_upload.mjs`, `DEVLOG.md`. Corrected the invalid WebGL `pixelStorei` parameter used while uploading packed mask slots 4–7; the focused regression calls that upload and requires a clean WebGL error state.
- Verification: mask composition identity/graph test, focused WebGL upload regression, Editor HTML validity, JS syntax, and `git diff --check` pass. Separately, raw GPU readback still differs for an asymmetric slot-0 mask in a forced single-tile path; that diagnostic remains preserved in a named stash and parity is not claimed.
- Publication: feature commit `b908bc808c238a976cc1e7f89d779911f4770333` was integrated as `69f01991f1c642666cd26225012bb090157064ef`, pushed to `origin/main`, and confirmed with `git ls-remote` at that exact hash.


### 2026-10-11 — CHR-267 large-library navigation and RAW-first review
- Cached filtered/sorted navigation and path indexes with metadata/undo invalidation, and scrolled virtual cursor targets into view. RAW Quick Look now develops sensor data using saved native settings and bounded display-only proxies, serialized preparation, loading/error and stale-generation guards; no camera-JPEG fallback or full persistent editor decode is created for review. Files: `desktop/library-ui.js`, `desktop/src-tauri/src/main.rs`, `test/library_cull_50k.mjs`, `test/library_raw_quicklook.mjs`; issue CHR-267.
- Passed 50k navigation (48 keys 585.8 ms, zero rebuilds), existing culling/Survey, RAW browser provenance/cache/stale/failure regressions, native cache-hit and real 45.75MP Nikon RAW tests, content lint and diff checks. Cold real RAW test took 55.10 s; multi-camera latency, native RSS and saved creative FXR parity remain unverified. Full editor gates have structural/visual/accessibility failures; separate unified-view test timed out before RAW assertions. Details: `docs/validation/chr267/raw-review-followup-2026-10-11.md`.
- Formalized priority, evidence and token/storage-efficient execution in `docs/plans/large-library-raw-culling.md`. Reused one existing checkout, shared Cargo target/browser and RAW fixture; installed nothing and created no worktree.

### 2026-10-11 — CHR-267 RAW-first follow-up publication
- Published feature `bf4e4689` through clean integration as `cfe5ed5244c2443d56f2e5d99f0f5b426a470055`; non-force push and remote `ls-remote` confirmed the exact main hash. Integrated RAW browser regression passed; no source conflicts or base changes during integration.
- Matching CHR-267 navigation and developed-RAW review criteria checked; broader RAW latency/camera/RSS and FXR parity criterion stays open. Issue kept In Review. Reused the same checkout serially; unrelated prior drafts remain on their branches.

### 2026-10-11 — CHR-269 completed focus-score refresh
- Successful local focus-job completion refreshes the current cull picker's selected catalog rows in batches of 500, updates focus-only fields and reranks automatic keepers. Manual Previous/Next choices survive; per-session tokens reject query results after reentry/exit. Files: `desktop/library-ui.js`, `test/library_culling.mjs`, `docs/plans/large-library-raw-culling.md`; issue CHR-269.
- Focused culling test passed automatic rerank, newest scores, explicit manual preservation, delayed stale-query rejection, post-exit rejection and existing grouping/near-duplicate/keyboard/undo behavior; diff check passed. No new model/eye-warning or labelled-accuracy claim; full ticket remains incomplete.
- Reused the existing checkout/shared browser; no install or new worktree. Removed the primary checkout's verified ignored inactive native target cache (22.42GB), preserving source, all drafts and shared Cargo target; repository remains above its 50GB target.

### 2026-10-11 — CHR-269 focus refresh publication
- Published feature `1e713f53` through clean main integration as `9f5bbc6915ea609212ef015258e069b26972c234`; integrated culling regression passed. Non-force push and ls-remote confirmed the exact remote hash.
- CHR-269 follow-up checklist records tested refresh/manual/stale/query-bound behavior and remains In Review; original eye warnings, durable-job completeness and labelled quality criteria remain unchecked.

### 2026-10-11 — CHR-200 RAW review scheduling
- Display-only RAW development uses the existing interactive Rayon pool for demosaic and DCP/sRGB conversion; full persistent-cache batch work stays on its prior caller/global-pool placement. Existing pool-off A/B setting is preserved. Files: `desktop/src-tauri/src/main.rs`; issue CHR-200.
- Offline targeted native suite passed 2 tests (review/batch dispatch and proxy-cache reuse), plus ignored Nikon Z7 45.75MP real RAW test passed in 55.81s with bounded proxy and no full/editor cache insertion. Shared target/fixture reused; diff check passed. This is scheduling groundwork, not proof of measured foreground latency under real background load or faster cold development.

### 2026-10-11 — CHR-200 RAW scheduling publication
- Published feature `e7305c20` through clean integration as `74295ab2ea9083914e2467b155b3e0bad045e27a`; non-force push and ls-remote verified exact remote main. No base-source changes or conflicts during integration; verified native source patch preserved and diff check passed.
- Matching CHR-200 follow-up checklist records dispatch/cache validation and remains In Review; original native responsiveness, interruption and restart/retry criteria remain open.

### 2026-10-11 — CHR-200 selected RAW review preparation
- Added selected-RAW preparation in context menu and More, using developed fit-only proxies and the shared foreground-prioritized review queue. Enqueues one preparation item at a time; one active plus bounded speculative requests. Jobs reports progress/failures, cancellation removes pending work or waits for the active frame, and completed caches remain reusable. Files: `desktop/library-ui.js`, `test/library_raw_preparation.mjs`, `test/library_raw_quicklook.mjs`; issue CHR-200.
- Focused prep browser regression passed real menu reachability, serialization/priority, display-only calls, active/queued cancellation, truthful partial-failure history and no embedded/full-cache calls. Syntax/diff checks pass; broader UI gates run once after the combined RAW review UI slice. No restart/resume checkpoint or mid-demosaic cancellation claim.

### 2026-10-11 — CHR-269 developed RAW face review
- RAW current-photo contact sheets share one developed fit proxy through the review queue, forward its recipe key to native cropping, and reject stale/closed panel work. Native RAW review refuses missing developed proxies and keys crop caches by source proxy, face and box; legacy People/non-RAW paths remain. Files: `desktop/library-ui.js`, `desktop/src-tauri/src/catalog.rs`, `test/library_raw_faces.mjs`; issue CHR-269.
- RAW-face browser regression passed shared decode/settings/key forwarding, superseded source, late crops and honest unavailable state without embedded fallback; existing assisted-culling/JPEG/People test passed. Native synthetic developed-proxy pixel/cache-key/missing-source test passed; syntax/diff checks pass. Fit crops are not native 100% detail; varied real portrait RAW geometry and full creative recipe parity remain unverified. Combined UI gates follow before publication.

### 2026-10-11 — CHR-276 RAW rendering boundary
- Edited RAW Quick Look now identifies developed RAW previews whose saved creative edits are omitted and directs reviewers to Editor. Unedited previews retain the plain filename; cached previews do not redevelop merely to update this caption. Files: desktop/library-ui.js, test/library_raw_quicklook.mjs, docs/plans/raw-review-recipe-parity.md; issue CHR-276.
- Focused RAW Quick Look regression passed caption transitions, warm-cache reuse and existing settings/stale/no-fallback/Editor-isolation contracts. The renderer plan requires immutable per-photo recipes/resources and pixel-diff evidence before creative parity; original CHR-276 criteria remain open. Combined Library UI gates follow before publication.

### 2026-10-11 — CHR-269 face compatibility test correction
- Updated test/library_assisted_culling.mjs to explicitly exercise the legacy JPEG close-up and People flows using a non-RAW catalog fixture. The prior RAW fixture now correctly requires developed preview IPC; dedicated library_raw_faces.mjs covers that contract separately.
- Focused compatibility regression passes with the canonical shared browser; diff check passes. No production behavior changed; issue CHR-269.

### 2026-10-11 — CHR-200/269/276 combined RAW review publication
- Published selected RAW preparation (e90b226f), developed RAW face review (8a1dd012), rendering-boundary caption/plan (0daaae21), and JPEG compatibility test (44cc38e4) through merged main f32b62bb29c684e08ae38970ef7133c9cd83142b. Normal push and ls-remote verified the exact remote tip after preserving concurrent HDR-cache changes.
- Merged Quick Look/preparation/RAW-face regressions, Library syntax/content lint, diff check and native display-only tests (2 passed, real-fixture test intentionally not repeated) pass. Full UI gates: 20/33 pass; unchanged 879 inventory findings, token CRLF-only drift resolves with regeneration/check, 12 other failures remain. Files/evidence: docs/validation/chr267/raw-review-followup-2026-10-11.md; each linked issue remains partially complete.

### 2026-10-11 — CHR-267 runtime decode-cache maintenance
- Added coalesced background maintenance after completed display/full decode-cache writes, retaining the existing 14GB decode budget. Filesystem scans run outside scheduler locks with background QoS; requests during scans/cooldown and grace-deferred overage schedule a trailing pass. Files: desktop/src-tauri/src/library.rs; issue CHR-267.
- Runtime eviction preserves temp files, symlinks, registries, unknown files and newly written entries for 30 seconds; oldest accessed eligible files are removed only until the cap. Focused deterministic tests cover protected entries, LRU order, deferred cleanup and concurrent/cooldown request state. Windows timestamp fixture initially needed a writable handle; corrected before final verification. This is eventual maintenance, not a hard instantaneous cap or foreground latency measurement.
- Final offline native cache_prune_tests: 4/4 passed in 0.01s; shared target reused. Diff check passed. No Library/shader/layout edits in this slice; no additional full UI gate run required.

### 2026-10-11 — CHR-267 runtime cache publication
- Feature 483b1e22 published through clean main integration as b008c789cd616e2df16a26d58eb829c4bb9dec43; fetch found no intervening source change, exact native patch comparison/diff check passed, and normal push plus ls-remote confirmed publication.
- Offline cache-prune suite passed 4/4. Runtime grace/cooldown permit temporary overage; protected files and failed removals can remain. No new checkout, fixture/model copy or local native target was created. CHR-267 remains In Review with broader RAW/native performance acceptance open.

### 2026-10-11 — CHR-267 batch RAW decode settings
- Batch-opened RAW files retain aligned surviving source paths and immutable per-photo saved NR/demosaic choices, passed through loadRw2 to NativeLibRawShim. Explicit profile/lens/full-cleanup values take precedence for that call; existing callers retain global defaults. Unsupported-profile sRGB retries retain the same source/settings. Files: desktop/library-ui.js, desktop/desktop-native.js, chromasmith-22.html; issue CHR-267.
- New test/library_batch_raw_settings.mjs executes production batch/RAW-loading functions and the native shim with controlled IPC pixels. It passes different same-basename sources, failed-read alignment, immutable settings, native dimensions, explicit false/empty values, sRGB retry, refinement and decoder-global isolation. No photographic colour or retained-frame/RSS claim; shared creative UI and profile/lens defaults remain separate. Full UI gates follow before publication; docs/plans/large-library-raw-culling.md records the remaining memory/fidelity plan.
  Final settings verification: production-function/native-shim regression, existing Survey and Cull, syntax/content lint/diff checks pass; independent Luna review found no blocker. Full UI gates 20/33 pass with unchanged inventory findings; service-worker isolation timed out under concurrent load but standalone rerun passed (652ms initial load, isolated=true). Twelve other design/accessibility/catalog failures remain; no blanket gate pass.
- Storage follow-up: retired clean inactive published .worktrees/chr294-integration (2.21GB measured), retaining codex/chr194-source-render-status at b71d060f. Git hit a Windows filename-length error; verified-target PowerShell removal succeeded and absence/ref were confirmed. AGENTS.md records the safe fallback. Other checkouts/drafts remain preserved; the 50GB folder target is still not claimed.

### 2026-10-11 — CHR-267 batch RAW settings publication
- Feature 5e0cd0e1 published through clean integration as 681606e0b2c5d00901d79437e9ab601e2f0c4db4. Refreshed main had no intervening changes; exact production-source comparison and integrated batch RAW regression passed. Normal push and ls-remote verified the exact remote tip.
- Per-photo NR/demosaic, explicit decoder settings, source/refinement/fallback persistence contracts are tested with controlled IPC; real multi-camera photographic colour and peak retained-frame/native latency remain open. CHR-267 stays In Review. Additional 2.21GB checkout retirement and its durable Windows fallback instructions are included; unique drafts remain preserved.

### 2026-10-11 — CHR-267 path-backed batch RAW loading
- Native batch Editor/Cull/Survey/Compare opts into read_file_head and the existing path-backed File helper, preserving source size/path and lazy full reads. Generic Blob readers and non-RAW paths retain full contents; invalid/missing headers fall back to the original source. Files: desktop/library-ui.js, chromasmith-22.html, test/library_batch_raw_paths.mjs; issue CHR-267.
- Production-helper tests pass no eager full RAW read, lazy arrayBuffer, generic/JPEG compatibility, header validation/fallback and failed-read alignment; batch settings regression also passes. Editor/cache load identity now includes native source path to distinguish equal-name/size files across folders. Full UI verification follows once after the combined source/cache-loading slice; no measured RSS or photographic latency claim.

### 2026-10-11 — CHR-267 finished RAW batch-cache reuse
- Batch files carry immutable exact resolved RAW recipe read/write targets; native shim reuses existing full-size finished cache pixels without another decode or full-frame copy. Miss/error/malformed responses develop normally; HDR requires a clear-headroom marker and film paths bypass cache. Explicit per-file targets override legacy global targets while legacy size matching remains. Files: desktop/library-ui.js, desktop/desktop-native.js, chromasmith-22.html; issue CHR-267.
- New test/library_batch_raw_cache_reuse.mjs passes exact-tier/source hits, zero decode on a warm hit, guarded HDR/film paths, malformed fallback, explicit Auto Lens, source ISO/PhotoStyle and honest source-owned unknown correction status. Updated batch-settings and path-backed tests pass together; syntax/diff checks pass. Full UI gates run once for the combined slice; no live native timing or photographic parity claim.
- Storage: retired two additional inactive clean Android checkouts after moving 217 unique benchmark files into _shared-test-runtime/archives and verifying every SHA256. Original branches plus private archive refs retain unpublished commits; manifests record restore locations. Measured redundant file lengths removed total 3.93GB excluding preserved evidence. Current checkout is still reused serially; dirty/active checkouts remain intact.
  Final combined verification: three focused source/cache/settings tests and independent review pass; full Editor gates 21/33 PASS with the same 879 finding strings and 12 other failures. Existing Survey/Compare flow passes; final Cull/content/diff checks recorded before publication. No new native presentation timing claimed.
# CHR-267 publication — 12 October 2026

- Published path-backed batch RAW loading and exact finished-cache reuse (`desktop/library-ui.js`, `desktop/desktop-native.js`, `chromasmith-22.html`) to main as `d991c124bee74133650cbf06a1a834d210d7b05b`; non-force push and remote ref verified.
- Integrated sources match feature `5adf5044`; all three focused RAW regressions pass. Combined UI gates passed 21/33 with 12 existing failures and unchanged 879 inventory findings; current-build native memory/latency and varied-camera colour validation remain open.
- Preserved storage cleanup evidence and branches; no new checkout, RAW copy or Cargo target was created for this slice. CHR-267 remains In Review for user testing.

### 2026-10-12 — CHR-268 bounded private Compare loading

- Compare retains its full path selection but decodes only the two visible photos, serializes loads, releases departed canvases and rejects stale results. Private RAW decoding carries saved settings/cache identity, awaits refinement and preserves Editor persistence/lens/input/image state. Files: `desktop/library-ui.js`, `desktop/desktop-native.js`, `chromasmith-22.html`.
- Production RAW settings/cache/path regressions and expanded Survey/Compare browser checks pass, including two-frame bounds and one active decode. Added explicit isolated native 45MP validation harness `test/library_compare_native.mjs`; execution and broader gate results are recorded separately, without claiming native performance from mocks.
- Twelve inactive worktrees are preserved under private recovery refs and checksum-verified shared evidence; 25 unique diagnostic dumps are losslessly compressed (7,718,299,077 bytes reclaimed). `AGENTS.md` records permanent shared dependency roots and junction checks; shared Playwright resolution and affected tests pass after migration. Primary drafts and the active CHR-195 test checkout remain preserved.

### 2026-10-12 — CHR-268 review safety and disk budget

- Pending/failed Compare replacements cannot receive flags or ratings until their requested source has been presented; loading status and preserved prior pixels stay honest. `desktop/library-ui.js` and `test/library_survey.mjs` cover delayed success/failure and metadata-action guards.
- Fourteen inactive worktrees now have source recovery refs and verified evidence archives. Repository logical file lengths measured 49,425,795,878 bytes (49.43 GB / 46.03 GiB), below the 50 GB target; active/unrelated drafts remain preserved.
- Added `scripts/diagnostics-light.py` and `AGENTS.md` guidance to retain routine diagnostics without automatic full Windows memory dumps. Removed only seven unnecessary dumps created by this turn's idle validation session, preserving checksum records, events and thread-state text; prior unique dumps remain in verified lossless archives.

### 2026-10-12 — CHR-268 native Enter conflict

- Native validation exposed capture-phase `library.open` consuming Enter while Compare was active. Its handler now yields to Compare promotion; real-card browser selection exercises the keyboard cursor that the former fixture selection helper omitted.
- `test/library_survey.mjs` passes with actual card clicks, promotion and pending/failed action guards. `test/library_compare_native.mjs` records page/detach events and permits retry only against its exact three-source disposable catalog; native final validation follows this commit.

### 2026-10-12 — CHR-268 final verification

- Actual native BUILD `1.1012E` / frontend `baeb2de7` passed four real 8256×5504 RAW Compare checkpoints: fit, cycle, promote and linked 100% detail. Maximum retained private frames two, concurrent decode one; Editor state unchanged, no recorded page/detach errors. Three paths are hard links to one CC0 Nikon capture, not varied-camera evidence. Reports: `docs/validation/chr268/private-compare-native-2026-10-12.{json,md}`.
- Final Editor gates passed 21/33; the same twelve failures remain and inventory is unchanged at 879 findings. Focused production RAW and real-card Survey/Compare regressions pass. Current native total RSS/latency, varied captures and creative/HDR parity remain open; user testing remains In Review after publication.

### 2026-10-12 — CHR-268 publication

- Published Compare source/action guards and native evidence to main as `b0a5bdb3bf47fc1b7d07d0244efbf9aca2919795`; non-force push and remote ref confirmed. All four integrated task patches match their feature counterparts; newer HDR companion work `897a21f9` is preserved.
- Integrated production RAW regressions, real-card Survey/Compare and HDR densify pass; native display-cache tests pass 2/2 with the separate real-RAW unit ignored, and HDR companion passes 1/1. Actual native RAW Compare evidence remains scoped to BUILD `1.1012E` / `baeb2de7`; final Editor gates are 21/33 with unchanged 879 inventory findings. CHR-268 is In Review.


### CHR-200 — durable RAW review preparation (12 October 2026)

- Added a SQLite RAW review journal with immutable per-photo settings/source identity, short checkpoints, explicit cancel/interrupt/resume, exact proxy verification and completed-history retention; `desktop/src-tauri/src/raw_review_jobs.rs` and native command wiring.
- Extended existing Jobs history with RAW resume, renderer restart reconciliation, source/settings conflict reporting and foreground-prioritized preparation; `desktop/library-ui.js`. Failed or evicted proxies can be rebuilt while valid prepared proxies are skipped.
- Focused frontend recovery tests (2), existing RAW preparation browser flow and job-history tests (12) pass. Native journal tests pass (4). Actual 45.75 MP Nikon RAW native verification passes: prepared proxy preservation, renderer restart and visible Jobs resume, exact proxy eviction, and changed-settings rejection (BUILD 1.1012H, implementation 1f252412). Full UI run: 20/33 pass, 879 unchanged inventory findings; standalone token regeneration fixes CRLF-only drift without changing normalized source content, leaving the 12 previously recorded UI failures. Full import/export durability and responsiveness targets remain open. Native helper: `scripts/verify-raw-review-jobs-native.mjs`.

### CHR-200 — verified main publication (12 October 2026)

- Published RAW preparation implementation as `f2e658f4`, native evidence as `760a40a983d021ac6d15b9917644f3a5a7c56979`; non-force push and exact remote `ls-remote` verified. Clean integration used the existing shared checkout, with no new worktree or dependency install.
- Integration recovery/history tests pass (2+12); native journal 4/4 and actual Nikon RAW renderer restart/cache recovery PASS. Linear is In Review; broader import/export recovery, real responsiveness targets and the existing UI failures remain open.

### CHR-269 — developed RAW face detail (12 October 2026)

- Added explicit RAW detail in existing face close-ups, one queued transient full-resolution-source decode per panel, crop-pixel inspection/retry, mode/source guards and truthful fit/detail labels; `desktop/library-ui.js`, `test/library_raw_faces.mjs`. Saved NR/demosaic/profile/lens inputs share the existing native resolver; no embedded-JPEG display fallback.
- Native `catalog_raw_face_detail` reuses RAW development/color math, snapshots face rows outside filesystem work, uses spawn_blocking plus the interactive pool, validates source identity, crops without a full-frame copy, omits HDR/cache writes, caps 128 faces/2048px/16MiB, and reports applied lens correction; `main.rs`, `catalog.rs`. Face boxes are not yet transformed for lens warps; representative portrait/eye accuracy remains open.
- Focused native tests pass (16, one fixture test ignored by default); browser detail/stale/malformed/inspect/retry flow passes. Full UI gates: 21/33 pass, 879 unchanged structural findings and the same 12 known failures. Actual native RAW detail PASS on BUILD 1.1012K / implementation 48cb8c30: source 8256x5504, crop 945x2048, unique decode/display/editor-cache misses before and after, unchanged Editor state. The test uses baseline sRGB/off/AHD and synthetic boxes on a test chart, not a portrait or DCP quality proof. Two native attempts were needed because the first helper lost binary data through CDP; the corrected helper marshals bytes before transport. Successful request took 46.764s under concurrent validation load; no latency target is asserted. Evidence: docs/validation/chr269/raw-face-detail-native-2026-10-12.json and one crop JPEG. Storage/formatting/integration safeguards and culling-plan checkpoints are recorded in AGENTS.md and docs/plans/large-library-raw-culling.md.

### CHR-269 — verified RAW detail main publication (12 October 2026)

- Published implementation `f6c70342`, native evidence/crop `aed6691c2e61f6e287dcdd1b6cae1460221dc434`; non-force push and exact remote hash verified. Integration preserved shared-build diagnostics `080262aa`; range-diff confirmed all task patches unchanged.
- Integrated RAW faces/preparation/journal tests pass; native 16 regressions and actual RAW crop verification pass. Full UI gates 21/33 retain 12 known failures/879 existing findings. Linear is In Review with checked slice evidence and open portrait/lens/AI/quality criteria. No new checkout, dependency/model install or RAW copy was created.

### CHR-192 — navigation and persistent Jobs disclosure (12 October 2026)

- Removed the duplicate photo-caption/zoom clone and retained the canonical Studio header; named icon rail controls expose Exposure & Tone, Crop, Masks and Versions & History. Updated chromasmith-22.html and desktop/library-ui.js.
- Moved the original activity/thumbnail widgets into one Jobs disclosure shared between Gallery and Studio. Idle history recovery actions now bind correctly; Enter/Space respect focused controls, Escape returns focus and click-away closes the disclosure.
- Browser navigation in both themes at 1366x768 passes with folder/scroll/source/225% zoom preserved; job-history 12/12, RAW preparation, RAW face-review and syntax/content checks pass. Added test/library_navigation.mjs and scripts/verify-library-navigation-native.mjs; full UI gates and actual native navigation validation are pending in the candidate build.

### CHR-192 — Gallery transition regression and final validation candidate

- Native normal-motion testing exposed synthetic scroller clamping during Studio layout changes. Added separate Gallery anchors, early photo-open snapshots, guarded restoration after layout transitions, and cancellation on user navigation in desktop/library-ui.js.
- The focused navigation gate now covers dark/light reduced motion and dark normal motion; target photos are centered before measuring the real click-start anchor, and assertions wait for stable geometry. This corrects an automation auto-scroll artifact in earlier diagnostics while retaining strict source/anchor/offset checks.
- Added isolated native test catalog/profile guards and reusable WebView profile guidance in AGENTS.md. Full first UI run retained 21/33 passes, 12 known failures and 879 unchanged inventory findings; final native evidence and post-fix gate results follow.

### CHR-192 — native visual header follow-up

- Actual native PNG navigation passed on 1.1012P with exact Session/chart-036 anchor and 1167.33px scroll restoration, source chart-050 and 225% zoom, both themes and Jobs keyboard/focus behavior.
- Screenshot review found leftover caption-era unbounded title CSS overlapping the scope/zoom toolbar. Bounded the canonical title/status column, corrected zoom folding selectors and shortened visible scope copy while retaining the complete explanation in its title/ARIA description; chromasmith-22.html. Final visual verification follows this candidate.

### CHR-192 — native timing and laptop header candidate

- Expanded Gallery restoration to wait for the Library overlay width transition as well as the layout grid, then verify stable geometry before restoring the anchor. Strict normal-motion browser trace restores chart-036 at -104.89px and scrollTop 1162; temporary instrumentation was removed.
- Native Q testing exposed these timing and header-folding limits; retained failed evidence rather than claiming a pass. The laptop header now uses the existing compact wordmark at widths below 1400px, keeping the logo and Gallery/Studio switch to free space for photo identity and zoom.

### CHR-192 — measured title readability and async completion gates

- The native title column accepted 40.9px and left only 8.9px after padding. The fit calculation now requires measured filename/availability width and folds optional controls before hiding identity; one-photo scope copy is compact, with complete scope/export semantics in title and ARIA text.
- Navigation gates wait for the expected path and viewport offset before checking stability, and require readable filename bounds, accessible zoom, and no title/scope/zoom/Jobs overlap. A short fully visible filename is measured against its natural text width; the former clipped/hidden title still fails. Normal-motion focused browser gate passes after this correction.

### CHR-192 — final native S verification

- Actual isolated Tauri/WebView2 verification PASS on source 010635e70ac44197e1ba800db08c886205f8c21e / BUILD 1.1012S: 72 hardlinked ordinary PNG paths; Gallery restores Session, chart-036, -117.354px offset and 1167.333px scroll, with chart-050 at 225% zoom preserved. Both themes and Enter/Space/Escape/click-away Jobs behavior pass; no RAW decoding is part of this navigation gate.
- Native filename renders fully at 55.5px against 56px natural width; zoom is visible at 80x24px and scope/Jobs bounds do not overlap. Screenshot visually reviewed. Browser dark/light reduced motion and dark normal motion all pass; history recovery dispatch is exercised. Evidence: docs/validation/chr192/library-navigation-native-2026-10-12-S.json and PNG. Earlier failed harness/header attempts are preserved in the shared runtime, not reported as final success.
- Backend source tree matches compiled 48cb8c30 and current main; no native rebuild, RAW copy, model/dependency installation or new checkout was needed. Previous full UI run on R retained 21/33 passes, the same 12 known failed gates and 879 inventory findings; final integrated gates follow. Native test process was closed by verified PID/path.

### CHR-192 — integrated verification

- Integrated the task as 8538bdf6 on top of current main ff60622f, preserving its HDR warm-up-before-marker fix. Three-way application and blob comparisons prove all 11 task files match the feature tip, except the build stamp and the preserved six-line main HDR addition. All feature commits remain on codex/chr192-culling-navigation; stamp-only cherry-pick attempt is also preserved.
- Final integrated gates: 21/33 pass, the same 12 known failing gates and 879 inventory findings; full suite is not green. Focused navigation/RAW preparation/RAW faces/history/shortcut checks pass. Extra normal-motion discovery verifies a named visible resizer and visible Reset layout under Settings / Appearance; no reset was invoked. Native S source/state/header verification and reviewed screenshot are included.

### CHR-192 — verified main publication

- Published c20bd2ac2eec354888a4f75cffb3ab354c7d0fb6 to origin/main by normal fast-forward push; git ls-remote matched exactly. Newer main HDR behavior is preserved, all task changes/native evidence are published, and the original feature commits remain named and recoverable.
- Linear CHR-192 is In Review with all five supported criteria checked and verification limits recorded: native laptop state/header checks pass, Settings / Appearance reset discovery passes, integrated UI gates retain 21/33 passes and the same 12 failed gates/879 findings. No claim of a fully green suite or new RAW quality/performance evidence is made.
