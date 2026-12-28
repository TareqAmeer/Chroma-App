// Chromasmith desktop shell glue. Injected ONLY into the staged Tauri build (build-desktop.sh
// appends this before </body>; the source chromasmith-22.html is never touched, so the web
// and iOS builds are completely unaffected). Everything here is gated on window.__TAURI__ so
// this file is a safe no-op if it were ever loaded outside the native shell.
(function () {
  if (!window.__TAURI__ || window.__csRender) return;
  // Cheap wall-clock marks into window.__rawPerfLog (same array library-ui.js's rawPerf fills) so
  // the cold-open timeline can be read precisely from the live app (tools/diagnostics/app_control.py eval).
  window.__pm = (e) => { (window.__rawPerfLog || (window.__rawPerfLog = [])).push({ event: e, t: performance.now(), wall: Date.now() }); };
  // Keep this dynamic: the diagnostics bridge wraps core.invoke after the page script loads.
  const invoke = (...args) => window.__TAURI__.core.invoke(...args);

  // ── window.CS_PLATFORM (docs/windows-port.md ground rule 1, G12) ─────────────────
  // The ONE place shared JS (library-ui.js) may branch on macOS vs Windows — and it must check
  // a capability field (e.g. `CS_PLATFORM.haptics`), never `CS_PLATFORM.os` directly, so a
  // feature that's macOS-only today shows up on Windows as either working or cleanly hidden the
  // moment the Rust side gains it. Set synchronously here from a `navigator.platform` sniff (so
  // nothing that runs before the IPC round-trip below resolves — e.g. the first menu built —
  // ever sees `undefined`), then immediately corrected from the real `platform_capabilities`
  // Tauri command, which is the actual source of truth (e.g. it's the only side that knows
  // Ultra HDR JPEG export shipped on Windows too — docs/windows-port.md Phase 4). Anything
  // already rendered off the sniffed guess re-renders on the 'cs-platform-ready' event fired
  // once the correction lands.
  const macGuess = /Mac/.test(navigator.platform || '');
  window.CS_PLATFORM = {
    os: macGuess ? 'macos' : 'windows',
    hdrExport: macGuess ? 'heic' : 'uhdr',
    eject: true,
    haptics: macGuess,
    fastThumb: true,
    videoPoster: true,
    revealLabel: macGuess ? 'Finder' : 'Explorer',
    modKey: macGuess ? '⌘' : 'Ctrl',
  };
  invoke('platform_capabilities')
    .then((caps) => {
      window.CS_PLATFORM = caps;
      window.dispatchEvent(new CustomEvent('cs-platform-ready', { detail: caps }));
    })
    .catch((e) => console.error('platform_capabilities', e));

  // BEGIN CHR183_EXPORT_NOTIFICATIONS
  // CHR-183: request macOS notification access only when the user starts an export. The
  // completion notice is then ready if the user switches apps during a long render.
  let _exportNotificationAllowed = false;
  window.chromasmithPrepareExportNotification = async () => {
    if (window.CS_PLATFORM.os !== 'macos') return false;
    if (!window.Notification || typeof window.Notification.requestPermission !== 'function') return false;
    try {
      let granted = window.Notification.permission === 'granted';
      if (!granted) granted = await invoke('plugin:notification|is_permission_granted');
      if (!granted) granted = (await window.Notification.requestPermission()) === 'granted';
      _exportNotificationAllowed = !!granted;
    } catch (e) { _exportNotificationAllowed = false; }
    return _exportNotificationAllowed;
  };
  window.chromasmithNotifyExportDone = ({ count, path }) => {
    if (!_exportNotificationAllowed || !path || !window.Notification) return;
    const directory = String(path).replace(/[\\/][^\\/]*$/, '').split(/[\\/]/).pop() || 'export folder';
    try {
      const title = 'Export complete';
      const body = `${count} photo${count === 1 ? '' : 's'} saved to ${directory}. Select to Show in Finder.`;
      // The plugin's JS Notification shim has no onclick on desktop, so macOS delivery + the
      // click-to-reveal go through the native command (main.rs notify_export_done).
      void invoke('notify_export_done', { title, body, path }).catch((e) => console.error('notify_export_done', e));
    } catch (e) { console.error('export completion notification', e); }
  };
  // END CHR183_EXPORT_NOTIFICATIONS

  // `⌘⇧E`-style shortcut-hint strings, without every call site hand-picking ⌘ vs Ctrl. `mods` is
  // zero or more of 'shift'/'alt' (Ctrl/Cmd is always implied — every use here is a modified
  // shortcut); order matches the existing hand-written labels (⌘⇧C, not ⌘C⇧).
  window.csKbd = function (mods, key) {
    const glyphs = { shift: '⇧', alt: '⌥' };
    const list = Array.isArray(mods) ? mods : mods ? [mods] : [];
    const macos = window.CS_PLATFORM.os === 'macos';
    const modPart = list.map((m) => (macos ? glyphs[m] || '' : m === 'shift' ? 'Shift+' : m === 'alt' ? 'Alt+' : '')).join('');
    return macos ? `${window.CS_PLATFORM.modKey}${modPart}${key}` : `${window.CS_PLATFORM.modKey}+${modPart}${key}`;
  };

  // A path's final component, independent of which OS wrote the separator — a path from the Rust
  // side is always native-separated (`/` on macOS, `\` on Windows), and a dropped-file path from
  // the WebView's own drag&drop is native-separated too, so splitting on either separator (never
  // just '/') is correct on both platforms without needing to check CS_PLATFORM.os at all.
  window.csBaseName = function (p) {
    const parts = String(p).split(/[\\/]/);
    return parts[parts.length - 1] || '';
  };

  // loadRw2() has an unconditional guard — `if(!self.crossOriginIsolated) throw ...` — that
  // blocks RW2 loading whenever cross-origin isolation is off, since the WEB build's decoder
  // (libraw-wasm) needs SharedArrayBuffer for that. The native shim below never touches
  // SharedArrayBuffer at all (decode happens in Rust), so that guard's assumption doesn't hold
  // here — but chromasmith-22.html has no way to know a native decoder is available, and it
  // must stay platform-agnostic. Spoofing the (real, correctly false) crossOriginIsolated
  // value to true — ONLY under Tauri — satisfies the guard without touching that file. `self`
  // and `window` are the same object in a page context, so this covers both call sites.
  try {
    Object.defineProperty(window, 'crossOriginIsolated', { value: true, configurable: true });
  } catch (e) {
    console.error('could not spoof crossOriginIsolated', e);
  }

  // ── Native RW2 decode ─────────────────────────────────────────────────────────
  // chromasmith-22.html's loadRw2() calls getLibRaw() then `new LibRaw()` expecting libraw-
  // wasm's interface (.open/.metadata()/.imageData()/.worker.terminate()) — that decoder needs
  // SharedArrayBuffer, which this native WKWebView shell could not reliably get cross-origin
  // isolation to expose (verified two independent ways: Tauri's declarative header config, and
  // a fully manual protocol handler hardcoding headers on every response including the first —
  // crossOriginIsolated stayed false both times). Same architecture RapidRAW uses: decode RAW
  // natively in Rust instead (src-tauri/src/raw_decode.rs, via the `rawler` crate), never in
  // the WebView. Overriding the global getLibRaw() here means loadRw2() itself needs no
  // changes at all — it just receives an object shaped like libraw-wasm's.
  // Framed raw-body invoke: [u32 jsonLen][json utf8][payload]. No base64 in either direction
  // (Tauri v2 sends ArrayBuffer/Uint8Array invoke args as a raw body; responses were already
  // raw ipc::Response buffers).
  const framedInvoke = (cmd, jsonObj, payload) => {
    const json = new TextEncoder().encode(JSON.stringify(jsonObj));
    const framed = new Uint8Array(4 + json.length + payload.length);
    new DataView(framed.buffer).setUint32(0, json.length, true);
    framed.set(json, 4);
    framed.set(payload, 4 + json.length);
    return invoke(cmd, framed);
  };
  function parseCachedRawFrame(value) {
    let bytes;
    if (value instanceof ArrayBuffer) bytes = new Uint8Array(value);
    else if (ArrayBuffer.isView(value)) bytes = new Uint8Array(value.buffer, value.byteOffset, value.byteLength);
    else return null;
    if (bytes.byteLength < 8) return null;
    const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    const width = view.getUint32(0, true), height = view.getUint32(4, true);
    const pixelBytes = width * height * 4;
    if (!width || !height || !Number.isSafeInteger(pixelBytes) || pixelBytes !== bytes.byteLength - 8) return null;
    return { width, height, pixels: new Uint8ClampedArray(bytes.buffer, bytes.byteOffset + 8, pixelBytes) };
  }
  // decode_raw_v2's optional fit-view working copy: [RGBA8][u32 w][u32 h]["WRK1"] after the body
  // (and extended-range companion) that ends at `end`. null when absent or malformed.
  function parseWorkTrailer(buf, end) {
    const n = buf.byteLength;
    if (n < end + 12) return null;
    const t = new Uint8Array(buf, n - 4, 4);
    if (t[0] !== 87 || t[1] !== 82 || t[2] !== 75 || t[3] !== 49) return null;
    const dv = new DataView(buf, n - 12, 8);
    const width = dv.getUint32(0, true), height = dv.getUint32(4, true);
    if (!width || !height || end + width * height * 4 + 12 !== n) return null;
    return { width, height, data: new Uint8ClampedArray(buf, end, width * height * 4) };
  }
  async function readCachedRawFrame(sourcePath, settings) {
    if (!sourcePath || !Array.isArray(settings && settings.cacheTargets) || settings.filmSource || settings.filmNegative) return null;
    for (const target of settings.cacheTargets) {
      if (!target || target.path !== sourcePath || typeof target.recipeKey !== 'string' || !target.recipeKey) continue;
      if (window.chromasmithHdrPreview) {
        try { if (await invoke('hdr_headroom_clear', { path: sourcePath, recipeKey: target.recipeKey }) !== true) continue; }
        catch (_) { continue; }
      }
      try {
        const frame = parseCachedRawFrame(await invoke('get_cached_raw_decode', { path: sourcePath, recipeKey: target.recipeKey }));
        if (frame) return frame;
      } catch (_) { /* missing or stale cache falls through to normal development */ }
    }
    return null;
  }
  const _rustLuts = {}; // lutKey -> true once registered with the Rust side this session
  // A camera without a colour profile resolves to linear16: sensor data for open(), which then decodes again as srgb. The passes
  // that draw what they get (High NR, export cleanup) ask for srgb at once, or the photo comes out dark and contrasty.
  const shownMode = (mode) => (mode === 'linear16' ? 'srgb' : mode);
  // CHR-162: one resolver for every native RAW develop (open, refine, High NR, export cleanup,
  // Library cache warm) so they can't disagree about a photo's colour. Order: bundled/Adobe-on-disk
  // DCP for the camera (unchanged), else the profile EMBEDDED in a DNG (iPhone/Pixel/Samsung/
  // converted files — ColorMatrix/ForwardMatrix + ProfileToneCurve + Look table, plus iPhone
  // ProRAW's ProfileGainTableMap local tone map, which Rust applies before the LUT). Before this,
  // desktop DNGs went linear16: 290MB of u16 over IPC, a second 75MB read of the whole file, and
  // two 48MP JS loops on the main thread — and the export/High-NR/cache paths rendered them with
  // no profile at all. Returns { mode: 'lut'|'linear16', lutKey }.
  // `src`: { path } (Rust reads it; only the first 16MB — where DNG metadata lives — crosses IPC
  // unless the tags turn out to sit past it) or { bytes }.
  const _dngLutByFile = new Map(); // path|size -> lutKey ('' = no usable embedded profile)
  const _hashNums = (h, arr) => { for (let i = 0; i < arr.length; i++) { h = Math.imul(h ^ Math.round(arr[i] * 1e6), 16777619) >>> 0; } return h; };
  // `dev`: develop state (fxDevPack): stops of Exposure to bake in (see bakeDcpLUT), and the area lift Rust applies (req.area). Such a LUT expects a `wide` decode, is only made for a camera profile,
  // is registered again on every use (Rust keeps a few) and is never tied to the camera maker.
  async function resolveRawLut(ident, profile, src, dev) {
    ident = ident || {};
    if (typeof rawProfileFor === 'function') profile = rawProfileFor(ident, profile); // "As Shot" → this photo's own Photo Style
    const dcpSource = (typeof resolveDcpSource === 'function') ? await resolveDcpSource(ident.make || '', ident.model || '') : null;
    const camPrefix = dcpSource ? dcpSource.prefix : null;
    if (camPrefix) {
      if (dev) {
        const lut = await getDcpLUT(camPrefix, profile, 200, dcpSource.source, fxDevSplit(dev).ev), lutKey = 'dcp:' + camPrefix + ':' + profile + '#dev' + fxDevSplit(dev).ev;
        await framedInvoke('store_dcp_lut', { key: lutKey }, new Uint8Array(lut.data.buffer, lut.data.byteOffset, lut.data.byteLength));
        return { mode: 'lut', lutKey, kind: 'dcp', dev };
      }
      const lutKey = 'dcp:' + camPrefix + ':' + profile;
      if (!_rustLuts[lutKey]) {
        const lut = await getDcpLUT(camPrefix, profile, 200, dcpSource.source); // iso arg vestigial (constants ISO-independent)
        // `make` (the raw EXIF camera make this LUT was resolved for) lets the offline
        // full-res background job (catalog::hq_offline_run) find the right persisted LUT by
        // the SAME `decoded.make` its own full decode already returns for free.
        await framedInvoke('store_dcp_lut', { key: lutKey, make: ident.make || '' },
          new Uint8Array(lut.data.buffer, lut.data.byteOffset, lut.data.byteLength));
        _rustLuts[lutKey] = true;
      }
      return { mode: 'lut', lutKey, kind: 'dcp' };
    }
    const make = (ident.make || '').trim();
    if (!make || typeof parseDngEmbeddedProfile !== 'function') return { mode: 'linear16', lutKey: '' };
    const fileId = src && src.path ? src.path : ''; // in-memory bytes aren't cached (parsing them is cheap; no stable id)
    let lutKey = fileId && _dngLutByFile.has(fileId) ? _dngLutByFile.get(fileId) : null;
    if (lutKey === null) {
      lutKey = '';
      try {
        let dcp = null;
        if (src && src.path) {
          const headBuf = await invoke('read_file_head', { path: src.path, len: 16 << 20 });
          dcp = parseDngEmbeddedProfile(new Uint8Array(headBuf, 8));
          if (dcp && dcp.truncated) dcp = parseDngEmbeddedProfile(new Uint8Array(await invoke('read_file_bytes', { path: src.path })));
        } else if (src && src.bytes && src.bytes.byteLength) {
          dcp = parseDngEmbeddedProfile(src.bytes);
        }
        if (dcp) {
          const fit = dcpFit(0, null);
          let h = 2166136261;
          h = _hashNums(h, dcp.fm); h = _hashNums(h, dcp.tone); h = _hashNums(h, dcp.dims); h = _hashNums(h, dcp.look);
          h = _hashNums(h, [dcp.enc, dcp.baseOff, dcp.gainMap ? 1 : 0]);
          // Key MUST start with "dcp:<make>" — main.rs's effective_dcp_mode only honours a LUT whose
          // prefix matches the file's own decoded make (the "wrong camera's profile" backstop).
          lutKey = 'dcp:' + make + ' ' + (ident.model || '').trim() + ':dng-' + h.toString(16);
          if (!_rustLuts[lutKey]) {
            const lut = await _cpuRun('bakeDcpLUT', [{ ...dcp, gainMap: undefined }, fit]);
            // No `make` here: this LUT belongs to THIS file's embedded profile, not to every photo
            // from the camera maker (hq_offline_run maps make -> LUT via that manifest).
            const req = { key: lutKey };
            if (dcp.gainMap) req.dngGain = dngGainInputMatrix(dcp, fit);
            await framedInvoke('store_dcp_lut', req, new Uint8Array(lut.data.buffer, lut.data.byteOffset, lut.data.byteLength));
            _rustLuts[lutKey] = true;
          }
        }
      } catch (e) { console.error('embedded DNG profile', e); lutKey = ''; }
      if (fileId) _dngLutByFile.set(fileId, lutKey);
    }
    return lutKey ? { mode: 'lut', lutKey, kind: 'dng' } : { mode: 'linear16', lutKey: '' };
  }
  window.chromasmithResolveRawLut = resolveRawLut;
  // Library open starts the (whole-file read + EXIF parse) peek the moment the click lands, so it
  // overlaps the JS-side save flush / snapshot instead of running after them. One-shot per path;
  // a failed prefetch rejects here and falls to the same catch as a direct call.
  const _peekPrefetch = new Map();
  window.chromasmithPrefetchRawPeek = function (path) {
    if (_peekPrefetch.has(path)) return;
    if (_peekPrefetch.size > 4) _peekPrefetch.clear();
    const p = invoke('peek_raw_camera_path', { path });
    p.catch(() => {});
    _peekPrefetch.set(path, p);
    setTimeout(() => { if (_peekPrefetch.get(path) === p) _peekPrefetch.delete(path); }, 15000);
  };
  class NativeLibRawShim {
    async open(bytes, settings) {
      // Clear the PREVIOUS photo's ground-truth lens-applied flag immediately. Deliberately NOT
      // calling chromasmithLensStatusRefresh() here (or right after decode, below) — at both of
      // those points fxImages[fxCurIdx].exif is still the OUTGOING photo's (library-ui.js only
      // attaches the new photo's real exif later, after its own getMeta() call resolves), so a
      // refresh here would read stale/wrong data and could flash a false "no lens model" for
      // the photo that's still loading. library-ui.js's post-getMeta refresh (right after
      // showExif) is the only correct place to trigger this — this flag update just makes sure
      // that later call has fresh data to read.
      const privateEntry = !!(settings && settings.privateEntry);
      if (!privateEntry) window.chromasmithLensApplied = undefined;
      this._cachedPixels = null; this._cacheLensStatusUnknown = false; this._devEv = 0;
      // DCP path: the whole develop (decode + PPG demosaic + baked-LUT apply) runs in Rust
      // and returns display-ready RGBA8 — the old flow shipped 145MB of u16 RGB over IPC and
      // ran a 24M-pixel trilinear loop on the JS main thread. The 65^3 LUT is baked once per
      // profile in JS (bakeDcpLUT; dcpFit is ISO-independent since the native-decode refit)
      // and registered with Rust once per session.
      const profile = settings && Object.prototype.hasOwnProperty.call(settings, 'profile')
        ? settings.profile : ((typeof rawProfile === 'function') ? rawProfile() : '');
      let mode = 'srgb', lutKey = '';
      // Cheap EXIF-only peek (no demosaic), ALWAYS — it yields make/model (for the DCP profile
      // choice) AND lens (with the RW2 kamadak-exif fallback rawler's own parse misses). Doing
      // it unconditionally means every open path gets lens into fxImages[].exif via metadata()
      // below, so the metadata panel shows lens no matter how the photo was opened — not just
      // the single library-card path that separately calls get_meta.
      // Timing breakdown for the "RAW load takes up to 15s" report, logged into the app's own
      // log panel (not console — the packaged .app has no attached terminal for anyone to read
      // console.log from) so the actual slow stage is visible without a profiler attached.
      if (!privateEntry) window.__pm('native-open-begin');
      const _t0 = performance.now();
      const _lap = (label) => { if (!privateEntry) { window.__pm('native-lap: ' + label); if (typeof log === 'function') log(`RAW load: ${label} ${(performance.now() - _t0).toFixed(0)}ms`, 'info'); } };
      this._privateEntry = privateEntry;
      this._ident = { make: '', model: '', lens: '' };
      // By-path open (library-ui's makePathRawFile → loadRw2): Rust reads the file for both the
      // peek and the decode, so the RAW never crosses IPC. Everything else sends its bytes.
      const sourcePath = (settings && settings.sourcePath) || null;
      this._sourcePath = sourcePath;
      try {
        const pre = sourcePath && _peekPrefetch.get(sourcePath);
        if (pre) _peekPrefetch.delete(sourcePath);
        this._ident = sourcePath ? await (pre || invoke('peek_raw_camera_path', { path: sourcePath })) : await invoke('peek_raw_camera', bytes);
      } catch (e) { console.error('peek_raw_camera', e); }
      _lap('peek_raw_camera done at');
      if (settings && settings.outputBps === 16) {
        // docs/ROADMAP.md's F1: bundled (Panasonic DC-S9 / Sony DSC-RX100M5) always wins when it
        // matches; otherwise ask dcp_store.rs whether Adobe Camera Raw / DNG Converter has a
        // real profile for this camera already installed on disk. `dcpSource.source` threads
        // through to getDcpLUT so it knows whether to fetch() the bundled file or invoke() the
        // disk one.
        const res = profile ? await resolveRawLut(this._ident, profile, sourcePath ? { path: sourcePath } : { bytes }, settings.devEv) : { mode: 'linear16', lutKey: '' };
        this._devEv = res.dev || 0;
        _lap('RAW colour profile resolved (' + (res.kind || 'none') + ') at');
        if (res.mode === 'lut') {
          mode = 'lut'; lutKey = res.lutKey;
          if (res.kind === 'dng' && typeof log === 'function') log(`No camera profile installed for ${this._ident.make || ''} ${this._ident.model || ''} — using the colour profile embedded in the DNG`, 'info');
        } else {
          mode = 'linear16';
          if (profile && typeof log === 'function') {
            log('No colour profile found for this camera (checked the bundled set and any Adobe Camera Raw / DNG Converter install) — RAW Noise Reduction and geometry still apply, but you\'ll need Basic Adjustments (White Balance/Exposure/etc.) to grade instead of a RAW profile.', 'warn');
          }
        }
      }
      const autoLens = settings && Object.prototype.hasOwnProperty.call(settings, 'autoLens') ? !!settings.autoLens : !!window.chromasmithAutoLens;
      // ⚠️ decode_raw_v2 only ever accepts "off"/"fast" — High-tier neural NR runs via the
      // SEPARATE denoise_raw_high command (window.chromasmithDenoiseHigh), never through this
      // path, so a 'high' selection collapses to 'fast' here (the cheap passes still run
      // automatically; the expensive one only runs on explicit request or at export — see
      // raw_decode.rs's NrTier and rawdenoise.rs's module doc for the full two-tier rationale).
      const rawNrSelected = settings && Object.prototype.hasOwnProperty.call(settings, 'rawNr')
        ? settings.rawNr : (window.chromasmithRawNr || (window.chromasmithNativeNr !== false ? 'fast' : 'off'));
      // 'chroma' = interactive tier (chroma-wavelet NR only; shadow NR / false-colour / hue
      // defringe are deferred to export or the manual "Full cleanup" toggle — see raw_decode.rs's
      // NrTier::Chroma). 'fast' = the complete pass. Everything that isn't the interactive open
      // (export, batch cache, thumbnails) keeps requesting the complete pass.
      const fullCleanup = settings && Object.prototype.hasOwnProperty.call(settings, 'fullCleanup') ? !!settings.fullCleanup : !!window.chromasmithRawFullCleanup;
      const rawNr = rawNrSelected === 'off' ? 'off' : (fullCleanup ? 'fast' : 'chroma');
      // Per-photo "RAW Processing" mode: "" (Standard/PPG, default) or "ahd" (Sparkle-
      // optimized — trades some general chroma-noise headroom for much cleaner rendering of
      // dense sunlit-water/specular sparkle fields; NOT a global default, see raw_decode.rs).
      const demosaicAlgo = settings && Object.prototype.hasOwnProperty.call(settings, 'demosaicAlgo')
        ? (settings.demosaicAlgo || '') : (window.chromasmithDemosaicAlgo || '');
      // Manual lens override — a "Maker Model" string from list_lens_profiles + a focal length
      // in mm, set by the Lens Correction panel when EXIF auto-detection has nothing to go on
      // (manual/adapted lenses like TTArtisan write no lens EXIF at all). Empty/0 means "use
      // EXIF detection as normal" — see raw_decode.rs's lens_override param.
      const lensOverride = settings && Object.prototype.hasOwnProperty.call(settings, 'lensOverride')
        ? (settings.lensOverride || '') : (window.chromasmithLensOverride || '');
      const lensOverrideFocal = settings && Object.prototype.hasOwnProperty.call(settings, 'lensOverrideFocal')
        ? (settings.lensOverrideFocal || 0) : (window.chromasmithLensOverrideFocal || 0);
      const extra = { autoLens, rawNr, demosaicAlgo, lensOverride, lensOverrideFocal, filmSource: !!settings.filmSource };
      if (this._devEv) { extra.wide = true; extra.area = fxDevArea(this._devEv); }
      // Two-phase decode ("RAW load takes 15s"): the FIRST decode always requests `fast:true`
      // — Rust skips the false-color-suppression / hue-defringe / native-NR passes (the serial
      // full-frame CPU work that dominates decode time), so this returns in roughly the time a
      // plain demosaic takes. If native NR is actually wanted, refine() below re-decodes the
      // SAME bytes at full quality in the background and loadRw2() swaps the pixels in once it
      // lands — the user sees a photo almost immediately instead of staring at a spinner.
      this._mode = mode; this._lutKey = lutKey; this._bytes = bytes; this._extra = extra;
      // Interactive chroma tier only: with the chroma NR at half resolution (~1.1s) a single full-quality pass shows the
      // FINAL image ~1.4s sooner than fast pass + refine (measured, CHR-121: 6.0s vs 7.4s) and skips the second 96MB IPC,
      // LUT conversion and canvas swap. The heavier 'fast' (Full cleanup) tier keeps the two-phase flow so a photo
      // still appears quickly. window.chromasmithTwoPhase = true restores two-phase for the chroma tier too.
      const single = !!this._devEv || (rawNr === 'chroma' && !window.chromasmithTwoPhase);
      this._single = single;
      this._needsRefine = rawNr !== 'off' && !single; // full quality still gets applied — just not before first paint
      // wantExt (docs/ROADMAP.md R1): only meaningful when mode is 'lut' — asks Rust for the
      // unquantized companion buffer alongside the normal RGBA8 body, so a real blown
      // highlight's headroom survives instead of being clamped away before this IPC round trip.
      const wantHdrPreview = !privateEntry && !!window.chromasmithHdrPreview;
      // Persistent decode cache: library-ui.js's openInEditor arms a one-shot target
      // ({path, recipeKey, size}) right before loadFXImages for a real on-disk RAW (never an
      // offline/hq-offline stand-in). Rust writes the cache from the FINAL pixels itself, so a
      // single-pass open (no refine) is cached too — it used to be written only from the refine
      // callback, which the single-pass chroma tier never reaches, so nothing was cached at all.
      // The size check keeps a dropped file (Match/Collage) from ever using a stale target.
      const globalTarget = privateEntry ? null : window.__chromasmithPersistTarget;
      if (!privateEntry) window.__chromasmithPersistTarget = null;
      const hasFileTarget = !!(settings && Object.prototype.hasOwnProperty.call(settings, 'cacheTarget'));
      const pt = hasFileTarget ? settings.cacheTarget : globalTarget;
      const targetMatches = hasFileTarget ? !!(pt && sourcePath && pt.path === sourcePath)
        : !!(pt && (sourcePath ? pt.path === sourcePath : pt.size === bytes.byteLength));
      this._persist = (!privateEntry && targetMatches && typeof pt.recipeKey === 'string' && pt.recipeKey
        && !this._devEv && !(settings && (settings.filmSource || settings.filmNegative)))
        ? { cachePath: pt.path, recipeKey: pt.recipeKey } : null;
      const src = sourcePath ? { sourcePath } : {};
      // Half-resolution first picture (cold Library open only — library-ui.js arms it on the
      // one-shot persist target): Rust returns a ~3000x2000 2x2-superpixel develop in well under a
      // second so the editor is usable at once, and refine() runs today's unchanged full-quality
      // decode right behind it (taking the half pass's parsed sensor data); library-ui swaps the
      // full frame in when it lands. Rust never persists a half frame — the cache is written by
      // the full call. window.chromasmithHalfFirst = false turns it off.
      const halfFirst = !privateEntry && !!sourcePath && !!(pt && pt.halfFirst) && !!this._persist && rawNr !== 'off'
        && (mode === 'lut' || mode === 'srgb') && !wantHdrPreview && !settings.filmSource && !settings.filmNegative
        && window.chromasmithHalfFirst !== false;
      // Library opens also take Rust's ~2560px working copy (fxDisplayTierCanvas's job, ~340ms on the main thread).
      const wantWork = !privateEntry && !!sourcePath;
      if (halfFirst) { this._single = false; this._needsRefine = true; }
      this._wantWork = wantWork;
      const persistNow = (this._persist && !this._needsRefine) ? this._persist : {};
      const cached = !this._devEv && await readCachedRawFrame(sourcePath, settings);
      if (cached) {
        this._w = cached.width; this._h = cached.height;
        this._cacheLensStatusUnknown = true;
        try { const meta = await invoke('get_meta', { path: sourcePath }); this._iso = Number.isFinite(meta && meta.iso) && meta.iso > 0 ? meta.iso : undefined; }
        catch (_) { this._iso = undefined; }
        this._cachedPixels = cached.pixels; this._hasExt = false;
        this._needsRefine = false; this._single = true;
        this._mode = mode === 'linear16' ? 'srgb' : mode;
        return;
      }
      if (!privateEntry) window.__pm('native-fast-invoke');
      // halfFirst: fast:false + half:true (and the persist target, which Rust honours only if it
      // had to fall back to a full frame — e.g. an X-Trans sensor that can't be superpixelled).
      const firstReq = halfFirst ? { half: true, fast: false, wantWork, ...this._persist } : { fast: !single, wantWork, ...persistNow };
      const buf = await framedInvoke('decode_raw_v2', mode === 'lut' ? { mode, lutKey, wantExt: wantHdrPreview, ...extra, ...src, ...firstReq } : { mode, ...extra, ...src, ...firstReq }, bytes);
      _lap('decode_raw_v2 FAST (native decode+demosaic+LUT, no NR yet) done at');
      // 4th header word: whether Rust actually applied the requested LUT. Rust re-checks the
      // camera make independently (main.rs's KNOWN_DCP_MAKES) as a backstop in case this
      // peek_raw_camera pre-check above ever disagrees with it — read the flag rather than
      // assuming our own requested mode was honored.
      // 5th header word: whether auto lens-profile correction was ACTUALLY applied on this
      // decode (ground truth, not a separate DB probe) — surfaced to the lens-auto status UI
      // via window.chromasmithLensApplied so it can show what really happened.
      // 6th header word (docs/ROADMAP.md R1): whether the extended-range companion buffer follows
      // the RGBA8 body — see main.rs's decode_raw_v2 for the exact wire layout.
      const head = new Uint32Array(buf, 0, 6);
      this._w = head[0]; this._h = head[1]; this._iso = head[2];
      const usedLut = head[3] === 1;
      if (!privateEntry) window.chromasmithLensApplied = head[4] === 1; // only an installed Editor photo owns the shared status
      // 6th word is a flag set: bit0 = extended-range companion follows, bit1 = half-resolution first picture.
      this._hasExt = (head[5] & 1) === 1;
      this._halfFirst = (head[5] & 2) === 2;
      if (halfFirst && !this._halfFirst) { this._needsRefine = false; this._single = true; } // Rust fell back to (and persisted) a full frame
      if (this._halfFirst) _lap('half-resolution first picture done at');
      this._mode = (mode === 'lut' && !usedLut) ? 'linear16' : mode;
      this._buf = buf;
      if (!privateEntry && mode === 'lut' && !usedLut && typeof log === 'function') {
        log('Rust declined to apply the DCP profile for this camera (unexpected — the JS-side check should have caught this first). RAW Noise Reduction and geometry still apply; use Basic Adjustments to grade manually.', 'warn');
      }
    }
    // make/model/lens now come from the always-on peek (this._ident). library-ui.js's
    // get_meta still refines the panel with the fuller set (shutter/aperture/date) on library
    // opens, but returning lens here means EVERY open path (import, drag-drop, batch) shows at
    // least camera+lens, which get_meta-only paths previously missed.
    async metadata() {
      const id = this._ident || {};
      // photoStyle: Panasonic PhotoStyle tag (docs/ROADMAP.md F2), 17 = V-Log — undefined for every
      // other make/camera, chromasmith-22.html's loadRw2 uses it to auto-enable the V-Log input
      // transform so footage shot in V-Log doesn't render flat/green until the user notices.
      return { iso_speed: this._iso, make: id.make || '', model: id.model || '', lens: id.lens || '', photoStyle: id.photoStyle, lensStatusUnknown: !!this._cacheLensStatusUnknown };
    }
    async imageData() {
      if (this._cachedPixels) return { width: this._w, height: this._h, colors: 4, bits: 8, rgba: true, data: this._cachedPixels };
      if (this._mode === 'linear16') {
        return { width: this._w, height: this._h, colors: 3, bits: 16, data: new Uint16Array(this._buf, 24) };
      }
      // rgba:true tells loadRw2 the pixels are final RGBA8 — no JS-side LUT/gamma pass needed.
      // sceneLinear (docs/ROADMAP.md R1): the unquantized companion buffer, immediately after the
      // RGBA8 body (main.rs's decode_raw_v2 wire layout) — undefined when Rust didn't send one
      // (has_ext=0), which loadRw2 treats as "no real headroom to preserve", same as today.
      const bodyLen = this._w * this._h * 4;
      const sceneLinear = this._hasExt ? new Float32Array(this._buf, 24 + bodyLen, this._w * this._h * 3) : undefined;
      const work = parseWorkTrailer(this._buf, 24 + bodyLen + (this._hasExt ? this._w * this._h * 12 : 0));
      return { width: this._w, height: this._h, colors: 4, bits: 8, rgba: true, data: new Uint8ClampedArray(this._buf, 24, bodyLen), sceneLinear, work, devEv: this._mode === 'lut' ? this._devEv : 0 };
    }
    // Compare/Scrub entries keep the developed canvas, not a second full native response
    // buffer. filmBase/filmDevelop need only sourcePath + decode recipe after initial decode.
    releaseDecodeBuffers() { this._buf = null; this._cachedPixels = null; this._bytes = null; }
    // Pixels only (loadRw2 calls this once the canvas holds them): keeps _bytes/_sourcePath, which
    // refine() and filmBase()/filmDevelop() still re-decode from. imageData() is one-shot.
    releasePixels() { this._buf = null; this._cachedPixels = null; }
    get worker() { return { terminate() {} }; }
    async filmBase(nx, ny) {
      const src = this._sourcePath ? { sourcePath: this._sourcePath } : {};
      const req = { ...this._extra, ...src, mode: 'sampleFilmBase', fast: false, filmSource: true, nx, ny };
      if (this._lutKey) req.lutKey = this._lutKey;
      const result = await framedInvoke('decode_raw_v2', req, this._bytes);
      return JSON.parse(new TextDecoder().decode(new Uint8Array(result)));
    }
    async filmDevelop(filmNegative) {
      const src = this._sourcePath ? { sourcePath: this._sourcePath } : {};
      // The original decode cache remains a negative; every develop starts from those pixels.
      const req = { ...this._extra, ...src, mode: this._mode, fast: false, filmSource: !!filmNegative, filmNegative };
      if (this._lutKey) req.lutKey = this._lutKey;
      if (req.mode === 'linear16') req.mode = 'srgb';
      const buf = await framedInvoke('decode_raw_v2', req, this._bytes);
      const head = new Uint32Array(buf, 0, 6);
      return { width: head[0], height: head[1], data: new Uint8ClampedArray(buf, 24, head[0] * head[1] * 4), rgba: true, filmApplied: !!filmNegative };
    }
    // Second phase of the two-phase decode: re-decodes the SAME bytes at full quality
    // (fast:false — false-color suppression + hue defringe + native NR all run) and returns
    // pixels in the identical shape imageData() does, so loadRw2() can swap them into the
    // already-displayed canvas without any new pixel-format handling. Returns null if this
    // instance's first decode didn't actually need refining (NR was off) or already failed.
    async refine() {
      if (!this._needsRefine || (!this._bytes && !this._sourcePath)) return null;
      const { _mode: mode, _lutKey: lutKey, _extra: extra, _bytes: bytes } = this;
      const wantHdrPreview = !this._privateEntry && !!window.chromasmithHdrPreview;
      if (!this._privateEntry) window.__pm('native-refine-invoke');
      const persist = this._persist || {};
      const src = this._sourcePath ? { sourcePath: this._sourcePath } : {};
      const wantWork = !!this._wantWork;
      const buf = await framedInvoke('decode_raw_v2', mode === 'lut' ? { mode, lutKey, wantExt: wantHdrPreview, ...extra, ...persist, ...src, fast: false, wantWork } : { mode, ...extra, ...persist, ...src, fast: false, wantWork }, bytes);
      if (!this._privateEntry) window.__pm('native-refine-returned');
      const head = new Uint32Array(buf, 0, 6);
      const w = head[0], h = head[1];
      const usedLut = head[3] === 1;
      const hasExt = (head[5] & 1) === 1;
      const effMode = (mode === 'lut' && !usedLut) ? 'linear16' : mode;
      if (effMode === 'linear16') {
        return { width: w, height: h, colors: 3, bits: 16, data: new Uint16Array(buf, 24, w * h * 3) };
      }
      const bodyLen = w * h * 4;
      const sceneLinear = hasExt ? new Float32Array(buf, 24 + bodyLen, w * h * 3) : undefined;
      const work = parseWorkTrailer(buf, 24 + bodyLen + (hasExt ? w * h * 12 : 0));
      return { width: w, height: h, colors: 4, bits: 8, rgba: true, data: new Uint8ClampedArray(buf, 24, bodyLen), sceneLinear, work };
    }
  }
  window.getLibRaw = async function () { return NativeLibRawShim; };

  // ── Native still decode (EXR/HDR/TGA/DDS/QOI/FF/PNM*/JXL) ──────────────────────
  // chromasmith-22.html's loadFXImages calls window.chromasmithDecodeStill for any
  // RUST_ONLY_RE-matched file — see that file's FORMAT REGISTRY comment. Only defined here
  // (native shell), so web/iOS correctly falls through to unsupportedFormatMessage() instead.
  window.chromasmithDecodeStill = async function (bytes, ext, frame) {
    // docs/ROADMAP.md F6: `frame` (0-based) picks a specific ICO/CUR directory entry — undefined/null
    // reproduces today's exact "largest entry" behaviour (see still_decode::open_any_bytes_at).
    const req = (typeof frame === 'number') ? { ext, frame } : { ext };
    const buf = await framedInvoke('decode_image_v1', req, bytes);
    const dv = new DataView(buf);
    const hlen = dv.getUint32(0, true);
    const hdr = JSON.parse(new TextDecoder().decode(new Uint8Array(buf, 4, hlen)));
    const bodyLen = hdr.w * hdr.h * 4;
    const rgba = new Uint8ClampedArray(buf, 4 + hlen, bodyLen);
    const c = document.createElement('canvas');
    c.width = hdr.w; c.height = hdr.h;
    c.getContext('2d').putImageData(new ImageData(rgba, hdr.w, hdr.h), 0, 0);
    // docs/ROADMAP.md F4: an EXR/HDR source that genuinely clipped carries a real-headroom companion
    // buffer (still_decode::hdr_to_srgb8) — same w*h*3 f32 LE shape as the RAW path's `ext`, so
    // this reuses the EXACT `_sceneLinear`/`_sceneLinearPresent` stash FX.setImage already checks
    // (chromasmith-22.html's setImage) for an RGBA16F float-texture upload — no shader change.
    if (hdr.hasExt) {
      const sceneLinear = new Float32Array(buf, 4 + hlen + bodyLen, hdr.w * hdr.h * 3);
      let any = false; for (let i = 0; i < sceneLinear.length; i++) { if (sceneLinear[i] > 1.05) { any = true; break; } }
      c._sceneLinear = { data: sceneLinear, w: hdr.w, h: hdr.h };
      c._sceneLinearPresent = any;
    }
    return { canvas: c, dpi: hdr.dpi, note: hdr.note, frameCount: hdr.frameCount };
  };

  // ── High-tier (neural) RAW denoise — "Denoise now" button in the Noise Reduction panel.
  // Deliberately NOT a NativeLibRawShim method: that class's instances are open()-call-scoped
  // locals inside loadRw2() and aren't retained anywhere, so a button pressed long after the
  // photo loaded (after switching photos, undoing, etc.) has no instance to call back into.
  // Re-derives mode/lutKey fresh from the CURRENT rawProfile()/curItem().exif — exactly
  // NativeLibRawShim.open()'s own logic — rather than trying to cache stale state, so if the
  // user changed the RAW profile dropdown since opening, the denoised result matches what's
  // actually on screen now, not what was on screen when the photo first loaded.
  // `targetItem` lets exportFX() denoise a SPECIFIC fxImages[] entry (not necessarily the one
  // currently selected/shown) — pass null/undefined for the interactive "Denoise now" button,
  // which always means "the current photo". When an explicit item IS passed, the canvas-
  // identity bail-out below is skipped: export already owns the iteration (its own cancel
  // button stops the batch loop, not this), so there's no concurrent-photo-switch race to
  // guard against the way there is for the interactive button.
  window.chromasmithDenoiseHigh = async function (targetItem, onProgress, onToken, over) {
    const it = targetItem || ((typeof curItem === 'function') ? curItem() : null);
    if (!it || !it.rawFile) throw new Error('No RAW photo selected — High-tier noise reduction only applies to RAW files.');
    const c = it.img; // canvas identity, re-checked after the async round trip — same guard refine()'s caller uses
    const bytes = new Uint8Array(await it.rawFile.arrayBuffer());
    const profile = (typeof rawProfile === 'function') ? rawProfile() : '';
    const ident = it.exif || {};
    let mode = 'srgb', lutKey = '', dev = fxDevHigh(it, over && over.devEv); // dev: Auto's exposure, taken in this decode
    if (profile) {
      // docs/ROADMAP.md's F1 — same bundled-then-disk resolution as open() above.
      const res = await resolveRawLut(ident, profile, it.rawFile.__csSourcePath ? { path: it.rawFile.__csSourcePath } : { bytes }, dev); // CHR-162: same resolver as open()
      mode = shownMode(res.mode); lutKey = res.lutKey; dev = res.dev || 0;
    } else dev = 0;
    const autoLens = !!window.chromasmithAutoLens;
    // over: a batch export's per-photo demosaic/strength — otherwise the open photo's.
    const demosaicAlgo = (over && typeof over.demosaicAlgo === 'string') ? over.demosaicAlgo : (window.chromasmithDemosaicAlgo || '');
    const lensOverride = window.chromasmithLensOverride || '';
    const lensOverrideFocal = window.chromasmithLensOverrideFocal || 0;
    const token = 'nrh-' + Date.now() + '-' + Math.random().toString(36).slice(2);
    if (typeof onToken === 'function') onToken(token); // lets the caller wire a Cancel button before the request lands
    let unlisten = null;
    if (typeof onProgress === 'function' && window.__TAURI__.event) {
      try {
        unlisten = await window.__TAURI__.event.listen('raw-nr-progress', (e) => {
          const p = e.payload || {};
          if (p.token === token) onProgress(p.done, p.total);
        });
      } catch (e) { console.error('raw-nr-progress listen failed', e); }
    }
    // 0-100, blend-toward-original amount — see chromasmith-22.html's sl-nr-high-strength /
    // rawdenoise.rs's `strength` param doc comment for why this exists.
    const highStrength = (over && typeof over.highStrength === 'number') ? over.highStrength : (typeof window.chromasmithRawNrHighStrength === 'number') ? window.chromasmithRawNrHighStrength : 70;
    let buf;
    try {
      const req = mode === 'lut'
        ? { mode, lutKey, wantExt: !dev, wide: !!dev, area: fxDevArea(dev), autoLens, demosaicAlgo, lensOverride, lensOverrideFocal, highStrength, token }
        : { mode, autoLens, demosaicAlgo, lensOverride, lensOverrideFocal, highStrength, token };
      req.filmNegative = typeof fnNativeRecipe === 'function' ? fnNativeRecipe(it) : null;
      req.filmSource = !!req.filmNegative;
      buf = await framedInvoke('denoise_raw_high', req, bytes);
    } finally {
      if (unlisten) unlisten();
    }
    // Same 24-byte header + RGBA8-or-raw-u16 [+ optional extended companion] body shape as
    // decode_raw_v2/refine() — see NativeLibRawShim.refine() above for the reference
    // implementation this mirrors. ⚠️ MUST stay in lockstep with main.rs's denoise_raw_high:
    // that command always writes the 6-word header now (has_ext, 0 or 1), regardless of
    // whether THIS caller asked for the extended body — reading only 5 words here would
    // misalign every subsequent offset.
    const head = new Uint32Array(buf, 0, 6);
    const w = head[0], h = head[1];
    const usedLut = head[3] === 1;
    const hasExt = head[5] === 1;
    const effMode = (mode === 'lut' && !usedLut) ? 'linear16' : mode;
    let rgba2, sceneLinear2;
    if (effMode === 'linear16') {
      const rgb2 = new Uint16Array(buf, 24);
      rgba2 = new Uint8ClampedArray(w * h * 4);
      for (let i = 0, j = 0; i < w * h; i++) {
        const s = i * 3;
        rgba2[j++] = rgb2[s] >> 8; rgba2[j++] = rgb2[s + 1] >> 8; rgba2[j++] = rgb2[s + 2] >> 8; rgba2[j++] = 255;
      }
    } else {
      const bodyLen2 = w * h * 4;
      rgba2 = new Uint8ClampedArray(buf, 24, bodyLen2);
      // docs/ROADMAP.md R1: thread the same extended companion buffer through the high-tier NR
      // path so "Denoise Now" doesn't quietly regress a photo back to clamped highlights.
      if (hasExt) sceneLinear2 = new Float32Array(buf, 24 + bodyLen2, w * h * 3);
    }
    if (!targetItem) {
      // Interactive path only: the user could have switched photos while this was in flight.
      const stillCurrent = (typeof fxImages !== 'undefined') && fxImages.some((x) => x.img === c);
      if (!stillCurrent) return { applied: false, reason: 'photo changed during denoise' };
    }
    if (c.width !== w || c.height !== h) { c.width = w; c.height = h; }
    c.getContext('2d').putImageData(new ImageData(rgba2, w, h), 0, 0);
    c._rgbaSrc = null; // the earlier decode's bytes: setImage would upload those instead of these pixels
    if (dev && usedLut) c._devEv = dev; else delete c._devEv; // the ordinary develop: the shader takes over Auto's exposure
    if (sceneLinear2) {
      let any = false; for (let i = 0; i < sceneLinear2.length; i++) { if (sceneLinear2[i] > 1.05) { any = true; break; } }
      c._sceneLinear = { data: sceneLinear2, w, h };
      c._sceneLinearPresent = any;
    } else {
      delete c._sceneLinear; delete c._sceneLinearPresent; // a re-denoise without headroom must not leave a stale stash from a PREVIOUS decode of this same canvas
    }
    if (!targetItem) {
      // Live-preview repaint — skipped for an explicit-item (export) call so a mid-batch
      // denoise never flashes an unrelated photo's canvas into the visible editor.
      if (typeof updateWork === 'function') updateWork();
      if (typeof renderPreview === 'function') renderPreview();
    }
    return { applied: true };
  };
  // Export-time completion of the deferred cleanup (shadow NR + false-colour suppression + hue
  // defringe). The interactive open only ran the chroma-wavelet tier; this re-decodes the SAME
  // source with the complete 'fast' tier and swaps the pixels into the item's canvas in place
  // (geometry, masks and history on the item are untouched — only pixels change), so the export
  // renders the complete pipeline. `sourcePath` is used when the item carries no rawFile (a photo
  // installed from the Library's decode cache).
  // opts.background: a batch export's prefetch of the NEXT photo — decoded on the native low-priority
  // pool (main.rs on_prefetch_pool) so it doesn't slow the photo currently rendering.
  window.chromasmithApplyFullCleanup = async function (it, sourcePath, opts) {
    if (!it || !it.img) return { applied: false, reason: 'no item' };
    let bytes, byPath = null;
    // Prefer letting Rust read the file (no 30MB IPC round trip) whenever there's a real path.
    if (it.rawFile && it.rawFile.__csSourcePath) { byPath = it.rawFile.__csSourcePath; bytes = new Uint8Array(0); }
    else if (it.rawFile) bytes = new Uint8Array(await it.rawFile.arrayBuffer());
    else if (sourcePath) { byPath = sourcePath; bytes = new Uint8Array(0); }
    else return { applied: false, reason: 'no source' };
    let c = it.img;
    const profile = (typeof rawProfile === 'function') ? rawProfile() : '';
    const ident = it.exif || {};
    const film = typeof fnNativeRecipe === 'function' ? fnNativeRecipe(it) : null;
    let mode = 'srgb', lutKey = '', dev = film ? 0 : c._devEv || 0; // dev: Exposure this picture was developed with
    if (profile) {
      const res = await resolveRawLut(ident, profile, byPath ? { path: byPath } : { bytes }, dev); mode = shownMode(res.mode); lutKey = res.lutKey; dev = res.dev || 0; // CHR-162: same resolver as open()
    } else dev = 0;
    const req = {
      // opts.rawNr / opts.demosaicAlgo: a batch export passes each photo's OWN saved values. 'high'
      // decodes at Fast here; the export runs the High pass on top.
      mode, autoLens: !!window.chromasmithAutoLens, rawNr: (opts && opts.rawNr === 'off') ? 'off' : 'fast', fast: false,
      demosaicAlgo: (opts && typeof opts.demosaicAlgo === 'string') ? opts.demosaicAlgo : (window.chromasmithDemosaicAlgo || ''),
      lensOverride: window.chromasmithLensOverride || '', lensOverrideFocal: window.chromasmithLensOverrideFocal || 0,
    };
    if (dev) { req.wide = true; req.area = fxDevArea(dev); }
    req.filmNegative = film;
    req.filmSource = !!req.filmNegative;
    if (mode === 'lut') { req.lutKey = lutKey; req.wantExt = !!window.chromasmithHdrPreview; }
    if (byPath) req.sourcePath = byPath;
    if (opts && opts.background) req.background = true;
    const buf = await framedInvoke('decode_raw_v2', req, bytes);
    const head = new Uint32Array(buf, 0, 6);
    const w = head[0], h = head[1];
    const usedLut = head[3] === 1;
    const hasExt = head[5] === 1;
    const effMode = (mode === 'lut' && !usedLut) ? 'linear16' : mode;
    let rgba2, sceneLinear2;
    if (effMode === 'linear16') {
      const rgb2 = new Uint16Array(buf, 24);
      rgba2 = new Uint8ClampedArray(w * h * 4);
      for (let i = 0, j = 0; i < w * h; i++) {
        const s = i * 3;
        rgba2[j++] = rgb2[s] >> 8; rgba2[j++] = rgb2[s + 1] >> 8; rgba2[j++] = rgb2[s + 2] >> 8; rgba2[j++] = 255;
      }
    } else {
      const bodyLen2 = w * h * 4;
      rgba2 = new Uint8ClampedArray(buf, 24, bodyLen2);
      if (hasExt) sceneLinear2 = new Float32Array(buf, 24 + bodyLen2, w * h * 3);
    }
    // A photo installed from the Library's decode cache carries an <img>/bitmap, not a canvas
    // (found live: c.getContext is not a function) — give the item a real canvas in that case.
    if (!c.getContext) {
      const nc = document.createElement('canvas');
      nc.width = w; nc.height = h;
      it.img = nc; c = nc;
    }
    if (c.width !== w || c.height !== h) { c.width = w; c.height = h; }
    c.getContext('2d').putImageData(new ImageData(rgba2, w, h), 0, 0);
    c._rgbaSrc = null; // the earlier decode's bytes: setImage would upload those instead of these pixels
    if (dev && usedLut) c._devEv = dev; else delete c._devEv;
    if (sceneLinear2) {
      let any = false; for (let i = 0; i < sceneLinear2.length; i++) { if (sceneLinear2[i] > 1.05) { any = true; break; } }
      c._sceneLinear = { data: sceneLinear2, w, h };
      c._sceneLinearPresent = any;
    } else {
      delete c._sceneLinear; delete c._sceneLinearPresent;
      // opts.uploadSrc (a batch export's own throwaway canvas): hand the renderer these exact bytes
      // so FXR.setImage uploads the typed array (~70 ms) instead of reading the 26MP canvas back
      // (~0.6 s in WebKit). One-shot — setImage drops it after the upload.
      if (opts && opts.uploadSrc && rgba2.length === w * h * 4) c._rgbaSrc = { data: rgba2, w, h };
    }
    return { applied: true };
  };
  // Export JPEG encode in Rust (main.rs encode_jpeg_rgba): the canvas pixels go over as a raw IPC
  // body and the finished JPEG (same header layout WebKit's encoder writes) comes back. WebKit's
  // canvas.toBlob spent 2-3 s per 26MP photo on the main thread; this is ~0.6 s off it plus the
  // pixel read. Returns null when the shell doesn't have the command (caller falls back to toBlob).
  // Opt-in (main.rs native_jpeg_flag / CS_NATIVE_JPEG=1): returns null when off, so the caller
  // uses toBlob. window.__csNativeJpegTimes carries the last call's getImageData / round-trip ms.
  let nativeJpegOn = null;
  window.chromasmithEncodeJpegNative = async function (canvas, quality) {
    if (nativeJpegOn === null) { try { nativeJpegOn = !!(await invoke('native_jpeg_flag')); } catch (e) { nativeJpegOn = false; } }
    if (!nativeJpegOn) return null;
    const w = canvas.width, h = canvas.height, t0 = performance.now();
    const px = canvas.getContext('2d').getImageData(0, 0, w, h).data;
    const t1 = performance.now();
    window.__csNativeJpegTimes = { getImageData: t1 - t0 };
    try {
      const r = await invoke('encode_jpeg_rgba', new Uint8Array(px.buffer, px.byteOffset, px.byteLength),
        { headers: { 'x-width': String(w), 'x-height': String(h), 'x-quality': String(Math.max(1, Math.min(100, Math.round((quality == null ? 0.92 : quality) * 100)))) } });
      const out = r instanceof ArrayBuffer ? new Uint8Array(r) : (ArrayBuffer.isView(r) ? new Uint8Array(r.buffer, r.byteOffset, r.byteLength) : null);
      window.__csNativeJpegTimes.roundTrip = performance.now() - t1; // IPC both ways + the Rust encode (logged separately as native_encode)
      return out && out.length > 4 && out[0] === 0xFF && out[1] === 0xD8 ? out : null;
    } catch (e) {
      if (/encode_jpeg_rgba/.test(String(e && e.message || e)) && /not found|unknown|Command/i.test(String(e && e.message || e))) return null;
      throw e;
    }
  };
  // AI noise reduction of a developed photo (photodenoise.rs). Returns a NEW canvas that keeps the original on it (_nrOf), so it can
  // be put back; an already denoised picture starts from that original again.
  window.chromasmithDenoisePhoto = async function (img, strength, onProgress, onToken) {
    const src = img._nrOf || img, w = src.naturalWidth || src.width, h = src.naturalHeight || src.height;
    const c = document.createElement('canvas'); c.width = w; c.height = h;
    const ctx = c.getContext('2d', { willReadFrequently: true }); ctx.drawImage(src, 0, 0);
    const frame = ctx.getImageData(0, 0, w, h), d = frame.data, rgb = new Uint8Array(w * h * 3);
    for (let i = 0, j = 0; i < d.length; i += 4) { rgb[j++] = d[i]; rgb[j++] = d[i + 1]; rgb[j++] = d[i + 2]; }
    const token = 'nrp-' + Date.now() + '-' + Math.random().toString(36).slice(2);
    if (typeof onToken === 'function') onToken(token);
    let unlisten = null;
    if (typeof onProgress === 'function' && window.__TAURI__.event) {
      try { unlisten = await window.__TAURI__.event.listen('raw-nr-progress', (e) => { const p = e.payload || {}; if (p.token === token) onProgress(p.done, p.total); }); }
      catch (e) { console.error('raw-nr-progress listen failed', e); }
    }
    let out;
    try { out = new Uint8Array(await framedInvoke('photo_denoise_run', { width: w, height: h, strength, token }, rgb)); }
    finally { if (unlisten) unlisten(); }
    if (out.length !== rgb.length) throw new Error('unexpected result size');
    for (let i = 0, j = 0; i < d.length; i += 4) { d[i] = out[j++]; d[i + 1] = out[j++]; d[i + 2] = out[j++]; }
    ctx.putImageData(frame, 0, 0);
    c._nrOf = src; c._nrStrength = strength;
    return c;
  };
  window.chromasmithCancelDenoiseHigh = function (token) {
    if (token) invoke('cancel_denoise_high', { token }).catch((e) => console.error('cancel_denoise_high', e));
  };

  // ── DRK-style shell layout: everything is chromasmith-22.html's `body.deskx` mode
  // (grid, icon rail right, panel toggle, ⋯ menu, 44px deskbar) — the shell only turns it on
  // and handles the one thing that differs by platform: the window drag region and traffic
  // lights, which exist ONLY under macOS's titleBarStyle:"Overlay" (tauri.macos.conf.json).
  // Windows uses a native title bar instead (decorations:true, tauri.windows.conf.json) with
  // its own min/max/close and drag handle already provided by the OS, so none of this — the
  // 84px traffic-light clearance (chromasmith-22.html/library-ui.js CSS, gated on
  // body.mac-titlebar-overlay below), -webkit-app-region:drag, or data-tauri-drag-region —
  // applies there; setting them anyway would just reserve dead space no button needs clearing.
  // docs/windows-port.md Phase 3 / G3's window-frame decision; CS_PLATFORM.os (not a bare
  // window.__TAURI__ check) is the capability gate per ground rule 1.
  const style = document.createElement('style');
  style.textContent = `
    body.mac-titlebar-overlay #fx-deskbar{-webkit-app-region:drag}
    body.mac-titlebar-overlay #fx-deskbar button,body.mac-titlebar-overlay #fx-deskbar-tools,
    body.mac-titlebar-overlay #fx-deskbar-tools *,body.mac-titlebar-overlay #fx-overflow,
    body.mac-titlebar-overlay #fx-overflow *{-webkit-app-region:no-drag}
    body.tauri-native{height:100vh;overflow:hidden}
    body.tauri-native #log-area{z-index:3500}
  `;
  document.head.appendChild(style);
  document.body.classList.add('tauri-native');
  document.body.classList.add('deskx');
  const secondDisplayButton=document.getElementById('btn-second-display');
  if(secondDisplayButton&&window.__TAURI__.webviewWindow?.WebviewWindow)secondDisplayButton.style.display='';
  if (window.CS_PLATFORM.os === 'macos') {
    document.body.classList.add('mac-titlebar-overlay');
    const deskbar = document.getElementById('fx-deskbar');
    if (deskbar) deskbar.setAttribute('data-tauri-drag-region', '');
    // Swiss Kinetic window squares replace the native traffic lights (hidden by main.rs
    // hide_traffic_lights). Windows controls live in header-menus.js.
    const winApi = window.__TAURI__.window && window.__TAURI__.window.getCurrentWindow && window.__TAURI__.window.getCurrentWindow();
    const sq = document.getElementById('cs-win');
    if (sq && winApi) {
      sq.hidden = false;
      document.getElementById('cs-win-close').addEventListener('click', () => winApi.close());
      document.getElementById('cs-win-min').addEventListener('click', () => winApi.minimize());
      document.getElementById('cs-win-full').addEventListener('click', async () => winApi.setFullscreen(!(await winApi.isFullscreen())));
    }
  }
  if (typeof applyFxLayout === 'function') applyFxLayout(); // re-fit now that deskx changed the geometry

  document.addEventListener('keydown', (e) => {
    const t = e.target;
    const typing = t && t.closest && t.closest('input,textarea,[contenteditable]');
    if (typing || e.metaKey || e.ctrlKey || e.altKey) return;
    if (e.key === 'Tab' && document.body.classList.contains('fx-deskb')) {
      // Toggle the tools panel like clicking the active rail icon (deskx panel-closed flow).
      e.preventDefault();
      const on = document.querySelector('#fx-toolrail .fx-rail-btn.on');
      if (on) on.click();
      else if (typeof fxSection === 'function') fxSection((typeof _activeSec === 'function' && _activeSec()) || 'adjust');
    } else if (e.key === 'l' || e.key === 'L') {
      window.chromasmithToggleLibrary && window.chromasmithToggleLibrary();
    }
  });

  // ── Native menu bar wiring ────────────────────────────────────────────────────
  // The Rust side (src-tauri/src/main.rs) builds a real macOS menu bar (App/File/Edit/
  // Window) and emits these events for the items that need to call into the app; standard
  // items (Quit, Minimize, Cut/Copy/Paste, About…) are handled natively with zero JS.
  const { listen } = window.__TAURI__.event;
  const menuActions = new Map();
  const wire = (event, fn) => {
    menuActions.set(event, fn);
    return listen(event, () => { Promise.resolve().then(fn).catch(e => console.error(event, e)); });
  };
  window.chromasmithRunMenuAction = (id) => {
    const action = menuActions.get(id);
    return action ? action() : window.__TAURI__.event.emit(id);
  };
  const bindShortcut = (id, fn) => window.chromasmithRegisterShortcut && window.chromasmithRegisterShortcut(id, fn);
  bindShortcut('editor.save-session', () => typeof saveSession === 'function' ? saveSession() : false);
  bindShortcut('editor.load-session', () => typeof loadSession === 'function' ? loadSession(true) : false);
  bindShortcut('editor.reset-edit', () => typeof fxResetAll === 'function' ? fxResetAll() : false);
  bindShortcut('editor.flip-h', () => typeof geomFlip === 'function' ? geomFlip('h') : false);
  bindShortcut('editor.flip-v', () => typeof geomFlip === 'function' ? geomFlip('v') : false);
  bindShortcut('editor.auto-enhance', () => typeof autoEnhance === 'function' ? autoEnhance() : false);
  bindShortcut('editor.wb-eyedrop', () => typeof wbEyedropper === 'function' ? wbEyedropper() : false);
  bindShortcut('editor.reshuffle-artifacts', () => typeof artReshuffle === 'function' ? artReshuffle() : false);
  bindShortcut('editor.guide', () => typeof switchTab === 'function' ? switchTab('guide') : false);
  bindShortcut('editor.whatsnew', () => typeof window.chromasmithShowWhatsNew === 'function' ? window.chromasmithShowWhatsNew() : false);
  bindShortcut('editor.tour', () => typeof window.chromasmithShowTour === 'function' ? window.chromasmithShowTour() : false);
  bindShortcut('library.expand', () => typeof window.chromasmithToggleExpandedView === 'function' ? window.chromasmithToggleExpandedView() : false);
  wire('menu-open-folder', () => document.getElementById('lib-pick').click());
  wire('menu-open', () => typeof fxPickPhotos === 'function' && fxPickPhotos());
  const inGallery = () => !!window.chromasmithMenuContext?.().galleryFull;
  const menuShortcut = id => typeof csShortcutHandlers !== 'undefined' && csShortcutHandlers[id]?.(new KeyboardEvent('keydown'));
  wire('menu-export', () => inGallery() ? document.getElementById('lib-export-btn').click() : exportFX());
  wire('menu-undo', () => typeof fxUndo === 'function' && fxUndo());
  wire('menu-redo', () => typeof fxRedo === 'function' && fxRedo());
  // Photo menu — same actions as the Library's right-click menu / X-P-U culling keys, just
  // reachable from the menu bar. fxToggleFlag/fxResetAll/geomRotate/geomFlip are chromasmith-
  // 22.html globals; the copy/paste-edit pair lives in library-ui.js (Library-only, since it
  // needs the sidecar + clipboard state that only exists there).
  wire('menu-reject', () => inGallery() ? menuShortcut('library.reject') : fxToggleFlag('Red'));
  wire('menu-pick', () => inGallery() ? menuShortcut('library.pick') : fxToggleFlag('Green'));
  wire('menu-clear-flag', () => inGallery() ? menuShortcut('library.clear-flag') : fxToggleFlag(''));
  wire('menu-reset-edit', () => typeof fxResetAll === 'function' && fxResetAll());
  wire('menu-rotate-left', () => typeof geomRotate === 'function' && geomRotate(-90));
  wire('menu-rotate-right', () => typeof geomRotate === 'function' && geomRotate(90));
  wire('menu-flip-h', () => typeof geomFlip === 'function' && geomFlip('h'));
  wire('menu-flip-v', () => typeof geomFlip === 'function' && geomFlip('v'));
  wire('menu-copy-edit', () => menuShortcut('editor.copy'));
  wire('menu-paste-edit', () => menuShortcut('editor.paste'));
  // Photo > Geometry > Crop/Straighten and Photo > Adjustments/Reshuffle — same functions the
  // on-canvas crop button / header Auto-enhance & WB Eyedropper buttons / Film Artifacts panel's
  // Re-roll button already call, just newly reachable from the menu bar (see main.rs comments).
  wire('menu-crop', () => typeof cropToggle === 'function' && cropToggle());
  wire('menu-auto-enhance', () => typeof autoEnhance === 'function' && autoEnhance());
  wire('menu-wb-eyedrop', () => typeof wbEyedropper === 'function' && wbEyedropper());
  wire('menu-reshuffle-artifacts', () => typeof artReshuffle === 'function' && artReshuffle());
  // File > Session — same saveSession()/loadSession() the Effects & Export buttons and the ⌘K
  // command palette already call.
  wire('menu-save-session', () => typeof saveSession === 'function' && saveSession());
  wire('menu-load-session', () => typeof loadSession === 'function' && loadSession(true));
  // View menu
  wire('menu-zoom-in', () => typeof zoomBy === 'function' && zoomBy(1.25));
  wire('menu-zoom-out', () => typeof zoomBy === 'function' && zoomBy(0.8));
  wire('menu-zoom-fit', () => typeof _resetZoom === 'function' && _resetZoom(true));
  wire('menu-zoom-100', () => typeof zoom100 === 'function' && zoom100());
  wire('menu-split', () => typeof toggleSplit === 'function' && toggleSplit());
  wire('menu-histogram', () => typeof toggleHist === 'function' && toggleHist());
  wire('menu-loupe', () => typeof toggleLoupe === 'function' && toggleLoupe());
  wire('menu-expand-library', () => typeof window.chromasmithToggleExpandedView === 'function' && window.chromasmithToggleExpandedView());
  // Help menu — Search opens the existing ⌘K command palette (cpOpen(), chromasmith-22.html).
  wire('menu-search', () => typeof cpOpen === 'function' && cpOpen());
  wire('menu-shortcuts', () => typeof window.chromasmithShowShortcuts === 'function' && window.chromasmithShowShortcuts());
  wire('menu-guide', () => typeof switchTab === 'function' && switchTab('guide'));
  wire('menu-whatsnew', () => typeof window.chromasmithShowWhatsNew === 'function' && window.chromasmithShowWhatsNew());
  wire('menu-tour', () => typeof window.chromasmithShowTour === 'function' && window.chromasmithShowTour());

  // CHR-196: push enabled-state + shortcut hints to the native macOS menu (Rust menu_sync).
  // Accelerators come from the user-remappable registry; bare keys, edit-sensitive keys and
  // keys macOS already owns (Cmd+H/M/W/Q) stay JS-only and show as a text hint in the label.
  (() => {
    if (!/Mac/.test(navigator.platform)) return;
    const base = {
      'menu-open': ['Open Photo…', 'editor.open'], 'menu-export': ['Export…', 'editor.export'],
      'menu-open-recent': ['Open Recent…', 'library.open-recent'], 'menu-library': ['Library…', 'library.toggle'],
      'menu-save-session': ['Save Session', 'editor.save-session'], 'menu-load-session': ['Load Session', 'editor.load-session'],
      'menu-undo': ['Undo', 'editor.undo'], 'menu-redo': ['Redo', 'editor.redo'],
      'menu-reject': ['Reject', 'library.reject'], 'menu-pick': ['Pick (Flag)', 'library.pick'], 'menu-clear-flag': ['Clear Flag', 'library.clear-flag'],
      'menu-reset-edit': ['Reset Edit', 'editor.reset-edit'], 'menu-rotate-left': ['Rotate Left', 'editor.rotate-left'], 'menu-rotate-right': ['Rotate Right', 'editor.rotate-right'],
      'menu-flip-h': ['Flip Horizontal', 'editor.flip-h'], 'menu-flip-v': ['Flip Vertical', 'editor.flip-v'], 'menu-crop': ['Crop / Straighten', 'editor.crop'],
      'menu-copy-edit': ['Copy Edit', 'editor.copy'], 'menu-paste-edit': ['Paste Edit', 'editor.paste'],
      'menu-auto-enhance': ['Auto Enhance', 'editor.auto-enhance'], 'menu-wb-eyedrop': ['White Balance Eyedropper', 'editor.wb-eyedrop'],
      'menu-reshuffle-artifacts': ['Reshuffle Film Artifacts', 'editor.reshuffle-artifacts'],
      'menu-zoom-in': ['Zoom In', 'editor.zoom-in'], 'menu-zoom-out': ['Zoom Out', 'editor.zoom-out'], 'menu-zoom-fit': ['Zoom to Fit', 'editor.zoom-fit'], 'menu-zoom-100': ['Zoom to 100%', 'editor.zoom-100'],
      'menu-split': ['Toggle Before/After Split', 'editor.split'], 'menu-histogram': ['Toggle Histogram', 'editor.histogram'], 'menu-loupe': ['Toggle 1:1 Loupe', 'editor.loupe'],
      'menu-expand-library': ['Toggle Full Library', 'library.expand'],
      'menu-search': ['Search…', 'editor.search'], 'menu-shortcuts': ['Keyboard Shortcuts…', 'editor.shortcuts'], 'menu-guide': ['Chromasmith Guide', 'editor.guide'],
      'menu-whatsnew': ["What's New", 'editor.whatsnew'], 'menu-tour': ['Welcome Tour', 'editor.tour'], 'menu-settings': ['Settings…', 'editor.settings'],
    };
    const textOnly = new Set(['menu-undo', 'menu-redo', 'menu-copy-edit', 'menu-paste-edit', 'menu-histogram']);
    const needsTarget = new Set(['menu-export', 'menu-copy-edit', 'menu-reject', 'menu-pick', 'menu-clear-flag', 'menu-paste-edit']);
    const photoOnly = new Set(['menu-undo', 'menu-redo', 'menu-reset-edit', 'menu-save-session', 'menu-rotate-left', 'menu-rotate-right', 'menu-flip-h', 'menu-flip-v', 'menu-crop', 'menu-auto-enhance', 'menu-wb-eyedrop', 'menu-reshuffle-artifacts', 'menu-zoom-in', 'menu-zoom-out', 'menu-zoom-fit', 'menu-zoom-100', 'menu-split', 'menu-histogram', 'menu-loupe']);
    const accelOf = b => {
      if (!b || !/(Cmd|Ctrl|CmdOrCtrl)\+/.test(b)) return null; // modifier required
      return b.replace(/\bBracketLeft\b/, '[').replace(/\bBracketRight\b/, ']').replace(/\bBackslash\b/, '\\').replace(/\bSlash\b/, '/').replace(/\bComma\b/, ',').replace(/\bMinus\b/, '-').replace(/\bPlus\b/, '=');
    };
    const macReserved = /^(CmdOrCtrl|Cmd)\+(H|M|W|Q)$/i;
    let last = '', busy = false;
    // A native accelerator already runs the action via the menu event; the webview still
    // receives the same keydown, so swallow it before the JS shortcut registry double-fires.
    let nativeBindings = [];
    window.addEventListener('keydown', e => {
      if (e.repeat && !nativeBindings.length) return;
      for (const b of nativeBindings) {
        if (typeof csShortcutMatch === 'function' && csShortcutMatch(e, b)) { e.stopImmediatePropagation(); return; }
      }
    }, true);
    async function sync() {
      if (busy) return; busy = true;
      try {
        const reg = window.chromasmithShortcutRegistry;
        const ctx = window.chromasmithMenuContext?.() || {};
        const gallery = !!ctx.galleryFull;
        const photo = !gallery && typeof fxImages !== 'undefined' && fxImages.length > 0;
        const targets = gallery ? (ctx.selectionCount || 0) > 0 : photo;
        const items = [];
        for (const [id, [label, sid]] of Object.entries(base)) {
          let enabled = true;
          if (needsTarget.has(id) && !targets) enabled = false;
          if (id === 'menu-paste-edit' && !window.__copiedRecipe) enabled = false;
          if (photoOnly.has(id) && !photo) enabled = false;
          const b = reg?.binding?.(sid) || null;
          const useAccel = !!b && !textOnly.has(id) && !macReserved.test(b);
          const accel = useAccel ? accelOf(b) : null;
          const hint = b && !accel ? reg.label(b) : '';
          items.push({ id, enabled, accel, text: hint ? `${label}    ${hint}` : label });
        }
        const sig = JSON.stringify(items);
        if (sig === last) return;
        last = sig;
        const failed = await window.__TAURI__.core.invoke('menu_sync', { items }) || [];
        nativeBindings = items.filter(i => i.accel && !failed.includes(i.id)).map(i => reg.binding(base[i.id][1]));
        if (failed?.length) {
          const retry = items.filter(i => failed.includes(i.id)).map(i => {
            const [label, sid] = base[i.id]; const b = reg.binding(sid);
            return { ...i, accel: null, text: b ? `${label}    ${reg.label(b)}` : label };
          });
          await window.__TAURI__.core.invoke('menu_sync', { items: retry });
        }
      } catch (e) { console.warn('menu_sync', e); } finally { busy = false; }
    }
    setInterval(sync, 700); setTimeout(sync, 1500);
  })();
  // Windows Edit > Settings opens preferences; the existing native Mac/About route is retained.
  wire('menu-preferences', () => typeof settingsToggle === 'function' && settingsToggle());
  wire('menu-settings', () => typeof window.csAbout === 'function' && window.csAbout());
  // File > Open Recent — handled directly in library-ui.js (next to its own menu-library
  // listener), not here: it needs the SAME recents dropdown that file's Recent button builds,
  // which is Library-internal state this file has no access to.
  // Surfaces download_url_native's (main.rs) byte-count/content-type/hex-header diagnostic
  // for Google Photos RAW downloads into the app's OWN log panel — it previously only went to
  // eprintln!, which is invisible in the packaged .app (no attached terminal), so a "DNG won't
  // load" report had no way to tell a genuine rawler gap from Google returning bad/re-encoded
  // bytes without the reporter running `cargo run`/`tauri dev` themselves.
  listen('gphotos-download-diag', (e) => { if (typeof log === 'function') log(e.payload, 'info'); });
  // Same reasoning for the Save-to-Lightroom metadata splice: its outcome must be visible in
  // the in-app log, not just stderr (a silent splice-skip cost a day of debugging).
  listen('lr-save-diag', (e) => { if (typeof log === 'function') log(e.payload, /NO metadata|could not read/.test(e.payload||'') ? 'warn' : 'info'); });

  // ── Native-feeling right-click: no bare WKWebView context menu on chrome, but text
  // fields/log keep normal editing (Cut/Copy/Paste) behaviour. ─────────────────────
  document.addEventListener('contextmenu', (e) => {
    const t = e.target;
    const editable = t.closest && t.closest('input,textarea,[contenteditable],#log-area');
    if (!editable) e.preventDefault();
  });

  // ── Streaming save for large video exports (V3) — desktop-only escape hatch from the
  // browser build's in-memory BufferTarget size cap (see CLAUDE.md §12 / the video plan's B5).
  // mediabunny's StreamTarget takes a plain WritableStream; each write(chunk) call forwards
  // {handle,pos} + the chunk bytes over the SAME framed raw-body protocol every other binary
  // command here uses (framedInvoke, defined above). `chunked:true` lets mediabunny coalesce
  // small writes into ~4MB chunks itself, so this file doesn't need its own backpressure pump.
  // ⚠️ `pos` is NOT append-only — stream_write (main.rs) seeks there before every write, because
  // mediabunny's mp4-muxer patches box sizes by seeking BACKWARD once final sizes are known.
  // chromasmith-22.html gates on `typeof window.chromasmithMakeVideoStreamTarget==='function'`
  // and falls back to mediabunny's own BufferTarget when this file isn't loaded (the browser/
  // Pages build), so the video export path stays platform-agnostic there — same pattern as
  // getLibRaw()/chromasmithDenoiseHigh above.
  window.chromasmithMakeVideoStreamTarget = async (MB, filename) => {
    const { handle } = await invoke('stream_open', { filename });
    const writable = new WritableStream({
      async write(chunk) {
        await framedInvoke('stream_write', { handle, pos: chunk.position }, chunk.data);
      },
    });
    const target = new MB.StreamTarget(writable, { chunked: true, chunkSize: 4 * 1024 * 1024 });
    target._chromasmithHandle = handle; // stashed for chromasmithCloseVideoStream below
    return target;
  };
  // commit:true renames the .part file to its final name; commit:false (cancel) deletes it —
  // see stream_close's own doc comment. Always call this after output.finalize()/output.cancel()
  // on a stream made above, or the .part file (and its open handle server-side) never gets closed.
  window.chromasmithCloseVideoStream = (target, commit) =>
    invoke('stream_close', { handle: target._chromasmithHandle, commit });
})();
