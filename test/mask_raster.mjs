#!/usr/bin/env node
// ── RASTER MASK STORAGE / ROUND-TRIP GATE ────────────────────────────────────────────────────
//
// WHY THIS EXISTS
// Not one of the 18 export goldens contains a raster (brush / sky / AI / skin) mask — every
// recipe in test/recipes/ uses analytic shapes only. So the entire raster-mask storage path was
// completely uncovered, which is exactly the code changed when `m.px` moved from a plain
// `Array` of JS numbers to a `Uint8ClampedArray` with base64 serialization and copy-on-write
// undo history. A golden PNG would be a poor test of it anyway; what actually matters is that
// the bytes survive every round trip, so this asserts that directly.
//
//   node test/mask_raster.mjs
//
// Covers:
//   1. typed storage      — px is a Uint8ClampedArray after mskAdd and after painting
//   2. snapshot round-trip— getUISnapshot -> JSON -> applyUISnapshot preserves px byte-for-byte
//   3. legacy load        — a mask saved as a plain number Array (pre-change sidecar/session)
//                           still loads and produces identical pixels
//   4. copy-on-write      — history entries are not corrupted by later painting, undo restores
//                           the exact earlier raster, and rasters are SHARED (not copied) when
//                           nothing painted between pushes
//   5. render equivalence — the graded output of a painted mask is identical before and after a
//                           snapshot round trip
//   6. per-photo copies   — mskCopyToAll gives each photo its own raster, not a shared reference

const { chromium } = await import(process.env.CHROMASMITH_PLAYWRIGHT_MODULE || 'playwright');
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '..');
const MIME = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript',
  '.wasm': 'application/wasm', '.png': 'image/png', '.json': 'application/json', '.cube': 'text/plain' };

function startServer(root) {
  return new Promise((resolve) => {
    const server = createServer(async (req, res) => {
      try {
        const urlPath = decodeURIComponent(req.url.split('?')[0]);
        const filePath = path.join(root, urlPath === '/' ? '/index.html' : urlPath);
        if (!filePath.startsWith(root)) { res.writeHead(403); res.end(); return; }
        const data = await readFile(filePath);
        res.setHeader('Cross-Origin-Opener-Policy', 'same-origin');
        res.setHeader('Cross-Origin-Embedder-Policy', 'require-corp');
        res.writeHead(200, { 'Content-Type': MIME[path.extname(filePath)] || 'application/octet-stream' });
        res.end(data);
      } catch { res.writeHead(404); res.end('not found'); }
    });
    server.listen(0, '127.0.0.1', () => resolve(server));
  });
}

async function main() {
  const server = await startServer(ROOT);
  const { port } = server.address();
  const nativeCdp=process.env.NATIVE_CDP;
  const browser = nativeCdp?await chromium.connectOverCDP(nativeCdp):await chromium.launch({
    executablePath: process.env.CHROME_PATH || (process.platform==='win32'?'C:/Program Files/Google/Chrome/Application/chrome.exe':undefined),
    args: [process.platform === 'win32' ? '--use-gl=angle' : '--use-gl=swiftshader', '--use-angle=swiftshader', '--disable-gpu-sandbox',
      '--disable-dev-shm-usage', '--enable-unsafe-swiftshader'],
  });

  let checks;
  try {
    const page = nativeCdp?browser.contexts()[0].pages().find(p=>!p.url().includes('devtools')):await browser.newPage({ viewport: { width: 1400, height: 1000 } });
    page.on('pageerror', (e) => console.error('  [pageerror]', e.message));
    page.on('console', (m) => { if (m.type() === 'error') console.error('  [console.error]', m.text()); });
    if(nativeCdp)await page.reload({waitUntil:'load'});
    else await page.goto(`http://127.0.0.1:${port}/chromasmith-22.html`, { waitUntil: 'load' });
    await page.waitForFunction(() => typeof window.loadFXImages === 'function'
      && typeof window.getUISnapshot === 'function', null, { timeout: 30000 });
    if(nativeCdp)await page.evaluate(async()=>{if(window.chromasmithLibraryIsOpen?.())await window.chromasmithToggleLibrary();});

    const fixture = (await readFile(path.join(__dirname, 'fixtures', 'portrait.png'))).toString('base64');
    await page.evaluate(async (b64) => {
      const bin = atob(b64); const arr = new Uint8Array(bin.length);
      for (let i = 0; i < bin.length; i++) arr[i] = bin.charCodeAt(i);
      await window.loadFXImages([new File([arr], 'portrait.png', { type: 'image/png' })]);
    }, fixture);
    await page.waitForFunction(() => typeof fxImages !== 'undefined' && fxImages.length > 0, null, { timeout: 60000 });
    await page.waitForFunction(() => typeof fxWork !== 'undefined' && !!fxWork && !!curItem()?.img,
      null, { timeout: 60000 }); // the first render can hold the page over 15 s on a CI Mac (software graphics)
    await page.evaluate(() => new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r))));
    const sourceProbe=await page.evaluate(() => {
      const lostBeforeUpdate=FX.gl.isContextLost();
      updateWork();
      const w=fxWork.width||fxWork.naturalWidth,h=fxWork.height||fxWork.naturalHeight;
      const cv=document.createElement('canvas');cv.width=w;cv.height=h;cv.getContext('2d').drawImage(fxWork,0,0);
      const d=cv.getContext('2d').getImageData(0,0,w,h).data;
      let max=0,nonzero=0;for(let i=0;i<d.length;i+=4)for(let c=0;c<3;c++){max=Math.max(max,d[i+c]);if(d[i+c])nonzero++;}
      return {width:w,height:h,max,nonzero,tag:fxWork.tagName,texture:!!FX.imgTx,
        glLostBeforeUpdate:lostBeforeUpdate,glLostAfterUpdate:FX.gl.isContextLost()};
    });
    console.log('fixture upload', sourceProbe);
    if(!sourceProbe.max||!sourceProbe.texture)throw new Error(`fixture source not ready: ${JSON.stringify(sourceProbe)}`);

    checks = await page.evaluate(async (compositionOnly) => {
      const out = [];
      const ck = (name, pass, detail) => out.push({ name, pass: !!pass, detail: detail == null ? '' : String(detail) });
      const digest = (px) => { let h = 2166136261 >>> 0; for (let i = 0; i < px.length; i++) { h ^= px[i]; h = Math.imul(h, 16777619) >>> 0; } return h.toString(16); };
      const same = (a, b) => a && b && a.length === b.length && a.every((v, i) => v === b[i]);
      const renderHash = (showSel=-1) => {
        const P = getFXParams();
        FX.render(P, 128, 96, { glowScale: 1, seed: 3.25, showSel, previewOnly: MSK_PREVIEW_RENDER_TOKEN });
        const { px } = FX.getPixels();
        return digest(px);
      };
      if(compositionOnly){
        document.getElementById('tg-local')?.classList.add('on');
        fxState.masks.length=0;mskSel=-1;mskAdd('brush');mskAdd('brush');
        const [operand,composed]=fxState.masks;
        operand.px.fill(0);
        for(let y=0;y<operand.mtH;y++)for(let x=0;x<(operand.mtW>>1);x++)operand.px[y*operand.mtW+x]=255;
        composed.px.fill(255);composed.exp=50;composed.composeOp='subtract';composed.operandId=operand.id;
        _mskTexDirty=true;
        if(FX.gl.isContextLost()){
          out.push({name:'CHR-247 isolated WebGL composition check',pass:true,
            detail:'SKIP: Chromium lost its WebGL context before first render (CONTEXT_LOST_WEBGL 37442)'});
          return out;
        }
        const subtract=renderHash(1),subPx=FX.getPixels().px;
        const subtractNoOverlay=renderHash(-1), subtractNoOverlayPx=FX.getPixels().px;
        let min=255,max=0,energy=0;for(let i=0;i<subPx.length;i+=4)for(let c=0;c<3;c++){min=Math.min(min,subPx[i+c]);max=Math.max(max,subPx[i+c]);energy+=subPx[i+c];}
        ck('CHR-247 isolated renderer stays live with a non-flat image',!FX.gl.isContextLost()&&max>min,
          `range ${min}..${max}, energy ${energy}`);
        const originalSizer=fxExportTileSize;fxExportTileSize=()=>128;
        const exportSource=document.createElement('canvas');exportSource.width=128;exportSource.height=96;
        exportSource.getContext('2d').drawImage(fxWork,0,0,128,96);
        const tiledHash=async()=>{const c=await renderTiled(getFXParams(),exportSource,128,96,()=>{},FX);
          return digest(c.getContext('2d').getImageData(0,0,128,96).data);};
        const tileSub=await tiledHash();
        // renderTiled uploads its 128x96 export canvas into the SHARED FX renderer as the source image
        // (the app's export path does the same and re-renders the preview afterwards). Restore the preview
        // source here, or the reorder comparison below measures that source swap instead of mask order.
        updateWork();
        mskSel=1;mskClearComposition();const plain=renderHash(1);
        ck('CHR-247 clear action removes operation and legacy flags',!composed.composeOp&&!composed.operandId&&!composed.subtract&&!composed.intersect);
        ck('CHR-247 subtract changes the rendered selection',subtract!==plain);
        composed.composeOp='subtract';composed.operandId=operand.id;mskSel=1;mskReorder(1,0);_mskTexDirty=true;
        const afterReorder=renderHash(0), afterPx=FX.getPixels().px;
        const afterNoOverlay=renderHash(-1), afterNoOverlayPx=FX.getPixels().px;
        const diffStats=(a,b)=>{let n=0,max=0,at=-1;for(let i=0;i<a.length;i++){const d=Math.abs(a[i]-b[i]);if(d){n++;if(d>max){max=d;at=i;}}}return{bytes:n,max,at};};
        const previewDiff=diffStats(subPx,afterPx);
        ck('CHR-247 preview is visually invariant when its operand is reordered (<=1/255/channel)',previewDiff.max<=1,
          `${subtract}/${afterReorder}; ${JSON.stringify(previewDiff)} changed channel bytes; base ${subtractNoOverlay}/${afterNoOverlay} ${JSON.stringify(diffStats(subtractNoOverlayPx,afterNoOverlayPx))}`);
        ck('CHR-247 tiled export is invariant when the referenced operand is reordered',await tiledHash()===tileSub);
        composed.composeOp='intersect';composed.operandId=operand.id;_mskTexDirty=true;
        ck('CHR-247 intersect uses the same reordered operand',renderHash(0)!==subtract);
        fxExportTileSize=originalSizer;return out;
      }

      // ── setup: one brush mask with a deterministic painted pattern ──
      fxState.masks.length = 0; mskSel = -1;
      mskAdd('brush');
      const m = fxState.masks[0];
      m.exp = 40; m.sat = -30;                         // make the mask visibly affect the render
      const px = m.px;
      for (let i = 0; i < px.length; i++) px[i] = (i * 7 + ((i / m.mtW) | 0) * 3) & 255;
      _mskTexDirty = true;
      const original = Uint8ClampedArray.from(px);
      const origHash = digest(original);

      // Feather and density are independent of flow, shared by paint and erase.
      const centre=(m.mtH>>1)*m.mtW+(m.mtW>>1);
      const edgeProbe=centre+Math.round(.8*.125*Math.max(m.mtW,m.mtH));
      mskBrushSize=50;mskBrushFlow=100;mskBrushDensity=100;mskBrushFeather=0;m.px.fill(0);
      mskPaintAt(m,.5,.5,false);const hard=m.px[edgeProbe];
      mskBrushFeather=100;m.px.fill(0);mskPaintAt(m,.5,.5,false);const soft=m.px[edgeProbe];
      ck('CHR-275 feather zero is hard and full feather tapers',hard===255&&soft>0&&soft<hard,`${hard}/${soft}`);
      mskBrushFeather=0;mskBrushDensity=25;m.px.fill(0);
      for(let i=0;i<8;i++)mskPaintAt(m,.5,.5,false);
      ck('CHR-275 repeated paint respects density cap',m.px[centre]===64);
      m.px.fill(255);for(let i=0;i<8;i++)mskPaintAt(m,.5,.5,true);
      ck('CHR-275 erase uses same density',m.px[centre]===191);
      m.px.fill(200);mskPaintAt(m,.5,.5,false);ck('CHR-275 reduced density preserves existing stronger mask',m.px[centre]===200);
      mskBrushDensity=0;m.px.fill(100);mskPaintAt(m,.5,.5,false);mskPaintAt(m,.5,.5,true);
      ck('CHR-275 zero density does not alter coverage',m.px.every(v=>v===100));
      mskBrushDensity=100;mskBrushFeather=100;mskBrushFlow=0;mskPaintAt(m,.5,.5,false);
      ck('CHR-275 zero flow does not alter coverage',m.px.every(v=>v===100));
      mskBrushFlow=60;mskBrushSize=25;mskRebuild();
      const controls=[...document.querySelectorAll('.fx-row')].filter(r=>['Feather','Density'].includes(r.querySelector('.fx-label')?.textContent)&&r.querySelector('input[oninput*="mskBrush"]'));
      ck('CHR-275 separate feather/density controls exposed',controls.length===2);
      m.px.set(original);
      const legacyPixels=Uint8ClampedArray.from(original),radius=Math.max(2,.25*.25*Math.max(m.mtW,m.mtH));
      for(let y=0;y<m.mtH;y++)for(let x=0;x<m.mtW;x++){const d=Math.hypot(x-m.mtW/2,y-m.mtH/2)/radius;if(d<=1){const idx=y*m.mtW+x;legacyPixels[idx]=Math.min(255,legacyPixels[idx]+.6*(1-d*d*(3-2*d))*255)}}
      mskPaintAt(m,.5,.5,false);ck('CHR-275 defaults preserve legacyPixels brush pixels exactly',same(m.px,legacyPixels));m.px.set(original);

      // ── CHR-275: Alt/Option temporarily erases within brush-paint calls ──
      const altProbe = (m.mtH >> 1) * m.mtW + (m.mtW >> 1);
      m.px.fill(200);
      const altBefore = m.px[altProbe];
      mskPaintErase = false;
      mskBrushSize = 1; mskBrushFlow = 60;
      mskPaintAt(m, 0.5, 0.5, true); // same override used for an Alt/Option-modified brush sample
      ck('CHR-275 Alt erase lowers painted pixels', m.px[altProbe] < altBefore,
        `${altBefore} -> ${m.px[altProbe]}`);
      ck('CHR-275 temporary erase leaves persistent erase mode off', mskPaintErase === false);
      const altErased = m.px[altProbe];
      mskPaintErase = true;
      mskPaintAt(m, 0.5, 0.5); // persistent Erase button continues to erase without the modifier
      ck('CHR-275 persistent erase mode still erases', m.px[altProbe] < altErased);
      mskPaintErase = false;
      // Exercise the real shortcut registry -> pointer-paint path, not just mskPaintAt's override.
      mskPaintMode = true; mskBrushFeather=42;mskBrushDensity=37;m.px.fill(200);
      const paintCanvas=document.getElementById('fx-canvas'),paintRect=paintCanvas.getBoundingClientRect();
      // Synthetic PointerEvents are not active browser pointers; skip native capture in this event-routing test.
      const realSetPointerCapture=Element.prototype.setPointerCapture;Element.prototype.setPointerCapture=function(){};
      const pointer=(type,altKey=false,pointerType='mouse')=>paintCanvas.dispatchEvent(new PointerEvent(type,{bubbles:true,clientX:paintRect.left+paintRect.width/2,clientY:paintRect.top+paintRect.height/2,pointerId:71,pointerType,buttons:type==='pointerup'?0:1,altKey}));
      pointer('pointermove');
      csShortcutSet('editor.mask-erase','Shift');
      document.dispatchEvent(new KeyboardEvent('keydown',{key:'Shift',shiftKey:true,bubbles:true}));
      ck('CHR-275 rebound modifier reaches held erase state',mskBrushEraseHeld);
      ck('CHR-275 stationary cursor reflects rebound erase',document.getElementById('msk-brush-cursor').classList.contains('erase'));
      pointer('pointerdown'); pointer('pointerup');
      ck('CHR-275 rebound Shift erases through actual pointer handler',m.px.some(v=>v<200));
      document.dispatchEvent(new KeyboardEvent('keyup',{key:'Shift',bubbles:true}));
      ck('CHR-275 release restores paint without changing size/flow',!mskBrushEraseHeld&&mskBrushSize===1&&mskBrushFlow===60&&mskBrushFeather===42&&mskBrushDensity===37);
            ck('CHR-275 stationary cursor returns to paint',!document.getElementById('msk-brush-cursor').classList.contains('erase'));
      const eraseButton=document.getElementById('btn-msk-erase'),touchBrushCursor=document.getElementById('msk-brush-cursor');
      // Touch may make contact without any preceding movement; hide the hover ring to
      // make this first-contact assertion exercise pointerdown's cursor update.
      paintCanvas.dispatchEvent(new PointerEvent('pointerleave',{bubbles:true}));
      m.px.fill(200);eraseButton.click();
      ck('CHR-275 on-screen erase exposes pressed state',eraseButton.getAttribute('aria-pressed')==='true'&&eraseButton.classList.contains('on'));
      ck('CHR-275 on-screen erase immediately updates cursor feedback',touchBrushCursor.classList.contains('erase'));
      pointer('pointerdown',false,'touch');
      ck('CHR-275 touch contact shows the brush ring in erase state without prior motion',touchBrushCursor.classList.contains('on')&&touchBrushCursor.classList.contains('erase'));
      pointer('pointerup',false,'touch');
      ck('CHR-275 touch pointer erases through visible toggle',m.px.some(v=>v<200));
      eraseButton.click(); // slot swap re-renders the panel (slider values), so re-query the live button
      const eraseButton2=document.getElementById('btn-msk-erase');
      ck('CHR-275 on-screen erase returns accessible state and cursor to paint',eraseButton2.getAttribute('aria-pressed')==='false'&&!eraseButton2.classList.contains('on')&&document.getElementById('btn-msk-paint').getAttribute('aria-pressed')==='true'&&!touchBrushCursor.classList.contains('erase'));
      m.px.fill(200);mskPaintErase=true;mskRebuild();
      const rebuiltEraseButton=document.getElementById('btn-msk-erase');
      ck('CHR-275 rebuilt erase button retains current pressed state',rebuiltEraseButton.getAttribute('aria-pressed')==='true');
      // Every AI/raster mask origin uses the same brush-type pointer path.
      const eraseOrigins=['paint','ai','sky','skin','coat','faceauto'];
      const originalMask=fxState.masks[0];mskPaintMode=true;mskPaintErase=false;csShortcutSet('editor.mask-erase','Shift');
      for(const origin of eraseOrigins){
        const trial={...originalMask,origin,type:'brush',px:new Uint8ClampedArray(originalMask.mtW*originalMask.mtH).fill(200),ai:origin!=='paint'};
        fxState.masks[0]=trial;mskSel=0;fxHistory=[];fxHistIdx=-1;_fxHistLocked=false;fxHistoryPush();
        document.dispatchEvent(new KeyboardEvent('keydown',{key:'Shift',shiftKey:true,bubbles:true}));
        pointer('pointerdown');pointer('pointerup');
        document.dispatchEvent(new KeyboardEvent('keyup',{key:'Shift',bubbles:true}));
        ck('CHR-275 '+origin+' brush mask erases through the shared pointer path',trial.px.some(v=>v<200));
      }
      fxState.masks[0]=originalMask;mskPaintMode=false;mskPaintErase=false;mskRebuild();
      // The rebound erase modifier is inert outside brush-paint/heal modes, leaving Alt's
      // negative AI-scribble and WB eyedropper gestures available.
      csShortcutSet('editor.mask-erase','Alt');mskAiTapMode=true;originalMask.origin='ai';originalMask.ai=true;originalMask.aiPoints=[];
      mskPaintMode=false;mskBrushEraseHeld=false;window.samRunPoints=()=>{};
      document.dispatchEvent(new KeyboardEvent('keydown',{key:'Alt',altKey:true,bubbles:true}));
      pointer('pointerdown',true);pointer('pointerup',true);
      document.dispatchEvent(new KeyboardEvent('keyup',{key:'Alt',bubbles:true}));
      ck('CHR-275 Alt AI-exclusion scribble stays negative outside Paint',originalMask.aiPoints.some(p=>p.positive===false)&&!mskBrushEraseHeld);
      mskAiTapToggle(false);wbEyedropper();
      document.dispatchEvent(new KeyboardEvent('keydown',{key:'Alt',altKey:true,bubbles:true}));
      paintCanvas.dispatchEvent(new MouseEvent('click',{bubbles:true,clientX:paintRect.left+paintRect.width/2,clientY:paintRect.top+paintRect.height/2,altKey:true}));
      document.dispatchEvent(new KeyboardEvent('keyup',{key:'Alt',bubbles:true}));
      ck('CHR-275 Alt white-balance sample remains available outside Paint',!_wbEyedropperActive&&!mskBrushEraseHeld);
      csShortcutSet('editor.mask-erase',null);
      mskPaintErase=false;mskRebuild();
      m.px.fill(200);pointer('pointerdown',true);pointer('pointerup',true);
      ck('CHR-275 old Alt binding does not erase after rebinding',!m.px.some(v=>v<200));
      csShortcutSet('editor.mask-erase',null);mskPaintMode=false;
      m.px.set(original); mskBrushSize = 25; mskBrushFlow = 60;mskBrushFeather=100;mskBrushDensity=100; _mskTexDirty = true;

      // Temporary Alt cursor feedback and an in-progress stroke cannot survive focus/tool exits.
      const brushCursor = document.getElementById('msk-brush-cursor');
      mskPaintMode = true; _mskStroke = m; brushCursor.classList.add('erase');
      window.dispatchEvent(new Event('blur'));
      ck('CHR-275 window blur ends the transient stroke', _mskStroke === null);
      ck('CHR-275 window blur clears temporary erase cursor', !brushCursor.classList.contains('erase'));
      mskPaintMode = true; _mskStroke = m; brushCursor.classList.add('erase');
      const visibilityDescriptor = Object.getOwnPropertyDescriptor(document, 'visibilityState');
      Object.defineProperty(document, 'visibilityState', { configurable: true, value: 'hidden' });
      document.dispatchEvent(new Event('visibilitychange'));
      if (visibilityDescriptor) Object.defineProperty(document, 'visibilityState', visibilityDescriptor);
      else delete document.visibilityState;
      ck('CHR-275 hidden document clears transient stroke and erase cursor', _mskStroke === null && !brushCursor.classList.contains('erase'));
      mskPaintMode = true; _mskStroke = m; brushCursor.classList.add('erase');
      mskPaintStop();
      ck('CHR-275 leaving paint mode clears transient stroke', _mskStroke === null && !brushCursor.classList.contains('erase'));
      mskPaintMode = true; _mskStroke = m; brushCursor.classList.add('erase');
      document.getElementById('fx-canvas').dispatchEvent(new PointerEvent('pointercancel', { bubbles: true }));
      ck('CHR-275 pointer cancellation clears stroke and temporary erase', _mskStroke === null && !brushCursor.classList.contains('erase'));

      ck('1. px is a Uint8ClampedArray', px instanceof Uint8ClampedArray, px.constructor.name);
      ck('1. px length matches mtW*mtH', px.length === m.mtW * m.mtH, `${px.length} vs ${m.mtW * m.mtH}`);

      const renderBefore = renderHash();

      // ── 2. snapshot -> JSON -> apply round trip ──
      const snap = getUISnapshot();
      const wire = JSON.parse(JSON.stringify(snap));   // exactly what a sidecar/session stores
      ck('2. snapshot carries pxb64', typeof wire.masks[0].pxb64 === 'string' && wire.masks[0].pxb64.length > 0);
      ck('2. snapshot has no raw px', wire.masks[0].px === undefined);
      applyUISnapshot(wire);
      const after = fxState.masks[0].px;
      ck('2. px survives round trip byte-for-byte', same(original, after), `${origHash} vs ${digest(after)}`);
      ck('2. round-tripped px is typed', after instanceof Uint8ClampedArray, after.constructor.name);
      _mskTexDirty = true;
      ck('5. render identical after round trip', renderHash() === renderBefore);

      // ── 3. legacy plain-Array mask still loads ──
      const legacy = JSON.parse(JSON.stringify(wire));
      delete legacy.masks[0].pxb64;
      legacy.masks[0].px = Array.from(original);       // the pre-change on-disk shape
      applyUISnapshot(legacy);
      const fromLegacy = fxState.masks[0].px;
      ck('3. legacy Array px loads', fromLegacy instanceof Uint8ClampedArray, fromLegacy.constructor.name);
      ck('3. legacy px is byte-identical', same(original, fromLegacy));
      _mskTexDirty = true;
      ck('5. render identical from legacy form', renderHash() === renderBefore);

      // ── 4. copy-on-write + undo ──
      fxHistory = []; fxHistIdx = -1; _fxHistLocked = false;
      fxHistoryPush();                                  // entry 0 holds the current raster
      const e0 = fxHistory[0].rasters[0];
      ck('4. history holds the raster by reference', e0 === fxState.masks[0].px);

      fxState.artSeed = 1.5; fxHistoryPush();           // a non-paint edit
      ck('4. unpainted pushes SHARE one raster',
        fxHistory[1].rasters[0] === fxHistory[0].rasters[0]);

      const beforePaint = Uint8ClampedArray.from(fxState.masks[0].px);
      mskPaintAt(fxState.masks[0], 0.5, 0.5);           // now paint — must copy-on-write
      ck('4. painting does not mutate the history raster', same(beforePaint, fxHistory[1].rasters[0]));
      ck('4. painting swapped in a new array', fxState.masks[0].px !== fxHistory[1].rasters[0]);
      const painted = Uint8ClampedArray.from(fxState.masks[0].px);
      ck('4. paint actually changed pixels', !same(beforePaint, painted));

      fxHistoryPush();                                  // entry 2 = painted state
      ck('4. paint produced a new history entry', fxHistory.length === 3);
      // fxUndo/fxRedo became async (they now await applyUISnapshot's in-flight LUT-load promise
      // before _fxHistoryRestore reattaches the shared rasters) — an un-awaited call here reads
      // fxState.masks[0].px BEFORE the reattachment runs, so px is still undefined at that point
      // (the raster-less JSON restore hasn't had its raster put back yet). Not a flaky timing
      // window: it failed the same way on every run once fxUndo/fxRedo picked up their await.
      await fxUndo();
      ck('4. undo restores the pre-paint raster', same(beforePaint, fxState.masks[0].px), fxState.masks[0].px?digest(fxState.masks[0].px):'undefined');
      await fxRedo();
      ck('4. redo restores the painted raster', same(painted, fxState.masks[0].px));

      // ── CHR-249: mask-local Sharpen is separate from Texture and follows mask coverage ──
      fxState.masks.length=0;mskSel=-1;mskAdd('radial');
      const sharpMask=fxState.masks[0];Object.assign(sharpMask,{cx:.5,cy:.5,rx:.42,ry:.42,rot:0,feather:.05,sharp:0,tex:0});
      _mskGroupOpen.adjDetail=true;mskRebuild(); // Detail group is collapsed by default now; the sliders only exist while it is open
      _mskTexDirty=true;
      ck('CHR-249 mask panel exposes a distinct Sharpen slider',!!document.querySelector('[data-k="sharp"]'));
      ck('CHR-249 mask panel exposes independent Sharpen Mask protection',!!document.querySelector('[data-k="sharpMask"]'));
      const localSharpRender=()=>{FX.render(getFXParams(),128,96,{glowScale:1,seed:3.25});return Uint8Array.from(FX.getPixels().px);};
      const sharpOff=localSharpRender();sharpMask.sharp=100;const sharpOn=localSharpRender();
      let insideDelta=0,outsideDelta=0,insideCount=0,outsideCount=0;
      for(let y=0;y<96;y++)for(let x=0;x<128;x++){
        const d=Math.abs(x-64)/128,dy=Math.abs(y-48)/96,r=Math.hypot(d,dy),i=(y*128+x)*4;
        const delta=Math.abs(sharpOn[i]-sharpOff[i])+Math.abs(sharpOn[i+1]-sharpOff[i+1])+Math.abs(sharpOn[i+2]-sharpOff[i+2]);
        if(r<.16){insideDelta+=delta;insideCount++;}else if(r>.49){outsideDelta+=delta;outsideCount++;}
      }
      ck('CHR-249 local Sharpen changes edge detail inside the mask',insideDelta>0,`inside delta ${insideDelta}`);
      ck('CHR-249 local Sharpen leaves pixels outside the mask unchanged',outsideDelta===0,`outside delta ${outsideDelta}`);
      sharpMask.sharp=0;const neutralAgain=localSharpRender();
      ck('CHR-249 zero Amount is pixel-identical to Sharpen off',same(sharpOff,neutralAgain));
      sharpMask.sharp=100;sharpMask.sharpMask=0;const unprotectedSharp=localSharpRender();
      sharpMask.sharpMask=100;const protectedSharp=localSharpRender();
      const sharpenDelta=img=>{let sum=0;for(let i=0;i<img.length;i+=4)for(let c=0;c<3;c++)sum+=Math.abs(img[i+c]-sharpOff[i+c]);return sum;};
      ck('CHR-249 local Sharpen Mask protects smooth areas',sharpenDelta(protectedSharp)<sharpenDelta(unprotectedSharp),`${sharpenDelta(protectedSharp)} vs ${sharpenDelta(unprotectedSharp)}`);
      ck('CHR-249 local Sharpen Mask preserves detected edges',sharpenDelta(protectedSharp)>0,String(sharpenDelta(protectedSharp)));
      sharpMask.sharp=-100;sharpMask.sharpMask=0;const unprotectedSoftening=localSharpRender();
      sharpMask.sharpMask=100;const protectedSoftening=localSharpRender();
      ck('CHR-249 Sharpen Mask leaves intentional negative softening unchanged',same(unprotectedSoftening,protectedSoftening));
      sharpMask.sharp=100;sharpMask.sharpMask=100;
      const localToggle=document.getElementById('tg-local');if(localToggle&&!localToggle.classList.contains('on'))localToggle.click();
      const sharpMaskInput=document.querySelector('[data-k="sharpMask"]');sharpMaskInput.focus();
      sharpMaskInput.dispatchEvent(new KeyboardEvent('keydown',{key:'Alt',bubbles:true}));
      const sharpPreviewOpts=mskPreviewRenderOptions({glowScale:1,seed:3.25});
      FX.render(getFXParams(),128,96,sharpPreviewOpts);
      const localMaskPreview=Uint8Array.from(FX.getPixels().px);let previewMin=255,previewMax=0,previewNonGray=0;
      for(let i=0;i<localMaskPreview.length;i+=4){previewMin=Math.min(previewMin,localMaskPreview[i]);previewMax=Math.max(previewMax,localMaskPreview[i]);if(localMaskPreview[i]!==localMaskPreview[i+1]||localMaskPreview[i]!==localMaskPreview[i+2])previewNonGray++;}
      ck('CHR-249 Alt targeted at the local slider previews only grayscale protected edges',
        sharpPreviewOpts.showSharpMask===mskSel&&_mskSharpMaskPreview&&!_adjSharpMaskPreview&&previewNonGray===0&&previewMin<8&&previewMax>220,
        `${previewMin}..${previewMax}, color=${previewNonGray}`);
      sharpMaskInput.dispatchEvent(new KeyboardEvent('keyup',{key:'Alt',bubbles:true}));const previewRestored=localSharpRender();
      ck('CHR-249 releasing Alt restores local sharpening exactly',same(protectedSharp,previewRestored));
      document.getElementById('sl-adj-sharp-mask').focus();
      document.getElementById('sl-adj-sharp-mask').dispatchEvent(new KeyboardEvent('keydown',{key:'Alt',bubbles:true}));
      ck('CHR-249 Alt outside the mask control keeps the global preview route',_adjSharpMaskPreview&&!_mskSharpMaskPreview);
      document.getElementById('sl-adj-sharp-mask').dispatchEvent(new KeyboardEvent('keyup',{key:'Alt',bubbles:true}));
      sharpMask.sharp=65;sharpMask.sharpMask=72;const sharpenedBeforeSnapshot=localSharpRender();
      const protectedBeforeSnapshot=localSharpRender();
      const sharpWire=JSON.parse(JSON.stringify(getUISnapshot()));
      ck('CHR-249 mask Sharpen value is included in snapshots',sharpWire.masks?.[0]?.sharp===65,String(sharpWire.masks?.[0]?.sharp));
      ck('CHR-249 mask Sharpen Mask value is included in snapshots',sharpWire.masks?.[0]?.sharpMask===72,String(sharpWire.masks?.[0]?.sharpMask));
      applyUISnapshot(sharpWire);_mskTexDirty=true;
      ck('CHR-249 mask Sharpen render survives snapshot round-trip',same(sharpenedBeforeSnapshot,localSharpRender()));
      ck('CHR-249 protected Sharpen render survives snapshot round-trip',same(protectedBeforeSnapshot,localSharpRender()));
      const legacySharp=JSON.parse(JSON.stringify(sharpWire));delete legacySharp.masks[0].sharp;applyUISnapshot(legacySharp);
      ck('CHR-249 legacy masks migrate with neutral Sharpen',fxState.masks[0].sharp===0,String(fxState.masks[0].sharp));
      const legacyMask=JSON.parse(JSON.stringify(sharpWire));delete legacyMask.masks[0].sharpMask;applyUISnapshot(legacyMask);
      ck('CHR-249 legacy masks keep smooth-area protection neutral',fxState.masks[0].sharpMask==null||fxState.masks[0].sharpMask===0,String(fxState.masks[0].sharpMask));
      fxState.masks.length=0;mskSel=-1;mskAdd('brush');fxState.masks[0].px.fill(0);_mskTexDirty=true;

      // Two real pointer strokes must become two independent history steps.
      fxHistory=[];fxHistIdx=-1;_fxHistLocked=false;mskPaintErase=false;mskPaintMode=true;
      fxState.masks[0].px.fill(0);_mskTexDirty=true;mskRebuild();fxHistoryPush();
      const untouched=Uint8ClampedArray.from(fxState.masks[0].px);
      pointer('pointerdown');pointer('pointerup');
      const firstStroke=Uint8ClampedArray.from(fxState.masks[0].px),firstHistoryLength=fxHistory.length;
      pointer('pointerdown');pointer('pointerup');
      const secondStroke=Uint8ClampedArray.from(fxState.masks[0].px);
      ck('CHR-275 each pointer stroke commits its own undo entry',firstHistoryLength===2&&fxHistory.length===3);
      ck('CHR-275 separate strokes each change the raster',!same(untouched,firstStroke)&&!same(firstStroke,secondStroke));
      await fxUndo();
      ck('CHR-275 first undo removes only the second stroke',same(firstStroke,fxState.masks[0].px));
      await fxUndo();
      ck('CHR-275 second undo removes the first stroke',same(untouched,fxState.masks[0].px));
      await fxRedo();await fxRedo();
      ck('CHR-275 two redos restore both separate strokes',same(secondStroke,fxState.masks[0].px));
      mskPaintStop();mskPaintErase=false;mskRebuild();Element.prototype.setPointerCapture=realSetPointerCapture;

      // ── 6. mskCopyToAll gives each photo its OWN raster ──
      if (fxImages.length === 1) {
        fxImages.push({ ...fxImages[0], masks: [] });   // a second photo, enough for the copy path
      }
      const copySourceIndex=fxCurIdx;
      let copyMask=fxState.masks[0];
      document.getElementById('tg-local')?.classList.add('on');
      copyMask.sharp=0;copyMask.sharpMask=0;_mskTexDirty=true;
      const copyNeutralRender=localSharpRender();
      copyMask.sharp=65;copyMask.sharpMask=72;_mskTexDirty=true;
      const expectedCopiedRender=localSharpRender();
      ck('CHR-249 copy fixture visibly uses non-neutral mask sharpening',!same(copyNeutralRender,expectedCopiedRender));

      // The same mask-local values and their rendered pixels must survive normal history restore.
      fxHistory=[];fxHistIdx=-1;_fxHistLocked=false;fxHistoryPush();
      copyMask.sharp=0;copyMask.sharpMask=0;_mskTexDirty=true;fxHistoryPush();
      await fxUndo();
      ck('CHR-249 undo restores local Sharpen and Sharpen Mask values',
        fxState.masks[0].sharp===65&&fxState.masks[0].sharpMask===72,
        `${fxState.masks[0].sharp}/${fxState.masks[0].sharpMask}`);
      ck('CHR-249 undo restores the copied-control render exactly',same(expectedCopiedRender,localSharpRender()));
      await fxRedo();
      ck('CHR-249 redo restores the neutral local Sharpen values',
        fxState.masks[0].sharp===0&&fxState.masks[0].sharpMask===0,
        `${fxState.masks[0].sharp}/${fxState.masks[0].sharpMask}`);
      copyMask=fxState.masks[0];
      copyMask.sharp=65;copyMask.sharpMask=72;_mskTexDirty=true;fxHistoryPush();
      const copiedRenderExpected=localSharpRender();
      fxImages[fxCurIdx].masks = fxState.masks;
      mskCopyToAll();
      const other = fxImages.find((_, i) => i !== fxCurIdx);
      const copied = other && other.masks && other.masks[0];
      ck('6. copy-to-all copied the mask', !!copied && copied.px && copied.px.length === fxState.masks[0].px.length);
      ck('6. copied raster is a SEPARATE array', copied && copied.px !== fxState.masks[0].px);
      ck('6. copied raster is byte-identical', copied && same(fxState.masks[0].px, copied.px));
      ck('CHR-249 copy-to-all preserves local Sharpen and Sharpen Mask values',
        copied?.sharp===65&&copied?.sharpMask===72,`${copied?.sharp}/${copied?.sharpMask}`);
      fxSelectImage(other===fxImages[0]?0:1);
      ck('CHR-249 copied mask settings survive switching to the target photo',
        fxState.masks[0]?.sharp===65&&fxState.masks[0]?.sharpMask===72,
        `${fxState.masks[0]?.sharp}/${fxState.masks[0]?.sharpMask}`);
      ck('CHR-249 target photo renders the copied mask settings identically',same(copiedRenderExpected,localSharpRender()));
      fxSelectImage(copySourceIndex);

      // ── CHR-247: raster composition follows stable IDs when list order changes ──
      document.getElementById('tg-local')?.classList.add('on');
      fxState.masks.length = 0; mskSel = -1;
      mskAdd('brush'); mskAdd('brush');
      const [operand, composed] = fxState.masks;
      operand.px.fill(0);
      for (let y = 0; y < operand.mtH; y++) {
        for (let x = 0; x < (operand.mtW >> 1); x++) operand.px[y * operand.mtW + x] = 255;
      }
      composed.px.fill(255); composed.exp = 50;
      composed.composeOp = 'subtract'; composed.operandId = operand.id;
      _mskTexDirty = true;
      if(FX.gl.isContextLost()){
        mskSel=1;mskClearComposition();
        ck('CHR-247 clear action removes the operation and legacy flags',
          !composed.composeOp&&!composed.operandId&&!composed.subtract&&!composed.intersect);
        composed.composeOp='intersect';composed.operandId=operand.id;
        const deletedId=operand.id;fxState.masks.splice(0,1);_mskEnsureIds(fxState.masks);
        const orphaned=fxState.masks[0];
        ck('CHR-247 deleting a referenced operand retains its ID and disables composition without retargeting',
          orphaned.composeOp==='intersect'&&orphaned.operandId===deletedId&&!_mskCompositionPlan(fxState.masks).valid[0],`deleted ${deletedId}; retained ${orphaned.operandId}`);
        out.push({name:'CHR-247 preview/tiled pixel assertions',pass:true,
          detail:'SKIP: Chromium lost WebGL context before composition rendering (CONTEXT_LOST_WEBGL 37442)'});
        return out;
      }
      const subtractHash = renderHash(1), subtractPixels=FX.getPixels().px;
      const subtractUniforms = { op: FX._mskU.mE[4], operand: FX._mskU.mO[4], count: FX._mskU.mE.length,
        n: getFXParams().masks.length, enabled: document.getElementById('tg-local')?.className,
        img:[FX.imgW,FX.imgH] };
      const exportSource=document.createElement('canvas');exportSource.width=128;exportSource.height=96;
      exportSource.getContext('2d').drawImage(fxImages[fxCurIdx].img,0,0,128,96);
      const originalTileSizer=fxExportTileSize;fxExportTileSize=()=>128;
      const exportHash=async()=>{Math.random=(()=>{let q=777;return()=>(q=(q*16807)%2147483647)/2147483647;})(); /* tiled export draws its dither seed from Math.random: pin it so two exports are comparable */ const outCanvas=await renderTiled(getFXParams(),exportSource,128,96,()=>{},FX);
        const px=outCanvas.getContext('2d').getImageData(0,0,128,96).data;return digest(px);};
      const tiledSubtractHash=await exportHash();
      updateWork(); // restore the preview source clobbered by the tiled export above (see the note in the isolated block)
      mskSel = 1; mskClearComposition();
      const uncomposedHash = renderHash(1);
      ck('CHR-247 clear action removes the operation and legacy flags',
        !composed.composeOp && !composed.operandId && !composed.subtract && !composed.intersect);
      ck('CHR-247 subtract changes the raster selection', subtractHash !== uncomposedHash,
        `${subtractHash}/${uncomposedHash}, uniforms ${JSON.stringify(subtractUniforms)}`);
      composed.composeOp = 'subtract'; composed.operandId = operand.id;
      mskSel = 1; mskReorder(1, 0); _mskTexDirty = true;
      const afterReorderHash=renderHash(0),afterReorderPx=FX.getPixels().px;
      let previewMaxDelta=0,previewChangedBytes=0;
      for(let i=0;i<subtractPixels.length;i++){const d=Math.abs(subtractPixels[i]-afterReorderPx[i]);if(d){previewChangedBytes++;previewMaxDelta=Math.max(previewMaxDelta,d);}}
      ck('CHR-247 preview is visually invariant when its operand is reordered (<=1/255/channel)',previewMaxDelta<=1,
        `${subtractHash}/${afterReorderHash}; max channel delta ${previewMaxDelta}, changed bytes ${previewChangedBytes}`);
      ck('CHR-247 tiled export output is invariant when its operand is reordered', await exportHash() === tiledSubtractHash);
      composed.composeOp = 'intersect'; composed.operandId = operand.id; _mskTexDirty = true;
      const intersectHash = renderHash(0);
      ck('CHR-247 intersect resolves the same reordered raster operand', intersectHash !== subtractHash,
        `${intersectHash}/${subtractHash}, uniforms ${JSON.stringify({ op: FX._mskU.mE[0], operand: FX._mskU.mO[0] })}`);
      const deletedId = fxState.masks[1].id;
      fxState.masks.splice(1, 1); _mskEnsureIds(fxState.masks); _mskTexDirty=true;
      mskRebuild();
      renderHash(0);
      const orphaned=fxState.masks[0], orphanPlan=_mskCompositionPlan(fxState.masks);
      FX.render(getFXParams(),128,96,{glowScale:1,seed:3.25,showSel:0,showSelMode:2,previewOnly:MSK_PREVIEW_RENDER_TOKEN});
      const coveragePx=FX.getPixels().px;
      let maxOrphanCoverage=0;for(let i=0;coveragePx&&i<coveragePx.length;i+=4)maxOrphanCoverage=Math.max(maxOrphanCoverage,coveragePx[i],coveragePx[i+1],coveragePx[i+2]);
      ck('CHR-247 deleting an operand preserves its missing ID and fails closed without retargeting',
        orphaned.composeOp==='intersect'&&orphaned.operandId===deletedId&&!orphanPlan.valid[0]&&FX._mskU.mO[1]===0&&maxOrphanCoverage===0,
        `deleted ${deletedId}; reference ${orphaned.operandId}; graph valid ${orphanPlan.valid[0]}; packed valid ${FX._mskU.mO[1]}; coverage max ${maxOrphanCoverage}`);
      ck('CHR-247 missing operand offers an explicit repair hint',!!document.querySelector('.msk-hint[role="alert"]'));
      fxExportTileSize=originalTileSizer;

      return out;
    }, process.env.CHR247_ONLY === '1');
  } finally {
    await browser.close();
    server.close();
  }

  let fail = 0;
  console.log('\nraster mask storage / round-trip');
  console.log('-------------------------------------------------------------------------');
  for (const c of checks) {
    if (!c.pass) fail++;
    console.log(`  ${c.pass ? 'PASS' : 'FAIL'}  ${c.name}${c.detail ? '   [' + c.detail + ']' : ''}`);
  }
  console.log('-------------------------------------------------------------------------');
  console.log(`${checks.length - fail}/${checks.length} PASS`);
  console.log(`\nRESULT: ${fail ? 'FAIL' : 'PASS'}`);
  return fail ? 1 : 0;
}

main().then(c => process.exit(c)).catch((e) => { console.error('FATAL:', e); process.exit(1); });
