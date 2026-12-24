// ── Accessibility: make every custom clickable <div> keyboard-reachable ──────────────────────
// 3 aria attributes and one :focus-visible rule existed in the whole app; primary navigation
// (the 5 .tab divs) and every on/off control (.fx-toggle, ~20 instances) were mouse-only. Rather
// than hand-editing role/tabindex/keydown onto each one, this single pass covers the two real
// component families plus a generic fallback, and a MutationObserver keeps aria-checked in sync
// with the SAME `.on` class every toggle call site already sets — so nothing about how toggles
// flip state needed to change, including future ones.
function a11yEnhanceToggles(){
  document.querySelectorAll('.fx-toggle, .fx-toggle-lb').forEach(el=>{
    if(el.hasAttribute('data-a11y'))return;
    el.setAttribute('data-a11y','1');
    const isSwitch=el.classList.contains('fx-toggle');
    if(isSwitch){el.setAttribute('role','switch');el.setAttribute('aria-checked',String(el.classList.contains('on')));}
    else el.setAttribute('role','button');
    if(!el.hasAttribute('tabindex'))el.tabIndex=0;
    el.addEventListener('keydown',e=>{
      if(e.key==='Enter'||e.key===' '){e.preventDefault();el.click();}
    });
    if(isSwitch){
      new MutationObserver(()=>el.setAttribute('aria-checked',String(el.classList.contains('on'))))
        .observe(el,{attributes:true,attributeFilter:['class']});
    }
  });
}
// T41 (editor_ux_spec.json, 2026-09-11): an axe-core sweep found 33 serious/critical violations
// across the Editor's panels — every plain slider/select/colour input had NO accessible name at
// all (label:CRITICAL), and every section-master .fx-toggle had no aria-label despite
// a11yEnhanceToggles() already giving it role="switch"+tabindex (aria-toggle-field-name:SERIOUS)
// — exactly the "keyboard-reachable but announces nothing" gap T41's own ticket predicted.
// The app's whole convention is a SIBLING `.fx-label` div next to the control inside one
// `.fx-row` (never a real `<label for>`), so this derives an aria-label from that sibling text
// instead of hand-authoring one per control — same "derive, don't hand-maintain" shape as
// a11yEnhanceToggles() itself, and it covers every row this way builds, present and future.
function a11yLabelText(row){
  const lb=row.querySelector(':scope > .fx-label');
  if(!lb)return null;
  // Strip nested interactive children (the fx-info-i tooltip button reads "i") — clone and remove
  // them rather than a fragile textContent-minus-substring subtraction.
  const clone=lb.cloneNode(true);
  clone.querySelectorAll('button,.fx-toggle').forEach(el=>el.remove());
  const txt=clone.textContent.trim();
  return txt||null;
}
function a11yEnhanceFormLabels(){
  document.querySelectorAll('.fx-row').forEach(row=>{
    const txt=a11yLabelText(row);
    if(!txt)return;
    const ctrl=row.querySelector(':scope > input.fx-slider, :scope > input[type=color], :scope > select.fx-select, :scope > .fx-toggle');
    if(ctrl&&!ctrl.hasAttribute('aria-label'))ctrl.setAttribute('aria-label',txt);
  });
  // Section-master toggles live in .fx-ctrl-title, not a .fx-row — same fix, different source
  // text (the title's own first text node, e.g. "Film Grain" from "Film Grain <toggle>").
  // NOT a direct child: the header-reset injector (_fxSectionResetOverride's caller) wraps it
  // together with .fx-ctrl-title-reset inside a `.fx-title-right` span, so this must be a
  // descendant query, not `:scope > .fx-toggle` (confirmed live — the direct-child form silently
  // matched nothing and left every section-master toggle unlabelled).
  document.querySelectorAll('.fx-ctrl-title').forEach(title=>{
    const tg=title.querySelector('.fx-toggle');
    if(!tg||tg.hasAttribute('aria-label'))return;
    const clone=title.cloneNode(true);
    clone.querySelectorAll('.fx-toggle,.fx-ctrl-title-reset,.fx-ctrl-title-reset-scoped,.fx-ctrl-title-reset-sep,button').forEach(el=>el.remove());
    const txt=clone.textContent.trim();
    if(txt)tg.setAttribute('aria-label',txt);
  });
}
a11yEnhanceToggles();a11yEnhanceFormLabels();
// Panels rebuild their own subtrees via innerHTML at runtime (mskRebuild, curve chips, the
// Looks gallery, …) — a one-shot boot pass would miss every .fx-toggle those create afterward.
// One body-level observer catches all of them at the source instead of re-running the enhancer
// from every rebuild call site (there are dozens, and a missed one is invisible until someone
// tries to Tab to that exact control).
// MutationObserver callbacks already fire once per batched set of synchronous DOM changes (an
// innerHTML rebuild is one batch), so this re-scans once per rebuild, not once per added node —
// the guard inside a11yEnhanceToggles makes a re-scan with nothing new to do effectively free.
new MutationObserver(()=>a11yEnhanceToggles())
  .observe(document.body,{childList:true,subtree:true});
document.addEventListener('keydown',e=>{
  if((e.metaKey||e.ctrlKey)&&!e.shiftKey&&e.key==='z'){e.preventDefault();fxUndo();}
  if((e.metaKey||e.ctrlKey)&&(e.key==='y'||(e.shiftKey&&e.key==='z'))){e.preventDefault();fxRedo();}
  // "O" cycles the mask overlay (Overlay -> Isolate -> Selection -> Off -> Overlay…), same Lightroom-style
  // convention the Masks panel's own segmented control offers by click — only while that panel
  // is actually open and the user isn't typing somewhere else.
  if(e.key==='o'||e.key==='O'){
    if(e.metaKey||e.ctrlKey||e.altKey)return;
    const t=e.target;if(t&&t.closest&&t.closest('textarea,select,[contenteditable],input:not([type=checkbox]):not([type=range]):not([type=button]):not([type=color])'))return;
    const ff=document.getElementById('ff-local');if(!ff||ff.offsetParent===null)return;
    e.preventDefault();
    const next=mskPreviewMode==='select'?'off':'select';
    mskSetPreviewMode(next);
  }
  // ── Editor shortcuts (Lightroom/Capture One idiom). All skip when typing in an input, and
  // (except Esc) when a modifier is held, so they never fight text fields or browser combos.
  const inInput=e.target&&e.target.closest&&e.target.closest('input,textarea,select,[contenteditable]');
  if(e.key==='Escape'){
    // Exit whatever modal-ish editing state is active, most specific first. The settings menu
    // (chromasmith-22.html's #fx-settings-menu) previously had no Escape handling at all — only
    // click-outside closed it, unlike every gear/sort menu in the Library (library-ui.js), which
    // already supports Escape. Confirmed missing live via editor_wireframe_behaviour.mjs's
    // ported a11y `quality` block before adding this.
    const _settingsMenuEl=document.getElementById('fx-settings-menu');
    if(_settingsMenuEl&&_settingsMenuEl.classList.contains('on')){e.preventDefault();if(typeof settingsClose==='function')settingsClose();return;}
    // Same "only click-outside closes it" gap, same fix, on every other floating menu/popover in
    // the Editor — found by checking sibling surfaces once the settings-menu case turned up real
    // (CLAUDE.md §10's "audit the bug pattern across the codebase in one pass" rule).
    const _splitPop=document.getElementById('fx-split-popover');
    if(_splitPop&&_splitPop.style.display!=='none'){e.preventDefault();_splitPop.style.display='none';return;}
    const _timelinePop=document.getElementById('fx-timeline-popover');
    if(_timelinePop&&_timelinePop.style.display!=='none'){e.preventDefault();_timelinePop.style.display='none';return;}
    const _bgMenu=document.querySelector('.fx-bgmenu');
    if(_bgMenu){e.preventDefault();document.querySelectorAll('.fx-bgmenu').forEach(m=>m.remove());return;}
    if(typeof _wbEyedropperActive!=='undefined'&&_wbEyedropperActive&&typeof wbEyedropper==='function'){e.preventDefault();wbEyedropper();return;}
    if(typeof cropMode!=='undefined'&&cropMode){e.preventDefault();cropCancel();return;}
    if(typeof fxLoupe!=='undefined'&&fxLoupe&&typeof toggleLoupe==='function'){e.preventDefault();toggleLoupe();return;}
    if(typeof mskAiTapMode!=='undefined'&&mskAiTapMode&&typeof mskAiTapToggle==='function'){e.preventDefault();mskAiTapToggle(false);return;}
    return;
  }
  if(inInput||e.metaKey||e.ctrlKey||e.altKey)return;
  if(csNativeActivationKey(e)&&csNativeActivationTarget(e.target))return;
  if(!fxImages.length)return;
  // ── Video transport shortcuts (Shotcut/Kdenlive/Resolve convention). Only while the CURRENT
  // item is a video, so photo shortcuts (arrows = filmstrip nav, Space = compare) are unaffected.
  const _vidIt=curItem();
  if(_vidIt&&_vidIt.kind==='video'){
    if(e.key===' '&&!e.repeat){e.preventDefault();fxVideoPlayToggle();return;}
    if(e.key==='ArrowLeft'){e.preventDefault();fxVideoStep(e.shiftKey?-Math.round(_vidIt.fps||30):-1);return;}
    if(e.key==='ArrowRight'){e.preventDefault();fxVideoStep(e.shiftKey?Math.round(_vidIt.fps||30):1);return;}
    if(e.key==='Home'){e.preventDefault();fxVideoGoToTrim('in');return;}
    if(e.key==='End'){e.preventDefault();fxVideoGoToTrim('out');return;}
    if(e.key==='i'||e.key==='I'){e.preventDefault();fxVideoSetTrimAtPlayhead('in');return;}
    if(e.key==='o'||e.key==='O'){e.preventDefault();fxVideoSetTrimAtPlayhead('out');return;}
  }
  if(e.key==='ArrowLeft'&&fxImages.length>1){e.preventDefault();fxSelectImage((fxCurIdx-1+fxImages.length)%fxImages.length);return;}
  if(e.key==='ArrowRight'&&fxImages.length>1){e.preventDefault();fxSelectImage((fxCurIdx+1)%fxImages.length);return;}
  if(e.key===' '&&e.shiftKey&&!e.repeat){ // Shift+Space = hold the previous committed step
    e.preventDefault();fxComparePreviousBegin(e);return;
  }
  if(e.key===' '&&!e.shiftKey&&!e.repeat){ // hold Space = original before/after compare
    e.preventDefault();if(!fxCompare&&!fxCompareFastBegin()){fxCompare=true;renderPreview();}return;
  }
  if((e.key==='c'||e.key==='C')&&typeof cropToggle==='function'&&!cropMode){e.preventDefault();cropToggle();return;}
  if(e.key==='1'&&typeof toggleLoupe==='function'&&!fxLoupe){e.preventDefault();toggleLoupe();return;}
  if((e.key==='0'||e.key==='f'||e.key==='F')&&typeof _resetZoom==='function'){e.preventDefault();_resetZoom();if(fxLoupe&&typeof toggleLoupe==='function')toggleLoupe();return;}
});
// E3: hold-Space before/after without a full renderPreview per toggle. The untouched original is
// rendered ONCE into #fx-canvas-orig (cached per recipe-without-grade + size + work image) and the
// toggle just shows/hides that canvas over the graded FX.cv. Only the whole-frame, un-bordered,
// un-zoomed, no-overlay case qualifies; anything else returns false and uses the old renderPreview path.
function fxCompareFastBegin(){
  try{
    const orig=document.getElementById('fx-canvas-orig');
    const it=curItem();
    if(!orig||!FX||!FX.ok||!FX.cv||!_fxWholeLast||!_fxWholeLast.key||!_fxWholeLast.work)return false;
    if(fxSplit||fxComparePreviousSnapshot!==null||fxLoupe||cropMode||fxFullResPreview||fxHistOn||fxPeakOn||_fxPreviewInteracting)return false;
    if(it&&it.kind==='video')return false;
    if(fxCrispZoom()&&fxZoom>1)return false;
    if(fxClipCode())return false;
    const bd=document.getElementById('fx-canvas-bd');if(bd&&bd.style.display!=='none')return false;
    const rd=document.getElementById('fx-canvas-redeye');if(rd&&rd.dataset.active==='1')return false;
    const P=fxCompareParams();
    if(P.bordersEnabled||(P.b1&&P.b1.thickness)||(P.b2&&P.b2.thickness))return false;
    const pw=FX.cv.width,ph=FX.cv.height;
    if(!pw||!ph)return false;
    const key=_fxRecipeKey(P)+'|'+pw+'x'+ph;
    const c=window._fxCmpCache;
    let clobbered=false;
    if(!(c&&c.key===key&&c.work===_fxWholeLast.work&&orig.width===pw&&orig.height===ph)){
      FX.render(P,pw,ph,mskPreviewRenderOptions({glowScale:fxGlowScale(),lutCache:true}));
      orig.width=pw;orig.height=ph;orig.getContext('2d').drawImage(FX.cv,0,0);
      window._fxCmpCache={key,work:_fxWholeLast.work};
      clobbered=true; // FX.cv now holds the original, not the graded frame
    }
    orig.style.display='block';orig.style.clipPath='';
    orig.style.width=FX.cv.style.width;orig.style.height=FX.cv.style.height;
    fxCompare=true;
    if(typeof csFirstEditCompareShown==='function')csFirstEditCompareShown();
    window._fxCmpFast={clobbered,seq:window.__fxRPseq|0};
    return true;
  }catch(e){window._fxCmpFast=null;return false;}
}
function fxCompareFastEnd(){
  const st=window._fxCmpFast;if(!st)return false;
  window._fxCmpFast=null;
  const orig=document.getElementById('fx-canvas-orig');
  if(orig){orig.style.display='none';orig.style.clipPath='';}
  return !st.clobbered&&st.seq===(window.__fxRPseq|0); // FX.cv still holds the graded frame: nothing to redraw
}
document.addEventListener('keyup',e=>{
  if(e.key===' '&&typeof fxCompare!=='undefined'&&fxCompare){
    const t=e.target;if(t&&t.closest&&t.closest('input,textarea,select,[contenteditable]'))return;
    fxCompare=false;if(!fxCompareFastEnd())renderPreview();
  }
});
// Shortcut callbacks stay thin adapters to existing application actions; registry dispatch
// handles modifiers, contexts, persistence and text-entry protection in one place.
csShortcutRegister('editor.mask-erase',e=>{if(e.phase==='start'){if(healMode){healEraseSetHeld(true);return;}if(!mskPaintMode||!fxState.masks[mskSel]||fxState.masks[mskSel].type!=='brush')return false;window.chromasmithBrushEraseHeld(true);}else{window.chromasmithBrushEraseHeld(false);healEraseSetHeld(false);}});
csShortcutRegister('editor.undo',()=>fxUndo());
csShortcutRegister('editor.redo',()=>fxRedo());
csShortcutRegister('editor.open',()=>typeof fxPickPhotos==='function'?fxPickPhotos():false);
csShortcutRegister('editor.copy',()=>window.chromasmithMenuCopyEdit?window.chromasmithMenuCopyEdit():false);
csShortcutRegister('editor.paste',()=>window.chromasmithMenuPasteEdit?window.chromasmithMenuPasteEdit():false);
csShortcutRegister('editor.compare',e=>{if(!fxImages.length)return false;if(e.repeat)return;csShortcutCompareHeld=true;if(!fxCompare){fxCompare=true;renderPreview();}});
csShortcutRegister('editor.compare-previous',e=>fxComparePreviousBegin(e));
csShortcutRegister('editor.next',()=>{if(fxImages.length<=1)return false;fxSelectImage((fxCurIdx+1)%fxImages.length);});
csShortcutRegister('editor.previous',()=>{if(fxImages.length<=1)return false;fxSelectImage((fxCurIdx-1+fxImages.length)%fxImages.length);});
csShortcutRegister('editor.crop',()=>{if(typeof cropToggle!=='function'||cropMode)return false;cropToggle();});
csShortcutRegister('editor.loupe',()=>{if(typeof toggleLoupe==='function'&&!fxLoupe)toggleLoupe();});
csShortcutRegister('editor.mask-overlay',()=>{const ff=document.getElementById('ff-local');if(!ff||ff.offsetParent===null)return false;const next=mskPreviewMode==='select'?'off':'select';mskSetPreviewMode(next);});
const _mskKeyOn=()=>{const ff=document.getElementById('ff-local');return !!(ff&&ff.offsetParent!==null);};
csShortcutRegister('editor.mask-panel',()=>{if(!fxImages.length||typeof fxSection!=='function')return false;fxSection('local');});
csShortcutRegister('editor.mask-overlay-style',()=>{if(!_mskKeyOn())return false;const i=MSK_SELVIEW_STYLES.indexOf(mskSelViewStyle);mskSetSelViewStyle(MSK_SELVIEW_STYLES[(i+1)%MSK_SELVIEW_STYLES.length]);});
const _mskAddKey=t=>{if(!fxImages.length||typeof fxSection!=='function'||fxState.masks.length>=MSK_MAX)return false;fxSection('local');mskAdd(t);};
csShortcutRegister('editor.mask-add-radial',()=>_mskAddKey('radial'));csShortcutRegister('editor.mask-add-linear',()=>_mskAddKey('linear'));csShortcutRegister('editor.mask-add-brush',()=>_mskAddKey('brush'));
const _mskKeyHas=()=>_mskKeyOn()&&!(typeof healMode!=='undefined'&&healMode)&&!(typeof cropMode!=='undefined'&&cropMode)&&!!fxState.masks[mskSel];
const _mskDeleteKey=()=>{if(!_mskKeyHas())return false;mskDelete();};
csShortcutRegister('editor.mask-delete',_mskDeleteKey);csShortcutRegister('editor.mask-delete-alt',_mskDeleteKey);
csShortcutRegister('editor.mask-duplicate',()=>{if(!_mskKeyHas())return false;mskDuplicate(false);});
csShortcutRegister('editor.mask-invert',()=>{if(!_mskKeyHas())return false;mskInvert();});
const _mskStep=d=>{if(!_mskKeyOn()||fxState.masks.length<2)return false;const n=Math.max(0,Math.min(fxState.masks.length-1,mskSel+d));if(n===mskSel)return;mskSel=n;if(mskSolo!=null){mskSolo=null;fxUpdate();}mskRebuild();};
csShortcutRegister('editor.mask-prev',()=>_mskStep(-1));csShortcutRegister('editor.mask-next',()=>_mskStep(1));
csShortcutRegister('editor.mask-pins',()=>{if(!_mskKeyOn())return false;mskPinsToggle(!mskShowPins);});
csShortcutRegister('editor.mask-brush',()=>{const m=fxState.masks[mskSel];if(!_mskKeyOn()||!m||m.type!=='brush')return false;mskPaintToggle();});
csShortcutRegister('editor.mask-brush-erase',()=>{const m=fxState.masks[mskSel];if(!_mskKeyOn()||!m||m.type!=='brush')return false;mskBrushSlotSelect(mskPaintErase?mskBrushPrevSlot:'E');});
csShortcutRegister('editor.mask-brush-slot',()=>{const m=fxState.masks[mskSel];if(!_mskKeyOn()||!m||m.type!=='brush')return false;mskBrushSlotSelect(mskBrushSlot==='A'?'B':'A');});
csShortcutRegister('editor.mask-brush-smaller',()=>mskBrushNudge('size',-5));
csShortcutRegister('editor.mask-brush-larger',()=>mskBrushNudge('size',5));
csShortcutRegister('editor.mask-feather-less',()=>mskBrushNudge('feather',-10));
csShortcutRegister('editor.mask-feather-more',()=>mskBrushNudge('feather',10));
csShortcutRegister('editor.crop-grid',()=>{if(!fxImages.length)return false;cropGridCycle();});
csShortcutRegister('editor.export',()=>exportFX());
csShortcutRegister('editor.rotate-left',()=>geomRotate(-90));
csShortcutRegister('editor.rotate-right',()=>geomRotate(90));
// CHR-264 focus mode: purely a body class (CSS above), so every stored panel/rail/dock size is
// untouched and toggling again restores the layout exactly, whatever happened in between.
function csFocusToggle(force){
  const b=document.body;if(!b.classList.contains('deskx'))return false;
  const on=typeof force==='boolean'?force:!b.classList.contains('cs-focus');
  b.classList.toggle('cs-focus',on);
  const chip=document.getElementById('cs-focus-exit');if(chip)chip.textContent='Exit focus · '+csShortcutLabel(csShortcutBinding('editor.focus-mode'));
  if(typeof fxLayoutSettle==='function')fxLayoutSettle();
  if(typeof fxLiveFit==='function')try{fxLiveFit(300);}catch(_){}
}
window.csFocusToggle=csFocusToggle;
csShortcutRegister('editor.focus-mode',()=>csFocusToggle());
csShortcutRegister('editor.zoom-in',()=>zoomBy(1.25));
csShortcutRegister('editor.zoom-out',()=>zoomBy(0.8));
csShortcutRegister('editor.zoom-fit',()=>_resetZoom(true));
csShortcutRegister('editor.zoom-100',()=>zoomSet(1));
csShortcutRegister('editor.split',()=>toggleSplit());
csShortcutRegister('editor.histogram',()=>toggleHist());
csShortcutRegister('editor.search',()=>cpOpen());
csShortcutRegister('editor.shortcuts',()=>window.chromasmithShowShortcuts());
csShortcutRegister('editor.settings',()=>window.csAbout());
csShortcutRegister('editor.next-tool',()=>{const ids=[...document.querySelectorAll('.fx-ctrl[data-fxsec]')].map(x=>x.dataset.fxsec);if(!ids.length)return false;const at=ids.indexOf(typeof _activeSec==='function'?_activeSec():'');fxSection(ids[(at+1)%ids.length]);});
csShortcutRegister('editor.previous-tool',()=>{const ids=[...document.querySelectorAll('.fx-ctrl[data-fxsec]')].map(x=>x.dataset.fxsec);if(!ids.length)return false;const at=ids.indexOf(typeof _activeSec==='function'?_activeSec():'');fxSection(ids[(at<=0?ids.length:at)-1]);});
csShortcutRegister('library.toggle',()=>window.chromasmithToggleLibrary&&window.chromasmithToggleLibrary());
// CHR-56: unit metadata is deliberately attached at the UI edge, leaving recipe values and
// render math unchanged. Only controls with physical/percentage units are listed; relative
// color and film-look controls remain unitless by design.