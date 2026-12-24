function _videoComposeBorderMatte(gradeCanvas,P,dims,borderedCanvas,finalCanvas,framedCanvas){
  const{gradedW,gradedH,b1t,b2t,borderedW,borderedH,framedW,framedH,hasFrame,finalW,finalH,hasMatte}=dims;
  let bordered=gradeCanvas;
  if(borderedCanvas){
    drawBorderLayers(borderedCanvas.getContext('2d'),gradeCanvas,P,b1t,b2t,dims.borderSeed||0);
    bordered=borderedCanvas;
  }
  if(hasFrame&&framedCanvas){
    // filmFrameCompose allocates its own canvas per call, which is exactly what a per-frame loop
    // must not do — so blit its result into the pre-allocated one and let it be garbage in one
    // step rather than accumulating a canvas per frame.
    const framed=filmFrameCompose(bordered,dims.filmFrame);
    const fx=framedCanvas.getContext('2d');
    fx.clearRect(0,0,framedW,framedH);
    fx.drawImage(framed,0,0);
    if(framed!==bordered)framed.width=framed.height=0;
    bordered=framedCanvas;
  }
  if(!hasMatte)return bordered;
  const CV=P.canvas;
  const fctx=finalCanvas.getContext('2d');
  fctx.fillStyle=CV.bg||'#000000';fctx.fillRect(0,0,finalW,finalH);
  if(CV.blur){
    const t=_videoComposeBorderMatte._blurTmp||(_videoComposeBorderMatte._blurTmp=document.createElement('canvas'));
    const tw=Math.max(1,Math.round(finalW/16)),th=Math.max(1,Math.round(finalH/16));
    t.width=tw;t.height=th;const tx=t.getContext('2d');
    const bw=bordered.width,bh=bordered.height;
    const s=Math.max(tw/bw,th/bh);
    tx.drawImage(bordered,(tw-bw*s)/2,(th-bh*s)/2,bw*s,bh*s);
    fctx.imageSmoothingEnabled=true;fctx.drawImage(t,0,0,finalW,finalH);
    fctx.fillStyle='rgba(0,0,0,.22)';fctx.fillRect(0,0,finalW,finalH);
  }
  const zoom=CV.zoom||1;
  const bw=bordered.width,bh=bordered.height;
  fctx.drawImage(bordered,(finalW-bw*zoom)/2,(finalH-bh*zoom)/2,bw*zoom,bh*zoom);
  return finalCanvas;
}
// V2 ("export it, small") — VideoEncoder + mediabunny mux, in-memory (BufferTarget) unless
// streaming (V3, desktop) is available. Reuses the stills export progress UI.
// ⚠️ Never getPixels() here — FX.render() draws into FX.cv (a WebGL canvas), and every frame is
// composited by drawImage(FX.cv,...) into a 2D canvas, a GPU-side blit with no CPU readback.
// Export-panel settings the video encode reads. A queued job takes a copy of these when it is queued,
// so changing the panel afterwards (or switching clips) can't leak into a job that is waiting or running.
function _fxVideoReadExportSettings(){
  const g=id=>document.getElementById(id),v=(id,d)=>(g(id)||{}).value||d;
  const wmText=v('exp-wm-text',''),wmEl=g('tg-exp-wm');
  return{res:v('sel-vid-resolution','1080'),fps:v('sel-vid-fps','source'),quality:v('sel-vid-quality','high'),codec:v('sel-vid-codec','avc'),
    fadeIn:Math.max(0,parseFloat(v('vid-fade-in',''))||0),fadeOut:Math.max(0,parseFloat(v('vid-fade-out',''))||0),
    wmOn:!!(wmEl&&wmEl.classList.contains('on')&&wmText.trim()),wmText,wmOpacity:(parseFloat(v('sl-exp-wm-op',''))||55)/100,muted:!!fxVideoMuted};
}
// `job` (optional) is a queued export: its own snapshot of the settings (job.settings), the grade
// parameters (job.P), the item (the `it` argument is the snapshot), and its own WebGL renderer
// (job.R, textures copied at queue time) — nothing here touches the live editor's FX, canvas or
// export panel. Without `job` this is the original foreground export on the shared FX renderer.
async function fxVideoExportSmall(it,job){
  const S=job?job.settings:_fxVideoReadExportSettings(),R=job?job.R:FX;
  const isCancelled=()=>job?job.cancelled:fxExportCancel;
  const P=job?job.P:getFXParams(it.adjustOverride||undefined);
  if(!videoSupported()){toast('Video export needs a browser with WebCodecs support',false);return;}
  const MB=await getMediabunny();
  // Streaming (V3): desktop only, via the native stream_open/write/close commands (see
  // desktop-native.js's chromasmithMakeVideoStreamTarget) — writes land on disk as they're
  // encoded instead of accumulating in one ArrayBuffer, so the size/duration caps below are a
  // BufferTarget-only limitation and lift entirely when streaming is available. Falls back to
  // the capped in-memory BufferTarget on the browser/Pages build, unchanged from V2.
  const canStream=typeof window.chromasmithMakeVideoStreamTarget==='function';
  const resSel=S.res;
  const resCap=resSel==='source'?Infinity:parseInt(resSel,10);
  const CAP_LONG_EDGE=Math.min(canStream?Infinity:1080,resCap),CAP_DURATION_S=canStream?Infinity:30;
  const srcW=it.img.width,srcH=it.img.height; // RAW sample dimensions — geometry (below) may change what's actually graded
  // Geometry (A7): crop/rotate/flip/straighten, via the SAME applyGeomTo pipeline stills use
  // (see geomCanvas) — the export loop used to bypass it entirely, silently ignoring the Crop
  // tool for video. Constant across the whole clip, so run it once on a throwaway canvas just to
  // learn the post-geometry dimensions; the real per-frame transform happens in the loop below.
  const hasGeom=!!(it.geom&&(it.geom.rot||it.geom.flipH||it.geom.flipV||it.geom.angle||it.geom.crop));
  let geomW=srcW,geomH=srcH;
  if(hasGeom){
    const probe=document.createElement('canvas');probe.width=srcW;probe.height=srcH;
    const probed=applyGeomTo(probe,it.geom);
    geomW=probed.width;geomH=probed.height;
  }
  const scale=Math.min(1,CAP_LONG_EDGE/Math.max(geomW,geomH));
  // GPU geometry: the lut pass applies crop/rotate/flip/straighten as a source-uv transform (FXR.geomUvXf reproduces applyGeomTo), so the
  // frame is never drawn through a 2D canvas per frame (~120 ms/frame in WKWebView) and native decode stays available. Lens/NR/deconv
  // run on the raw source texture before the lut pass, so those clips keep the 2D-canvas geometry.
  const srcGeo=hasGeom&&!FXR.srcStagesOn(P)&&typeof FXR.geomUvXf==='function'?FXR.geomUvXf(it.geom,srcW,srcH):null;
  if(srcGeo&&(srcGeo.w!==geomW||srcGeo.h!==geomH))throw new Error('video geometry size mismatch '+srcGeo.w+'x'+srcGeo.h+' vs '+geomW+'x'+geomH);
  // Even dimensions: a hard H.264/HEVC requirement (4:2:0 chroma subsampling needs whole chroma blocks).
  const outW=Math.max(2,Math.round(geomW*scale/2)*2),outH=Math.max(2,Math.round(geomH*scale/2)*2);
  const srcFps=it.fps||30;
  const fpsSel=S.fps;
  // Frame-rate decimation only — never interpolates up past the source's own rate.
  const fps=fpsSel==='source'?srcFps:Math.min(srcFps,parseInt(fpsSel,10));
  // Trim (V4): export only [trimIn,trimOut], with output timestamps REBASED to start at 0 — same
  // technique the audio pass already uses for negative AAC priming timestamps below. Frame
  // indices below are on the CLIP's own (srcFps) grid; sampling itself is time-based (see the
  // loop), which is what makes fps decimation just a different time step over the same window.
  const trimF0=Math.max(0,Math.min(it.trimInFrame||0,it.frameCount-1));
  const trimF1=Math.max(trimF0,Math.min(it.trimOutFrame!=null?it.trimOutFrame:it.frameCount-1,it.frameCount-1));
  const trimStartS=trimF0/srcFps,trimDurationS=(trimF1-trimF0+1)/srcFps;
  const outFrameCount=Math.max(1,Math.round(trimDurationS*fps));
  const totalFrames=Math.min(outFrameCount,Math.round(CAP_DURATION_S*fps)||outFrameCount);
  if(totalFrames<outFrameCount)log(`Export capped to the first ${CAP_DURATION_S}s of the ${trimDurationS.toFixed(1)}s trimmed range (browser export limit — the desktop app removes this cap).`,'warn');
  if(scale<1)log(`Export capped to ${outW}×${outH} (browser export limit — ${geomW}×${geomH} source; the desktop app removes this cap).`,'warn');

  // Quality (A6): bitrate scales off the SAME 20Mbps/1080p30 reference the export always used
  // (so "High" at 1080p30 is byte-for-byte the same setting as before this control existed),
  // adjusted for actual output area and frame rate, then multiplied by the quality tier. Film
  // grain is pathological for H.264/HEVC at normal bitrates (it's exactly the high-frequency
  // detail a DCT discards first) — 20 Mbps at 1080p30 is roughly 2x a typical default.
  const qualitySel=S.quality;
  const qualityMult={draft:0.3,standard:0.6,high:1.0,max:1.8}[qualitySel]||1.0;
  const BITRATE=Math.round(20_000_000*(outW*outH)/(1920*1080)*(fps/30)*qualityMult);
  const codecSel=S.codec;
  // HEVC falls back to AVC automatically: pass both, in preference order, to the same
  // "first the browser can actually encode" probe the codec-detection already used.
  const codec=await MB.getFirstEncodableVideoCodec(codecSel==='hevc'?['hevc','avc']:['avc'],{width:outW,height:outH,bitrate:BITRATE});
  if(!codec){toast('No supported video encoder found in this browser',false);return;}
  if(codecSel==='hevc'&&codec!=='hevc')log('HEVC isn\'t encodable in this browser — falling back to H.264.','info');

  // A queued job reports only through the activity indicator (its own row); the export panel's bar belongs to the foreground export.
  const btn=job?null:document.getElementById('btn-fx-export');if(btn)btn.disabled=true;
  if(!job)fxExportCancel=false;
  const cancelBtn=job?null:document.getElementById('btn-fx-cancel'),progBox=job?null:document.getElementById('fx-export-prog'),
    progBar=job?null:document.getElementById('fx-export-prog-bar'),progTxt=job?null:document.getElementById('fx-export-prog-txt');
  if(cancelBtn)cancelBtn.style.display='';
  if(progBox)progBox.style.display='block';
  const setProg=(frac,label)=>{if(progBar)progBar.style.width=Math.round(frac*100)+'%';if(progTxt)progTxt.textContent=label;
    if(job){if(typeof window.libActivityJob==='function')window.libActivityJob('export',{jobId:job.id,label:'Export: '+job.name,done:Math.round(frac*100),total:100,current:label,cancelFn:()=>{job.cancelled=true;}});return;}
    // N3.2: same shared-activity mirror exportFX's setProg does — see that comment.
    if(typeof window.libActivityJob==='function')window.libActivityJob('export',{label:'Exporting video',done:Math.round(frac*100),total:100,current:label,cancelFn:()=>{fxExportCancel=true;}});};

  // Borders + canvas matte (A7): sizes are constant for the whole clip (percentage-of-width
  // border thickness computed off the fixed graded size, matte aspect ratio likewise fixed), so
  // compute them ONCE and pre-allocate every canvas the per-frame loop needs — mirrors the
  // "allocate-only-when-used" treatment exportFX gives stills.
  const{b1t,b2t}=borderLayerSizes(P,outW);
  await filmEdgeReady(P);
  const borderedW=outW+2*(b1t+b2t),borderedH=outH+2*(b1t+b2t);
  // Film frame sits between the borders and the matte, exactly as it does for stills. Its size is
  // as invariant across the clip as the borders are, so it folds into this same precompute rather
  // than being called per frame.
  const frameSz=filmFrameOutSize(borderedW,borderedH,P.filmFrame);
  const hasFrame=frameSz.h!==borderedH||frameSz.w!==borderedW||
    !!(P.filmFrame&&P.filmFrame.style&&P.filmFrame.style!=='none');
  const framedW=frameSz.w,framedH=frameSz.h;
  const hasMatte=!!(P.canvas&&P.canvas.enabled&&P.canvas.ar);
  let finalW=framedW,finalH=framedH;
  if(hasMatte){
    const ar=P.canvas.ar;
    const mw=framedW/framedH>ar?framedW:framedH*ar,mh=framedW/framedH>ar?framedW/ar:framedH;
    finalW=Math.max(2,Math.round(mw/2)*2);finalH=Math.max(2,Math.round(mh/2)*2);
  }else{finalW=Math.max(2,Math.round(framedW/2)*2);finalH=Math.max(2,Math.round(framedH/2)*2);}
  const composeDims={gradedW:outW,gradedH:outH,b1t,b2t,borderedW,borderedH,
                     framedW,framedH,hasFrame,filmFrame:P.filmFrame,finalW,finalH,hasMatte,borderSeed:borderSeed(it,P)};

  const borderedCanvas=bordersAny(P,b1t,b2t)?Object.assign(document.createElement('canvas'),{width:borderedW,height:borderedH}):null;
  const finalCanvas=hasMatte?Object.assign(document.createElement('canvas'),{width:finalW,height:finalH}):null;
  const framedCanvas=hasFrame?Object.assign(document.createElement('canvas'),{width:framedW,height:framedH}):null;
  // compCanvas is the ONE canvas object bound to CanvasSource below — mediabunny reads whatever
  // is currently drawn on it at add() time, so every frame must end by drawing INTO this same
  // object (fades need an off-canvas source to fade FROM, hence the two-stage draw below).
  const compCanvas=document.createElement('canvas');compCanvas.width=finalW;compCanvas.height=finalH;
  const compCtx=compCanvas.getContext('2d');
  // Without geometry the grade renders at outW×outH anyway, so decode straight into a canvas of
  // that size: uploading a full 3840×2160 canvas to the GL texture cost ~243 ms/frame in WKWebView
  // (vs ~20 ms at 1080p); the draw() downscale is GPU-side and filtered.
  const fW=(!hasGeom&&scale<1)?outW:(srcGeo&&scale<1?Math.max(2,Math.round(srcW*scale)):srcW),fH=(!hasGeom&&scale<1)?outH:(srcGeo&&scale<1?Math.max(2,Math.round(srcH*scale)):srcH);
  const frameCanvas=document.createElement('canvas');frameCanvas.width=fW;frameCanvas.height=fH;
  const frameCtx=frameCanvas.getContext('2d');
  const fadeInS=S.fadeIn,fadeOutS=S.fadeOut;
  const outDurationS=totalFrames/fps;
  const fname=`${it.name}_graded.mp4`;
  let output=null,cancelled=false,streamTarget=null,videoExportFailed=false;
  try{
    const target=canStream?(streamTarget=await window.chromasmithMakeVideoStreamTarget(MB,fname)):new MB.BufferTarget();
    output=new MB.Output({format:new MB.Mp4OutputFormat(),target});
    // Prefer the hardware encoder (VideoToolbox/MediaFoundation); if the browser reports that config unsupported, request it plainly.
    let hwOK=false;try{hwOK=await MB.canEncodeVideo(codec,{width:finalW,height:finalH,bitrate:BITRATE,hardwareAcceleration:'prefer-hardware'});}catch(e){}
    // The encoder reads straight from whichever canvas already holds the finished frame (the
    // renderer's own canvas, or the border/frame/matte canvas) when nothing is drawn on top of it
    // afterwards — saves a full-frame copy into compCanvas per frame. Fades and the watermark still
    // need compCanvas, and so does an odd-sized composite (the encoder needs even dimensions).
    const wmOn=S.wmOn;
    const lastStage=finalCanvas||framedCanvas||borderedCanvas||R.cv;
    const encSrc=(fadeInS>0||fadeOutS>0||wmOn||lastStage.width!==finalW||lastStage.height!==finalH)?compCanvas:lastStage;
    const videoSource=new MB.CanvasSource(encSrc,hwOK?{codec,bitrate:BITRATE,hardwareAcceleration:'prefer-hardware'}:{codec,bitrate:BITRATE});
    output.addVideoTrack(videoSource,{frameRate:fps});
    // Audio passthrough (V4): re-mux the ORIGINAL encoded packets unchanged — no decode, no
    // re-encode, so there's no quality loss and no AudioEncoder dependency (which also sidesteps
    // Safari only gaining AudioEncoder in Safari 26). AAC only for now — MP4's universal audio
    // codec; PCM-in-MOV (some camera apps) is a real case but gets a clean "video only" export
    // rather than a silent transcode path, matching the plan's explicit non-goal here. Mute (A5)
    // simply skips adding the track — no re-encode needed either way.
    let audioSource=null,audioCodec=null;
    if(it._mbAudioTrack&&!S.muted){
      audioCodec=await it._mbAudioTrack.getCodec().catch(()=>null);
      if(audioCodec==='aac'){
        audioSource=new MB.EncodedAudioPacketSource('aac');
        output.addAudioTrack(audioSource);
      }else if(audioCodec){
        log(`Audio codec "${audioCodec}" isn't supported for passthrough — exporting video only.`,'warn');
      }
    }
    await output.start();

    // ONE sequential decode over the trim window (like playback's _fxPlayAdvance), NOT a fresh
    // samples(t) seek per output frame: a per-frame seek restarts decoding at the preceding
    // keyframe every time (150-1500 ms/frame on 4K H.264 in WKWebView = ~2.5 min for 5 s) and its
    // generator closed the yielded sample at end of stream ("VideoSample is closed").
    // pickFrame draws the latest sample due at time t into frameCanvas and holds it (the canvas
    // keeps the pixels) when t asks for the same/earlier sample, so fps decimation and a short tail work.
    // Desktop (macOS): frames come from the native media engine already decoded AND scaled to the
    // export size (videodecode.rs) — the WebView path's canvas draw + upload cost ~120 ms/frame in
    // WKWebView, a raw buffer uploads in ~4 ms. SDR clips only; crop/rotate/straighten ride the GPU (srcGeo) unless lens/NR/deconv
    // force the 2D-canvas geometry pass, which needs the WebCodecs frame; anything that fails to open falls back to WebCodecs.
    let nat=null;
    const natInvoke=window.__TAURI__&&window.__TAURI__.core&&window.__TAURI__.core.invoke;
    if(natInvoke&&it.path&&(!hasGeom||srcGeo)&&(!it.isHdr||(it.needsHlg&&window.__csNativeHlg))&&!window.__csNoNativeVideoDecode){
      const rot=((it.rotation||0)%360+360)%360,swap=rot===90||rot===270;
      try{
        const id=await natInvoke('video_dec_open',{path:it.path,startS:trimStartS,endS:trimStartS+trimDurationS,decodeW:swap?fH:fW,decodeH:swap?fW:fH,rotation:rot,tone709:window.__csNativeHlg==='a'});
        // A container whose timeline doesn't start at 0 would otherwise hold the first frame for
        // the whole export (pickFrame compares against trim-relative clip time): re-anchor if the
        // first timestamp is implausibly far from the in-point.
        let tsOff=null;
        const fetchNext=()=>natInvoke('video_dec_next',{id}).then(b=>{
          if(!b||!b.byteLength)return null;
          const dv=new DataView(b);const w=dv.getUint32(8,true),h=dv.getUint32(12,true);
          let ts=dv.getFloat64(0,true);
          if(tsOff===null)tsOff=Math.abs(ts-trimStartS)>1?trimStartS-ts:0;
          return{timestamp:ts+tsOff,w,h,data:new Uint8Array(b,16,w*h*4),close(){}};
        });
        let inflight=fetchNext();
        nat={id,next:async()=>{const r=await inflight;inflight=r?fetchNext():Promise.resolve(null);return r;}};
      }catch(e){log('Native video decode unavailable for this clip — using the browser decoder: '+((e&&e.message)||e),'info');nat=null;}
    }
    let natPx=null;
    const sIter=nat?{next:async()=>{const v=await nat.next();return v?{done:false,value:v}:{done:true};},return:async()=>{try{await natInvoke('video_dec_close',{id:nat.id});}catch(e){}}}
      :it._mbSampleSink.samples(trimStartS)[Symbol.asyncIterator]();
    let sAhead=null,sDone=false,haveFrame=false;
    const sEps=0.5/srcFps;
    const pickFrame=async(t)=>{
      let best=null;
      for(;;){
        if(!sAhead&&!sDone){const r=await sIter.next();if(r.done)sDone=true;else sAhead=r.value;}
        if(!sAhead)break;
        if(sAhead.timestamp<=t+sEps||(!best&&!haveFrame)){if(best)best.close();best=sAhead;sAhead=null;}
        else break;
      }
      if(best){
        if(nat){natPx=best;}
        else{
          frameCtx.clearRect(0,0,fW,fH);
          best.draw(frameCtx,0,0,fW,fH);
        }
        best.close();haveFrame=true;
      }
      return haveFrame;
    };
    // VIDEO_DIAG: per-stage wall time across the clip, written to the desktop log at the end.
    // window.__csVideoDiagSync=true adds a 1px readPixels after render so the GPU grade wait shows as
    // "gpuwait" instead of being absorbed into compose (off by default: it serialises the pipeline).
    const vSync=!!window.__csVideoDiagSync,vPx=new Uint8Array(4);
    const vT={pick:0,upload:0,render:0,blit:0,gpuwait:0,compose:0,encode:0},vT0=performance.now();let vTa=vT0;
    const vLap=k=>{const n=performance.now();vT[k]+=n-vTa;vTa=n;};
    let nextPick=null;
    try{
    for(let f=0;f<totalFrames;f++){
      if(isCancelled()){cancelled=true;break;}
      vTa=performance.now();
      const outTimeS=f/fps; // rebased output timeline — 0 at trim-in
      const srcTimeS=trimStartS+outTimeS; // time on the CLIP's own timeline — drives both sampling and the grain seed below
      // The frame for f was requested while the GPU graded f-1 (see below).
      const have=await (nextPick||pickFrame(srcTimeS));nextPick=null;
      if(!have){if(f+1<totalFrames)nextPick=pickFrame(trimStartS+(f+1)/fps);continue;}
      vLap('pick');
      if(nat)R.setVideoFrame(natPx.data,natPx.w,natPx.h,false);
      else{
        const geomFrame=hasGeom&&!srcGeo?applyGeomTo(frameCanvas,it.geom):frameCanvas;
        R.setVideoFrame(geomFrame,geomFrame.width,geomFrame.height);
      }
      vLap('upload');
      const srcFrameApprox=Math.round(srcTimeS*srcFps); // for the grain seed only — sampling itself is time-based, see above
      const seed=(typeof fxVideoFrameSeed==='function')?fxVideoFrameSeed({...it,curFrame:srcFrameApprox}):undefined;
      R.render(P,outW,outH,{glowScale:1,seed,hdrIntermediate:true,dither:true,srcGeo});
      vLap('render');
      // Fetch the next frame now, while the GPU is still grading this one: its pixels only reach
      // the renderer's texture at the NEXT upload, after this frame has been composed and encoded.
      if(f+1<totalFrames)nextPick=pickFrame(trimStartS+(f+1)/fps);
      vLap('blit');
      if(vSync){try{R.gl.readPixels(0,0,1,1,R.gl.RGBA,R.gl.UNSIGNED_BYTE,vPx);}catch(_){}vLap('gpuwait');}
      // Compose straight from the renderer's canvas (outW×outH, preserveDrawingBuffer): the old
      // intermediate copy into a 2D "grade" canvas was a whole extra WebGL->2D readback per frame
      // before borders/matte/encode copied it again.
      const composed=_videoComposeBorderMatte(R.cv,P,composeDims,borderedCanvas,finalCanvas,framedCanvas);
      // Fade in/out (B5): picture only — passthrough audio can't be faded without a decode/
      // re-encode pass (out of scope, see the plan's non-goals). Skip the extra full-frame copy
      // entirely when neither fade is configured (the common case).
      let alpha=1;
      if(fadeInS>0&&outTimeS<fadeInS)alpha=Math.min(alpha,outTimeS/fadeInS);
      if(fadeOutS>0&&outTimeS>outDurationS-fadeOutS)alpha=Math.min(alpha,Math.max(0,(outDurationS-outTimeS)/fadeOutS));
      if(alpha<1){
        compCtx.fillStyle='#000';compCtx.fillRect(0,0,finalW,finalH);
        compCtx.globalAlpha=alpha;compCtx.drawImage(composed,0,0);compCtx.globalAlpha=1;
      }else if(composed!==encSrc){
        compCtx.clearRect(0,0,finalW,finalH);compCtx.drawImage(composed,0,0);
      }
      if(wmOn&&typeof applyWatermark==='function')applyWatermark(compCanvas,{text:S.wmText,opacity:S.wmOpacity});
      vLap('compose');
      await videoSource.add(outTimeS,1/fps); // awaiting respects encoder/writer backpressure
      vLap('encode');
      setProg((f+1)/totalFrames,`Encoding frame ${f+1}/${totalFrames}…`);
    }
    }finally{
      try{const n=Math.max(1,totalFrames),ms=Math.round(performance.now()-vT0),per=Object.entries(vT).map(([k,v])=>`${k}=${(v/n).toFixed(1)}`).join(' ');
        const m=`VIDEO_DIAG native=${nat?1:0} frames=${totalFrames} src=${srcW}x${srcH} decodeTo=${fW}x${fH} out=${finalW}x${finalH} codec=${codec} hw=${hwOK?1:0} stream=${streamTarget?1:0} loop_ms=${ms} per_frame_ms{${per}}`;
        console.log(m);window.__TAURI__?.log?.info?.(m);}catch(_){}
      if(nextPick)try{await nextPick;}catch(e){} // a cancel can leave one request in flight
      if(sAhead)try{sAhead.close();}catch(e){}
      try{await sIter.return();}catch(e){}
    }
    // Audio pass: a separate loop AFTER video (mediabunny muxes tracks correctly regardless of
    // add() call interleaving) — copies encoded packets straight through, windowed to the
    // TRIMMED range and rebased to start at 0, same as the video timestamps above, so a trimmed
    // export's audio and picture stay in sync.
    if(audioSource&&!cancelled){
      const audioMinT=trimStartS,audioMaxT=trimStartS+outDurationS;
      const pktSink=new MB.EncodedPacketSink(it._mbAudioTrack);
      const decoderConfig=await it._mbAudioTrack.getDecoderConfig().catch(()=>null);
      // ⚠️ Real AAC streams routinely start at a NEGATIVE timestamp (encoder priming/pre-roll
      // samples) — verified on a real iPhone clip: "Timestamps must be non-negative (got
      // -0.044s)" on the very first packet. The standard remux fix (same one ffmpeg's
      // `-avoid_negative_ts make_zero` does) is to shift the WHOLE stream so it starts at exactly
      // 0, matching video's own timeline start — not clamp each packet independently, which would
      // collapse several leading packets onto the same timestamp and confuse the muxer. When
      // trimmed, the shift is audioMinT (plus any negative first-packet offset) rather than 0, so
      // the kept window rebases the same way the video loop above does.
      const firstPkt=await pktSink.getFirstPacket().catch(()=>null);
      const negOffset=firstPkt&&firstPkt.timestamp<0?firstPkt.timestamp:0;
      const tsOffset=audioMinT+negOffset;
      let first=true;
      // Include the packet straddling the in-point rather than dropping it (the standard NLE
      // convention — MLT/ffmpeg -ss included-packet behaviour) so trimmed audio is never short.
      let includeFromHere=false;
      for await(const pkt of pktSink.packets()){
        if(isCancelled()){cancelled=true;break;}
        const pktEnd=pkt.timestamp+(pkt.duration||0);
        if(!includeFromHere){
          if(pktEnd<=audioMinT)continue; // fully before the trim window — skip
          includeFromHere=true;
        }
        if(pkt.timestamp>=audioMaxT)break;
        const shifted=tsOffset!==0?pkt.clone({timestamp:Math.max(0,pkt.timestamp-tsOffset)}):pkt;
        await audioSource.add(shifted,first?{decoderConfig}:undefined);
        first=false;
      }
    }
    if(cancelled){
      await output.cancel();
      if(streamTarget)await window.chromasmithCloseVideoStream(streamTarget,false); // delete the .part file
      log('Video export cancelled','warn');
    }else{
      await output.finalize();
      if(streamTarget){
        const res=await window.chromasmithCloseVideoStream(streamTarget,true);
        log(`Saved to ${res.path}`,'ok');
      }else{
        await saveFile(output.target.buffer,fname,'video/mp4');
      }
      toast(job?job.name+' exported ✓':'Video exported ✓',true);
    }
  }catch(e){
    videoExportFailed=true;
    log('Video export error: '+(e&&e.message||e),'err');console.error(e);
    toast('Video export failed — see log',false);
    if(output)try{await output.cancel();}catch(e2){}
    if(streamTarget)try{await window.chromasmithCloseVideoStream(streamTarget,false);}catch(e2){}
  }finally{
    if(btn)btn.disabled=false;
    if(cancelBtn)cancelBtn.style.display='none';
    if(progBox)progBox.style.display='none';
    const wasCancelled=cancelled||isCancelled();
    if(job){
      job.result={cancelled:wasCancelled,failed:videoExportFailed};
      if(typeof window.libActivityJobDone==='function')window.libActivityJobDone('export',{jobId:job.id,label:'Export: '+job.name,outcome:wasCancelled?'cancelled':videoExportFailed?'failed':'completed',failedCount:videoExportFailed?1:0});
      return; // the editor was never driven by this job — nothing to restore
    }
    window.__csLastVideoExport={cancelled:wasCancelled,failed:videoExportFailed}; // read by the Library's multi-video export
    fxExportCancel=false;
    if(typeof window.libActivityJobDone==='function')window.libActivityJobDone('export',{label:'Exporting video',outcome:wasCancelled?'cancelled':videoExportFailed?'failed':'completed',failedCount:videoExportFailed?1:0});
    // The export loop drove FX with EXPORT-resolution frames — restore the live preview to
    // whichever frame the transport bar is actually showing, same as exportFX's own final
    // preview-refresh call (kept separately try/caught there for the same reason: a failure
    // here must never be confused with a real export failure).
    try{updateWork();renderPreview();}catch(e3){}
  }
}
