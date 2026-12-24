let _fxSeekGen=0,_fxSeekBusy=false,_fxSeekQueued=null;
// Draw a decoded sample into the item's source canvas and re-render. Shared by exact seeks and the
// sequential playback reader so both paths present a frame identically.
// Live-preview proxy: the preview canvas is a fraction of a 4K frame, and uploading the full frame to the GPU
// texture cost ~240ms/frame (11 fps). Unless the user picked Preview: Full (or the Full-res button), the decoded
// frame is scaled into a smaller canvas (it._pvImg, long edge <=1920 x quality) that updateWork feeds the renderer.
// it.img stays the full-res poster canvas (export + Capture Frame never read the proxy; capture re-decodes it).
function fxVideoProxyDims(it){
  if(fxVideoPreviewQualityMode==='full'||fxFullResPreview)return null;
  const W=it.img.width,H=it.img.height,long=Math.max(W,H),tgt=Math.max(320,Math.round(1920*fxVideoPreviewQuality));
  if(long<=tgt)return null;
  const k=tgt/long;return{w:Math.max(2,Math.round(W*k)),h:Math.max(2,Math.round(H*k))};
}
// ---- Preview proxy (smooth playback/scrub for big clips) ----------------------------------------------
// Decoding a 4K H.264 frame costs ~100 ms (draw+flush) regardless of the destination size, so a big clip tops out
// ~3 fps however small the preview is. For sources with a long edge > FX_PROXY_MIN_LONG we transcode ONCE (WebCodecs via
// mediabunny's Conversion) a small short-GOP H.264 proxy (video only: playback audio comes from the decoded
// AudioBuffer, export remuxes the original packets) and let scrub/playback/thumbnails read it through fxVideoPvSink.
// Export, Capture Frame and Preview: Full / Full-res NEVER read the proxy: they keep it._mbSampleSink (the original).
// One build at a time; switching clips cancels it; finished proxies are cached in IndexedDB (LRU, size-capped).
const FX_PROXY_VER=1,FX_PROXY_MIN_LONG=1920,FX_PROXY_LONG=1280,FX_PROXY_CACHE_MAX=600*1024*1024,FX_PROXY_CACHE_N=24;
let _fxProxyJob=null; // {it,conv,cancelled} - the single in-flight build
function fxVideoPvSink(it){return(it&&it._pvSink&&!fxFullResPreview&&fxVideoPreviewQualityMode!=='full')?it._pvSink:(it&&it._mbSampleSink);}
let _fxProxyDBp=null;
function _fxProxyDB(){return _fxProxyDBp||(_fxProxyDBp=new Promise((res,rej)=>{const rq=indexedDB.open('chromasmith-vproxy',1);
  rq.onupgradeneeded=()=>rq.result.createObjectStore('p',{keyPath:'key'});
  rq.onsuccess=()=>res(rq.result);rq.onerror=()=>{_fxProxyDBp=null;rej(rq.error);};}));}
function _fxProxyReq(db,mode,fn){return new Promise((res,rej)=>{const tx=db.transaction('p',mode),r=fn(tx.objectStore('p'));
  tx.oncomplete=()=>res(r&&r.result);tx.onerror=()=>rej(tx.error);tx.onabort=()=>rej(tx.error);});}
async function _fxProxyCacheGet(key){
  try{const db=await _fxProxyDB();const rec=await _fxProxyReq(db,'readonly',s=>s.get(key));
    if(rec&&rec.data){rec.t=Date.now();_fxProxyReq(db,'readwrite',s=>s.put(rec)).catch(()=>{});return new Blob([rec.data],{type:'video/mp4'});}}catch(e){}
  return null;
}
async function _fxProxyCachePut(key,blob){
  try{const db=await _fxProxyDB();const data=await blob.arrayBuffer(); // ArrayBuffer, not Blob: WKWebView hands back IndexedDB Blobs whose later reads throw NotFoundError
    await _fxProxyReq(db,'readwrite',s=>s.put({key,data,size:data.byteLength,t:Date.now()}));
    const all=await _fxProxyReq(db,'readonly',s=>s.getAll());
    all.sort((a,b)=>b.t-a.t);let total=0;const drop=[];
    all.forEach((r,i)=>{total+=r.size;if(i>0&&(total>FX_PROXY_CACHE_MAX||i>=FX_PROXY_CACHE_N))drop.push(r.key);}); // newest entry always survives
    if(drop.length)await _fxProxyReq(db,'readwrite',s=>{drop.forEach(k=>s.delete(k));return null;});
  }catch(e){}
}
function _fxProxyStatus(txt,busy){
  const el=document.getElementById('vid-proxy-status'),cb=document.getElementById('btn-vid-proxy-cancel');
  if(el){el.textContent=txt||'';el.style.display=txt?'':'none';}
  if(cb)cb.style.display=busy?'':'none';
}
function fxVideoProxyCancel(){const j=_fxProxyJob;if(!j)return;j.cancelled=true;try{j.conv&&j.conv.cancel();}catch(e){}}
// Attach a finished proxy blob to the item (validates it decodes and has the source's aspect ratio).
async function _fxProxyAttach(it,blob,MB){
  const input=new MB.Input({formats:MB.ALL_FORMATS,source:new MB.BlobSource(blob)});
  const tr=await input.getPrimaryVideoTrack();
  if(!tr||!(await tr.canDecode()))return false;
  const probeSink=new MB.VideoSampleSink(tr);
  try{let got=false;for await(const smp of probeSink.samples(0)){got=true;smp.close();break;}if(!got)return false;}catch(e){return false;} // a proxy that cannot actually be read is never used
  const w=await tr.getDisplayWidth(),h=await tr.getDisplayHeight(),ar=it.img.width/it.img.height;
  if(Math.abs(w/h-ar)>0.02*ar)return false; // wrong aspect/rotation: never show it
  it._pvSink=new MB.VideoSampleSink(tr);it._pvInfo={w,h,bytes:blob.size};
  _fxPlayClose();it._shownFrame=-1; // playback/seek re-open on the proxy
  return true;
}
// Build (or load from cache) the proxy for `it`. Resolves true when it._pvSink is ready.
// opts: force (ignore the size threshold), long (proxy long edge), noCache (tests).
async function fxVideoProxyBuild(it,opts){
  opts=opts||{};
  if(!it||it.kind!=='video'||!it.videoFile)return false;
  if(it._pvSink)return true;
  const W=it.img.width,H=it.img.height,srcLong=Math.max(W,H),tgtLong=opts.long||FX_PROXY_LONG;
  if(!opts.force&&(srcLong<=FX_PROXY_MIN_LONG||srcLong<=tgtLong))return false;
  if(_fxProxyJob)return false; // bounded: one build at a time
  const job=_fxProxyJob={it,conv:null,cancelled:false};
  try{
    const MB=await getMediabunny();
    const k=Math.min(1,tgtLong/srcLong),pw=Math.max(2,Math.round(W*k/2)*2),ph=Math.max(2,Math.round(H*k/2)*2);
    const key=`${it.name}|${it.fileSize}|${it.durationUs}|${it.clipSeed}|v${FX_PROXY_VER}|${pw}x${ph}`;
    if(!opts.noCache){
      const cached=await _fxProxyCacheGet(key);
      if(cached&&!job.cancelled&&await _fxProxyAttach(it,cached,MB))return true;
    }
    if(job.cancelled)return false;
    const fps=it.fps||30,bitrate=Math.max(300000,Math.round(pw*ph*Math.min(60,fps)*0.15));
    const vopt={width:pw,height:ph,fit:'fill',codec:'avc',bitrate,keyFrameInterval:0.5,latencyMode:'realtime',hardwareAcceleration:'prefer-hardware',forceTranscode:true};
    const mk=async()=>{
      const input=new MB.Input({formats:MB.ALL_FORMATS,source:new MB.BlobSource(it.videoFile)});
      const target=new MB.BufferTarget();
      const output=new MB.Output({format:new MB.Mp4OutputFormat(),target});
      return{target,conv:await MB.Conversion.init({input,output,video:vopt,audio:{discard:true}})};
    };
    let hwOK=false;try{hwOK=await MB.canEncodeVideo('avc',{width:pw,height:ph,bitrate,hardwareAcceleration:'prefer-hardware'});}catch(e){}
    if(!hwOK)delete vopt.hardwareAcceleration; // hint unsupported here -> plain request
    const r=await mk();
    if(!r.conv.isValid)return false;
    job.conv=r.conv;
    r.conv.onProgress=p=>{if(curItem()===it&&!job.cancelled)_fxProxyStatus(`Building preview… ${Math.round(p*100)}%`,true);};
    if(curItem()===it)_fxProxyStatus('Building preview… 0%',true);
    await r.conv.execute();
    if(job.cancelled||!r.target.buffer)return false;
    const blob=new Blob([r.target.buffer],{type:'video/mp4'});
    if(!(await _fxProxyAttach(it,blob,MB)))return false;
    if(!opts.noCache)_fxProxyCachePut(key,blob);
    return true;
  }catch(e){
    if(!job.cancelled)console.warn('video preview proxy failed',e);
    return false;
  }finally{
    _fxProxyJob=null;
    if(job.cancelled)it._pvTried=false; // dropped (clip switched): a later visit may build again
    _fxProxyStatus('');
  }
}
// Called when a clip becomes current (fxSyncTransportUI) and from playback when it can't hold fps.
function fxVideoProxyMaybe(it,opts){
  if(_fxProxyJob&&_fxProxyJob.it!==it)fxVideoProxyCancel(); // switched clips: drop the old build
  if(!it||it.kind!=='video'||it._pvSink||it._pvTried)return;
  it._pvTried=true;
  setTimeout(()=>{ // let the first frame paint before decode competes for the CPU
    let n=0;
    const go=()=>{
      if(curItem()===it&&(_fxVe||_fxPlayRAF===-1)){setTimeout(go,1000);return;} // never transcode while the clip plays (starves playback); not counted against the retry cap
      if(curItem()!==it||n++>120){it._pvTried=false;return;}
      if(_fxProxyJob){setTimeout(go,500);return;} // previous (cancelling) build still unwinding
      fxVideoProxyBuild(it,opts).then(ok=>{
        if(ok&&curItem()===it){if(!_fxPlayRAF){it._shownFrame=-1;fxVideoSeekTo(it,it.curFrame||0);}}
      });
    };
    go();
  },400);
}
function _fxVideoPresent(it,sample,frameIndex){
  let d=fxVideoProxyDims(it);
  if(d&&it._pvSink&&fxVideoPvSink(it)===it._pvSink){ // proxy source: keep its native size when smaller than the target
    const sw=sample.displayWidth||sample.codedWidth||0,sh=sample.displayHeight||sample.codedHeight||0;
    if(sw&&sh&&sw<d.w)d={w:sw,h:sh};
  }
  if(d){
    if(!it._pvImg||it._pvImg.width!==d.w||it._pvImg.height!==d.h){it._pvImg=document.createElement('canvas');it._pvImg.width=d.w;it._pvImg.height=d.h;}
    const pc=it._pvImg.getContext('2d');
    pc.clearRect(0,0,d.w,d.h);
    sample.draw(pc,0,0,d.w,d.h);
    it._imgStale=true;
  }else{
    it._pvImg=null;it._imgStale=false;
    const ctx=it.img.getContext('2d');
    ctx.clearRect(0,0,it.img.width,it.img.height);
    sample.draw(ctx,0,0,it.img.width,it.img.height);
  }
  it.curFrame=frameIndex; // read by fxVideoFrameSeed so the grain seed follows whichever frame is actually on screen
  it._shownFrame=frameIndex;
  updateWork();renderPreview();
}
// Exact-frame seek. Scrubbing fires this far faster than a keyframe-seek+decode can finish, so
// requests are COALESCED: while one decode is in flight only the newest target is kept (every
// waiter resolves once that final frame is on screen) instead of decoding each stale position and
// throwing the result away. A seek to the frame already shown is a no-op.
function fxVideoSeekTo(it,frameIndex){
  if(!it||it.kind!=='video'||!it._mbSampleSink)return Promise.resolve();
  _fxPlayClose(); // any manual seek invalidates the sequential playback reader
  if(_fxSeekBusy){
    return new Promise(res=>{
      if(_fxSeekQueued){_fxSeekQueued.it=it;_fxSeekQueued.frame=frameIndex;_fxSeekQueued.waiters.push(res);}
      else _fxSeekQueued={it,frame:frameIndex,waiters:[res]};
    });
  }
  return _fxSeekRun(it,frameIndex);
}
async function _fxSeekRun(it,frameIndex){
  _fxSeekBusy=true;
  try{await _fxSeekDecode(it,frameIndex);}
  catch(e){console.error('video seek failed',e);}
  finally{_fxSeekBusy=false;}
  const q=_fxSeekQueued;
  if(q){_fxSeekQueued=null;_fxSeekRun(q.it,q.frame).then(()=>q.waiters.forEach(r=>r()));}
}
async function _fxSeekDecode(it,frameIndex){
  if(it._shownFrame===frameIndex&&it.curFrame===frameIndex)return;
  const myGen=++_fxSeekGen;
  const t=frameIndex/(it.fps||30);
  const sink=fxVideoPvSink(it);
  const hit=_fxFrameCacheGet(it,frameIndex,sink);
  if(hit){_fxVideoPresent(it,hit,frameIndex);return;}
  let sample=null;
  for await(const s of sink.samples(t)){sample=s;break;}
  if(myGen!==_fxSeekGen||curItem()!==it){if(sample)sample.close();return;} // item switched / newer seek won — drop this stale result
  if(!sample)return;
  _fxVideoPresent(it,sample,frameIndex);
  sample.close();
  if(_fxPreviewInteracting)_fxFrameCachePut(it,frameIndex,sink);
}
// E5: small LRU of recently decoded frames for back-and-forth scrubbing. Entries are 2D-canvas COPIES of the
// drawn frame (never the mediabunny sample / VideoFrame, which must be closed straight away), so eviction
// needs no close(). Keyed by integer frame index; the whole cache drops when the decode sink changes.
const _FX_FCACHE_MAX=8,_FX_FCACHE_MAXPX=2.2e6;
function _fxFrameCacheGet(it,frameIndex,sink){
  const c=it._fcache;if(!c||c.sink!==sink)return null;
  const cv=c.map.get(frameIndex);if(!cv)return null;
  c.map.delete(frameIndex);c.map.set(frameIndex,cv); // LRU touch
  return{displayWidth:cv.width,displayHeight:cv.height,draw:(ctx,x,y,w,h)=>ctx.drawImage(cv,x,y,w,h)};
}
function _fxFrameCachePut(it,frameIndex,sink){
  const src=it._pvImg||it.img;if(!src||!src.width||src.width*src.height>_FX_FCACHE_MAXPX)return;
  if(!it._fcache||it._fcache.sink!==sink)it._fcache={sink,map:new Map()};
  const m=it._fcache.map;if(m.has(frameIndex))return;
  const cv=document.createElement('canvas');cv.width=src.width;cv.height=src.height;
  cv.getContext('2d').drawImage(src,0,0);
  m.set(frameIndex,cv);
  while(m.size>_FX_FCACHE_MAX){const k=m.keys().next().value;const o=m.get(k);o.width=o.height=0;m.delete(k);}
}
// Deterministic hash of an integer -> [0,1): the standard GLSL-style sin/fract trick, in JS.
// frameIndex+1 avoids the degenerate sin(0)=0 case landing every clip's frame 0 at hash 0.
function fxHash01(n){const x=Math.sin(n*12.9898)*43758.5453;return x-Math.floor(x);}
// Hash of the CLIP itself (name+size+durationUs), so reloading the same file reproduces the
// same grain rather than a fresh Math.random() roll — set once at load (loadFXVideoFile).
function fxClipSeed(name,size,durationUs){
  let s=`${name}:${size}:${durationUs}`,h=0;
  for(let i=0;i<s.length;i++)h=(h*31+s.charCodeAt(i))>>>0;
  return (h%10000)/100; // 0..100, matching the seed uniform's existing range
}
// The per-frame grain seed video rendering uses in place of Math.random(). Blends the per-frame
// hash toward the clip-constant seed by `grainMotion` (0=grain frozen to the screen, 100=fully
// independent every frame — see CLAUDE.md §12 on why a linear step (clipSeed+frameIndex*k) was
// REJECTED: 13*7.7371~=100.58 makes frames 13 apart land under 1 lattice cell from each other,
// a periodic correlation that reads as a visible pulse. A sin/fract hash has no such structure.
function fxVideoFrameSeed(it){
  if(!it||it.kind!=='video'||it.clipSeed==null)return null;
  const motion=(it.grainMotion!=null?it.grainMotion:75)/100;
  const frameHash=fxHash01((it.curFrame||0)+1)*100;
  return it.clipSeed*(1-motion)+frameHash*motion;
}
function fxVideoGrainMotionChanged(v){
  const it=curItem();if(!it||it.kind!=='video')return;
  it.grainMotion=+v;
  document.getElementById('vl-grain-motion').textContent=v;
  renderPreview();
}
// ---- Playback (V1) — does NOT chase real-time at high resolution; drops frames instead of
// queuing (a queued backlog would make playback progressively LAG further behind, which reads
// as broken, whereas a dropped frame just looks like a lower live frame rate). Export (later)
// renders every frame regardless of how long each one takes — playback and export are
// deliberately different code paths with different tradeoffs, not the same loop reused.
let _fxPlayRAF=null,_fxPlayStartMs=0,_fxPlayStartFrame=0,_fxPlayFrameTimes=[],fxVideoLoop=false;
// Sequential playback reader: ONE decoder session walks forward through the clip and each tick
// presents the newest frame whose timestamp has arrived (earlier ones are decoded but dropped).
// The old per-tick samples(t) did a keyframe seek + decode-forward every frame, which is O(GOP)
// work per frame and the main source of stutter on long-GOP footage. If playback falls more than
// _FX_PLAY_RESYNC_S behind the clock, the reader jumps (one keyframe seek) instead of crawling.
let _fxPlayIter=null,_fxPlayAhead=null,_fxPlayItem=null;
const _FX_PLAY_RESYNC_S=1.0;
function _fxPlayClose(){
  if(_fxPlayAhead){try{_fxPlayAhead.close();}catch(e){}_fxPlayAhead=null;}
  const i=_fxPlayIter;_fxPlayIter=null;_fxPlayItem=null;
  if(i&&i.return){try{i.return();}catch(e){}}
}
// Returns the frame index presented, or -1 when no new frame was due.