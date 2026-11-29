let _bwDetectDone=false;
function autoDetectBW(img){
  const tg=document.getElementById('tg-hal-white');if(!tg||!img||_bwDetectDone)return;
  _bwDetectDone=true;
  let bw=false;
  try{
    const{px}=getPx(img,256);                       // small downscaled sample
    let s=0,nseen=0;
    for(let i=0;i<px.length;i+=4){
      const r=px[i],g=px[i+1],b=px[i+2];
      s+=(Math.max(r,g,b)-Math.min(r,g,b))/255; nseen++;
    }
    bw = nseen>0 && (s/nseen)<0.05;                  // mean saturation < 5% → monochrome
  }catch(e){}
  tg.classList.toggle('on',bw);
  if(bw)log('Black-and-white photo detected — halation set to white (toggle in Halation)','info');
}
function toggleFX(name){const tg=document.getElementById(`tg-${name}`);const on=!tg.classList.contains('on');tg.classList.toggle('on',on);const ff=document.getElementById(`ff-${name}`);if(ff){ff.style.display='';ff.classList.toggle('ff-off',!on);}
  // Turning a section ON is an explicit "I want this" — leaving its card collapsed (a title bar
  // with no visible body, per .fx-sec-collapsed>:not(.fx-ctrl-title){display:none}) means the
  // sliders you just enabled are still invisible, reading as "the toggle doesn't do anything."
  // The card can end up collapsed from an earlier session (fxSecToggle persists it in
  // localStorage) with no relation to which effects are on/off, so this reconciles the two.
  if(on){const card=ff&&ff.closest('.fx-ctrl');if(card&&card.classList.contains('fx-sec-collapsed')&&typeof fxSecToggle==='function')fxSecToggle(card);}if(name==='curves'&&on)setTimeout(drawCurveEditor,0);if(name==='hsl'&&on)setTimeout(hslBuildHist,60);if(name==='wheels'&&on)setTimeout(wheelsInitAll,0);if(name==='local'&&typeof mskOverlaySync==='function')setTimeout(mskOverlaySync,60);if((name==='hsl'||name==='pointcolor')&&typeof bakeHsl==='function')bakeHsl();if(typeof hapt==='function')hapt();fxUpdate();if(typeof syncSectionEnabled==='function')syncSectionEnabled();if(typeof syncAllFxBtn==='function')syncAllFxBtn();}
// Touching a control in a dimmed (off) section turns that section on, rather than the control
// silently doing nothing. This is the other half of showing off-sections instead of hiding them:
// the controls are visible, so they have to be live. Registered once, delegated, capture-phase so
// it runs before the control's own oninput reads state.
function _ffAutoEnable(e){
  const ff=e.target&&e.target.closest&&e.target.closest('.fx-fields.ff-off');
  if(!ff)return;
  // Picking a band/zone only changes which one you're looking at — not an edit, so it must not switch the section on.
  if(e.target.closest('.hsl-hist-zone,.hsl-chip'))return;
  const name=ff.id.replace(/^ff-/,'');
  const tg=document.getElementById('tg-'+name);
  if(!tg||tg.classList.contains('on'))return;
  toggleFX(name);
  if(typeof toast==='function'){const lb=(FX_SECTIONS.find(x=>x[0]===name)||[])[1]||(name.charAt(0).toUpperCase()+name.slice(1));toast(lb+' turned on');}
}
document.addEventListener('input',_ffAutoEnable,true);
document.addEventListener('change',_ffAutoEnable,true);
// Buttons that only pick a view/mode/band or arm a tool (curve mode/channel, HSL band, mask preview,
// eyedroppers, brush/heal toggles, reset) are not edits: pressing them must NOT switch the section on.
// The edit itself (a drag, a pick, a slider move) enables it through its own change.
const _FF_VIEW_ONLY_SEL='.hsl-hist-zone,.hsl-chip,.crv-chip,.crv-mode-chip,.phone-reset,.fx-btn-primary';
const _FF_VIEW_ONLY_FN=/^\s*(?:window\.)?(mskSetPreviewMode|mskAddMenu|pcEyedropper|wbEyedropper|fnPickBase|healToggle|healEraseToggle|healDustToggle|redeyeToggle|chromasmithInpaint)/;
document.addEventListener('pointerdown',(e)=>{const b=e.target.closest&&e.target.closest('.fx-fields.ff-off button:not(.fx-info-i),.fx-fields.ff-off .fx-toggle');if(!b)return;if(b.matches(_FF_VIEW_ONLY_SEL)||_FF_VIEW_ONLY_FN.test(b.getAttribute('onclick')||''))return;_ffAutoEnable(e);},true);
function fxUpdate(){
  fxHlLabelSync();
  ['grain-a','grain-sz','art-du','art-sc','art-lk','hal-a','hal-r','hal-p','bloom-a','bloom-th','bloom-r','b1-t','b2-t','b1-g','b2-g','b1-glow','b2-glow','b1-pos','b2-pos',
    'adj-exp','adj-con','adj-hi','adj-sh','adj-wh','adj-bl','adj-temp','adj-tint','adj-vib','adj-sat','adj-clarity','adj-sharp','adj-sharp-radius','adj-sharp-detail','adj-sharp-mask','adj-wavelet-1','adj-wavelet-2','adj-wavelet-3','adj-wavelet-res','adj-mix-rr','adj-mix-rg','adj-mix-rb','adj-mix-gr','adj-mix-gg','adj-mix-gb','adj-mix-br','adj-mix-bg','adj-mix-bb','adj-lab-l','adj-lab-con','adj-lab-chroma','adj-tone-sa','adj-tone-sb','adj-tone-ha','adj-tone-hb','adj-skin','adj-dehaze','adj-texture','adj-drc-sh','adj-drc-hl','nr-lum','nr-col','nr-det','nr-con','nr-color-detail','nr-smooth','nr-hldesat','fneg-exp','fneg-red','fneg-blue','deconv-amt','deconv-rad','lens-dist','lens-vig','lens-ca','lens-defr','lens-pv','lens-ph','lens-rot','lens-scale','lens-asp','lens-ox','lens-oy','gate-weave','film-breath','vig','lut-mix'].forEach(id=>{
    const sl=document.getElementById('sl-'+id),vl=document.getElementById('vl-'+id);
    if(sl&&vl){const v=parseFloat(sl.value);let txt=v.toString();if(id.endsWith('-t')&&!id.startsWith('adj'))txt=v+'%';vl.textContent=txt}
  });
  {const slLM=document.getElementById('sl-lut-mix');if(slLM)fxState.lutMix=parseFloat(slLM.value)/100;}
  if(typeof nrSyncGate==='function')nrSyncGate();
  if(typeof fnSyncStatus==='function')fnSyncStatus();
  // Persist the live Adjust sliders into whichever store the CURRENT photo actually reads at
  // render/export time: its own it.adjustOverride if it's been made independent (adjToggleScope),
  // else the shared batch-wide baseline — otherwise switching photos would lose whatever was
  // just typed the moment fxSelectImage overwrites these same DOM elements for the next photo.
  {const it=typeof curItem==='function'?curItem():null;
   if(it&&it.adjustOverride)it.adjustOverride=domAdjustVals();
   else fxState.sharedAdjust=domAdjustVals();}
  if(typeof secScopePersist==='function')secScopePersist();
  if(window.__TAURI__&&typeof fnEnsureNative==='function')fnEnsureNative(curItem()).catch(e=>fnSetStatus(errStr(e),true));
  // History push is debounced here (unlike the curve editor/brush, which push explicitly on
  // pointerup) because every one of the ~35 sliders above calls fxUpdate() on `oninput` —
  // dozens of times per second while dragging. fxHistoryPush() stringifies the whole UI
  // snapshot, including any brush mask's full mtW*mtH pixel array, so doing that per-tick
  // was the single biggest cause of slider lag on photos with a brush mask. Same 400ms
  // cadence as the render debounce below — fires once, ~400ms after the user stops moving
  // the slider, not on every tick.
  clearTimeout(_fxHistPushTimer);_fxHistPushTimer=setTimeout(fxHistoryPush,400);
  // Grading changed: cached 1:1 tiles and the coarse underlay are stale. A counter bump only —
  // the underlay is rebuilt on idle after the settle frame, never per slider tick.
  if(typeof fxInvalidateTiles==='function')fxInvalidateTiles();
  fxScheduleRender();
}