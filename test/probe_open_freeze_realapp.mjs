#!/usr/bin/env node
// Real desktop app (started with `python3 tools/diagnostics/app_control.py start --automation`): open N RAW photos
// from the Library grid and fail if any main-thread frame gap during the open (5 s settle) exceeds the budget, or
// a zoom past fit afterwards never reaches full quality. Catches synchronous WebGL readbacks (drawImage of the WebGL canvas, fenceSync /
// readPixels behind a CPU-heavy GPU-process queue) that freeze WKWebView for ~1 s per open; Chromium can't see them.
// Usage: node test/probe_open_freeze_realapp.mjs [startIndex=30] [count=3] [budgetMs=300]
import { execFileSync } from 'node:child_process';
const [start = 30, count = 3, budget = 300] = process.argv.slice(2).map(Number);
const js = `(async()=>{
 const sleep=ms=>new Promise(r=>setTimeout(r,ms));
 if(document.visibilityState!=='visible')return {hidden:true};
 const libOpen=()=>document.body.classList.contains('lib-full');
 if(!libOpen()){document.getElementById('cs-tog-lib').click();await sleep(1500);}
 const paths=[...document.querySelectorAll('#lib-grid .lib-card')].map(c=>c.dataset.path).filter(p=>/\\.RW2$/i.test(p)).slice(${start},${start + count});
 const errs=[];const oe=window.onerror;window.onerror=(m)=>{errs.push(String(m));};
 const res=[];
 for(const p of paths){
  const gaps=[];let last=performance.now(),run=true;(function f(){const n=performance.now();if(n-last>60)gaps.push(Math.round(n-last));last=n;if(run)requestAnimationFrame(f);})();
  window.__rawPerfLog=[];
  window.chromasmithOpenInEditor(p);
  const isProm=()=>window.chromasmithFullQualityReady===true&&(window.__rawPerfLog||[]).some(e=>e.event==='open-full-quality-promoted');
  await sleep(5000);run=false; // a plain open stays on the display tier: measure the whole settle
  const promotedOnOpen=isProm();
  // Zoom past fit must still promote to full resolution (gaps here are not budgeted: that is a real need for pixels).
  fxEnsureFullQuality('zoom');const s=performance.now();let promoted=false;
  while(performance.now()-s<15000){promoted=isProm();if(promoted)break;await sleep(50);}
  await sleep(800);
  res.push({p:p.split('/').pop(),max:Math.max(0,...gaps),gaps,promoted,promotedOnOpen});
  document.getElementById('cs-tog-lib').click();await sleep(1500);
 }
 window.onerror=oe;return {res,errs};
})()`;
const out = execFileSync('python3', ['tools/diagnostics/app_control.py', 'run', '--action', 'eval', '--timeout', '180', '--code', js]).toString().trim().split('\n').pop();
const r = JSON.parse(out).result; if (!r || !r.res) { console.log("bad result:", out.slice(0, 600)); process.exit(2); }
if (r.hidden) { console.log('FAIL: app window hidden — timings meaningless'); process.exit(2); }
let ok = r.res.length === count && !r.errs.length;
for (const x of r.res) { const good = x.promoted && !x.promotedOnOpen && x.max <= budget; ok = ok && good; console.log(`${good ? 'ok  ' : 'FAIL'} ${x.p} max gap ${x.max}ms promotedOnOpen=${x.promotedOnOpen} promotedOnZoom=${x.promoted} gaps=${x.gaps.join(',')}`); }
if (r.errs.length) console.log('JS errors:', r.errs);
console.log(ok ? 'PASS' : `FAIL (budget ${budget}ms)`);
process.exit(ok ? 0 : 1);
