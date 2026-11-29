// ── B3: shared snapshot-source resolver. Plain top-level function (not closured inside the
// split-toolbar UI) so a later Library compare-pair mode can call it too — see CLAUDE.md-adjacent
// plan notes. Resolves a `fxSplitSrc`-shaped descriptor to whatever renderSnapshotTo(B1) accepts.
function resolveSplitSnapshot(src){
  if(!src||src==='orig')return 'orig';
  if(src==='pin')return fxPinned||'orig'; // nothing pinned yet → fall back to original, never throw
  if(src==='prev')return fxHistIdx>0?resolveSplitSnapshot({hist:fxHistIdx-1}):'orig'; // tracks the live history cursor, so it follows each new edit
  if(src.hist!==undefined){
    const e=fxHistory[src.hist];
    if(!e)return 'orig';
    // This snapshot is fed straight to renderSnapshotTo, which applies it without going through
    // _fxHistoryRestore — so the raster-less history JSON has to be re-hydrated here or the
    // "before" side of a split would render that step WITHOUT its brush masks.
    const snap=JSON.parse(e.j);
    if(snap.masks)snap.masks.forEach((mk,i)=>{const p=e.rasters[i];if(p)mk.pxb64=_pxToB64(p,true);});
    return snap;
  }
  if(src.style!==undefined){
    const st=stylesList().find(s=>s.name===src.style);
    return st?st.recipe:'orig';
  }
  if(src.export!==undefined){
    // Export versions are fetched async (window.chromasmithGetExportHistory) at MENU-SELECT time,
    // not here — the resolver itself must stay synchronous for renderPreview's hot path. The
    // decoded recipe is cached on the descriptor by the menu handler below.
    return src.recipe||'orig';
  }
  return 'orig';
}
function fxComparePreviousBegin(e){
  if(!fxImages.length||fxCompare||fxComparePreviousSnapshot!==null||fxHistIdx<=0)return false;
  // Freeze the previous committed recipe at keydown; rehydrate its brush rasters via the
  // same history resolver as split compare. Rendering this snapshot never applies it to the edit.
  fxComparePreviousSnapshot=resolveSplitSnapshot({hist:fxHistIdx-1});
  fxComparePreviousCode=e?.code||'Space';
  renderPreview();
  return true;
}
function fxComparePreviousEnd(){
  if(fxComparePreviousSnapshot===null)return;
  fxComparePreviousSnapshot=null;fxComparePreviousCode='';renderPreview();
}
window.addEventListener('blur',fxComparePreviousEnd);
document.addEventListener('visibilitychange',()=>{if(document.visibilityState==='hidden')fxComparePreviousEnd();});
document.addEventListener('keyup',e=>{
  if(fxComparePreviousSnapshot!==null&&(e.code||'')===fxComparePreviousCode){e.preventDefault();fxComparePreviousEnd();}
},true);
function _curIsVideoDraft(){const c=typeof curItem==='function'?curItem():null;return !!(c&&c.kind==='video');}
// Sharp visible-region tile of the PHOTO placed inside the bordered/matted composite (#fx-canvas-bd, kept as the coarse underlay).
// bd handles pointer input (its _fxDisplayMap maps to the photo), so FX.cv is click-through here.
function _fxBorderCropOverlay(P,iw,ih){
  const bd=document.getElementById('fx-canvas-bd'),m=_fxDisplayMap;
  if(!bd||bd.style.display==='none'||!m||!bd.width||!fxWork)return false;
  const k=parseFloat(bd.style.width)/bd.width;if(!(k>0))return false;
  const off={fw:parseFloat(bd.style.width),fh:parseFloat(bd.style.height),ox:m.offX*k,oy:m.offY*k};
  const gen=++_fxBdGen;clearTimeout(_fxBdSlice);
  // Tiles are rendered a couple at a time with the main thread free in between, so the view fills in sharp from the underlay and a
  // new edit (gen change / recipe key change) abandons the rest instead of waiting behind it.
  const step=(first)=>{
    if(gen!==_fxBdGen)return;
    const ok=renderFullResCrop(P,iw,ih,m.w*k,m.h*k,1,off,2);
    if(!ok){fxRenderBusy(false);return;}
    FX.cv.style.position='absolute';FX.cv.style.left='0';FX.cv.style.top='0';FX.cv.style.pointerEvents='none';FX.cv.style.display='block';
    window.__fxBorderCrop=true;
    const v=window.__fxCrispView;window.__fxCrispView=null;
    if(v&&!v.complete){_fxBdSlice=setTimeout(()=>step(false),0);}else fxRenderBusy(false);
  };
  step(true);
  return true;
}
function _fxPreviewComposition(){const p=getFXParams();return !!(
    (p.filmFrame&&p.filmFrame.style&&p.filmFrame.style!=='none')||
    p.bordersEnabled||(p.canvas&&p.canvas.enabled&&p.canvas.ar));}
// Zoomed past Fit with Borders/frame/matte: every edit goes through the progressive sharp-tile path (no separate draft frame).
function fxBdHeavy(){return !window.__fxNoBorderCrop&&_fxBdZoomed();}
function _fxBdZoomed(){return !!(fxZoom>1&&fxCrispZoom()&&!fxSplit&&!fxCompare&&!fxLoupe&&fxComparePreviousSnapshot===null&&_fxPreviewComposition());}
let _fxBdSlice=0,_fxBdGen=0;
function fxRenderBusy(on){let el=document.getElementById('fx-render-busy');const wrap=document.getElementById('fx-wrap');
  if(on&&wrap){if(!el){el=document.createElement('div');el.id='fx-render-busy';el.setAttribute('role','status');el.setAttribute('aria-live','polite');el.innerHTML='<span class="msk-ai-spin"></span><span>Rendering\u2026</span>';wrap.appendChild(el);}el.classList.add('on');}
  else if(el)el.classList.remove('on');}
function renderPreview(){
  // A desktop Library open installs the photo, restores its recipe and renders ONCE in its own frame
  // (library-ui.js holds renders meanwhile). Without the hold the layout settle and the recipe's look
  // pick each rendered the same photo first: three full GPU renders queued in ~100 ms, which WebKit's
  // canvas presentation then waited on (~1 s without a frame on the Intel Mac, measured live).
  if(window.__fxRenderHold){window.__fxRenderHeld=true;return;}
  window.__fxRPseq=(window.__fxRPseq|0)+1; // E3: lets hold-Space tell whether FX.cv was redrawn during the hold
  _fxBdGen++;clearTimeout(_fxBdSlice); // abandon any half-finished progressive tile pass
  if(!fxBdHeavy())fxRenderBusy(false);
  // Every renderPreview that is not a pure zoom/pan settle may carry a recipe or photo change:
  // retire the cached 1:1 tiles and underlay (they are also keyed by a params fingerprint).
  if(!_fxViewOnlyRender)fxInvalidateTiles();
  const nativeItem=typeof curItem==='function'?curItem():null;
  if(window.__TAURI__&&nativeItem&&fnNativeNeedsDevelop(nativeItem)){fnEnsureNative(nativeItem).catch(e=>fnSetStatus(errStr(e),true));return;}
  if(typeof fxCompare!=='undefined'&&fxCompare&&typeof csFirstEditCompareShown==='function')csFirstEditCompareShown();
  // Preview requests are also the app's central signal for recipe and photo changes. Debounce
  // the export render and invalidate any in-flight result immediately while the sheet is open.
  fxSoftProofSchedule();
  // Video export keeps the original main renderer because its encoder streams frames through FX.
  if(window.__csVideoExporting)return;
  if(fxHlStale())updateWork();
  fxDrcPreviewSync();
  const work=fxWork||fxImg;
  if(!work||!FX.ok)return;
  if(cropMode)return;            // crop overlay owns the canvas while active
  if(fxLoupe){_fxCropShown=false;_fxHideFullBase();renderLoupe();return;}
  const iw=work.naturalWidth||work.width,ih=work.naturalHeight||work.height;
  const wrap=document.getElementById('fx-wrap');
  const deskx=document.body.classList.contains('deskx');
  // deskx: no 900px cap — the photo fills the whole preview cell (DRK-style). The GPU
  // cost is bounded by the BACKING-STORE cap below, not the CSS size.
  // Content box on phones too: clientWidth includes the canvas inset, so the render came out wider
  // than fxLiveFit's fit and the photo jumped (and a zoomed view shifted) every time the sheet moved.
  const maxW=deskx?(fxWrapInner().w||900):Math.min(900,fxWrapInner().w||wrap.clientWidth||900);
  const maxH=fxPreviewMaxH();                           // cap height on phones (sticky preview)
  _fxFitBox={w:maxW,h:maxH}; // measured BEFORE this render resizes anything inside #fx-wrap (see applyPreviewBorders)
  const sc=Math.min(1,maxW/iw,maxH/ih);
  const cw=iw*sc|0,ch=ih*sc|0;                         // CSS (display) size — stays ~900px
  const _previewComposition=_fxPreviewComposition();
  // Bordered/matted photo zoomed past Fit: render the (cheap, Fit-density) composite as an underlay and draw ONLY the visible part
  // of the photo, sharp, on top of it (see _fxBorderCropOverlay). The whole-frame render at zoom-tier density was 21MP and froze every edit.
  const _bdCropOK=!!(!window.__fxNoBorderCrop&&_previewComposition&&fxCrispZoom()&&!_fxPreviewInteracting&&fxZoom>1&&!fxSplit&&fxComparePreviousSnapshot===null&&!fxCompare&&!fxLoupe&&!_curIsVideoDraft()
    &&!(document.getElementById('fx-canvas-redeye')||{style:{display:'none'}}).style.display.replace('none',''));
  // Full-res + zoomed in: visible-crop render (see renderFullResCrop). Falls through to the
  // normal full-frame path for framed/matted images, whose composition must span the whole
  // image rather than be rebuilt from only the visible source tile.
  if(fxCrispZoom()&&!_fxPreviewInteracting&&fxZoom>1&&!fxSplit&&!_previewComposition&&fxComparePreviousSnapshot===null){
    const Pc=fxCompare?fxCompareParams():getFXParams();
    // Crisp crop FIRST; the coarse underlay behind it (smooth panning) is only shown here — a
    // missing or stale one is rebuilt on idle afterwards, never ahead of the crisp frame.
    if(renderFullResCrop(Pc,iw,ih,cw,ch)){
      _fxCropShown=true;_fxShowFullBase(iw,ih,cw,ch);
      const orig=document.getElementById('fx-canvas-orig');if(orig){orig.style.display='none';orig.style.clipPath='';}
      const bd=document.getElementById('fx-canvas-bd');if(bd)bd.style.display='none';_fxBdLayeredOff();
      document.getElementById('fx-no-img').style.display='none';
      document.getElementById('fx-info').textContent=`Full res ${Math.round(_fxZoomToPct(fxZoom))}% — native-quality crop of ${iw}×${ih}`;
      document.getElementById('btn-fx-export').disabled=false;
      if(fxHistOn)drawHistogram();
      if(fxPeakOn)fxPeakUpdate();
      return;
    }
  }
  const _wasCropShown=_fxCropShown;
  _fxCropShown=false;_fxHideFullBase();window.__fxCrispView=null; // leaving crop mode — hide the underlay (kept, keyed by recipe)
  const zw=document.getElementById('fx-zoom-wrap');
  // Read the footprint BEFORE un-pinning the wrap: once zw's width is cleared the footprint falls
  // back to FX.cv's style width, which in crop mode is only the crisp TILE, so _zoomRefit below
  // scaled the pan by footprint/tile (~3x) and the photo jumped on any re-render (toggle, app switch).
  const _preFootW=_fxZoomFootprint().w;
  if(zw){zw.style.width='';zw.style.height='';}
  FX.cv.style.transform='';                            // clear any full-res-crop offset
  FX.cv.style.position='';FX.cv.style.left='';FX.cv.style.top='';FX.cv.style.pointerEvents='';window.__fxBorderCrop=false; // leaving the bordered-crop overlay
  // Render the backing store at devicePixelRatio (capped at 2x in-browser so the preview is
  // crisp on HiDPI screens without costing much: 2×900=1800px is still ~1/13 of a 24MP
  // export). Native iOS GPUs handle full-res live preview comfortably, so the Capacitor
  // shell raises the cap to 3x for a noticeably sharper preview; the browser/Pages build is
  // left untouched since we can't verify perf/memory headroom on arbitrary mobile Safari.
  // deskx: CSS width can now reach ~1600+, so cap the backing store at 4800px wide (crisp on a
  // 2400px-wide window at dpr 2, i.e. a maximized 5K/6K display) instead of letting cw*dpr grow
  // unbounded. Raised from 3200 (was capped for a 1440p window) — GPU cost is one full-screen
  // shader pass per render, not per-pixel-scaled work elsewhere, so 1.5x the linear dimension
  // (2.25x the pixels) stays comfortably inside the existing drag_renders/frame budgets, which
  // are keyed to render COUNT, not per-render duration (test/perf_bench.mjs).
  let dpr=Math.min(window.devicePixelRatio||1,capNative()?3:2);
  // The display footprint is still fit-to-window, but the backing store should retain at
  // least half of the source detail for usable editing. This is a resolution change, not a
  // layout change: the preview remains responsive while faces, texture and masks stop being
  // judged from a tiny ~500px proxy.
  // Slider drags render a screen-resolution draft (Lightroom/darktable compute at reduced
  // resolution while editing); the 180ms settle frame restores the half-source detail.
  if(cw>0&&ch>0&&!_fxPreviewInteracting){
    const halfSourceDpr=Math.min(iw/cw,ih/ch)*0.5;
    dpr=Math.max(dpr,halfSourceDpr);
  }
  // Fit / zoomed-out: the compositor shrinks this buffer to its displayed size, and anything but a clean 2:1 shrink aliases or
  // softens (the old half-source rule gave 2.2-2.5x). Render so the DISPLAYED bitmap is exactly 2x its device size; for a
  // bordered composite (photo + borders, shrunk to the fit box as a whole) solve for the photo width that makes the composite 2x.
  if(!fxFullResPreview&&!_fxPreviewInteracting&&(fxZoom<=1||_bdCropOK)&&cw>0&&ch>0&&!_curIsVideoDraft()){
    const dd=window.devicePixelRatio||1,zf=_bdCropOK?1:Math.max(fxZoom,0.25); // bordered-crop underlay: Fit density, the sharp tile sits on top
    const mul=_bdCropOK?0.55:(window.__fxFitMul||1); // backing px per displayed device px at Fit. 1 = one rendered px per screen px: ~4x less GPU work than the old 2 (longest post-edit gap ~300ms -> ~80ms) and closer to the export (p99 dE2000 vs export 2.55 against 5.15 for 2x, which was softer); user chose it 2026-11-29
    let pwT=cw*zf*mul*dd;
    try{
      const Pq=getFXParams(),bordersOnly=Pq.bordersEnabled&&!(Pq.canvas&&Pq.canvas.enabled&&Pq.canvas.ar)&&!(Pq.filmFrame&&Pq.filmFrame.style&&Pq.filmFrame.style!=='none');
      if(_previewComposition&&bordersOnly){
        const pw0=Math.max(2,Math.round(pwT)),ph0=Math.round(pw0*ch/cw),bz=borderLayerSizes(Pq,pw0),inset=2*(bz.b1t+bz.b2t);
        const Wc0=pw0+inset,Hc0=ph0+inset,cssDisp=Math.min(maxW,maxH*Wc0/Hc0,Wc0)*zf;
        pwT=pw0*(mul*dd*cssDisp)/Wc0;
      }
    }catch(e){}
    dpr=Math.min(pwT/cw,iw/cw,ih/ch);
  }
  if(deskx&&cw>0)dpr=Math.min(dpr,4800/cw);
  // Framed/matted photo zoomed past Fit (Full res off): the composition needs the whole frame, so the crop path is skipped and the capped
  // buffer was CSS-upscaled (4x at 200%). Raise the density in power-of-2 tiers of the zoom (few re-renders), bounded by the source and 8192px.
  if(_previewComposition&&!_bdCropOK&&!fxFullResPreview&&!_fxPreviewInteracting&&fxZoom>1&&cw>0&&ch>0){
    // Tier cap 16 (was 4): at dpr 2 a 100% view of a 26MP photo needs ~9x the Fit density, so the old cap of 4 left the
    // composite CSS-upscaled ~1.1-2x at 100-200%. Still bounded by the source's own pixels, 8192px and a 50MP budget.
    const t=Math.min(16,Math.pow(2,Math.ceil(Math.log2(fxZoom))));
    dpr=Math.max(dpr,Math.min((window.devicePixelRatio||1)*t,Math.min(iw/cw,ih/ch),8192/Math.max(cw,ch),Math.sqrt(5e7/(cw*ch))));
  }
  // Phones: a mid-drag draft only needs ~1.5x (2.25 vs 9 Mpx at dpr 3 on a 900px preview); the settle frame
  // (_fxPreviewInteracting false) restores the full dpr above. Desktop / non-constrained devices untouched.
  if(_fxPreviewInteracting&&!deskx&&!_curIsVideoDraft()&&isMemoryConstrained())dpr=Math.min(dpr,1.5);
  // Desktop: the mid-drag draft renders at 1 backing px per CSS px (a quarter of the pixels at dpr 2). Both the
  // grade and the bordered composite scale with pixel count; the 180ms settle frame restores full density.
  if(_fxPreviewInteracting&&deskx&&!_curIsVideoDraft()&&!window.__fxNoDraftScale)dpr=Math.min(dpr,1);
  // Full-res preview: the dpr/4800px caps above exist to bound GPU cost for the DEFAULT preview;
  // when the user explicitly opts into Full res, honor it at every zoom level (still clamped to
  // the source's own resolution). Framed/matted previews stay on this whole-frame path so their
  // composition remains coherent while zooming.
  if(fxFullResPreview&&!_fxPreviewInteracting){
    dpr=Math.min(iw/(cw||1),ih/(ch||1));
    // Fit / zoomed-out: the compositor shrinks this canvas to cw*fxZoom CSS px. Handing it the whole source (4.7x too
    // many pixels) makes that a point-sampled shrink (gritty, shimmering next to Lightroom). Render at 2x the displayed
    // device size instead: the final 2:1 shrink is a clean bilinear/box, and the render is far cheaper.
    if(fxZoom<=1)dpr=Math.min(dpr,Math.max(1,2*Math.max(fxZoom,0.25)*(window.devicePixelRatio||1)));
    // Full res on a RAW opens on the ~2560px working copy and only promotes to the real frame after a
    // settle delay or a first edit/zoom; until then "Full res" is just that copy stretched (soft next to
    // Lightroom). Opting into Full res means "show me the real pixels": ask for the promotion once per photo.
    const it0=curItem();if(it0&&!it0._fullResKicked&&typeof fxEnsureFullQuality==='function'){it0._fullResKicked=true;Promise.resolve(fxEnsureFullQuality('zoom')).then(()=>{if(curItem()===it0)fxRenderPreviewViewOnly();}).catch(()=>{});}
  }
  let pw=(cw*dpr)|0,ph=(ch*dpr)|0;                     // WebGL backing store
  // cw/ch are floored, so a 1:1 render of a 6240x4160 source came out 6240x4154: a 0.14% non-integer resample (bilinear
  // blur, and it never matched the export pixel grid). Within 1.5% of the source, render the source grid exactly.
  if(!_curIsVideoDraft()&&Math.abs(pw/iw-1)<0.015&&Math.abs(ph/ih-1)<0.015&&(pw!==iw||ph!==ih)){pw=iw;ph=ih;}
  // (fxZoom>1 full-res now renders a visible crop — see renderFullResCrop above; this path
  // only handles Fit and the split/interacting fallbacks.)
  // "hold to compare": render the untouched original (no LUT / adjust / FX, but with geometry)
  const P=fxCompare?fxCompareParams():getFXParams();
  // Video only: a deterministic per-frame grain seed (see fxVideoFrameSeed) instead of the
  // photo default (Math.random() inside FX.render itself when opts.seed is omitted) — a photo
  // re-rolling grain on every renderPreview() call is harmless jitter between edits, but a video
  // frame must look IDENTICAL every time it's shown, or pausing/scrubbing back to the same frame
  // would visibly reroll the grain. {} spreads to nothing, so photo behavior is untouched.
  const _curIsVideo=!!(curItem()&&curItem().kind==='video');
  const vSeedOpt=(typeof fxVideoFrameSeed==='function')?fxVideoFrameSeed(curItem()):null;
  // hdrIntermediate/dither are ALSO video-only for now: a still's 12-14-bit source plus grain
  // already dithers the S-curve/LUT quantization for free (see CLAUDE.md §12), so there is
  // nothing to fix and nothing should change for photos. Video starts from 8-bit 4:2:0.
  const seedOpt=(vSeedOpt!=null?{seed:vSeedOpt}:{});
  if(_curIsVideo)Object.assign(seedOpt,{hdrIntermediate:true,dither:true});
  // Preview proxy (B6): scales the LIVE PREVIEW's WebGL backing store only — export always
  // renders at full quality regardless of this. Every other frame-drop mechanism in this app
  // (fxVideoPlayTick) is about keeping playback live; this is about keeping it live in the FIRST
  // place on a heavy grade over 4K footage, the way any NLE's proxy/quarter-res preview does.
  if(_curIsVideo&&typeof fxVideoPreviewQuality==='number'&&fxVideoPreviewQuality<1){
    pw=Math.max(2,Math.round(pw*fxVideoPreviewQuality));
    ph=Math.max(2,Math.round(ph*fxVideoPreviewQuality));
  }
  // Once settled this is fxGlowScale() — i.e. the scale the export uses, so the preview stays
  // faithful; only interim frames mid-drag are cheaper. See fxPreviewGlowScale.
  const gs=fxPreviewGlowScale();
  // ⚠️ In split mode this render is DISCARDED — renderSnapshotTo below repaints FX.cv with the
  // "before" snapshot, so the processed frame has to be drawn again afterwards. Rendering it
  // here as well meant split view paid for the graded frame TWICE on every single preview
  // update. Only render it up front when we are not about to throw it away.
  // A zoom/pan settle (view-only) on this whole-frame path whose backing store would come out identical
  // to what FX.cv already holds (same size, no recipe change, nothing else drawn into FX.cv since) is pure
  // CSS: skip it. At Full res on a bordered/matted photo zoomed in, this render is the WHOLE source
  // (~2s in WKWebView) and used to run on every pan release.
  const _wholeKey=_fxTileGen+'|'+pw+'x'+ph+'|'+cw+'x'+ch+'|'+(fxCompare?1:0)+'|'+JSON.stringify(mskPreviewRenderOptions({}))+'|'+gs;
  if(_fxViewOnlyRender&&!_wasCropShown&&!fxSplit&&fxComparePreviousSnapshot===null&&!_curIsVideo&&
     _fxWholeLast.key===_wholeKey&&_fxWholeLast.rc===FX._rc&&_fxWholeLast.work===work){
    if(window.__fxBdLayered)_fxBdPlaceLive(); // the reset above un-placed the live canvas; the layers themselves are unchanged
    _zoomRefit(_preFootW);
    if(_bdCropOK&&_fxBorderCropOverlay(P,iw,ih)){_fxWholeLast.rc=FX._rc;return;}
    if(fxFullResPreview)document.getElementById('fx-info').textContent=`Full res ${Math.round(_fxZoomToPct(fxZoom))}% — rendered ${pw}\u00d7${ph}`;
    if(typeof mskOverlaySync==='function')mskOverlaySync();
    return;
  }
  if(fxComparePreviousSnapshot===null&&!fxSplit)FX.render(P,pw,ph,mskPreviewRenderOptions({glowScale:gs,gamutWarn:fxClipCode(),lutCache:!_curIsVideo,...seedOpt}));
  const _oldFootW=_preFootW;
  FX.cv.style.display='block';FX.cv.style.width=cw+'px';FX.cv.style.height=ch+'px'; // pin CSS size; backing store is dpr-scaled
  // The centring offset AND the pan are derived from this footprint — re-fit at any zoom (it used
  // to only run below 100%, so a zoomed-in photo jumped when the sheet changed the preview size).
  document.getElementById('fx-no-img').style.display='none';
  // Split view: render original into overlay canvas, clip each side at fxSplitPos
  if(fxComparePreviousSnapshot!==null){
    const origCv=document.getElementById('fx-canvas-orig');
    renderSnapshotTo(origCv,fxComparePreviousSnapshot,pw,ph,mskPreviewRenderOptions({gamutWarn:fxClipCode(),...seedOpt}));
    if(origCv){origCv.style.display='block';origCv.style.width=cw+'px';origCv.style.height=ch+'px';origCv.style.clipPath='';}
    FX.render(getFXParams(),pw,ph,mskPreviewRenderOptions({glowScale:gs,gamutWarn:fxClipCode(),...seedOpt}));
    const splitLine=document.getElementById('fx-split-line');if(splitLine)splitLine.style.display='none';
    FX.cv.style.clipPath='';
  }else if(fxSplit){
    const origCv=document.getElementById('fx-canvas-orig');
    const _splitBase=resolveSplitSnapshot(fxSplitSrc);
    renderSnapshotTo(origCv,_splitBase,pw,ph); // B1 primitive — default fxSplitSrc='orig' keeps this byte-identical to the old hardcoded origP render
    origCv.style.display='block';origCv.style.width=cw+'px';origCv.style.height=ch+'px';
    FX.render(P,pw,ph,mskPreviewRenderOptions({glowScale:gs,gamutWarn:fxClipCode(),lutCache:!_curIsVideo,...seedOpt}));      // re-render processed into FX.cv
    _applySplitPos();
    fxBaselineValuesSync(_splitBase);
  } else {
    if(document.querySelector('.fx-base-val'))fxBaselineValuesSync();
    const orig=document.getElementById('fx-canvas-orig');
    if(orig){orig.style.display='none';orig.style.clipPath='';}
    if(FX&&FX.cv)FX.cv.style.clipPath='';
  }
  // Compose from the actual backing-store render. Passing cw/ch here downsampled a 2k×3k
  // preview back to the ~500×750 fit footprint before the border was added, making bordered
  // previews visibly pixelated; CSS scales the finished canvas to the fit footprint below.
  if(fxComparePreviousSnapshot===null)drawRedEyePreview(P);
  applyPreviewBorders(P,pw,ph,!_bdCropOK); // zoomed-in bordered view keeps the single-canvas underlay its sharp tiles sit on
  // Pin #fx-zoom-wrap to the on-screen footprint (the photo, or the bordered composite) in this
  // whole-frame mode too, exactly like the full-res crop mode does. Left auto, the wrap took the
  // width of its widest child, so the photo sat ~25px off the centre the zoom maths assumes, and
  // every switch between this path and the crop path (slider draft while zoomed, Alt preview,
  // panel toggle) jumped the zoomed photo by that offset times the zoom.
  {const bdv=document.getElementById('fx-canvas-bd');const onBd=bdv&&bdv.style.display!=='none'&&parseFloat(bdv.style.width);
   if(zw){zw.style.width=onBd?bdv.style.width:cw+'px';zw.style.height=onBd?bdv.style.height:ch+'px';}}
  _zoomRefit(_oldFootW); // after the composite is sized: with borders on, IT is the footprint
  _fxWholeLast=(fxComparePreviousSnapshot===null&&!fxSplit)?{key:_wholeKey,rc:FX._rc,work}:{};
  if(_bdCropOK&&_fxBorderCropOverlay(P,iw,ih))_fxWholeLast.rc=FX._rc;
  document.getElementById('fx-info').textContent=fxFullResPreview&&!_fxPreviewInteracting
    ?`Full res ${Math.round(_fxZoomToPct(fxZoom))}% — rendered ${pw}\u00d7${ph}`
    :`Preview ${pw}\u00d7${ph}`;
  fxRefreshDims();
  document.getElementById('btn-fx-export').disabled=false;
  fxScopesAfterRender(); // E1: histogram/peaking readbacks are skipped on draft frames, run on settle
  if(typeof mskOverlaySync==='function')mskOverlaySync(); // canvas rect may have just changed (new photo / resize)
  fxSecondDisplayUpdate();
}