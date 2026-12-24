async function _fxPlayAdvance(it,tS){
  const fps=it.fps||30;
  if(_fxPlayItem!==it||!_fxPlayIter){
    _fxPlayClose();
    _fxPlayIter=fxVideoPvSink(it).samples(Math.max(0,tS))[Symbol.asyncIterator]();_fxPlayItem=it;
  }
  const iter=_fxPlayIter;
  let best=null;
  const eps=0.5/fps; // a frame is due once the clock is within half a frame of its timestamp
  for(;;){
    if(!_fxPlayAhead){
      const r=await iter.next();
      if(iter!==_fxPlayIter||curItem()!==it){if(r&&r.value)try{r.value.close();}catch(e){}if(best)best.close();return -1;}
      if(r.done)break;
      _fxPlayAhead=r.value;
    }
    if(_fxPlayAhead.timestamp<=tS+eps){
      if(best)best.close();
      best=_fxPlayAhead;_fxPlayAhead=null;
      if(tS-best.timestamp>_FX_PLAY_RESYNC_S){ // hopelessly behind: jump to the clock
        _fxPlayClose();_fxPlayIter=fxVideoPvSink(it).samples(tS)[Symbol.asyncIterator]();_fxPlayItem=it;
        const r=await _fxPlayIter.next();
        if(r.value){best.close();best=r.value;}
        break;
      }
    }else break; // lookahead is in the future — keep it for a later tick
  }
  if(!best)return -1;
  const fi=Math.min(it.frameCount-1,Math.max(0,Math.round(best.timestamp*fps)));
  _fxVideoPresent(it,best,fi);
  best.close();
  return fi;
}
function fxVideoLoopToggle(){
  fxVideoLoop=!fxVideoLoop;
  const btn=document.getElementById('btn-vid-loop');
  if(btn)btn.classList.toggle('bsec',fxVideoLoop);
}
// In-playback audio: an AudioBufferSourceNode re-created on every play/seek-while-playing/loop —
// a source node is one-shot by the Web Audio spec (can't be re-started or re-offset once
// created), so "restart" always means stop the old one and make a fresh one. Once playing, its
// own AudioContext clock (fxAudioCtx().currentTime) becomes the playback clock instead of
// performance.now() — tighter A/V sync than a wall-clock RAF loop drifting independently of
// whatever the audio hardware is actually doing.
let fxVideoMuted=false,_fxPlayAudioSrc=null,_fxPlayAudioCtxStart=0;
function _fxAudioStop(){
  if(_fxPlayAudioSrc){try{_fxPlayAudioSrc.stop();}catch(e){}try{_fxPlayAudioSrc.disconnect();}catch(e){}}
  _fxPlayAudioSrc=null;
}
function _fxAudioStart(it,offsetSec){
  _fxAudioStop();
  if(fxVideoMuted||!it._audioBuffer)return;
  const ctx=fxAudioCtx();
  if(ctx.state==='suspended')ctx.resume().catch(()=>{}); // a suspended context's clock never advances -> frozen picture
  const src=ctx.createBufferSource();
  src.buffer=it._audioBuffer;
  src.connect(ctx.destination);
  const clamped=Math.max(0,Math.min(it._audioBuffer.duration-0.001,offsetSec));
  src.start(0,clamped);
  src.onended=()=>{if(_fxPlayAudioSrc===src)_fxPlayAudioSrc=null;}; // clip runs past its own audio (video is usually a hair longer) — fine, just stop tracking it
  _fxPlayAudioSrc=src;_fxPlayAudioCtxStart=ctx.currentTime; // elapsed = PLAYED time only; fxVideoPlayTick adds _fxPlayStartFrame itself (the old '-clamped' double-counted the start offset when playing from mid-clip)
}
function fxVideoAudioSelChanged(v){if((v==='mute')!==fxVideoMuted)fxVideoMuteToggle();}
// One-line "what will this export produce" under the Output card's video controls. Mirrors the
// size/fps/bitrate math in fxVideoExportSmall (same constants) so the line matches the file.
function fxVideoExportSummary(){
  const el=document.getElementById('vid-exp-summary');if(!el)return;
  const it=curItem();
  if(!it||it.kind!=='video'){el.textContent='';return;}
  const g=id=>(document.getElementById(id)||{}).value;
  const cap=g('sel-vid-resolution')==='source'?Infinity:parseInt(g('sel-vid-resolution'),10)||1080;
  const gw=it.img.width,gh=it.img.height;
  const sc=Math.min(1,cap/Math.max(gw,gh));
  const ow=Math.max(2,Math.round(gw*sc/2)*2),oh=Math.max(2,Math.round(gh*sc/2)*2);
  const srcFps=it.fps||30,fps=g('sel-vid-fps')==='source'?srcFps:Math.min(srcFps,parseInt(g('sel-vid-fps'),10)||srcFps);
  const f0=it.trimInFrame||0,f1=it.trimOutFrame!=null?it.trimOutFrame:it.frameCount-1;
  const dur=Math.max(1,f1-f0+1)/srcFps;
  const mult={draft:0.3,standard:0.6,high:1.0,max:1.8}[g('sel-vid-quality')]||1;
  const br=20e6*(ow*oh)/(1920*1080)*(fps/30)*mult;
  const mb=br*dur/8/1048576;
  el.textContent=`${ow}×${oh} · ${fps%1?fps.toFixed(2):fps} fps · ${dur.toFixed(1)} s · about ${mb<10?mb.toFixed(1):Math.round(mb)} MB`+(it.trimInFrame||f1<it.frameCount-1?' (trimmed)':'');
}
function fxVideoMuteToggle(){
  fxVideoMuted=!fxVideoMuted;
  {const sa=document.getElementById('sel-vid-audio');if(sa)sa.value=fxVideoMuted?'mute':'keep';}
  const btn=document.getElementById('btn-vid-mute');if(btn)btn.innerHTML=icon(fxVideoMuted?'volumeOff':'volume',18);
  const it=curItem();
  if(_fxVe){_fxVe.v.muted=fxVideoMuted;return;} // native-<video> playback owns its own audio
  if(_fxPlayRAF&&it&&it.kind==='video'){ // playing right now — apply immediately instead of waiting for the next play
    if(fxVideoMuted)_fxAudioStop();
    else _fxAudioStart(it,(+document.getElementById('vid-scrub').value||0)/(it.fps||30));
  }
}
function fxVideoGuidesToggle(){
  const ov=document.getElementById('fx-guides-overlay');if(!ov)return;
  const on=ov.style.display==='none';
  ov.style.display=on?'block':'none';fxPlacePhotoOverlay(ov);
  const btn=document.getElementById('btn-vid-guides');if(btn)btn.classList.toggle('bsec',on);
}
// Live-preview-only resolution scale (see renderPreview's own hook) — export always renders at
// full quality regardless of this setting.
let fxVideoPreviewQuality=1,fxVideoPreviewQualityMode='auto'; // 'auto' = proxy source at <=1920; 'full' = full-res source; ½/¼ = proxy x quality
function fxVideoPreviewQualityChanged(v){
  fxVideoPreviewQualityMode=v==='full'?'full':(v==='auto'?'auto':'q');
  fxVideoPreviewQuality=(v==='full'||v==='auto')?1:(+v||1);
  const it=curItem();
  if(it&&it.kind==='video'&&it._mbSampleSink){it._shownFrame=-1;fxVideoSeekTo(it,it.curFrame||0);}else renderPreview();
}