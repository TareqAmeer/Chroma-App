// ── Native <video> playback (hardware decode) ─────────────────────────────────────────────────────
// The JS decode path (mediabunny/WebCodecs -> 2D canvas -> texture) costs ~150-400 ms per 4K frame on the Intel
// Mac (decode alone 4.7 fps on 4K HEVC 10-bit), so no clock trick could reach the clip's frame rate. A hidden
// <video> plays the clip through the platform decoder (VideoToolbox on macOS) at real time WITH its own audio
// (A/V sync comes from the media element, not from our code); requestVideoFrameCallback hands us each frame the
// compositor actually presents, which we upload straight into the GL texture (FX.setVideoElement, ~15 ms) and
// grade. If the grade can't keep up, rVFC simply skips frames: playback stays at real speed and drops frames
// (never slow motion). Desktop shell only (colour of the element upload verified on WKWebView only);
// HDR/HLG clips off macOS and compare/split/loupe keep the JS path (geometry rides the GPU). On pause the exact frame is
// re-presented through the normal full-quality seek path, so a paused frame is unchanged by this feature.
let _fxVe=null,_fxVeGen=0,_fxVeItem=null; // _fxVe = the active run {it,v,gen,...}; _fxVeItem = clip that owns a hidden element
function _fxVeEligible(it){
  if(!window.__TAURI__&&!window.__fxVeForce)return false;
  if(!it||it.kind!=='video'||!it.videoFile||it._veFail)return false;
  // HLG: WKWebView relabels the element's pixels exactly like it does a WebCodecs VideoFrame (no conversion), so the lut pass's
  // hlg2rec709 applies unchanged - measured equal to the canvas path on an iPhone HLG clip (mean RGB within 1.5/255). Other engines (WebView2)
  // convert HLG themselves, so HDR clips stay on the JS path there.
  if((it.isHdr||it.needsHlg)&&!/Mac/.test(navigator.platform||''))return false;
  if(typeof HTMLVideoElement==='undefined'||typeof HTMLVideoElement.prototype.requestVideoFrameCallback!=='function')return false;
  const g=it.geom||defGeom();
  // healOps() leaves an EMPTY array on the item as soon as the Retouch panel syncs, so test for actual spots (measured live: with `[]` this
  // was always false and every clip played on the 0.2-6 fps JS path).
  if((it.heal&&it.heal.length)||(it.inpaint||[]).some(p=>p.enabled!==false))return false;
  // Geometry (crop/rotate/flip/straighten) rides the GPU as a source-uv transform (FXR.geomUvXf, tapped into FX.render below); only the
  // stages that run on the raw source (lens/NR/deconv) can't take it.
  if((g.crop||g.rot||g.flipH||g.flipV||g.angle)&&(typeof FXR.geomUvXf!=='function'||FXR.srcStagesOn(getFXParams(it.adjustOverride||undefined))))return false;
  if(fxCompare||fxSplit||fxComparePreviousSnapshot!==null||fxLoupe||cropMode)return false;
  return true;
}
// Creates (once per clip) the hidden element over a blob URL of the clip's File; e.ok is null while loading.
function _fxVeEnsure(it){
  if(it._ve)return it._ve;
  const v=document.createElement('video');
  v.muted=true;v.playsInline=true;v.preload='auto';v.tabIndex=-1;v.setAttribute('aria-hidden','true');
  v.style.cssText='position:fixed;left:0;top:0;width:2px;height:2px;opacity:0.01;pointer-events:none;z-index:-1';
  const url=URL.createObjectURL(it.videoFile);
  const e={v,url,ok:null,ready:null};
  e.ready=new Promise(res=>{
    const tm=setTimeout(()=>done(false),8000);
    const done=ok=>{clearTimeout(tm);v.onloadeddata=v.onerror=null;e.ok=ok;res(ok);};
    v.onloadeddata=()=>done(v.videoWidth>0);v.onerror=()=>done(false);
  });
  document.body.appendChild(v);v.src=url;
  it._ve=e;
  if(_fxVeItem&&_fxVeItem!==it)_fxVeDrop(_fxVeItem);
  _fxVeItem=it;
  return e;
}
function _fxVeDrop(it){
  const e=it&&it._ve;if(!e)return;
  it._ve=null;if(_fxVeItem===it)_fxVeItem=null;
  try{e.v.pause();}catch(_){}
  e.v.onloadeddata=e.v.onerror=e.v.onended=null;e.v.removeAttribute('src');try{e.v.load();}catch(_){}
  e.v.remove();URL.revokeObjectURL(e.url);
}
function _fxVeStop(){
  const r=_fxVe;_fxVe=null;
  if(r){if(r.ownRender)FX.render=r.origRender;else delete FX.render;clearTimeout(r.wd);r.v.onended=null;r.v.onseeked=null;try{r.v.pause();}catch(_){}}
  return r;
}
const _fxVePx=new Uint8Array(4),_FX_VE_SCALES=[1,0.85,0.7,0.6,0.5,0.42,0.35,0.3];
// Adaptive render size while playing (the same idea as the scrub draft): GPU cost of the grade is ~proportional to
// pixels (measured 70 ms at 1808x1018 with a look+grain+bloom, ~20 ms at half the edge), so if one frame's GPU time
// would eat the frame budget, step the backing store down; step back up when there is headroom. Pausing restores
// full size through the normal seek path. Target = 80% of the frame period (the probe includes the video upload the GPU still owes).
function _fxVeAdapt(run,ms,fps,dt){
  const target=0.8*1000/fps;let i=_FX_VE_SCALES.indexOf(run.scale);if(i<0)i=0;
  run.gpuMs=run.gpuMs?run.gpuMs*0.5+ms*0.5:ms;
  const cur=_FX_VE_SCALES[i];
  if(run.gpuMs>target&&i<_FX_VE_SCALES.length-1){ // jump straight to the step that should fit (cost ~ scale^2)
    const want=cur*Math.sqrt(target/run.gpuMs);
    while(i<_FX_VE_SCALES.length-1&&_FX_VE_SCALES[i]>want)i++;
  }else if(dt>1.12*1000/fps&&i<_FX_VE_SCALES.length-1)i++; // GPU probe looks fine but frames still arrive late (upload/decode share the GPU): measured pace wins
  else if(i>0&&dt<1.06*1000/fps&&run.gpuMs*Math.pow(_FX_VE_SCALES[i-1]/cur,2)<0.8*target)i--;
  if(_FX_VE_SCALES[i]!==run.scale){run.scale=_FX_VE_SCALES[i];run.it._veScale=run.scale;run.gpuMs=0;}
  window.__fxVeStats={scale:run.scale,gpuMs:ms,fps:fps};
}
function _fxVeStart(it){
  // The preview-proxy transcode (WebCodecs encode) saturates the GPU/CPU and starved playback to zero frames for its whole duration
  // (measured live, 4K HEVC: no frame for 24 s, build 11% after 28 s); the element path never reads the proxy. Drop the build now,
  // fxVideoPause re-offers it once playback stops.
  if(_fxProxyJob&&_fxProxyJob.it===it){fxVideoProxyCancel();it._pvTried=false;}
  const e=it._ve,v=e.v,fps=it.fps||30,maxFrame=it.frameCount-1;
  const loopIn=it.trimInFrame||0,loopOut=it.trimOutFrame!=null?Math.min(it.trimOutFrame,maxFrame):maxFrame;
  const scrub=document.getElementById('vid-scrub');
  let f0=+scrub.value||0;if(f0>=loopOut||f0<loopIn)f0=loopIn;
  // Logical render size = what the JS path's source canvas would be (proxy dims at the chosen preview quality).
  const d=fxVideoProxyDims(it);
  const lw=d?d.w:it.img.width,lh=d?d.h:it.img.height;
  if(d){if(!it._pvImg||it._pvImg.width!==d.w||it._pvImg.height!==d.h){it._pvImg=document.createElement('canvas');it._pvImg.width=d.w;it._pvImg.height=d.h;}it._imgStale=true;}
  else{it._pvImg=null;it._imgStale=false;}
  updateWork(); // fxWork = a canvas of the logical size; its pixels are never read while the element supplies the texture
  _fxSeekGen++;_fxSeekQueued=null; // an exact-frame seek still decoding from the last pause must not paint over the live texture
  const run={it,v,gen:++_fxVeGen,n:0,fr:0,scale:it._veScale||1,gpuMs:0,times:[],lw,lh,loopIn,loopOut,seeking:true};
  _fxVe=run;_fxPlayRAF=-1; // sentinel: "playing" for the rest of the transport code (it only tests truthiness / cancels a RAF id)
  const btn=document.getElementById('btn-vid-play');if(btn)btn.innerHTML=icon('pause',18);
  v.muted=fxVideoMuted||!it._mbAudioTrack;
  const wrap=()=>{ // loop-in / end of clip: restart inside the trim window, or stop on the last frame
    if(_fxVe!==run)return;
    if(fxVideoLoop&&loopOut>loopIn){run.seeking=true;v.currentTime=(loopIn+0.25)/fps;if(v.paused)v.play().catch(()=>{});}
    else{it.curFrame=Math.min(loopOut,it.curFrame||0);fxVideoPause();}
  };
  // Tap FX.render for the duration of the run: remembers the arguments of the latest real preview render (see the lean frame below).
  run.ownRender=Object.prototype.hasOwnProperty.call(FX,'render');run.origRender=FX.render;
  FX.render=function(P,w,h,o){const sg=FXR.geomUvXf(it.geom,lw,lh),a=[P,w,h,sg?{...o,srcGeo:sg}:o];run.last=a;return run.origRender.apply(this,a);}; // sg: the clip's geometry as a source-uv transform (also on every re-issue, via a[3])
  v.onseeked=()=>{run.seeking=false;};
  v.onended=wrap;
  const cb=(now,md)=>{
    if(_fxVe!==run)return;
    v.requestVideoFrameCallback(cb); // re-arm first: a throw below must not end playback silently
    run.n++;it._veStrikes=0;it._veRetried=false;
    if(run.seeking)return;
    const fi=Math.max(0,Math.round(md.mediaTime*fps));
    if(fi>loopOut){wrap();return;}
    FX.setVideoElement(v,lw,lh);
    it.curFrame=fi;it._shownFrame=fi; // fxVideoFrameSeed reads curFrame: grain follows the frame on screen
    // Lean frame: renderPreview's JS (sizing, DOM text, borders, overlays) costs ~14 ms of main thread per call and none of it
    // changes between frames. The first frame (and any frame after the user touched the recipe, which re-enters renderPreview
    // and refreshes run.last through the FX.render tap below) goes through it; the rest re-issue the SAME FX.render call
    // with the new frame's grain seed (0.5 ms). Scopes need renderPreview's readbacks, so they keep the full path.
    if(run.last&&!fxHistOn&&!fxPeakOn){
      const a=run.last,sd=fxVideoFrameSeed(it),k=run.scale;
      const rw=k<1?Math.max(2,Math.round(a[1]*k)):a[1],rh=k<1?Math.max(2,Math.round(a[2]*k)):a[2];
      const probe=(run.fr++%12)===3,t0=probe?performance.now():0;
      run.origRender.call(FX,a[0],rw,rh,sd!=null?{...a[3],seed:sd}:a[3]); // origRender, not the tap: run.last must keep the FULL-size args
      if(probe){ // GPU time is invisible to JS timers (calls return at once): a 1-px readback waits for the queue
        FX.gl.readPixels(0,0,1,1,FX.gl.RGBA,FX.gl.UNSIGNED_BYTE,_fxVePx);
        const tt=run.times,dt=tt.length>11?(tt[tt.length-1]-tt[tt.length-12])/11:0; // mean frame interval over the last 12 presented frames
        _fxVeAdapt(run,performance.now()-t0,fps,dt);
      }
    }else{renderPreview();run.fr=0;}
    scrub.value=fi;
    document.getElementById('vid-time').textContent=fxVideoTimeLabel(fi,fps);
    run.times.push(now);if(run.times.length>30)run.times.shift();
    if(run.times.length>1){
      const dt=(run.times[run.times.length-1]-run.times[0])/(run.times.length-1);
      const ro=document.getElementById('vid-fps-readout');if(ro&&dt>0)ro.textContent=(1000/dt).toFixed(1)+' fps';
    }
  };
  v.requestVideoFrameCallback(cb);
  v.currentTime=(f0+0.25)/fps; // half-open frame slot: lands on frame f0 whatever the timestamp rounding
  v.play().catch(()=>{ // refused / undecodable: this clip permanently falls back to the JS path
    if(_fxVe!==run)return;
    _fxVeStop();it._veFail=true;_fxPlayRAF=null;fxVideoPlayToggle();
  });
  // Watchdog: started but no frame callback yet. (a) the element is advancing: the callback may just be queued behind a blocked
  // main thread (the first render of a heavy look compiles shaders for seconds) - wait once. (b) still none: this element's
  // rVFC is dead (seen in WKWebView after play/pause cycles) - replace the element and start again, once. (c) otherwise a
  // strike; two in a row = this clip stays on the JS path.
  let waited=false;
  const chk=()=>{
    if(_fxVe!==run||run.n>0)return;
    if(!waited&&!v.paused&&v.currentTime>run.t0+0.5){waited=true;run.wd=setTimeout(chk,3000);return;}
    _fxVeStop();_fxPlayRAF=null;
    if(!it._veRetried){it._veRetried=true;_fxVeDrop(it);fxVideoPlayToggle();return;}
    it._veStrikes=(it._veStrikes||0)+1;if(it._veStrikes>=2)it._veFail=true;
    const was=it._veFail;it._veFail=true;fxVideoPlayToggle();it._veFail=was;
  };
  run.t0=(f0+0.25)/fps;
  run.wd=setTimeout(chk,4000);
}
// Playback yields background work: while a clip plays, the desktop shell is told every ~1 s that the foreground is busy
// (Rust holds a 3 s lease - background AI scans / sweeps / bulk thumbnails wait on it, interactive lanes ignore it).
// Pause/stop/clip switch send "false" (1.5 s tail on the Rust side); page hide stops the heartbeat and the lease expires on
// its own, so work can never stay paused.
let _fxFgTimer=null;
function _fxFgSend(b){try{if(window.__TAURI__&&window.__TAURI__.core)window.__TAURI__.core.invoke('set_foreground_busy',{busy:b}).catch(()=>{});}catch(_){}}
function _fxFgSync(){
  const playing=!!_fxPlayRAF&&!document.hidden;
  if(playing&&!_fxFgTimer){_fxFgSend(true);_fxFgTimer=setInterval(()=>{if(_fxPlayRAF&&!document.hidden)_fxFgSend(true);else _fxFgSync();},1000);}
  else if(!playing&&_fxFgTimer){clearInterval(_fxFgTimer);_fxFgTimer=null;_fxFgSend(false);}
}
document.addEventListener('visibilitychange',()=>{try{_fxFgSync();}catch(_){}});
window.addEventListener('pagehide',()=>{if(_fxFgTimer){clearInterval(_fxFgTimer);_fxFgTimer=null;}_fxFgSend(false);});
function fxVideoPlayToggle(){try{_fxVideoPlayToggle();}finally{try{_fxFgSync();}catch(_){}}}
function _fxVideoPlayToggle(){
  const it=curItem();if(!it||it.kind!=='video')return;
  if(_fxPlayRAF){fxVideoPause();return;}
  if(_fxVeEligible(it)){
    const e=_fxVeEnsure(it);
    if(e.ok===true){_fxVeStart(it);return;} // synchronous: play() must stay inside the click's user gesture (audio)
    if(e.ok===null){ // still loading the element: show "playing", start when it is ready
      const btn=document.getElementById('btn-vid-play');if(btn)btn.innerHTML=icon('pause',18);
      _fxPlayRAF=-1;const gen=_fxVeGen;
      e.ready.then(ok=>{
        if(_fxPlayRAF!==-1||_fxVe||_fxVeGen!==gen||curItem()!==it)return; // paused / switched meanwhile
        _fxPlayRAF=null;
        if(ok)_fxVeStart(it);else{it._veFail=true;_fxVeDrop(it);fxVideoPlayToggle();}
      });
      return;
    }
    it._veFail=true;_fxVeDrop(it); // load failed: JS path
  }
  const btn=document.getElementById('btn-vid-play');if(btn)btn.innerHTML=icon('pause',18);
  _fxPlayStartMs=performance.now();
  _fxPlayStartFrame=+document.getElementById('vid-scrub').value||0;
  _fxPlayFrameTimes=[];
  _fxPlayClose();
  _fxAudioStart(it,_fxPlayStartFrame/(it.fps||30));
  _fxPlayRAF=requestAnimationFrame(fxVideoPlayTick);
}
function fxVideoPause(){
  try{return _fxVideoPause();}finally{try{_fxFgSync();}catch(_){}}
}
function _fxVideoPause(){
  const ve=_fxVeStop();
  if(_fxPlayRAF&&_fxPlayRAF!==-1)cancelAnimationFrame(_fxPlayRAF);
  _fxPlayRAF=null;
  _fxPlayClose();
  _fxAudioStop();
  const btn=document.getElementById('btn-vid-play');if(btn)btn.innerHTML=icon('play',18);
  if(ve){
    // A played element is replaced, not reused: its frame callbacks were observed to stop for good after a few play/pause
    // cycles in WKWebView. A fresh one loads in ~0.2 s; preload it a moment later (not while the exact-frame decode runs).
    const it=ve.it;_fxVeDrop(it);
    setTimeout(()=>{if(curItem()===it&&!_fxVe&&!_fxPlayRAF)fxVideoProxyMaybe(it);},1500); // resume the build cancelled by playback (scrub/thumbnail benefit)
    setTimeout(()=>{if(curItem()===it&&!_fxVe&&_fxVeEligible(it))_fxVeEnsure(it);},600);
    if(curItem()===it&&it._mbSampleSink){it._shownFrame=-1;fxVideoSeekTo(it,it.curFrame||0);} // paused frame = the normal full-quality path
  }
}
async function fxVideoPlayTick(nowMs){
  const it=curItem();
  if(!it||it.kind!=='video'||!_fxPlayRAF){fxVideoPause();return;}
  // Prefer the audio clock once a source is actually running — see _fxAudioStart's comment.
  const elapsedS=_fxPlayAudioSrc?(fxAudioCtx().currentTime-_fxPlayAudioCtxStart):(nowMs-_fxPlayStartMs)/1000;
  let targetFrame=_fxPlayStartFrame+Math.round(elapsedS*(it.fps||30));
  const maxFrame=it.frameCount-1;
  // Loop within the trim window (or the whole clip when untrimmed) instead of always stopping
  // at the end — the V1 "stop" behaviour is now just fxVideoLoop=false.
  const loopIn=it.trimInFrame||0,loopOut=it.trimOutFrame!=null?Math.min(it.trimOutFrame,maxFrame):maxFrame;
  if(targetFrame>loopOut){
    if(fxVideoLoop&&loopOut>loopIn){
      targetFrame=loopIn;
      _fxPlayStartMs=nowMs;_fxPlayStartFrame=loopIn; // resync the wall-clock baseline to the loop-in point
      _fxAudioStart(it,loopIn/(it.fps||30));
      _fxPlayClose(); // reader restarts at loop-in
    }else{fxVideoPause();return;}
  }
  const scrub=document.getElementById('vid-scrub');
  if(+scrub.value!==targetFrame){
    // Present the newest frame that is due on the clock (sequential decode, see _fxPlayAdvance).
    // The RAF below only re-arms after this resolves, so a slow frame can never queue a backlog.
    const clockS=_fxPlayStartFrame/(it.fps||30)+elapsedS;
    let shown=-1;
    try{shown=await _fxPlayAdvance(it,clockS);}catch(e){console.error('playback decode failed',e);fxVideoPause();return;}
    if(!_fxPlayRAF||curItem()!==it)return;
    if(shown<0){_fxPlayRAF=requestAnimationFrame(fxVideoPlayTick);return;} // nothing new due yet
    scrub.value=shown;
    document.getElementById('vid-time').textContent=fxVideoTimeLabel(shown,it.fps);
    _fxPlayFrameTimes.push(nowMs);
    if(_fxPlayFrameTimes.length>30)_fxPlayFrameTimes.shift();
    if(_fxPlayFrameTimes.length>1){
      const dtAvg=(_fxPlayFrameTimes[_fxPlayFrameTimes.length-1]-_fxPlayFrameTimes[0])/(_fxPlayFrameTimes.length-1);
      const readout=document.getElementById('vid-fps-readout');
      if(readout&&dtAvg>0)readout.textContent=(1000/dtAvg).toFixed(1)+' fps';
      if(_fxPlayFrameTimes.length>=30&&dtAvg>1250/(it.fps||30)&&!it._pvSink&&Math.max(it.img.width,it.img.height)>FX_PROXY_LONG)fxVideoProxyMaybe(it,{force:true}); // can't hold fps live: build the proxy even for <=1920 sources
    }
  }
  if(_fxPlayRAF)_fxPlayRAF=requestAnimationFrame(fxVideoPlayTick);
}
// HH:MM:SS:FF (frames, not tenths) — I/O trim points are frame-accurate, so the readout should
// be too, matching the Shotcut/Resolve convention rather than a tenths-of-a-second display.
function fxVideoTimeLabel(frameIndex,fps){
  fps=fps||30;
  const totalSec=Math.floor(frameIndex/fps);
  const h=Math.floor(totalSec/3600),m=Math.floor((totalSec%3600)/60),s=totalSec%60;
  const f=Math.round(frameIndex-totalSec*fps);
  return `${String(h).padStart(2,'0')}:${String(m).padStart(2,'0')}:${String(s).padStart(2,'0')}:${String(f).padStart(2,'0')}`;
}
// Wires the transport bar's ranges to the current video's frameCount/trim, and shows/hides the
// whole bar — called from fxSyncVideoUI on every photo/video switch, same as the Clip info row.
function fxSyncTransportUI(){
  const bar=document.getElementById('fx-transport');if(!bar)return;
  fxVideoPause(); // switching photo/video (or between videos) must not leave a RAF loop targeting the OUTGOING item
  const it=curItem();
  // Every video-only row hides together — one list so a new one can't be added to the show path
  // and forgotten in the hide path, which is how a control ends up stranded on a still photo.
  const vidRows=['row-grain-motion','row-gate-weave','row-film-breath'].map(id=>document.getElementById(id));
  document.body.classList.toggle('fx-cur-video',!!(it&&it.kind==='video')); // swaps the Output card between still and video export controls (.fx-still-only / .fx-vid-only)
  if(_fxVeItem&&_fxVeItem!==it)_fxVeDrop(_fxVeItem); // free the previous clip's hidden <video> + blob URL
  if(!it||it.kind!=='video'){bar.style.display='none';vidRows.forEach(r=>{if(r)r.style.display='none';});if(typeof fxVideoProxyCancel==='function')fxVideoProxyCancel();return;}
  bar.style.display='';
  vidRows.forEach(r=>{if(r)r.style.display='';});
  const scrub=document.getElementById('vid-scrub'),trimIn=document.getElementById('vid-trim-in'),trimOut=document.getElementById('vid-trim-out');
  const maxFrame=Math.max(0,it.frameCount-1);
  scrub.max=maxFrame;trimIn.max=maxFrame;trimOut.max=maxFrame;
  scrub.value=it.curFrame||0;
  document.getElementById('vid-time').textContent=fxVideoTimeLabel(it.curFrame||0,it.fps);
  trimIn.value=it.trimInFrame||0;trimOut.value=it.trimOutFrame!=null?it.trimOutFrame:maxFrame;
  document.getElementById('vid-time-total').textContent=fxVideoTimeLabel(maxFrame,it.fps);
  document.getElementById('vid-fps-readout').textContent='—';
  fxVideoTrimChanged();
  {  // visibility is handled by vidRows above; this only restores the per-clip value
    const sl=document.getElementById('sl-grain-motion');
    if(sl){sl.value=it.grainMotion!=null?it.grainMotion:75;
      document.getElementById('vl-grain-motion').textContent=sl.value;}
  }
  const mb=document.getElementById('btn-vid-mute');if(mb)mb.innerHTML=icon(fxVideoMuted?'volumeOff':'volume',18);
  const asel=document.getElementById('sel-vid-audio');
  if(asel){asel.value=fxVideoMuted?'mute':'keep';
    // No audio track / not AAC: say so instead of offering a choice that does nothing.
    asel.disabled=!it._mbAudioTrack;if(!it._mbAudioTrack)asel.title='This clip has no audio track';}
  fxVideoExportSummary();
  fxVideoProxyMaybe(it);
  if(_fxVeEligible(it))_fxVeEnsure(it); // preload so Play starts inside the click's user gesture
  if(typeof fxVideoBuildThumbs==='function')fxVideoBuildThumbs(it); // fire-and-forget — fills in #vid-thumbstrip as frames decode
}
// Thumbnail strip (B3): N evenly-spaced low-res frames under the scrubber, Premiere/Resolve-
// style. Built once per item (it._thumbsBuilt guards re-entry — fxSyncTransportUI calls this on
// every switch back to an already-thumbnailed clip) and abandons early if the user switches to a
// different item mid-build, since drawing into a strip that's no longer on screen would just be
// wasted decode work racing whatever the newly-selected item is doing.
async function fxVideoBuildThumbs(it){
  if(!it||it.kind!=='video'||it._thumbsBuilt||!it._mbSampleSink)return;
  it._thumbsBuilt=true;
  const strip=document.getElementById('vid-thumbstrip');if(!strip)return;
  strip.innerHTML='';
  const N=16,maxFrame=Math.max(0,it.frameCount-1),fps=it.fps||30;
  const sw=it.img.width,sh=it.img.height;
  const canvases=[];
  for(let i=0;i<N;i++){
    const c=document.createElement('canvas');c.style.cssText='flex:1;height:100%;min-width:0';
    strip.appendChild(c);canvases.push(c);
  }
  for(let i=0;i<N;i++){
    if(curItem()!==it)return; // switched away — the strip for this item is gone, stop decoding for it
    const t=Math.round(i/(N-1)*maxFrame)/fps;
    let sample=null;
    try{for await(const s of fxVideoPvSink(it).samples(t)){sample=s;break;}}catch(e){}
    if(!sample||curItem()!==it){if(sample)sample.close();continue;}
    const c=canvases[i],tw=48,th=28;c.width=tw;c.height=th;
    const ctx=c.getContext('2d');
    const s=Math.max(tw/sw,th/sh); // cover-fit, same centering math canvasCompose/buildFilmstrip use
    sample.draw(ctx,(tw-sw*s)/2,(th-sh*s)/2,sw*s,sh*s);
    sample.close();
    await new Promise(r=>requestAnimationFrame(r)); // yield so scrubbing/playback stays responsive while the strip builds
  }
}
function fxVideoScrubInput(v){
  if(_fxPlayRAF)fxVideoPause(); // scrubbing takes over from playback (the clock would otherwise snap the playhead back)
  _fxPreviewInteracting=true; // E5: draft-quality renders for the duration of the drag; fxVideoScrubCommit settles
  document.getElementById('vid-time').textContent=fxVideoTimeLabel(+v,curItem()&&curItem().fps);
  fxVideoSeekTo(curItem(),+v);
}
function fxVideoScrubCommit(v){ // exact final seek on release — the drag-time seeks above may have been superseded/dropped
  const it=curItem(),f=+v,was=_fxPreviewInteracting;
  _fxPreviewInteracting=false;
  if(it&&it.kind==='video'&&was&&it._shownFrame===f&&it.curFrame===f){renderPreview();return;} // frame already on screen at draft quality: re-render at full
  fxVideoSeekTo(it,f);
}
// Frame-step + I/O trim-set — shared by the transport buttons and the keyboard map below.
function fxVideoStep(delta){
  const it=curItem();if(!it||it.kind!=='video')return;
  fxVideoPause();
  const scrub=document.getElementById('vid-scrub');if(!scrub)return;
  const maxFrame=Math.max(0,it.frameCount-1);
  const v=Math.max(0,Math.min(maxFrame,(+scrub.value||0)+delta));
  scrub.value=v;
  document.getElementById('vid-time').textContent=fxVideoTimeLabel(v,it.fps);
  fxVideoSeekTo(it,v);
}
function fxVideoGoToTrim(which){
  const it=curItem();if(!it||it.kind!=='video')return;
  fxVideoPause();
  const scrub=document.getElementById('vid-scrub');if(!scrub)return;
  const v=which==='in'?(it.trimInFrame||0):(it.trimOutFrame!=null?it.trimOutFrame:it.frameCount-1);
  scrub.value=v;
  document.getElementById('vid-time').textContent=fxVideoTimeLabel(v,it.fps);
  fxVideoSeekTo(it,v);
}
function fxVideoSetTrimAtPlayhead(which){
  const it=curItem();if(!it||it.kind!=='video')return;
  const scrub=document.getElementById('vid-scrub');if(!scrub)return;
  const v=+scrub.value||0;
  const trimIn=document.getElementById('vid-trim-in'),trimOut=document.getElementById('vid-trim-out');
  if(which==='in')trimIn.value=v;else trimOut.value=v;
  fxVideoTrimChanged();
}
// A2: the two trim sliders can no longer cross a handle PAST the other one — each slider's own
// min/max is clamped to the other's current value every time either one moves, so a drag simply
// stops at the opposite handle instead of swapping past it (Shotcut/Kdenlive convention). The
// swap-after-the-fact fallback stays as a belt-and-braces guard for the (now unreachable in the
// UI, but still possible via the keyboard Set-In/Out path) case of a still-inverted pair.
function fxVideoTrimChanged(){
  const it=curItem();if(!it||it.kind!=='video')return;
  const trimIn=document.getElementById('vid-trim-in'),trimOut=document.getElementById('vid-trim-out');
  let a=+trimIn.value,b=+trimOut.value;
  if(a>b){[a,b]=[b,a];trimIn.value=a;trimOut.value=b;}
  trimIn.max=b;trimOut.min=a;
  it.trimInFrame=a;it.trimOutFrame=b;
  fxVideoExportSummary();
  const full=a===0&&b>=it.frameCount-1;
  document.getElementById('vid-trim-lb').textContent=full?'full clip':`${fxVideoTimeLabel(a,it.fps)}–${fxVideoTimeLabel(b,it.fps)}`;
  // Visual range fill on the scrub track — a background gradient from 0..a (dimmed, outside the
  // trim) / a..b (normal, the playable/exported range) / b..end (dimmed again).
  const scrub=document.getElementById('vid-scrub');
  if(scrub){
    const max=Math.max(1,+scrub.max||it.frameCount-1);
    const p0=a/max*100,p1=b/max*100;
    scrub.style.background=full?'':`linear-gradient(to right, var(--sur) 0%, var(--sur) ${p0}%, var(--acc) ${p0}%, var(--acc) ${p1}%, var(--sur) ${p1}%, var(--sur) 100%)`;
  }
}
// Capture Frame (V2): exports the CURRENTLY DISPLAYED frame through the exact same full-res
// still export path a photo uses (processToCanvas → toBlob) — the video already owns its own
// full-res source canvas (it.img, kept current by fxVideoSeekTo), so this is just "export it
// like a photo, once." getPixels() inside processToCanvas is fine here: it's a single still,
// not the per-frame-in-a-loop pattern the video export path itself must avoid.
async function fxVideoCaptureFrame(){
  const it=curItem();
  if(!it||it.kind!=='video'){toast('No video loaded',false);return;}
  const P=getFXParams(it.adjustOverride||undefined);
  if(it._imgStale&&it._mbSampleSink){ // preview shows a proxy: decode the shown frame at full res into it.img for the capture
    for await(const s of it._mbSampleSink.samples((it.curFrame||0)/(it.fps||30))){const c=it.img.getContext('2d');c.clearRect(0,0,it.img.width,it.img.height);s.draw(c,0,0,it.img.width,it.img.height);s.close();break;}
  }
  const src=geomCanvas(it);
  const iw=src.naturalWidth||src.width,ih=src.naturalHeight||src.height;
  const proc=await processToCanvas(P,src,iw,ih);
  const blob=await new Promise((resolve,reject)=>proc.toBlob(b=>b?resolve(b):reject(new Error('toBlob failed')),'image/png'));
  await saveFile(blob,`${it.name}_frame${it.curFrame||0}.png`,'image/png');
  toast('Frame captured ✓',true);
}
// Build the photo picker's accept list from the FORMAT REGISTRY (near loadTiff) rather than
// hand-writing extensions in the HTML, which is exactly how the old accept="image/*,.tif,.tiff,
// .rw2,.raw" went stale — it listed 2 of 8 RAW extensions the app already accepted, so the file
// picker greyed out formats loadFXImages would happily open. RUST_ONLY_RE formats are listed on
// EVERY platform, including web — better to accept-and-explain (unsupportedFormatMessage) than to
// grey a file out, matching loadFXImages' own openable() policy. Video is appended separately,
// only when this browser can actually grade it — never advertise a type the drop/pick path
// would just reject.
if(typeof window!=='undefined')window.addEventListener('DOMContentLoaded',()=>{
  const inp=document.getElementById('in-fx-img');
  if(!inp)return;
  const exts=FMT_ALL.map(e=>'.'+e);
  if(videoSupported())exts.push('video/*','.mp4','.mov','.m4v');
  inp.setAttribute('accept',['image/*',...exts].join(','));
});
