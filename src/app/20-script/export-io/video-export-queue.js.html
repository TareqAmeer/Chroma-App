// ── Video export queue ────────────────────────────────────────────────────────────────────
// Exporting the open clip no longer blocks the editor: the recipe (grade params, export-panel
// settings, trim/geometry, the GPU look/curve/print textures) is snapshotted NOW and the job
// runs later, one at a time, through the same fxVideoExportSmall pipeline on a private WebGL
// renderer (_fxVq.R) — never FX, FX.cv, curItem() or the export panel. Progress, percent and
// Cancel are one `libActivityJob` row per job (jobId 'vexp-N').
const _fxVq={jobs:[],running:null,seq:0,R:null};
function _fxVqRenderer(){
  if(!_fxVq.R){_fxVq.R=new FXR(document.createElement('canvas'));if(!_fxVq.R.ok){_fxVq.R=null;throw new Error('Could not create the export WebGL renderer');}}
  return _fxVq.R;
}
function _fxVqRelease(){
  const R=_fxVq.R;_fxVq.R=null;
  if(R)try{R.gl.getExtension('WEBGL_lose_context')?.loseContext();}catch(e){}
}
function _fxVqClone(v){try{return structuredClone(v);}catch(e){try{return JSON.parse(JSON.stringify(v));}catch(e2){return v;}}}
function fxVideoExportEnqueue(it){
  if(!it||it.kind!=='video')return null;
  const id='vexp-'+(++_fxVq.seq),name=it.name||'clip';
  // Textures are held by reference: FXR replaces its _*Snapshot arrays on every set (never edits one
  // in place), so these stay the look this clip had when it was queued.
  const tex={};['_lutSnapshot','_printLutSnapshot','_hslSnapshot','_pcSelSnapshot','_curveSnapshot','_stockShoulderSnapshot','_drcSnapshot'].forEach(k=>{tex[k]=FX[k]||null;});
  const snapIt=Object.assign({},it,{geom:_fxVqClone(it.geom),adjustOverride:it.adjustOverride?_fxVqClone(it.adjustOverride):it.adjustOverride});
  const job={id,name,it:snapIt,P:_fxVqClone(getFXParams(it.adjustOverride||undefined)),settings:_fxVideoReadExportSettings(),tex,cancelled:false,result:null};
  _fxVq.jobs.push(job);
  const ahead=_fxVq.jobs.length-1+(_fxVq.running?1:0);
  if(typeof window.libActivityJob==='function')window.libActivityJob('export',{jobId:id,label:'Export: '+name,done:0,total:100,current:ahead?'Queued':'Starting…',cancelFn:()=>fxVideoExportCancelJob(id)});
  toast(ahead?`${name} added to the export queue (${ahead} ahead)`:`Exporting ${name} in the background`,true);
  _fxVqPump();
  return job;
}
function fxVideoExportCancelJob(id){
  const j=_fxVq.running&&_fxVq.running.id===id?_fxVq.running:null;
  if(j){j.cancelled=true;return;}
  const i=_fxVq.jobs.findIndex(q=>q.id===id);
  if(i<0)return;
  const [q]=_fxVq.jobs.splice(i,1);q.cancelled=true;q.result={cancelled:true,failed:false};
  if(typeof window.libActivityJobDone==='function')window.libActivityJobDone('export',{jobId:id,label:'Export: '+q.name,outcome:'cancelled'});
}
async function _fxVqPump(){
  if(_fxVq.running)return;
  while(_fxVq.jobs.length){
    const job=_fxVq.jobs.shift();_fxVq.running=job;
    try{
      job.R=_fxVqRenderer();job.R.resetTextureSnapshotFrom(job.tex);
      await fxVideoExportSmall(job.it,job);
    }catch(e){log('Queued video export error: '+(e&&e.message||e),'err');console.error(e);}
    if(!job.result){ // bailed out before the export body's own bookkeeping (e.g. no encoder)
      job.result={cancelled:false,failed:true};
      if(typeof window.libActivityJobDone==='function')window.libActivityJobDone('export',{jobId:job.id,label:'Export: '+job.name,outcome:'failed',failedCount:1});
    }
    job.R=null;_fxVq.running=null;
    (window.__csVideoQueueDone||(window.__csVideoQueueDone=[])).push({id:job.id,name:job.name,...job.result});
  }
  _fxVqRelease();
}
window.fxVideoExportEnqueue=fxVideoExportEnqueue;window.fxVideoExportCancelJob=fxVideoExportCancelJob;

// ═══════════════════════════
// QUICK ACTIONS
// ═══════════════════════════
const _ALLFX=['grain','hal','bloom','borders'];