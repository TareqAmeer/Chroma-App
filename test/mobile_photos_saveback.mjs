// "Save edit to original in Photos" in the iOS app flow: the real gallery, renderer and clip encoder with only the
// native bridges replaced. The native half is tested against a real photo library in test/ios-photokit.
import assert from 'node:assert/strict';
import {createServer} from 'node:http';
import {readFile} from 'node:fs/promises';
import {resolve,extname,sep} from 'node:path';
import {chromium} from 'playwright';
import {repositoryRootFromTestUrl} from './lib/repo-paths.mjs';

const root=repositoryRootFromTestUrl(import.meta.url),fixture=n=>readFile(resolve(root,'test/fixtures',n)).then(b=>b.toString('base64'));
const mime={'.html':'text/html','.js':'text/javascript','.mjs':'text/javascript','.css':'text/css','.wasm':'application/wasm','.png':'image/png'};
const server=createServer(async(req,res)=>{
  const path=resolve(root,'.'+decodeURIComponent(new URL(req.url,'http://localhost').pathname).split('/').join(sep));
  if(!path.startsWith(root+sep)){res.writeHead(403).end();return;}
  try{const b=await readFile(path);res.writeHead(200,{'Content-Type':mime[extname(path)]||'application/octet-stream','Cross-Origin-Opener-Policy':'same-origin','Cross-Origin-Embedder-Policy':'require-corp'}).end(b);}catch{res.writeHead(404).end();}
});
await new Promise(r=>server.listen(0,'127.0.0.1',r));
const browser=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});
try{
  const page=await(await browser.newContext({viewport:{width:390,height:844},hasTouch:true,isMobile:true})).newPage();
  page.setDefaultTimeout(60000);
  await page.route('https://**/*',r=>r.abort());
  const errors=[];page.on('pageerror',e=>errors.push(e.message));
  await page.addInitScript(()=>{
    localStorage.setItem('chromasmith-tour-seen-v1','1');localStorage.setItem('cs_install_seen','1');
    window.saves=[];window.files={};window.stored={};window.picked=[];
    window.Capacitor={isNativePlatform:()=>true,getPlatform:()=>'ios',convertFileSrc:p=>p,Plugins:{
      App:{addListener:async()=>({remove(){}})},
      Filesystem:{writeFile:async o=>{window.files[o.path]=o.data;return{uri:'file:///cache/'+o.path};},deleteFile:async o=>{delete window.files[o.path];}},
      PhotoPair:{pick:async()=>({files:window.picked}),takeShared:async()=>({files:[]}),
        readAdjustment:async o=>({recipeJSON:window.stored[o.assetIdentifier]||null}),
        saveAdjustment:async o=>{
          if(window.failSave)throw Error('Photos said no');
          const get=u=>u&&window.files[u.replace('file:///cache/','')];
          window.saves.push({...o,still:get(o.renderedPath),clip:get(o.renderedClipPath)});window.stored[o.assetIdentifier]=o.recipeJSON;return{status:'updated-source'};}}
    }};
  });
  await page.goto(`http://127.0.0.1:${server.address().port}/chromasmith-22.html?mlib=1`);
  await page.waitForFunction(()=>window.MobileLibrary?.isOpen()&&window.MobileUI&&window.MobileExport);
  const check=async(label,fn)=>{await fn();console.log('PASS '+label);};
  const png=await fixture('gradient.png'),mp4=await fixture('video_tiny.mp4'),portrait=await fixture('portrait.png'),chart=await fixture('chart.png');
  const pick=async files=>{await page.evaluate(async files=>{window.picked=files;await MobileLibrary.importPhotos();},files);await page.waitForFunction(n=>!MobileLibrary.isOpening&&MobileLibrary.queue.length===n,files.length);};
  const setExposure=v=>page.evaluate(v=>{const s=document.getElementById('sl-adj-exp');s.value=v;s.dispatchEvent(new Event('input',{bubbles:true}));},v);
  const saveEdit=async()=>{
    await page.evaluate(()=>{fxMobileExportSheet();});await page.locator('[data-save-photos]').click();await page.locator('[data-answer=yes]').click();
    await page.waitForFunction(()=>document.querySelector('.phone-dialog h2')?.textContent==='Export results');
    const text=await page.locator('.phone-dialog-content').textContent();return text;
  };
  const closeSheet=()=>page.locator('.phone-close').click();
  // Decode what was handed to Photos.
  const still=b64=>page.evaluate(async b=>{const bm=await createImageBitmap(await(await fetch('data:image/jpeg;base64,'+b)).blob());return[bm.width,bm.height];},b64);
  const clip=b64=>page.evaluate(async b=>{
    const file=new File([await(await fetch('data:video/mp4;base64,'+b)).blob()],'c.mp4'),v=await loadFXVideoFile(file,{forExport:true}),levels=[],times=[];
    for await(const s of v._mbSampleSink.samples()){const c=document.createElement('canvas');c.width=c.height=1;const x=c.getContext('2d');s.draw(x,0,0,1,1);levels.push(x.getImageData(0,0,1,1).data[0]);times.push(s.timestamp);s.close();}
    return{w:v.img.width,h:v.img.height,levels,times,audio:!!v._mbAudioTrack};
  },b64);
  const uri=(type,b)=>`data:${type};base64,${b}`;

  await check('a RAW photo saves as a full-size JPEG tagged as a RAW edit, whatever the export settings say',async()=>{
    await pick([{path:uri('image/png',png),name:'IMG_1.png',raw:true,photosAssetIdentifier:'RAW-1'}]);
    await setExposure(20);
    await page.evaluate(()=>{document.getElementById('sel-exp-fmt').value='png';document.getElementById('sel-exp-size').value='1080';});
    assert.match(await saveEdit(),/original preserved/);await closeSheet();
    const s=(await page.evaluate(()=>saves)).at(-1);
    assert.equal(s.assetIdentifier,'RAW-1');assert.match(s.renderedPath,/\.jpg$/);assert(!s.renderedClipPath);
    assert.deepEqual(await still(s.still),await page.evaluate(()=>[fxImages[0].img.width,fxImages[0].img.height]));
    const recipe=JSON.parse(s.recipeJSON);assert.equal(recipe.photosSource,'raw');assert.equal(recipe.sliders['adj-exp'],'20');
    assert.deepEqual(await page.evaluate(()=>[document.getElementById('sel-exp-fmt').value,document.getElementById('sel-exp-size').value,Object.keys(files).length,chromasmithMobilePhotoAdjustmentAsset]),['png','1080',0,null]);
  });
  await check('the JPEG half of that RAW pair does not take over the RAW recipe',async()=>{
    await pick([{path:uri('image/png',chart),name:'IMG_1b.png',photosAssetIdentifier:'RAW-1'}]);
    assert.equal(await page.locator('#sl-adj-exp').inputValue(),'0');
  });
  await check('a Live Photo sends a clip with the same edit, crop, length and frame order',async()=>{
    await pick([{path:uri('image/png',portrait),name:'IMG_2.png',photosAssetIdentifier:'LIVE-1',livePhoto:true,livePhotoIdentifier:'LIVE-1',pairedVideoPath:uri('video/mp4',mp4),pairedVideoName:'IMG_2.MOV'}]);
    assert.match(await saveEdit(),/original preserved/);await closeSheet();
    const plain=await clip((await page.evaluate(()=>saves)).at(-1).clip);
    assert.equal(plain.levels.length,10);assert(plain.levels.every((v,i)=>!i||v>plain.levels[i-1]),'frames in order '+plain.levels);
    assert(plain.times.every((t,i)=>Math.abs(t-i/10)<.01),'same timeline '+plain.times);assert.equal(plain.audio,false);
    await setExposure(40);await page.evaluate(()=>{curItem().geom={...defGeom(),crop:{x:0,y:0,w:.5,h:.5}};updateWork();fxUpdate();});
    await saveEdit();await closeSheet();
    const s=(await page.evaluate(()=>saves)).at(-1),edited=await clip(s.clip);
    assert.deepEqual([edited.w,edited.h],[plain.w/2,plain.h/2]);
    assert(edited.levels[4]>plain.levels[4]+10,`edit reaches the clip: ${plain.levels[4]} to ${edited.levels[4]}`);
    const [w,h]=await still(s.still),full=await page.evaluate(()=>[fxImages[0].img.width,fxImages[0].img.height]);
    assert.deepEqual([w,h],[Math.round(full[0]/2),Math.round(full[1]/2)]);
  });
  await check('where H.264 High takes frames and never answers (iOS 26.2), the clip is encoded as Baseline',async()=>{
    await page.evaluate(()=>{
      _h264Stalls=null;window.codecs=[];const p=VideoEncoder.prototype,configure=p.configure,encode=p.encode;
      p.configure=function(c){this.dead=/^avc1\.6400/.test(c.codec);codecs.push(c.codec);return configure.call(this,c);};
      p.encode=function(...a){if(!this.dead)return encode.apply(this,a);};
      window.unpatch=()=>{p.configure=configure;p.encode=encode;_h264Stalls=null;};
    });
    assert.match(await saveEdit(),/original preserved/);await closeSheet();
    const codecs=await page.evaluate(()=>{unpatch();return codecs;});
    assert.match(codecs.at(-1),/^avc1\.42c0/);
    assert.equal((await clip((await page.evaluate(()=>saves)).at(-1).clip)).levels.length,10);
  });
  await check('a failed save says why, and Retry reuses the rendered clip',async()=>{
    await page.evaluate(()=>{window.failSave=true;window.renders=0;const real=fxRenderLivePhotoClip;window.fxRenderLivePhotoClip=(...a)=>{window.renders++;return real(...a);};});
    assert.match(await saveEdit(),/Photos said no/);
    const before=await page.evaluate(()=>{window.failSave=false;return saves.length;});
    await page.locator('[data-retry]').click();await page.waitForFunction(n=>saves.length===n+1,before);
    assert.equal(await page.evaluate(()=>renders),1);assert((await page.evaluate(()=>saves)).at(-1).clip);
    await page.waitForFunction(()=>/original preserved/.test(document.querySelector('.phone-dialog-content')?.textContent||''));await closeSheet();
  });
  await check('a Live Photo whose motion is missing is not saved as a still',async()=>{
    await pick([{path:uri('image/png',await fixture('orientation_portrait.png')),name:'IMG_3.png',photosAssetIdentifier:'LIVE-2',livePhoto:true,livePhotoIdentifier:'LIVE-2'}]);
    const n=await page.evaluate(()=>saves.length);assert.match(await saveEdit(),/motion of this Live Photo is missing/);await closeSheet();
    assert.equal(await page.evaluate(()=>saves.length),n);
  });
  await check('a photo that did not come from Photos has no such button',async()=>{
    await pick([{path:uri('image/png',await fixture('orientation_panorama.png')),name:'IMG_4.png'}]);
    assert.equal(await page.evaluate(()=>MobileLibrary.canSaveToPhotos()),false);
    await page.evaluate(()=>{fxMobileExportSheet();});await page.waitForTimeout(300);assert.equal(await page.locator('[data-save-photos]').count(),0);await closeSheet();
  });
  assert.deepEqual(errors,[]);
}finally{await browser.close();server.close();}
