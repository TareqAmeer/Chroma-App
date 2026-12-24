// ── Super Resolution (CHR-249): desktop-only Real-ESRGAN enlargement of a finished render ──────
// Native side: superres.rs (tiled, cancellable, progress events). Returns a NEW canvas at scale x;
// on any failure the caller keeps the original canvas and says why instead of exporting silently
// un-enlarged files.
async function fxSuperResInitUI(){
  const row=document.getElementById('exp-sr-row');
  if(row&&await fxSuperResAvailable())row.style.display='';
}
if(document.readyState==='loading')document.addEventListener('DOMContentLoaded',()=>{fxSuperResInitUI();});else setTimeout(fxSuperResInitUI,0);
async function fxSuperResAvailable(){
  if(!window.__TAURI__)return false;
  try{return !!(await window.__TAURI__.core.invoke('superres_available'));}catch(e){return false;}
}
async function fxSuperResCanvas(cv,scale,onProgress){
  const w=cv.width,h=cv.height,d=cv.getContext('2d').getImageData(0,0,w,h).data;
  const rgb=new Uint8Array(w*h*3);
  for(let i=0,j=0;i<w*h;i++){rgb[j++]=d[i*4];rgb[j++]=d[i*4+1];rgb[j++]=d[i*4+2];}
  let un=null;
  if(onProgress&&window.__TAURI__.event)un=await window.__TAURI__.event.listen('superres-progress',e=>onProgress(e.payload.done,e.payload.total));
  try{
    const buf=await _samFramedInvoke('superres_run',{width:w,height:h,scale},rgb);
    const dv=new DataView(buf),hlen=dv.getUint32(0,true);
    const hd=JSON.parse(new TextDecoder().decode(new Uint8Array(buf,4,hlen)));
    const body=new Uint8Array(buf,4+hlen);
    if(body.length!==hd.width*hd.height*3)throw new Error('unexpected result size');
    const out=document.createElement('canvas');out.width=hd.width;out.height=hd.height;
    const octx=out.getContext('2d'),img=octx.createImageData(hd.width,hd.height),o=img.data;
    for(let i=0,j=0;i<hd.width*hd.height;i++){o[i*4]=body[j++];o[i*4+1]=body[j++];o[i*4+2]=body[j++];o[i*4+3]=255;}
    octx.putImageData(img,0,0);
    return out;
  }finally{if(un)un();}
}
async function processToCanvas(P,src,iw,ih,onTile,renderer=FX){
  const previousMaskSize=renderer._maskReferenceSize;
  renderer._maskReferenceSize={w:iw,h:ih};
  // Export-size work gets the GPU memory the preview caches were holding (parked buffer sets,
  // cached 1:1 tiles) — they rebuild on demand. Memory only; the pixels rendered are unchanged.
  if(renderer===FX&&typeof _fxTilesClear==='function')_fxTilesClear();
  if(typeof renderer.releaseBufferPool==='function')renderer.releaseBufferPool();
  try{
    await fxDrcApplyFor(renderer,P,src);
    if(shouldTile(iw,ih))return await renderTiled(P,src,iw,ih,onTile,renderer);
    // Sub-phase times for the export's EXPORT_DIAG line (renderer._p2cTimes, read by exportFX).
    const T={},now=()=>performance.now();let t=now();renderer._p2cTimes=T;
    // Film negative: a 16-bit PNG/TIFF <img> uploaded straight to WebGL rounds to 8 bits differently
    // from the 2D-canvas copy renderTiled uploads; the inversion amplifies that 1 level to ~40, so
    // single-shot and tiled exports of a real scan disagreed (CHR-262). Upload the same canvas decode.
    let upSrc=src;
    if(P.filmNeg&&P.filmNeg.enabled&&typeof HTMLImageElement!=='undefined'&&src instanceof HTMLImageElement){
      upSrc=document.createElement('canvas');upSrc.width=src.naturalWidth||src.width;upSrc.height=src.naturalHeight||src.height;
      upSrc.getContext('2d').drawImage(src,0,0);
    }
    renderer.setImage(upSrc);T.upload=now()-t;t=now();
    fxSetCapturedExportDepth(renderer,P);
    renderer.render(P,iw,ih,{glowScale:fxGlowScale(),...fxStillQualityOpts(iw,ih,false)});T.submit=now()-t;t=now();
    // WebKit (the Mac app): fence-polled readback so the UI stays live while the GPU finishes. Chromium
    // keeps the plain read — its ANGLE pixel-pack path measured ~20% slower per photo there.
    const{px,w,h}=typeof renderer.getPixelsAsync==='function'&&/Apple/.test(navigator.vendor||'')?await renderer.getPixelsAsync():renderer.getPixels();
    T.readback=now()-t;if(renderer._lastReadTimes)Object.assign(T,renderer._lastReadTimes);t=now();
    const c=document.createElement('canvas');c.width=w;c.height=h;
    // view over the SAME buffer (no full-size copy — getPixels already returns a fresh array)
    c.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(px.buffer),w,h),0,0);T.put=now()-t;t=now();
    const out=applyRedEyeCorrections(c,P.redEyeOps);T.redeye=now()-t;
    return out;
  }finally{renderer._maskReferenceSize=previousMaskSize;}
}
// Port of GEGL's red-eye-removal point operation (GNOME commit 1870ad1d8c26be68be88e07ff2b56044dc417df8):
// test adjusted channels using RED_FACTOR=.5133333, GREEN_FACTOR=1, BLUE_FACTOR=.1933333,
// then replace red with (adjusted green + adjusted blue)/(2*RED_FACTOR). The drawn pupil mask
// and darken blend follow Lightroom Classic's documented interface. The elliptical mask keeps
// processing within the manually selected pupil; all coordinates use the working image.
function applyRedEyeCorrections(canvas,ops){
  if(!ops||!ops.length)return canvas;
  const w=canvas.width,h=canvas.height,x=canvas.getContext('2d',{willReadFrequently:true});
  for(const op of ops){
    if(op.enabled===false)continue;
    const cx=op.x*w,cy=op.y*h,rx=Math.max(1,(op.rx||0.02)*w),ry=Math.max(1,(op.ry||op.rx||0.02)*h);
    const x0=Math.max(0,Math.floor(cx-rx)),x1=Math.min(w-1,Math.ceil(cx+rx)),y0=Math.max(0,Math.floor(cy-ry)),y1=Math.min(h-1,Math.ceil(cy+ry));
    const iw=x1-x0+1,ih=y1-y0+1;if(iw<1||ih<1)continue;
    const id=x.getImageData(x0,y0,iw,ih),d=id.data,pupil=Math.max(0.05,Math.min(0.95,(op.pupilSize==null?60:op.pupilSize)/100)),dark=Math.max(0,Math.min(1,(op.darken==null?75:op.darken)/100)),threshold=op.threshold==null?0.4:op.threshold,adjustedThreshold=(threshold-0.4)*2,prx=rx*pupil,pry=ry*pupil;
    for(let py=0;py<ih;py++)for(let px=0;px<iw;px++){
      const dx=(x0+px+0.5-cx)/prx,dy=(y0+py+0.5-cy)/pry,q=dx*dx+dy*dy;if(q>=1)continue;
      const rad=Math.sqrt(q),t=Math.max(0,Math.min(1,(1-rad)/0.08)),edge=t*t*(3-2*t),i=(py*iw+px)*4,r=d[i],g=d[i+1],b=d[i+2],mode=op.mode||'human',ar=r*0.5133333,ag=g,ab=b*0.1933333;
      if(mode==='human'){
        if(ar>=ag-adjustedThreshold&&ar>=ab-adjustedThreshold){const corrected=Math.max(0,Math.min(255,(ag+ab)/(2*0.5133333)));
          // The red is always removed; Darken is a separate, additional darkening of the pupil
          // (Lightroom's model). Using Darken as the correction strength left a dark-red pupil at its default.
          const fix=Math.round(r+(corrected-r)*edge),k=1-dark*edge;
          d[i]=Math.round(fix*k);d[i+1]=Math.round(g*k);d[i+2]=Math.round(b*k);}
      }else{
        // Pet Eye: follow the channel-mixer approach documented by darktable for local pupil
        // correction. Neutralize only the selected reflection hue, retaining the pupil's local
        // luminance and feather. White reflection uses the same weighted-gray coefficients as
        // darktable's documented RGB-to-gray mixer.
        let rr=r,gg=g,bb=b;
        if(mode==='white')rr=gg=bb=0;
        else if(mode==='green')gg=(r+b)*0.5;
        else if(mode==='yellow'){rr=(g+b)*0.5;gg=(r+b)*0.5;}
        else {const gray=.24*r+.68*g+.08*b;rr=gg=bb=gray;}
        // White reflection is already a darkening (target 0), so Darken scales its strength; the
        // hue modes neutralise fully and Darken then darkens the pupil on top.
        const wt=(mode==='white'?dark:1)*edge,k=mode==='white'?1:1-dark*edge;
        d[i]=Math.round((r+(rr-r)*wt)*k);d[i+1]=Math.round((g+(gg-g)*wt)*k);d[i+2]=Math.round((b+(bb-b)*wt)*k);
      }
    }
    x.putImageData(id,x0,y0);
  }
  return canvas;
}
function drawRedEyePreview(P){
  const g=drawRedEyePreview._g=(drawRedEyePreview._g||0)+1; // any call supersedes a pending deferred draw
  const cv=document.getElementById('fx-canvas-redeye');if(!cv)return;
  if(fxCompare||!P.redEyeOps||!P.redEyeOps.some(o=>o.enabled!==false)){cv.dataset.active='0';cv.style.display='none';return;}
  // E1: the overlay costs a GPU readback + pixel pass per frame — skip it on draft frames (hide the now-stale
  // overlay so the live canvas shows through); the settle render redraws it.
  if(_fxPreviewInteracting){if(cv.dataset.active==='1'){cv.dataset.active='0';cv.style.display='none';}return;}
  // The readback waits for the whole queued render on the GPU, so it runs once the GPU is idle, not inside renderPreview
  // (before the settled frame is shown). A newer render supersedes a pending one; geometry is re-read at draw time.
  const run=()=>{
    if(g!==drawRedEyePreview._g||fxCompare||_fxPreviewInteracting)return;
    if(cv.width!==FX.cv.width||cv.height!==FX.cv.height){cv.width=FX.cv.width;cv.height=FX.cv.height;}
    const x=cv.getContext('2d',{willReadFrequently:true});x.clearRect(0,0,cv.width,cv.height);x.drawImage(FX.cv,0,0);applyRedEyeCorrections(cv,P.redEyeOps);
    ['width','height','left','top'].forEach(key=>cv.style[key]=FX.cv.style[key]);cv.dataset.active='1';cv.style.display='block';
  };
  if(typeof fxGpuIdle==='function')fxGpuIdle(()=>setTimeout(run,60));else run();
}
// TILED full-res render: process the image in overlapping tiles so peak GPU memory stays tiny
// and CONSTANT regardless of resolution. Each tile is processed with a halo wide enough for the
// blur kernel (≥3σ), then only its central region is kept — so seams are mathematically invisible.
// Grain runs INSIDE each tile via the composite's uvOff/uvScale (local→global uv) + a fixed
// seed: the hash is deterministic in global uv, so overlapping tiles produce identical grain —
// seamless by construction. (The old design did grain as a final FULL-RES FX pass over the
// assembled image, which allocated ~4 full-res GPU buffers and was exactly what crashed the
// tab on large iPhone photos — the very thing tiling exists to avoid.)
// Android's old 1024px tiles repeated uploads, readbacks and overlapping work 24 times for
// a 24MP JPEG. Use 2048px for ordinary 8-bit exports when the expanded tile fits the GPU.
// Keep the smaller working set for low-memory devices and expensive/float pipelines.
function fxExportTileSize(P,src,halo,renderer){
  const gl=renderer.gl;
  const viewport=gl.getParameter(gl.MAX_VIEWPORT_DIMS);
  const limit=Math.min(gl.getParameter(gl.MAX_TEXTURE_SIZE),gl.getParameter(gl.MAX_RENDERBUFFER_SIZE),viewport[0],viewport[1],2560);
  const memory=navigator.deviceMemory;
  // Keep float, geometric and other unvalidated spatial pipelines on their existing tile
  // layout. Larger tiles are validated here for point adjustments, grain, glow and skin masks.
  const conservative=P.tonemap||src._sceneLinearPresent
    ||(P.nr&&(P.nr.luma>0||P.nr.color>0||P.nr.hlDesat>0))
    ||(P.deconv&&P.deconv.amount>0)||(P.depthBlur&&P.depthBlur.enabled)
    ||(P.lens&&(P.lens.dist||P.lens.vig||P.lens.ca||P.lens.defringe||P.lens.pv||P.lens.ph||P.lens.rot||P.lens.asp||P.lens.ox||P.lens.oy||(P.lens.scale!=null&&P.lens.scale!==1)))
    ||(P.tiltShift&&P.tiltShift.enabled);
  const advanced=P.debug||(P.halation&&P.halation.enabled)||(P.bloom&&P.bloom.enabled)||(P.masks||[]).some(m=>m.crOn);
  const larger=!conservative&&/Android/i.test(navigator.userAgent)&&typeof memory==='number'&&memory>=(advanced?4:2);
  return Math.max(1,Math.min(larger?2048:1024,limit-2*halo));
}
// Read only a tile's useful center; keep the existing shader/halo/global coordinates.
// This removes the intermediate 2D canvas/upload and discarded halo readback on Android.
function fxCanReadExportTile(renderer){
  return typeof renderer.gl?.readPixels==='function';
}
// Between export tiles: hand the main thread back cheaply (setTimeout 0, so Cancel clicks and input
// stay responsive) instead of waiting a full ~16ms animation frame per tile. A real frame is still
// awaited about every 100ms so the progress bar repaints, and that wait is raced against a timer so
// a hidden/occluded window (rAF paused) cannot stall the export.
let _fxTileYieldAt=0;
async function fxTileYield(){
  const now=performance.now();
  if(now-_fxTileYieldAt>=100){
    _fxTileYieldAt=now;
    await new Promise(r=>{let done=false;const fin=()=>{if(!done){done=true;r();}};requestAnimationFrame(fin);setTimeout(fin,50);});
    return;
  }
  await new Promise(r=>setTimeout(r,0));
}
function fxReadExportTile(renderer,x,y,w,h){
  const gl=renderer.gl,px=new Uint8Array(w*h*4),row=w*4,tmp=new Uint8Array(row);
  gl.readPixels(x,renderer.h-y-h,w,h,gl.RGBA,gl.UNSIGNED_BYTE,px);
  for(let top=0;top<h>>1;top++){
    const bottom=h-1-top;tmp.set(px.subarray(top*row,top*row+row));
    px.copyWithin(top*row,bottom*row,bottom*row+row);px.set(tmp,bottom*row);
  }
  return new ImageData(new Uint8ClampedArray(px.buffer),w,h);
}
async function renderTiled(P,src,iw,ih,onTile,renderer=FX){
  const REF=FXR.CAL.refWidth,sc=iw/REF;
  const H=FXR.CAL.halation,B=FXR.CAL.bloom;
  let maxSig=Math.max((P.halation&&P.halation.radius||H.sigmaR)*sc,(P.bloom&&P.bloom.radius||B.sigma)*sc);
  // The skin-tone frequency separation blurs luminance at skinBlurFrac of the reference width, so a
  // tile needs that neighbourhood too — without it each tile would compute its own local lightness
  // from a different neighbourhood and the seams would show as brightness steps across the skin.
  if((P.masks||[]).some(m=>m.crOn&&m.uL&&m.crSamples&&m.crSamples.length))
    maxSig=Math.max(maxSig,FXR.CAL.skinBlurFrac*REF*sc);
  const halo=Math.ceil(maxSig*3)+16;                 // neighbourhood the blur needs on every side
  const TILE=fxExportTileSize(P,src,halo,renderer);
  const out=document.createElement('canvas');out.width=iw;out.height=ih;const software=!!src._nativeJpegFull;
  const octx=out.getContext('2d',software?{willReadFrequently:true}:undefined);
  // Reuse backing stores for equal-sized tiles, rather than creating and destroying two
  // canvases per tile. Resize only at the image edges; always clear transparent source pixels.
  // WebKit: fence-polled whole-tile readback (same pattern as processToCanvas) keeps the UI live instead of
  // stalling in a synchronous readPixels per tile; the centre is cropped by drawImage below.
  const asyncRead=typeof renderer.getPixelsAsync==='function'&&/Apple/.test(navigator.vendor||'');
  const centerReadback=!asyncRead&&fxCanReadExportTile(renderer);
  const tileSrc=document.createElement('canvas'),rc=centerReadback?null:document.createElement('canvas');
  const tileCtx=tileSrc.getContext('2d',software?{willReadFrequently:true}:undefined),rcCtx=rc?.getContext('2d');
  const seed=Math.random()*100; // ONE seed for every tile → continuous grain across seams
  let complete=false;
  try{
  fxSetCapturedExportDepth(renderer,P);
  let tiles=0;const total=Math.ceil(iw/TILE)*Math.ceil(ih/TILE);
  for(let ty=0;ty<ih;ty+=TILE)for(let tx=0;tx<iw;tx+=TILE){
    const tw=Math.min(TILE,iw-tx),th=Math.min(TILE,ih-ty);
    const sx=Math.max(0,tx-halo),sy=Math.max(0,ty-halo),ex=Math.min(iw,tx+tw+halo),ey=Math.min(ih,ty+th+halo);
    const rw=ex-sx,rh=ey-sy;
    if(tileSrc.width!==rw)tileSrc.width=rw;if(tileSrc.height!==rh)tileSrc.height=rh;
    tileCtx.clearRect(0,0,rw,rh);tileCtx.drawImage(src,sx,sy,rw,rh,0,0,rw,rh);
    renderer.setImage(tileSrc);
    // uv origin is bottom-left (texture uploaded flipped), so global v of this tile's bottom
    // row (image row ey-1) is (ih-ey)/ih.
    renderer.render(P,rw,rh,{glowScale:1,scOverride:sc,seed,...fxStillQualityOpts(iw,ih,true),
      uvOff:[sx/iw,(ih-ey)/ih],uvScale:[rw/iw,rh/ih]});
    if(centerReadback)octx.putImageData(fxReadExportTile(renderer,tx-sx,ty-sy,tw,th),tx,ty);
    else{
      const{px}=asyncRead?await renderer.getPixelsAsync():renderer.getPixels();
      if(rc.width!==rw)rc.width=rw;if(rc.height!==rh)rc.height=rh;
      rcCtx.putImageData(new ImageData(new Uint8ClampedArray(px.buffer),rw,rh),0,0);
      octx.drawImage(rc,tx-sx,ty-sy,tw,th,tx,ty,tw,th);
    } // keep only the central (halo-free) region
    tiles++;log(`  tile ${tiles}/${total}`,'info');
    if(onTile)onTile(tiles,total);
    // Cancel used to be checked only BETWEEN images in exportFX — a huge single-photo tiled
    // export ignored the Cancel button entirely until it finished. Throwing here unwinds
    // through processToCanvas into exportFX's per-photo try/catch, which logs and moves on
    // (and its own between-images cancel check then stops the batch).
    if(typeof fxExportCancel!=='undefined'&&fxExportCancel)throw new Error('export cancelled');
    await fxTileYield();
  }
  const result=applyRedEyeCorrections(out,P.redEyeOps);complete=true;return result;
  }finally{
    tileSrc.width=tileSrc.height=0;if(rc)rc.width=rc.height=0;
    if(!complete)out.width=out.height=0;
  }
}
// Export scope: 'all' processes every loaded photo, 'current' only the one being previewed
// (the filmstrip selection). Only meaningful — and only shown — when >1 photo is loaded.
function setExportScope(scope){fxExportScope=scope;syncExportScopeUI();}
function syncBatchScopeStatus(){
  const el=document.getElementById('fx-batch-scope');if(!el)return;
  const count=fxImages.length;
  if(!count){el.style.display='none';el.textContent='';el.removeAttribute('title');el.removeAttribute('aria-label');return;}
  const item=curItem(),index=Math.min(fxCurIdx+1,count);
  const activeCard=document.querySelector('.fx-ctrl.sec-active[data-fxsec]');
  const section=activeCard&&activeCard.dataset.fxsec||'adjust';
  const sectionName=CS_NAMES[section]||({masks:'Masks',adjustments:'Adjustments'}[section]||section);
  const perPhoto=SEC_ALWAYS_ONE.includes(section)||(section==='adjust'?!!(item&&item.adjustOverride):!!(item&&item.secOverride&&item.secOverride[section]));
  const scope=count===1||SEC_ALWAYS_ONE.includes(section)?'this photo only':perPhoto?'this photo (override)':`all ${count} open photos`;
  const exportLabel=count>1?(fxExportScope==='current'?'this photo':`all ${count}`):'this photo';
  const sectionTarget=count>1&&perPhoto?'this photo only':count>1?`all ${count} open photos`:'this photo only';
  const visible=count>1?`Photo ${index}/${count} · ${sectionName} → ${scope} · Export ${exportLabel}`:`Photo 1 · ${sectionName}`;
  const detail=`Photo ${index} of ${count}. ${sectionName} affects ${sectionTarget}${perPhoto&&SEC_SCOPE_DOM.includes(section)?' and overrides the shared value':''}. Basic adjustments ${item&&item.adjustOverride?'override the shared value for this photo':'follow the shared batch value unless overridden per photo'}. Masks and crop/transform always affect this photo only; copying masks or applying geometry to all photos is explicit. Export currently targets ${exportLabel}${fxExportScope==='current'?' only':' open photos'}.`;
  if(el.textContent!==visible)el.textContent=visible;
  if(el.title!==detail)el.title=detail;
  if(el.getAttribute('aria-label')!==detail)el.setAttribute('aria-label',detail);
  el.style.display='inline-flex';
}