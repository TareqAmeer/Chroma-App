function clSetTemplate(idx,reset){
  CL.templateIdx=idx;CL.tree=clClone(CL.templates[idx]);
  const lc=clLeafCount(CL.tree);
  if(reset||!CL.assign.length){CL.assign=[];for(let i=0;i<lc;i++)CL.assign.push(i<CL.photos.length?i:null);}
  else{while(CL.assign.length<lc)CL.assign.push(CL.assign.length<CL.photos.length?CL.assign.length:null);CL.assign.length=lc;}
  CL.cells=[];for(let i=0;i<lc;i++)CL.cells.push({scale:1,ox:0,oy:0});
  CL.sel=-1;clHideCellPanel();clMarkShapes();clRenderFrame();
}
function clRebuildShapes(){
  const host=document.getElementById('cl-shapes');if(!host)return;host.innerHTML='';
  const hint=document.getElementById('cl-shape-hint');
  if(!CL.photos.length){if(hint)hint.textContent='Add photos to see layout options.';return;}
  if(hint)hint.textContent=CL.photos.length+' photo'+(CL.photos.length>1?'s':'')+' — pick an arrangement.';
  CL.templates.forEach((t,i)=>{
    const rects=clLayoutRects(clClone(t),0,0,100,100,3,null);
    const svg='<svg viewBox="0 0 100 100">'+rects.map(r=>`<rect x="${r.x}" y="${r.y}" width="${Math.max(0,r.w)}" height="${Math.max(0,r.h)}" rx="2" fill="currentColor" opacity=".5"/>`).join('')+'</svg>';
    const b=document.createElement('div');b.className='cl-shape'+(i===CL.templateIdx?' on':'');b.style.color=t._saved?'var(--acc)':'var(--mut)';b.innerHTML=svg;
    if(t._saved){b.title=t._saved+' — saved layout (right-click to delete)';b.oncontextmenu=e=>{e.preventDefault();confirmModal(`Delete saved layout "${t._saved}"?`,'Delete').then(ok=>{if(ok)clDeleteLayout(t._saved);});};}
    b.onclick=()=>{if(t._saved)clApplySavedOpts(t._saved);clSetTemplate(i,false);};host.appendChild(b);
  });
}
function clMarkShapes(){document.querySelectorAll('#cl-shapes .cl-shape').forEach((el,i)=>el.classList.toggle('on',i===CL.templateIdx));}
function clRenderTray(){
  const tray=document.getElementById('cl-tray');if(!tray)return;tray.innerHTML='';
  CL.photos.forEach((p,i)=>{
    const t=document.createElement('div');t.className='cl-thumb';t.draggable=true;t.setAttribute('role','button');t.tabIndex=0;t.setAttribute('aria-label',`Add ${p.name||'photo'} to scrapbook`);
    t.innerHTML=`<img src="${p.url}" alt=""><div class="cl-thumb-x" title="Remove">${icon('close',12)}</div>`;
    t.addEventListener('dragstart',e=>{e.dataTransfer.setData('text/plain','photo:'+i);e.dataTransfer.effectAllowed='copy';});
    t.addEventListener('click',e=>{if(e.target.closest('.cl-thumb-x'))return;if(CL.mode==='freeform')clFreeAddPhoto(i);});
    t.addEventListener('keydown',e=>{if(CL.mode==='freeform'&&(e.key==='Enter'||e.key===' ')){e.preventDefault();clFreeAddPhoto(i);}});
    t.querySelector('.cl-thumb-x').onclick=e=>{e.stopPropagation();clRemovePhoto(i);};
    tray.appendChild(t);
  });
}
function clRemovePhoto(i){
  const selectedPhoto=CL.freeItems[CL.freeSel]?.photo;
  clRevokePhoto(CL.photos[i]);CL.photos.splice(i,1);
  CL.assign=CL.assign.map(a=>a==null?null:(a===i?null:(a>i?a-1:a)));
  CL.freeItems=CL.freeItems.filter(a=>a.photo!==i).map(a=>({...a,photo:a.photo>i?a.photo-1:a.photo}));
  CL.freeSel=selectedPhoto==null||selectedPhoto===i?-1:CL.freeItems.findIndex(a=>a.photo===(selectedPhoto>i?selectedPhoto-1:selectedPhoto));
  clPhotosChanged();
}
// CHR-215: one place decides where the title band goes and how big text is, in units of the
// frame's short side — so the on-screen frame and the exported file always match.
function clTextGeom(W,H){
  const base=Math.min(W,H),outer=CL.outer/1000*base;
  const tPx=CL.title.trim()?CL.titleSize/1000*base:0,band=tPx?tPx*1.9:0;
  return{base,outer,tPx,band,capPx:CL.capSize/1000*base,
    lx:outer,ly:outer+(CL.titlePos==='top'?band:0),lw:W-2*outer,lh:H-2*outer-band,
    ty:CL.titlePos==='top'?outer:H-outer-band};
}
function clTextColor(){if(CL.titleColor)return CL.titleColor;const h=CL.bg.replace('#','');const n=parseInt(h.length===3?h.replace(/./g,'$&$&'):h,16)||0;
  const l=(0.299*(n>>16&255)+0.587*(n>>8&255)+0.114*(n&255))/255;return l<0.55?'#ffffff':'#111111';}
// CHR-217: per-cell photo frames. Returns the photo's inset inside its cell (px) and the mat
// colour; "print" is the instant-print shape (thick bottom, where its caption is written).
function clFrameInset(w,h){
  const m=Math.min(w,h);
  if(CL.frame==='keyline'){const k=Math.max(2,m*0.015);return{t:k,r:k,b:k,l:k,col:'#ffffff'};}
  if(CL.frame==='mat'){const k=m*0.05;return{t:k,r:k,b:k,l:k,col:'#ffffff'};}
  if(CL.frame==='print'){const k=m*0.055;return{t:k,r:k,b:k*3.6,l:k,col:'#fbfaf6'};}
  if(CL.frame==='deckle'){const k=m*0.07;return{t:k,r:k,b:k,l:k,col:'#f6f1e6',deckle:true};}
  if(CL.frame==='shadow')return{t:0,r:0,b:0,l:0,col:'#ffffff',round:true,heavy:true};
  return null;
}
// CHR-217: deckled paper edge. One deterministic outline (fractions of the cell, so the preview
// polygon and the exported path are the same shape at any size); seeded per cell.
function clDeckPts(w,h,seed){
  const m=Math.min(w,h),amp=m*0.014,nx=Math.max(8,Math.round(w/m*46)),ny=Math.max(8,Math.round(h/m*46));
  let a=(seed*2654435761+12345)>>>0;const rnd=()=>{a=(a+0x6D2B79F5)>>>0;let t=a;t=Math.imul(t^t>>>15,t|1);t^=t+Math.imul(t^t>>>7,t|61);return((t^t>>>14)>>>0)/4294967296;};
  const j=()=>rnd()*amp,pts=[];
  for(let i=0;i<nx;i++)pts.push([w*i/nx,j()]);
  for(let i=0;i<ny;i++)pts.push([w-j(),h*i/ny]);
  for(let i=0;i<nx;i++)pts.push([w-w*i/nx,h-j()]);
  for(let i=0;i<ny;i++)pts.push([j(),h-h*i/ny]);
  return pts;
}
function clFontFam(){return CL.font||getComputedStyle(document.body).fontFamily||'sans-serif';}
// CHR-215: automatic caption info (file name, date, camera, film look). Each part is simply left
// out when the file carries no such metadata, so a stripped photo gives an empty caption, never "undefined".
function clPhotoDate(p){const e=p.exif&&p.exif.date;if(e&&/^\d{4}[:\-]\d\d[:\-]\d\d/.test(e))return e.slice(0,10).replace(/:/g,'-');
  if(p.mtime>0){try{return new Date(p.mtime).toISOString().slice(0,10);}catch(x){}}return'';}
function clAutoCaption(p){const parts=[];
  if(CL.capAuto){const n=String(p.name||'').replace(/\.[^.]+$/,'');if(n)parts.push(n);}
  if(CL.capDate){const d=clPhotoDate(p);if(d)parts.push(d);}
  if(CL.capCam&&p.exif){const mk=String(p.exif.make||'').trim(),md=String(p.exif.model||'').trim();
    const c=md?(mk&&md.toLowerCase().indexOf(mk.split(' ')[0].toLowerCase())!==0?mk+' '+md:md):mk;if(c)parts.push(c);}
  if(CL.capLook&&CL.edits&&(p.item||CL.oneLook)){const l=clLookName();if(l)parts.push(l);}
  return parts.join(' · ');}
function clCaption(i){const p=CL.photos[CL.assign[i]];if(!p)return'';return(p.caption!=null&&p.caption!=='')?p.caption:clAutoCaption(p);}
function clSetCaption(v){const p=CL.photos[CL.assign[CL.sel]];if(!p)return;p.caption=v;clRenderFrame();}
function clRenderFrame(){
  const stage=document.getElementById('cl-stage'),frame=document.getElementById('cl-frame');if(!stage||!frame)return;
  if(!CL.photos.length||!CL.tree){frame.style.display='none';return;}
  frame.style.display='block';
  const availW=stage.clientWidth-36,availH=stage.clientHeight-36;
  const ar=CL.aspect[1]/CL.aspect[2];
  let fw=availW,fh=fw/ar;if(fh>availH){fh=availH;fw=fh*ar;}
  CL.frameW=fw;CL.frameH=fh;
  frame.style.width=fw+'px';frame.style.height=fh+'px';frame.style.background=CL.bg;
  if(CL.mode==='freeform'){clEnsureFreeItems(fw,fh);clRenderFreeform(frame,fw,fh);return;}
  frame.style.overflow='';frame.ondrop=null;frame.ondragover=null;
  const base=Math.min(fw,fh),gap=CL.inner/1000*base,rad=CL.radius/1000*base,tg=clTextGeom(fw,fh);
  CL.dividers=[];
  const rects=clLayoutRects(CL.tree,tg.lx,tg.ly,tg.lw,tg.lh,gap,CL.dividers);
  frame.innerHTML='';
  if(tg.band){const t=document.createElement('div');t.className='cl-title';t.textContent=CL.title;
    t.style.cssText=`top:${tg.ty}px;height:${tg.band}px;font-size:${tg.tPx}px;color:${clTextColor()};${CL.font?'font-family:'+CL.font.replace(/;/g,'')+';':''}`;frame.appendChild(t);}
  rects.forEach((r,i)=>{
    const cell=document.createElement('div');cell.className='cl-cell'+(i===CL.sel?' sel':'');
    cell.style.cssText=`left:${r.x}px;top:${r.y}px;width:${r.w}px;height:${r.h}px;border-radius:${rad}px`;
    const pIdx=CL.assign[i];
    const hasPhoto=pIdx!=null&&CL.photos[pIdx];
    let im=null;
    const fi=hasPhoto&&clFrameInset(r.w,r.h);let host=cell;
    if(fi){cell.classList.add('cl-framed');cell.style.background=fi.col;host=document.createElement('div');host.className='cl-in';
      if(fi.heavy)cell.style.boxShadow='0 8px 22px rgba(0,0,0,.45)';
      if(fi.deckle){ // jagged paper edge: the shadow lives on a sibling because clip-path would cut a box-shadow off
        const pts='polygon('+clDeckPts(r.w,r.h,i+1).map(q=>q[0].toFixed(1)+'px '+q[1].toFixed(1)+'px').join(',')+')';
        cell.classList.add('cl-deckle');cell.style.clipPath=pts;cell.style.boxShadow='none';cell.style.borderRadius='0';
        const sh=document.createElement('div');sh.className='cl-deck-sh';sh.style.cssText=`left:${r.x}px;top:${r.y}px;width:${r.w}px;height:${r.h}px`;
        const pp=document.createElement('div');pp.style.cssText=`position:absolute;inset:0;background:${fi.col};clip-path:${pts}`;sh.appendChild(pp);frame.appendChild(sh);}
      host.style.cssText=`left:${fi.l}px;top:${fi.t}px;right:${fi.r}px;bottom:${fi.b}px`;cell.appendChild(host);}
    if(hasPhoto){im=document.createElement('img');im.alt='';im.src=CL.photos[pIdx].url;host.appendChild(im);cell.classList.add('has-photo');}
    else cell.innerHTML='<div class="cl-cell-empty">'+icon('plus',22)+'</div>';
    cell.dataset.i=i;cell.draggable=false; // assigned cells pan on drag; rearrange via the tray
    const cap=hasPhoto&&clCaption(i);
    if(cap){const c=document.createElement('div');c.className='cl-cap';c.textContent=cap;c.style.fontSize=tg.capPx+'px';
      if(CL.font)c.style.fontFamily=CL.font;if(CL.capColor){c.style.color=CL.capColor;c.style.background='none';}
      if(CL.frame==='print'){c.classList.add('cl-cap-mat');c.style.height=fi.b+'px';c.style.left=fi.l+'px';cell.appendChild(c);}else host.appendChild(c);}
    clWireCell(cell,i,r);frame.appendChild(cell);
    if(im){ // cell is now in the DOM (real size) — position the photo (cover-fit + clamped offset)
      const[iw,ih]=clNat(i);
      const place=()=>clApplyTransform(im,CL.cells[i],iw||im.naturalWidth,ih||im.naturalHeight);
      im.onload=place;place();
    }
  });
  CL.dividers.forEach(d=>{
    const el=document.createElement('div');el.className='cl-div '+d.axis;
    if(d.axis==='v')el.style.cssText=`left:${d.x}px;top:${d.y}px;height:${d.len}px`;
    else el.style.cssText=`top:${d.y}px;left:${d.x}px;width:${d.len}px`;
    clWireDivider(el,d);frame.appendChild(el);
  });
}
function clEnsureFreeItems(fw,fh){
  const have=new Set(CL.freeItems.map(x=>x.photo));
  CL.photos.forEach((p,i)=>{if(have.has(i))return;const iw=p.img.naturalWidth||p.img.width||1,ih=p.img.naturalHeight||p.img.height||1;
    const w=40,h=w*(fw/fh)/(iw/ih),col=CL.freeItems.length%2,row=Math.floor(CL.freeItems.length/2);
    CL.freeItems.push({photo:i,x:28+col*44,y:38+row*24,w,h,rotation:0});});
}
function clSetMode(mode){
  if(mode!=='grid'&&mode!=='freeform')return;CL.mode=mode;
  const panel=document.getElementById('panel-collage');if(panel)panel.classList.toggle('cl-freeform',mode==='freeform');
  const grid=document.getElementById('cl-mode-grid'),free=document.getElementById('cl-mode-free'),hint=document.getElementById('cl-free-hint');
  if(grid){grid.setAttribute('aria-pressed',String(mode==='grid'));grid.className='btn '+(mode==='grid'?'bpri':'bsec');}
  if(free){free.setAttribute('aria-pressed',String(mode==='freeform'));free.className='btn '+(mode==='freeform'?'bpri':'bsec');}
  if(hint)hint.style.display=mode==='freeform'?'block':'none';
  if(mode==='freeform'){clEnsureFreeItems(CL.frameW||1,CL.frameH||1);if(CL.freeSel<0&&CL.freeItems.length)CL.freeSel=0;clUpdateFreeSelection();}
  else if(CL.sel<0)clHideCellPanel();
  clRenderFrame();
}
function clRenderFreeform(frame,fw,fh){
  frame.innerHTML='';frame.style.overflow='hidden';frame.ondragover=e=>e.preventDefault();frame.ondrop=clFreeDrop;
  CL.freeItems.forEach((it,i)=>{
    const p=CL.photos[it.photo];if(!p||!p.img)return;
    const box=document.createElement('div');box.className='cl-free-item'+(i===CL.freeSel?' sel':'');box.dataset.i=i;
    box.setAttribute('role','button');box.setAttribute('aria-label',`${p.name||'Photo '+(it.photo+1)}, scrapbook layer ${i+1}`);box.setAttribute('aria-pressed',String(i===CL.freeSel));
    box.style.cssText=`left:${it.x}%;top:${it.y}%;width:${it.w}%;height:${it.h}%;z-index:${i+1};transform:translate(-50%,-50%) rotate(${it.rotation}deg)`;
    const im=document.createElement('img');im.alt=p.name||'';im.src=p.url;box.appendChild(im);
    const layer=document.createElement('button');layer.type='button';layer.className='cl-free-order';layer.title='Select scrapbook photo';layer.setAttribute('aria-label','Select scrapbook photo');layer.textContent=String(i+1);box.appendChild(layer);
    const resize=document.createElement('div');resize.className='cl-free-resize';resize.setAttribute('role','separator');resize.setAttribute('aria-label','Resize photo');box.appendChild(resize);
    clWireFreeItem(box,resize,i,fw,fh);frame.appendChild(box);
  });
  clUpdateFreeSelection();
}
function clUpdateFreeSelection(){
  document.querySelectorAll('#cl-frame .cl-free-item').forEach((el,i)=>{el.classList.toggle('sel',i===CL.freeSel);el.setAttribute('aria-pressed',String(i===CL.freeSel));});
  const panel=document.getElementById('cl-cellpanel');if(!panel)return;
  panel.classList.toggle('cl-has-sel',CL.mode==='freeform'?CL.freeSel>=0:CL.sel>=0);
  const controls=document.getElementById('cl-free-controls');if(controls)controls.style.display=CL.mode==='freeform'&&CL.freeSel>=0?'block':'none';
  if(CL.mode==='freeform'&&CL.freeSel>=0){const it=CL.freeItems[CL.freeSel],rot=document.getElementById('cl-free-rotation'),val=document.getElementById('cl-free-rotation-v');
    if(rot)rot.value=it.rotation;if(val)val.textContent=it.rotation+'°';
    const cap=document.getElementById('cl-caption'),p=CL.photos[it.photo];if(cap)cap.value=(p&&p.caption)||'';}
  if(document.body.classList.contains('mobile-cl')&&CL.mode==='freeform'&&CL.freeSel>=0){clBuildNav();clSection('sel');}
}
function clFreeSelect(i){CL.freeSel=i;clUpdateFreeSelection();}
function clFreeRotate(v){const it=CL.freeItems[CL.freeSel];if(!it)return;it.rotation=Math.max(-180,Math.min(180,+v||0));const val=document.getElementById('cl-free-rotation-v');if(val)val.textContent=it.rotation+'°';const box=document.querySelector(`#cl-frame .cl-free-item[data-i="${CL.freeSel}"]`);if(box)box.style.transform=`translate(-50%,-50%) rotate(${it.rotation}deg)`;}
function clFreeLayer(step){const i=CL.freeSel,j=i+step;if(i<0||j<0||j>=CL.freeItems.length)return;const a=CL.freeItems[i];CL.freeItems[i]=CL.freeItems[j];CL.freeItems[j]=a;CL.freeSel=j;clRenderFrame();}
function clWireFreeItem(box,resize,i,fw,fh){
  box.addEventListener('pointerdown',e=>{if(e.target===resize||e.target.classList.contains('cl-free-order'))return;e.preventDefault();e.stopPropagation();clFreeSelect(i);
    const it=CL.freeItems[i],sx=e.clientX,sy=e.clientY,ox=it.x,oy=it.y,r=box.parentElement.getBoundingClientRect();try{box.setPointerCapture(e.pointerId)}catch(_){}
    const mv=ev=>{it.x=Math.max(-20,Math.min(120,ox+(ev.clientX-sx)/r.width*100));it.y=Math.max(-20,Math.min(120,oy+(ev.clientY-sy)/r.height*100));box.style.left=it.x+'%';box.style.top=it.y+'%';};
    const up=()=>{box.removeEventListener('pointermove',mv);box.removeEventListener('pointerup',up);clRenderFrame();};box.addEventListener('pointermove',mv);box.addEventListener('pointerup',up);
  });
  box.addEventListener('click',e=>{e.stopPropagation();clFreeSelect(i);});
  box.querySelector('.cl-free-order').onclick=e=>{e.stopPropagation();clFreeSelect(i);};
  resize.addEventListener('pointerdown',e=>{e.preventDefault();e.stopPropagation();clFreeSelect(i);const it=CL.freeItems[i],sx=e.clientX,w0=it.w,r=box.parentElement.getBoundingClientRect();
    const mv=ev=>{it.w=Math.max(10,Math.min(120,w0+(ev.clientX-sx)/r.width*100));const p=CL.photos[it.photo],iw=p.img.naturalWidth||p.img.width||1,ih=p.img.naturalHeight||p.img.height||1;it.h=it.w*(r.width/r.height)/(iw/ih);box.style.width=it.w+'%';box.style.height=it.h+'%';};
    const up=()=>{document.removeEventListener('pointermove',mv);document.removeEventListener('pointerup',up);clRenderFrame();};document.addEventListener('pointermove',mv);document.addEventListener('pointerup',up);
  });
}
function clFreeAddPhoto(photo,x,y){
  let i=CL.freeItems.findIndex(a=>a.photo===photo);
  if(i<0){const p=CL.photos[photo];if(!p)return;const iw=p.img.naturalWidth||p.img.width||1,ih=p.img.naturalHeight||p.img.height||1,w=42;
    CL.freeItems.push({photo,x:x==null?50:x,y:y==null?50:y,w,h:w*(CL.frameW/CL.frameH)/(iw/ih),rotation:0});i=CL.freeItems.length-1;}
  else if(x!=null&&y!=null){CL.freeItems[i].x=x;CL.freeItems[i].y=y;}
  CL.freeSel=i;clRenderFrame();
}
function clFreeDrop(e){e.preventDefault();const d=e.dataTransfer&&e.dataTransfer.getData('text/plain');if(!d||d.indexOf('photo:')!==0)return;
  const r=document.getElementById('cl-frame').getBoundingClientRect(),x=(e.clientX-r.left)/r.width*100,y=(e.clientY-r.top)/r.height*100;clFreeAddPhoto(+d.slice(6),Math.max(-20,Math.min(120,x)),Math.max(-20,Math.min(120,y)));}
function clNat(i){const p=CL.photos[CL.assign[i]];return p?[p.img.naturalWidth||p.img.width||1,p.img.naturalHeight||p.img.height||1]:[1,1];}
// Position the photo exactly like clExport (cover-scale + centred + offset), and CLAMP the
// offset so the image always fully covers the cell — so dragging only reframes within the
// photo and never reveals the cell background. ox/oy are stored as a fraction of the cell.
function clApplyTransform(im,c,iw,ih){
  const cell=im.parentElement;if(!cell)return;
  const cw=cell.clientWidth,ch=cell.clientHeight;if(!cw||!ch)return;
  iw=iw||im.naturalWidth||1;ih=ih||im.naturalHeight||1;
  const cover=Math.max(cw/iw,ch/ih)*c.scale,dw=iw*cover,dh=ih*cover;
  const mx=Math.max(0,(dw-cw)/(2*cw)),my=Math.max(0,(dh-ch)/(2*ch)); // pannable half-range
  c.ox=Math.min(mx,Math.max(-mx,c.ox));c.oy=Math.min(my,Math.max(-my,c.oy));
  im.style.width=dw+'px';im.style.height=dh+'px';
  im.style.left=((cw-dw)/2+c.ox*cw)+'px';im.style.top=((ch-dh)/2+c.oy*ch)+'px';
}
function clWireCell(cell,i,r){
  cell.onclick=()=>{if(cell._panned){cell._panned=false;return;}clSelectCell(i);};
  cell.addEventListener('wheel',e=>{e.preventDefault();const c=CL.cells[i];if(!c||CL.assign[i]==null)return;
    c.scale=Math.min(5,Math.max(1,c.scale*(e.deltaY<0?1.08:1/1.08)));const im=cell.querySelector('img');const[iw,ih]=clNat(i);if(im)clApplyTransform(im,c,iw,ih);if(i===CL.sel)clSyncZoom();},{passive:false});
  // Drag a photo to reposition it within its frame (any cell, no pre-selection needed).
  cell.addEventListener('pointerdown',e=>{
    if(CL.assign[i]==null||e.button!==0)return;
    if(i!==CL.sel)clSelectCell(i);          // auto-select so the very first drag reframes
    const c=CL.cells[i],im=cell.querySelector('img');if(!im)return;e.preventDefault();
    const[iw,ih]=clNat(i);
    const sx=e.clientX,sy=e.clientY,ox0=c.ox,oy0=c.oy;cell._panned=false;
    try{cell.setPointerCapture(e.pointerId);}catch(_){}
    const mv=ev=>{if(Math.abs(ev.clientX-sx)+Math.abs(ev.clientY-sy)>3)cell._panned=true;c.ox=ox0+(ev.clientX-sx)/r.w;c.oy=oy0+(ev.clientY-sy)/r.h;clApplyTransform(im,c,iw,ih);};
    const up=()=>{cell.removeEventListener('pointermove',mv);cell.removeEventListener('pointerup',up);};
    cell.addEventListener('pointermove',mv);cell.addEventListener('pointerup',up);
  });
  cell.addEventListener('dragstart',e=>{e.dataTransfer.setData('text/plain','cell:'+i);e.dataTransfer.effectAllowed='move';});
  cell.addEventListener('dragover',e=>{e.preventDefault();cell.classList.add('dragover');});
  cell.addEventListener('dragleave',()=>cell.classList.remove('dragover'));
  cell.addEventListener('drop',e=>{e.preventDefault();cell.classList.remove('dragover');
    const d=e.dataTransfer.getData('text/plain');
    if(d.indexOf('cell:')===0){const src=+d.slice(5);if(src===i)return;
      const a=CL.assign[src];CL.assign[src]=CL.assign[i];CL.assign[i]=a;
      const t=CL.cells[src];CL.cells[src]=CL.cells[i];CL.cells[i]=t;clRenderFrame();}
    else if(d.indexOf('photo:')===0){CL.assign[i]=+d.slice(6);CL.cells[i]={scale:1,ox:0,oy:0};clRenderFrame();}
  });
}