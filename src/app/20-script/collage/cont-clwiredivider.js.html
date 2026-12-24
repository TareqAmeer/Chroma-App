function clWireDivider(el,d){
  el.addEventListener('pointerdown',e=>{e.preventDefault();e.stopPropagation();try{el.setPointerCapture(e.pointerId);}catch(_){}
    const ch=d.parent.children,s0i=ch[d.i].size,s0j=ch[d.i+1].size,combined=s0i+s0j,factor=d.total/d.avail,minS=combined*0.12;
    const start=d.axis==='v'?e.clientX:e.clientY;
    const mv=ev=>{const cur=d.axis==='v'?ev.clientX:ev.clientY;let ni=s0i+(cur-start)*factor;ni=Math.min(combined-minS,Math.max(minS,ni));ch[d.i].size=ni;ch[d.i+1].size=combined-ni;clRenderFrame();};
    const up=()=>{document.removeEventListener('pointermove',mv);document.removeEventListener('pointerup',up);};
    document.addEventListener('pointermove',mv);document.addEventListener('pointerup',up);
  });
}
function clSelectCell(i){CL.sel=i;
  document.querySelectorAll('#cl-frame .cl-cell').forEach((el,j)=>{el.classList.toggle('sel',j===i);el.draggable=false;});
  document.getElementById('cl-cellpanel').classList.add('cl-has-sel');clSyncZoom();
  {const ci=document.getElementById('cl-caption'),p=CL.photos[CL.assign[i]];if(ci)ci.value=(p&&p.caption)||'';}
  if(document.body.classList.contains('mobile-cl')){clBuildNav();clSection('sel');}
}
function clHideCellPanel(){const p=document.getElementById('cl-cellpanel');if(p)p.classList.remove('cl-has-sel');if(document.body.classList.contains('mobile-cl'))clBuildNav();}
function clSyncZoom(){const c=CL.cells[CL.sel];if(!c)return;const z=Math.round(c.scale*100);document.getElementById('cl-zoom').value=z;document.getElementById('cl-zoom-v').textContent=z;}
function clCellZoom(v){const c=CL.cells[CL.sel];if(!c)return;c.scale=v/100;document.getElementById('cl-zoom-v').textContent=v;const im=document.querySelector('#cl-frame .cl-cell.sel img');const[iw,ih]=clNat(CL.sel);if(im)clApplyTransform(im,c,iw,ih);}
function clCellReset(){const c=CL.cells[CL.sel];if(!c)return;c.scale=1;c.ox=0;c.oy=0;clSyncZoom();clRenderFrame();}
function clCellClear(){if(CL.sel<0)return;CL.assign[CL.sel]=null;clRenderFrame();}
function clReplaceSelected(){
  if(CL.sel<0)return;
  const inp=document.createElement('input');inp.type='file';inp.accept='image/*';
  inp.onchange=()=>{const f=inp.files[0];if(!f)return;const url=URL.createObjectURL(f),img=new Image();
    img.onload=()=>{CL.photos.push({img,url,name:f.name,orig:{img,url},mtime:f.lastModified||0,exif:null});CL.assign[CL.sel]=CL.photos.length-1;CL.cells[CL.sel]={scale:1,ox:0,oy:0};if(CL.oneLook&&CL.edits)clRegrade(true);clRenderTray();clRenderFrame();};img.src=url;};
  inp.click();
}
function clSet(p,v){CL[p]=v;const el=document.getElementById('cl-'+p+'-v');if(el)el.textContent=v;if(p==='bg'){const b=document.getElementById('cl-bg');if(b)b.value=v;}clRenderFrame();}
function clSetAspect(k){const a=CL_ASPECTS.find(x=>x[0]===k);if(a){CL.aspect=a;if(CL.preset){CL.preset='';const ps=document.getElementById('cl-preset');if(ps)ps.value='';clSyncPresetNote();}clRenderFrame();}}
// CHR-218: export size. A preset fixes the pixel size exactly (social) or computes it from the
// print size and DPI (capped at 8000 px a side so a 600 dpi A-size cannot exhaust memory);
// otherwise the long-side picker applies.
const CL_MAX_PX=8000;
function clPresetDims(v){const m=/^(px|in):(\d+)x(\d+)$/.exec(v||'');if(!m)return null;const w=+m[2],h=+m[3];
  if(m[1]==='px')return{w,h,px:true};const k=CL.dpi||300;let W=Math.round(w*k),H=Math.round(h*k),cap=1;
  const big=Math.max(W,H);if(big>CL_MAX_PX){cap=CL_MAX_PX/big;W=Math.round(W*cap);H=Math.round(H*cap);}
  return{w:W,h:H,inW:w,inH:h,capped:cap<1,px:false};}
function clTargetSize(){
  const pd=clPresetDims(CL.preset);if(pd)return{W:pd.w,H:pd.h};
  const long=+document.getElementById('cl-res').value,ar=CL.aspect[1]/CL.aspect[2];
  return ar>=1?{W:long,H:Math.round(long/ar)}:{H:long,W:Math.round(long*ar)};
}
function clSyncPresetNote(){
  const note=document.getElementById('cl-preset-note'),dpiRow=document.getElementById('cl-dpi-row'),resRow=document.getElementById('cl-res-row');
  const pd=clPresetDims(CL.preset);
  if(dpiRow)dpiRow.style.display=pd&&!pd.px?'flex':'none';if(resRow)resRow.style.display=pd?'none':'flex';
  if(note){note.style.display=pd?'block':'none';
    if(pd)note.textContent=pd.px?`Exports exactly ${pd.w} x ${pd.h} px.`:`${pd.inW} x ${pd.inH} in at ${CL.dpi} dpi = ${pd.w} x ${pd.h} px${pd.capped?' (limited to '+CL_MAX_PX+' px on the long side)':''}.`;}
}
function clSetPreset(v){
  CL.preset=v||'';const m=/^(?:px|in):(\d+)x(\d+)$/.exec(CL.preset);
  if(m){const w=+m[1],h=+m[2];let a=CL_ASPECTS.find(x=>Math.abs(x[1]/x[2]-w/h)<1e-3);if(!a)a=[w+':'+h,w,h];CL.aspect=a;
    const sel=document.getElementById('cl-aspect');if(sel)sel.value=a[0];
    const sp=document.getElementById('cl-split');if(sp)sp.checked=a[0].indexOf('carousel')>=0&&CL.preset.indexOf('2160x')>=0;}
  clSyncPresetNote();clRenderFrame();
}
function clShuffle(){
  const lc=CL.assign.length,idxs=CL.photos.map((_,i)=>i);
  for(let i=idxs.length-1;i>0;i--){const j=Math.random()*(i+1)|0;const t=idxs[i];idxs[i]=idxs[j];idxs[j]=t;}
  CL.assign=[];for(let i=0;i<lc;i++)CL.assign.push(i<idxs.length?idxs[i]:null);
  CL.cells=CL.cells.map(()=>({scale:1,ox:0,oy:0}));clRenderFrame();
}
function clReset(){CL.photos.forEach(clRevokePhoto);CL.photos=[];CL.assign=[];CL.cells=[];CL.freeItems=[];CL.freeSel=-1;CL.sel=-1;CL.templateIdx=0;clHideCellPanel();clPhotosChanged();clRenderTray();}
function clRoundRect(ctx,x,y,w,h,r){r=Math.max(0,Math.min(r,w/2,h/2));ctx.beginPath();ctx.moveTo(x+r,y);ctx.arcTo(x+w,y,x+w,y+h,r);ctx.arcTo(x+w,y+h,x,y+h,r);ctx.arcTo(x,y+h,x,y,r);ctx.arcTo(x,y,x+w,y,r);ctx.closePath();}
function clDrawFreeform(ctx,W,H){
  CL.freeItems.forEach(it=>{const p=CL.photos[it.photo];if(!p||!p.img)return;const w=it.w/100*W,h=it.h/100*H;
    ctx.save();ctx.translate(it.x/100*W,it.y/100*H);ctx.rotate((it.rotation||0)*Math.PI/180);ctx.drawImage(p.img,-w/2,-h/2,w,h);ctx.restore();});
}
// One cell, drawn identically for the single-image export and the Book pages. Frame shapes come
// from clFrameInset; the deckled outline from clDeckPts (same shape as the on-screen polygon).
function clDrawCell(ctx,R,i,base,rad,tg,fam){
  const pIdx=CL.assign[i],photo=pIdx!=null&&CL.photos[pIdx];if(!photo||!photo.img)return;
  const img=photo.img,c=CL.cells[i]||{scale:1,ox:0,oy:0},iw=img.naturalWidth||img.width,ih=img.naturalHeight||img.height;if(!iw||!ih)return;
  const fi=clFrameInset(R.w,R.h);let matCap=null,r=R;
  if(fi){ // mat + soft shadow first, then the photo clipped to the opening
    ctx.save();ctx.shadowColor=fi.heavy?'rgba(0,0,0,.45)':'rgba(0,0,0,.28)';ctx.shadowBlur=base*(fi.heavy?0.025:0.012);ctx.shadowOffsetY=base*(fi.heavy?0.008:0.003);
    ctx.fillStyle=fi.col;
    if(fi.deckle){ctx.beginPath();clDeckPts(R.w,R.h,i+1).forEach((q,k)=>k?ctx.lineTo(R.x+q[0],R.y+q[1]):ctx.moveTo(R.x+q[0],R.y+q[1]));ctx.closePath();}
    else clRoundRect(ctx,R.x,R.y,R.w,R.h,rad);
    ctx.fill();ctx.restore();
    if(CL.frame==='print')matCap={x:R.x+fi.l,y:R.y+R.h-fi.b,h:fi.b,w:R.w-fi.l-fi.r};
    r={x:R.x+fi.l,y:R.y+fi.t,w:R.w-fi.l-fi.r,h:R.h-fi.t-fi.b};
  }
  ctx.save();if(fi&&!fi.round){ctx.beginPath();ctx.rect(r.x,r.y,r.w,r.h);}else clRoundRect(ctx,r.x,r.y,r.w,r.h,rad);ctx.clip();
  const cover=Math.max(r.w/iw,r.h/ih)*c.scale,dw=iw*cover,dh=ih*cover;
  const mx=Math.max(0,(dw-r.w)/(2*r.w)),my=Math.max(0,(dh-r.h)/(2*r.h)); // keep the image covering the cell
  const ox=Math.min(mx,Math.max(-mx,c.ox)),oy=Math.min(my,Math.max(-my,c.oy));
  ctx.drawImage(img,r.x+(r.w-dw)/2+ox*r.w,r.y+(r.h-dh)/2+oy*r.h,dw,dh);
  const cap=clCaption(i);
  if(cap&&matCap){ctx.restore();ctx.save();ctx.fillStyle=CL.capColor||'#222';ctx.font=`${tg.capPx}px ${fam}`;ctx.textBaseline='middle';ctx.textAlign='left';
    ctx.fillText(cap,matCap.x+tg.capPx*0.6,matCap.y+matCap.h/2,matCap.w-tg.capPx*1.2);}
  else if(cap){if(!CL.capColor){const ch=tg.capPx*2.4,g=ctx.createLinearGradient(0,r.y+r.h-ch,0,r.y+r.h);g.addColorStop(0,'rgba(0,0,0,0)');g.addColorStop(1,'rgba(0,0,0,.55)');
      ctx.fillStyle=g;ctx.fillRect(r.x,r.y+r.h-ch,r.w,ch);}
    ctx.fillStyle=CL.capColor||'#fff';ctx.font=`${tg.capPx}px ${fam}`;ctx.textBaseline='alphabetic';ctx.textAlign='left';
    ctx.fillText(cap,r.x+tg.capPx*0.6,r.y+r.h-tg.capPx*0.55,r.w-tg.capPx*1.2);}
  ctx.restore();
}
function clExport(){
  if(!CL.photos.length){log('Add photos to the collage first','warn');return;}
  const{W,H}=clTargetSize();
  const cv=document.createElement('canvas');cv.width=W;cv.height=H;const ctx=cv.getContext('2d');
  ctx.fillStyle=CL.bg;ctx.fillRect(0,0,W,H);
  if(CL.mode==='freeform')clDrawFreeform(ctx,W,H);
  else{
    const base=Math.min(W,H),gap=CL.inner/1000*base,rad=CL.radius/1000*base,tg=clTextGeom(W,H);
    const rects=clLayoutRects(CL.tree,tg.lx,tg.ly,tg.lw,tg.lh,gap,null);
    const fam=clFontFam();
    if(tg.band){ctx.save();ctx.fillStyle=clTextColor();ctx.font=`600 ${tg.tPx}px ${fam}`;ctx.textAlign='center';ctx.textBaseline='middle';
      ctx.fillText(CL.title,W/2,tg.ty+tg.band/2,W-2*tg.outer);ctx.restore();}
    rects.forEach((r,i)=>clDrawCell(ctx,r,i,base,rad,tg,fam));
  }
  // CHR-218: format/quality choice, optional split into equal square panels for a swipeable
  // Instagram carousel, and saving through saveFiles() — the same path the Effects export uses —
  // so the desktop app's native save and the iOS share sheet work (was a plain <a download>).
  const fmt=(document.getElementById('cl-fmt')||{}).value||'jpg',q=(+((document.getElementById('cl-q')||{}).value||95))/100;
  const mime=fmt==='png'?'image/png':'image/jpeg',split=!!(document.getElementById('cl-split')||{}).checked;
  const panels=split?Math.max(1,Math.round(W/H)):1,pw=Math.floor(W/panels);
  const enc=c=>new Promise(r=>c.toBlob(r,mime,q));
  (async()=>{
    const items=[];
    for(let k=0;k<panels;k++){
      let c=cv;if(panels>1){c=document.createElement('canvas');c.width=pw;c.height=H;c.getContext('2d').drawImage(cv,k*pw,0,pw,H,0,0,pw,H);}
      const b=await enc(c);if(!b){log('Export failed','err');return;}
      items.push({content:new Uint8Array(await b.arrayBuffer()),fname:`collage${panels>1?'_'+(k+1):''}.${fmt}`,mime});
    }
    await saveFiles(items);
    log(`Collage exported (${panels>1?panels+' panels of '+pw+'×'+H:W+'×'+H})`,'ok');
  })();
}
// CHR-237 bounded Book slice. It follows the static-browser approach in Spacerat/photobook:
// keep photo order, paginate contiguous groups, and print one exact-ratio sheet per page
// (https://github.com/Spacerat/photobook). The existing Collage tree, text geometry, frame,
// caption and crop math are reused; book pages live only for this session until catalog linking
// and reopen support are implemented.
let CL_BOOK=null;
function clBookPaginate(assign,pageSize){
  const photos=(assign||[]).map((photoIndex,slot)=>({photoIndex,slot})).filter(x=>Number.isInteger(x.photoIndex)&&x.photoIndex>=0);
  const size=Math.max(1,Math.min(4,Math.floor(+pageSize||4))),pages=[];
  for(let i=0;i<photos.length;i+=size)pages.push(photos.slice(i,i+size));
  return pages;
}
function clBookTree(count){
  const templates=clTemplates(count); // first two are Collage's all-in-row/all-in-column primitives
  const index=count<=2?0:2; // the first balanced split for 3–4 photos; 1 photo is a full page
  return clClone(templates[index]||templates[0]);
}
function clBookReleasePreviews(book){
  (book?.pages||[]).forEach(p=>{if(p.previewUrl)URL.revokeObjectURL(p.previewUrl);p.previewUrl=null;});
}
function clBookCapture(){
  const assigned=CL.assign.slice(),pageSize=+(document.getElementById('cl-book-size')||{}).value||4;
  const pages=clBookPaginate(assigned,pageSize).map(group=>({photos:group,tree:clBookTree(group.length),previewUrl:null}));
  return{photos:CL.photos.slice(),pages,pageSize,aspect:CL.aspect,bg:CL.bg,inner:CL.inner,outer:CL.outer,radius:CL.radius,
    frame:CL.frame,title:CL.title,titlePos:CL.titlePos,titleSize:CL.titleSize,capSize:CL.capSize,capAuto:CL.capAuto,
    cells:CL.cells.map(c=>({...c}))};
}
function clBookCanvas(book,page,pageNo,longSide){
  const old={photos:CL.photos,assign:CL.assign,cells:CL.cells,tree:CL.tree,aspect:CL.aspect,bg:CL.bg,inner:CL.inner,outer:CL.outer,
    radius:CL.radius,frame:CL.frame,title:CL.title,titlePos:CL.titlePos,titleSize:CL.titleSize,capSize:CL.capSize,capAuto:CL.capAuto};
  try{
    CL.photos=book.photos;CL.assign=page.photos.map(x=>x.photoIndex);CL.cells=page.photos.map(x=>book.cells[x.slot]||{scale:1,ox:0,oy:0});CL.tree=page.tree;
    Object.assign(CL,{aspect:book.aspect,bg:book.bg,inner:book.inner,outer:book.outer,radius:book.radius,frame:book.frame,
      title:book.title,titlePos:book.titlePos,titleSize:book.titleSize,capSize:book.capSize,capAuto:book.capAuto});
    const ar=book.aspect[1]/book.aspect[2],W=ar>=1?longSide:Math.round(longSide*ar),H=ar>=1?Math.round(longSide/ar):longSide;
    const cv=document.createElement('canvas');cv.width=W;cv.height=H;const ctx=cv.getContext('2d');if(!ctx)throw new Error('Canvas is unavailable');
    ctx.fillStyle=CL.bg;ctx.fillRect(0,0,W,H);
    const base=Math.min(W,H),gap=CL.inner/1000*base,rad=CL.radius/1000*base,tg=clTextGeom(W,H);
    const rects=clLayoutRects(page.tree,tg.lx,tg.ly,tg.lw,tg.lh,gap,null),fam=clFontFam();
    if(tg.band){ctx.save();ctx.fillStyle=clTextColor();ctx.font=`600 ${tg.tPx}px ${fam}`;ctx.textAlign='center';ctx.textBaseline='middle';
      ctx.fillText(CL.title,W/2,tg.ty+tg.band/2,W-2*tg.outer);ctx.restore();}
    rects.forEach((r,i)=>clDrawCell(ctx,r,i,base,rad,tg,fam));
    const fs=Math.max(12,base*.018),pad=fs*.45,label=`Page ${pageNo} of ${book.pages.length}`;
    ctx.save();ctx.font=`500 ${fs}px ${fam}`;ctx.textAlign='right';ctx.textBaseline='bottom';
    const tw=ctx.measureText(label).width;ctx.fillStyle='rgba(0,0,0,.58)';ctx.fillRect(W-tw-pad*2,H-fs-pad*1.8,tw+pad*2,fs+pad*1.3);
    ctx.fillStyle='#fff';ctx.fillText(label,W-pad,H-pad*.3);ctx.restore();
    return cv;
  }finally{Object.assign(CL,old);}
}
function clBookPaginateHtmlEscape(s){return String(s||'').replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));}
async function clBookCanvasBlob(cv){return new Promise((resolve,reject)=>cv.toBlob(b=>b?resolve(b):reject(new Error('A book page could not be encoded')),'image/jpeg',.94));}
function clBookPaperSettings(book=CL_BOOK){
  const ar=book?.aspect?.[1]/book?.aspect?.[2]||.8,paper=(document.getElementById('cl-book-paper')||{}).value||'photo';
  let width,height;
  if(paper==='a4'){width=8.27;height=11.69;if(ar>1)[width,height]=[height,width];}
  else if(paper==='letter'){width=8.5;height=11;if(ar>1)[width,height]=[height,width];}
  else if(paper==='square'){width=height=8;}
  else{width=ar>=1?8:8*ar;height=ar>=1?8/ar:8;}
  const margin=Math.max(0,Math.min(.5,+((document.getElementById('cl-book-margin')||{}).value||0)));
  return{paper,width,height,margin};
}
function clBookApplyPageSetup(){
  if(!CL_BOOK)return;
  const host=document.getElementById('cl-book-pages');if(!host)return;
  const setup=clBookPaperSettings(CL_BOOK),paperAspect=setup.width/setup.height;
  host.style.setProperty('--book-paper-ar',`${setup.width}/${setup.height}`);
  host.style.setProperty('--book-page-pad',`${(setup.margin/setup.width*100).toFixed(3)}%`);
  host.querySelectorAll('.cl-book-page').forEach(card=>{
    card.dataset.paper=setup.paper;card.dataset.paperWidth=setup.width.toFixed(3);card.dataset.paperHeight=setup.height.toFixed(3);card.dataset.margin=setup.margin.toFixed(2);
    const sheet=card.querySelector('.cl-book-paper');if(sheet)sheet.style.aspectRatio=`${setup.width}/${setup.height}`;
  });
}
async function clBookBuild(){
  if(!CL.photos.length||!CL.assign.some(x=>Number.isInteger(x)&&x>=0)){toast('Assign at least one photo before building a book');return;}
  const b=document.getElementById('cl-book-build');if(b)b.disabled=true;
  try{
    const book=clBookCapture();if(!book.pages.length){toast('No assigned photos to paginate');return;}
    clBookReleasePreviews(CL_BOOK);CL_BOOK=book;
    const host=document.getElementById('cl-book-pages'),review=document.getElementById('cl-book-review'),frame=document.getElementById('cl-frame');
    if(!host||!review||!frame)return;host.innerHTML='';
    const ar=book.aspect[1]/book.aspect[2];host.style.setProperty('--book-ar',`${book.aspect[1]}/${book.aspect[2]}`);
    const label=document.getElementById('cl-book-count');if(label)label.textContent=`Book preview · ${book.pages.length} page${book.pages.length===1?'':'s'} · ${book.pages.reduce((n,p)=>n+p.photos.length,0)} photos`;
    review.classList.add('on');frame.style.display='none';
    for(let i=0;i<book.pages.length;i++){
      const page=book.pages[i],cv=clBookCanvas(book,page,i+1,420);
      page.previewUrl=URL.createObjectURL(await clBookCanvasBlob(cv));cv.width=cv.height=0;
      const card=document.createElement('article');card.className='cl-book-page';card.dataset.page=String(i);card.dataset.photoIndices=page.photos.map(x=>x.photoIndex).join(',');
      const sheet=document.createElement('div');sheet.className='cl-book-paper';sheet.style.aspectRatio='var(--book-paper-ar)';
      const im=document.createElement('img');im.src=page.previewUrl;im.alt=`Book page ${i+1}`;im.style.aspectRatio=`${ar}`;sheet.appendChild(im);card.appendChild(sheet);
      const caption=document.createElement('div');caption.className='cl-book-page-label';caption.innerHTML=`<span>Page ${i+1} · ${page.photos.length} photo${page.photos.length===1?'':'s'}</span>`;
      const controls=document.createElement('span');
      const up=document.createElement('button');up.className='btn bgh';up.type='button';up.innerHTML=icon('chevron',12);up.firstElementChild.style.transform='rotate(180deg)';up.setAttribute('aria-label',`Move page ${i+1} earlier`);up.disabled=i===0;up.onclick=()=>clBookMove(i,-1);
      const down=document.createElement('button');down.className='btn bgh';down.type='button';down.innerHTML=icon('chevron',12);down.setAttribute('aria-label',`Move page ${i+1} later`);down.disabled=i===book.pages.length-1;down.onclick=()=>clBookMove(i,1);
      controls.append(up,down);caption.appendChild(controls);card.appendChild(caption);host.appendChild(card);
    }
    clBookApplyPageSetup();
    toast('Book pages ready to preview or print',true);
  }catch(e){toast(`Could not build book: ${String(e?.message||e)}`,false);}
  finally{if(b)b.disabled=false;}
}
async function clBookMove(index,delta){
  if(!CL_BOOK)return;const next=index+delta;if(next<0||next>=CL_BOOK.pages.length)return;
  [CL_BOOK.pages[index],CL_BOOK.pages[next]]=[CL_BOOK.pages[next],CL_BOOK.pages[index]];
  // Re-render only the small preview to keep page numbering in sync with the final print output.
  await clBookBuildFromState();
}
async function clBookBuildFromState(){
  if(!CL_BOOK)return;const book=CL_BOOK,host=document.getElementById('cl-book-pages');if(!host)return;
  clBookReleasePreviews(book);host.innerHTML='';const ar=book.aspect[1]/book.aspect[2];
  for(let i=0;i<book.pages.length;i++){
    const page=book.pages[i],cv=clBookCanvas(book,page,i+1,420);page.previewUrl=URL.createObjectURL(await clBookCanvasBlob(cv));cv.width=cv.height=0;
    const card=document.createElement('article');card.className='cl-book-page';card.dataset.page=String(i);card.dataset.photoIndices=page.photos.map(x=>x.photoIndex).join(',');
    const sheet=document.createElement('div');sheet.className='cl-book-paper';sheet.style.aspectRatio='var(--book-paper-ar)';
    const im=document.createElement('img');im.src=page.previewUrl;im.alt=`Book page ${i+1}`;im.style.aspectRatio=`${ar}`;sheet.appendChild(im);card.appendChild(sheet);
    const caption=document.createElement('div');caption.className='cl-book-page-label';caption.innerHTML=`<span>Page ${i+1} · ${page.photos.length} photo${page.photos.length===1?'':'s'}</span>`;
    const controls=document.createElement('span');
    const up=document.createElement('button');up.className='btn bgh';up.type='button';up.innerHTML=icon('chevron',12);up.firstElementChild.style.transform='rotate(180deg)';up.setAttribute('aria-label',`Move page ${i+1} earlier`);up.disabled=i===0;up.onclick=()=>clBookMove(i,-1);
    const down=document.createElement('button');down.className='btn bgh';down.type='button';down.innerHTML=icon('chevron',12);down.setAttribute('aria-label',`Move page ${i+1} later`);down.disabled=i===book.pages.length-1;down.onclick=()=>clBookMove(i,1);
    controls.append(up,down);caption.appendChild(controls);card.appendChild(caption);host.appendChild(card);
  }
  clBookApplyPageSetup();
}