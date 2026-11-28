async function genBlindLUT(settings,pfId){
  const lut=new Float32Array(SZ*SZ*SZ*3);
  for(let r=0;r<SZ;r++){for(let g=0;g<SZ;g++)for(let b=0;b<SZ;b++){const[or,og,ob]=applyGrade(r/32,g/32,b/32,settings),i=li(r,g,b);lut[i]=or;lut[i+1]=og;lut[i+2]=ob}
  if(r%5===4){setP(pfId,r/32*100);await yd()}}
  setP(pfId,100);return lut;
}

// ═══════════════════════════
// WEBGL FX RENDERER
// ═══════════════════════════
// Lightroom-style GPU preference. WebGL is already the editor's display, image-processing,
// and still-export pipeline, so these are deliberately ONE renderer preference rather than
// three misleading independent toggles. `powerPreference` is a user-agent hint (not a promise
// to select a particular adapter); Windows Graphics settings remains the authoritative place
// to bind the app to a discrete GPU.
const GPU_PREF_KEY='chromasmithGpuPreference';
function gpuPreference(){
  try{
    const v=localStorage.getItem(GPU_PREF_KEY);
    return v==='high-performance'||v==='low-power'?v:'default';
  }catch(e){return'default';}
}
function gpuContextOptions(){
  return{preserveDrawingBuffer:true,antialias:false,premultipliedAlpha:false,powerPreference:gpuPreference()};
}
// WebKit (Safari, the macOS/iOS app's WKWebView) answers gl.getUniformLocation with a synchronous
// round trip to its GPU process, ~0.7 ms each on an Intel Mac. render() asks ~200 times per call,
// so 150 ms of a 160 ms grade was these lookups (measured live: video export spent ~2x per frame
// on them). A program's locations never change once linked, so remember them per program.
function glCacheUniformLocations(gl){
  if(!gl||gl.__csUlocCache)return;
  const raw=gl.getUniformLocation.bind(gl),byProg=new WeakMap();
  gl.getUniformLocation=(prog,name)=>{
    if(!prog)return raw(prog,name);
    let m=byProg.get(prog);if(!m){m=new Map();byProg.set(prog,m);}
    let loc=m.get(name);if(loc===undefined){loc=raw(prog,name);m.set(name,loc);}
    return loc;
  };
  // getAttribLocation is the same synchronous round trip (~2.5 ms each, 11 per render).
  const rawA=gl.getAttribLocation.bind(gl),attrByProg=new WeakMap();
  gl.getAttribLocation=(prog,name)=>{
    if(!prog)return rawA(prog,name);
    let m=attrByProg.get(prog);if(!m){m=new Map();attrByProg.set(prog,m);}
    let loc=m.get(name);if(loc===undefined){loc=rawA(prog,name);m.set(name,loc);}
    return loc;
  };
  const link=gl.linkProgram.bind(gl);gl.linkProgram=prog=>{byProg.delete(prog);attrByProg.delete(prog);return link(prog);}; // a relink invalidates
  gl.__csUlocCache=true;
}
class FXR{
  constructor(canvas){
    this.cv=canvas||document.getElementById('fx-canvas')||document.createElement('canvas');
    const options=gpuContextOptions();
    this.gl=this.cv.getContext('webgl2',options)||this.cv.getContext('experimental-webgl2',options);
    this.ok=!!this.gl;if(!this.ok)return;
    glCacheUniformLocations(this.gl);
    // A browser may later discard a high-performance context to conserve power. Persist Auto
    // for the next renderer creation instead of repeatedly asking for a context that just lost.
    this.cv.addEventListener('webglcontextlost',e=>{
      // preventDefault is what asks the browser to fire webglcontextrestored later (without it a lost context stays dead).
      try{e.preventDefault();}catch(_){}
      this._lost=true;
      if(gpuPreference()==='high-performance'){
        try{localStorage.setItem(GPU_PREF_KEY,'default');}catch(e){}
        if(typeof log==='function')log('GPU context was lost; reverting the next launch to Auto.','warn');
      }
    });
    this.cv.addEventListener('webglcontextrestored',()=>{try{this._restoreContext();}catch(err){console.error('GL context restore failed',err);if(typeof log==='function')log('Graphics context restore failed: '+(err&&err.message||err),'warn');}});
    this._init();
  }
  // Every GL object dies with the context. Rebuild this instance in place (other code holds the const FX): drop all own state except
  // the canvas and the render counter, recompile, then re-upload what only the renderer knows about (grade textures from their CPU
  // shadows, the source image). The page then re-renders (onRestored).
  _restoreContext(){
    const cv=this.cv,snap={_lutSnapshot:this._lutSnapshot,_printLutSnapshot:this._printLutSnapshot,_hslSnapshot:this._hslSnapshot,
      _curveSnapshot:this._curveSnapshot,_stockShoulderSnapshot:this._stockShoulderSnapshot},img=this._lastSetImg,rc=(this._rc||0)+1000,cb=this.onRestored,gone=this._lostLog;
    for(const k of Object.keys(this))if(k!=='cv')delete this[k];
    this.cv=cv;this.gl=cv.getContext('webgl2',gpuContextOptions());this.ok=!!this.gl;
    if(!this.ok)throw new Error('no WebGL2 context after restore');
    glCacheUniformLocations(this.gl);
    this._rc=rc;this.onRestored=cb;this._lost=false;
    this._init();
    this.resetTextureSnapshotFrom(snap);
    if(img)this.setImage(img);
    if(typeof log==='function')log('Graphics context restored; preview re-rendered.','ok');
    if(typeof this.onRestored==='function')this.onRestored();
  }
  // Lut-pass cache support: every upload into a bound texture bumps that texture's __v, so a cache key can tell "same bytes" from
  // "re-uploaded" without hashing. Conservative: unknown writes (anything not wrapped here) are never inputs of the lut pass.
  _hookTexVersions(){const gl=this.gl;if(!gl||gl.__csTexHook)return;gl.__csTexHook=true;
    let au=0;const bt={},aT=gl.activeTexture.bind(gl),bT=gl.bindTexture.bind(gl);
    gl.activeTexture=u=>{au=u-gl.TEXTURE0;return aT(u);};
    gl.bindTexture=(t,x)=>{bt[au+':'+t]=x;return bT(t,x);};
    const bump=(t)=>{const x=bt[au+':'+t];if(x)x.__v=(x.__v||0)+1;};
    ['texImage2D','texImage3D','texSubImage2D','texSubImage3D','texStorage2D','texStorage3D','copyTexImage2D','copyTexSubImage2D','copyTexSubImage3D','compressedTexImage2D','compressedTexSubImage2D','compressedTexImage3D','compressedTexSubImage3D','generateMipmap'].forEach(n=>{
      const f=gl[n];if(typeof f!=='function')return;const g=f.bind(gl);gl[n]=function(t){bump(t);return g.apply(null,arguments);};});}
  // Stage cache (lens -> nr -> lut): a preview render that opts in (opts.lutCache) skips a stage when NOTHING it reads changed since the
  // last time it wrote its texture: the key is the stage's complete uniform set + identity/upload-version of every texture it can sample
  // + the previous stage's own key. Self-validating (the key lives on the output texture, set to null by any uncached write) and never
  // used for export/tiles/offscreen targets. Typical win: only grain/halation/bloom/vignette/print/sat changed -> the lut pass (the dominant
  // GPU cost of a settled frame) is skipped.
  _stageKey(u,name,srcName,srcSig){const id=(t)=>{if(!t)return 0;if(!t.__id)t.__id=(FXR._tid=(FXR._tid||0)+1);return t.__id+'.'+(t.__v||0);};
    const tx=this.txs;
    return name+'|'+JSON.stringify(u,(k,v)=>v instanceof Float32Array?Array.from(v):v)+'|'+[this.w,this.h,srcName,srcName==='img'?id(this.imgTx):srcSig,id(tx[name]),this.imgW,this.imgH].join(',')
      +(name==='lut'?'|'+[id(this.lutTx),id(this.hslTx),id(this.pcSelTx),id(this.curveTx),id(this.maskTx),id(this.maskTx2),id(tx.stockShoulder),id(this.depthTx),id(this.mskCrvTx),id(this.drcTx)].join(','):'');}
  _stagePass(name,u,b,srcName,opts,uncacheable){
    const tx=this.txs[name];let key=null;
    if(tx&&opts&&opts.lutCache===true&&!uncacheable&&!opts.outFb&&!this._lost){
      const ss=srcName==='img'?'':(this.txs[srcName]&&this.txs[srcName]._stageSig);
      if(srcName==='img'||ss){try{key=this._stageKey(u,name,srcName,ss);}catch(e){key=null;}}
    }
    if(key!==null&&tx._stageSig===key){this._lutSkips=(this._lutSkips||0)+1;(this._stageSkips||(this._stageSkips={}))[name]=((this._stageSkips||{})[name]||0)+1;return;}
    this._pass(this.progs[name],this.fbs[name],u,b);
    if(tx)tx._stageSig=key;
  }
  _init(){
    this._hookTexVersions();
    this.progs={};this.fbs={};this.txs={};this.imgTx=null;this.lutTx=null;this.w=0;this.h=0;
    // CPU shadows let a still export copy the exact active grade textures into its own FXR.
    // These are private immutable snapshots, separate from UI state that can change mid-export.
    this._lutSnapshot=null;this._printLutSnapshot=null;this._hslSnapshot=null;
    this._curveSnapshot=null;this._depthSnapshot=null;this._stockShoulderSnapshot=null;
    this._setupQuad();this._compileAll();
  }
  _setupQuad(){const gl=this.gl,b=gl.createBuffer();gl.bindBuffer(gl.ARRAY_BUFFER,b);gl.bufferData(gl.ARRAY_BUFFER,new Float32Array([-1,-1,1,-1,-1,1,1,1]),gl.STATIC_DRAW);this.qb=b}
  _sh(t,src){const gl=this.gl,s=gl.createShader(t);gl.shaderSource(s,src);gl.compileShader(s);if(!gl.getShaderParameter(s,gl.COMPILE_STATUS)){const e=gl.getShaderInfoLog(s);console.error('GLSL compile error:',e);log('Shader error: '+e.split('\n')[0],'err');}return s}
  _prog(vs,fs){const gl=this.gl,p=gl.createProgram();gl.attachShader(p,this._sh(gl.VERTEX_SHADER,vs));gl.attachShader(p,this._sh(gl.FRAGMENT_SHADER,fs));gl.linkProgram(p);if(!gl.getProgramParameter(p,gl.LINK_STATUS)){const e=gl.getProgramInfoLog(p);console.error('GLSL link error:',e);log('Link error: '+e,'err');}return p}
  _compileAll(){
    const VS=`#version 300 es\nin vec2 a;out vec2 uv;\nvoid main(){uv=a*.5+.5;gl_Position=vec4(a,0,1);}`;
    // ── OKLAB (Björn Ottosson) — shared by the lut pass and lumdown, interpolated into both so the
    // skin path and the low-frequency lightness it compares against live in the SAME space.
    //
    // Why the skin tool moved here from HSV: HSV is not a perceptual space, it is a cheap
    // reprojection of RGB, and every boundary problem this tool hit lived where that shows.
    // Its "saturation" is max-min over max, which is near-identical for bright limestone and for
    // deep-shadow skin, so separating them needed two hand-tuned luminance-gated cuts. Oklab
    // CHROMA separates them outright: measured on __TM3390.jpg, rock C=0.0046 and sunglasses
    // C=0.0051, against C=0.0186 for the darkest real skin and 0.049-0.075 for lit skin — a single
    // threshold with ~3.6x margin. Oklab L is also real lightness rather than max(r,g,b), which is
    // what the frequency separation and Preserve modeling were always meant to act on.
    //
    // Constants verified before use: white/black/mid-grey give a=b=0 exactly, and a 20k-sample
    // round trip over random sRGB has a max error of 4.2e-4 / 255. Input/output is DISPLAY sRGB;
    // the linearisation is done inside, since Oklab is defined on linear light.
    const GLSL_OKLAB=`
float _ok_s2l(float c){return c<=0.04045?c/12.92:pow((c+0.055)/1.055,2.4);}
float _ok_l2s(float c){c=max(c,0.0);return c<=0.0031308?c*12.92:1.055*pow(c,1.0/2.4)-0.055;}
float _ok_cbrt(float x){return sign(x)*pow(abs(x),1.0/3.0);}
vec3 rgb2oklab(vec3 c){
  vec3 lin=vec3(_ok_s2l(c.r),_ok_s2l(c.g),_ok_s2l(c.b));
  float l=0.4122214708*lin.r+0.5363325363*lin.g+0.0514459929*lin.b;
  float m=0.2119034982*lin.r+0.6806995451*lin.g+0.1073969566*lin.b;
  float s=0.0883024619*lin.r+0.2817188376*lin.g+0.6299787005*lin.b;
  float l_=_ok_cbrt(l),m_=_ok_cbrt(m),s_=_ok_cbrt(s);
  return vec3(0.2104542553*l_+0.7936177850*m_-0.0040720468*s_,
              1.9779984951*l_-2.4285922050*m_+0.4505937099*s_,
              0.0259040371*l_+0.7827717662*m_-0.8086757660*s_);
}
vec3 oklab2rgb(vec3 lab){
  float l_=lab.x+0.3963377774*lab.y+0.2158037573*lab.z;
  float m_=lab.x-0.1055613458*lab.y-0.0638541728*lab.z;
  float s_=lab.x-0.0894841775*lab.y-1.2914855480*lab.z;
  float l=l_*l_*l_,m=m_*m_*m_,s=s_*s_*s_;
  return vec3(_ok_l2s( 4.0767416621*l-3.3077115913*m+0.2309699292*s),
              _ok_l2s(-1.2684380046*l+2.6097574011*m-0.3413193965*s),
              _ok_l2s(-0.0041960863*l-0.7034186147*m+1.7076147010*s));
}
// LCh: x = L, y = chroma, z = hue as a 0..1 turn (so the existing circular-distance code carries
// over unchanged from the HSV version).
vec3 rgb2oklch(vec3 c){
  vec3 lab=rgb2oklab(c);
  float C=length(lab.yz);
  float h=fract(atan(lab.z,lab.y)/6.28318530718+1.0);
  return vec3(lab.x,C,h);
}
vec3 oklch2rgb(vec3 lch){
  float a=lch.y*cos(lch.z*6.28318530718),b=lch.y*sin(lch.z*6.28318530718);
  return oklab2rgb(vec3(lch.x,a,b));
}
`;
    this.progs.lut=this._prog(VS,`#version 300 es
precision highp float;
precision highp sampler3D;
in vec2 uv;out vec4 o;
uniform sampler2D img;uniform sampler3D lut3;uniform float useLut;uniform float lutMix;
// ROADMAP.md R4 -- native film-stock highlight shoulder. Extends (does not replace) the
// look LUT's own edge-clamp behaviour: texture(lut3,...) with CLAMP_TO_EDGE means any scene
// value above white (c.rgb component > 1.0) samples the SAME white-node output regardless of
// how far above white it is -- a flat clip that discards real RAW headroom (R1) before it ever
// reaches the comp-pass tonemap. stockShoulderTex is a 256x1 RGB texture (one column per
// channel), baked offline from the REAL spektrafilm density-curve model at synthetic exposures
// up to +4 stops above white (see tools/calib/ R4 notes / ROADMAP.md); its u=0 texel is, by
// construction, numerically continuous with this LUT's own white-node output (verified in the
// bake script, not assumed) so there is no seam at the c.rgb==1.0 boundary. useStockShoulder is
// 1 only when the active look is one of the 16 baked spektra_* keys AND the user picked 'Film
// stock (native)' -- gated in JS (render()), never inferred here, so this branch is fully
// unreachable (and stockShoulderTex is never sampled) at every existing recipe/golden.
uniform sampler2D stockShoulderTex;uniform float useStockShoulder;
// VIDEO source transform — the only two uniforms a video frame needs at the actual entry
// point of the pipeline (everything downstream already treats img as just "the source pixel").
// Both default to the identity so every still golden in test/golden/ stays byte-exact.
// srcFlipY: video frames are NOT flipped with UNPACK_FLIP_Y_WEBGL (see setVideoFrame's comment
// — flipping a VideoFrame can force a CPU readback), so this negates V on the SOURCE SAMPLE only.
// srcXf: 2x2 rotation packed (a,b,c,d) -> [x',y']=[a*x+b*y, c*x+d*y], applied about the uv centre,
// for the MP4 display-matrix rotation (0/90/180/270) WebCodecs does not apply for you.
uniform float srcFlipY;uniform vec4 srcXf;
// srcUvXf: video GEOMETRY (crop, 90-degree rotate, flip, straighten) as a column-major mat3 on uv (y-up),
// mapping an OUTPUT uv to the uv of the oriented source frame. Identity (the default every photo gets) is
// exact, so stills and goldens stay byte-identical. Built on the CPU by FXR.geomUvXf to reproduce applyGeomTo.
uniform mat3 srcUvXf;
// GATE WEAVE + FILM BREATH (video). A film projector's gate never holds a frame perfectly still,
// and the lamp/shutter never delivers exactly the same exposure twice — a clip graded with
// otherwise-perfect stability reads as digital no matter how good the grain is. Both default to
// zero, so a still (which has no frame index) is byte-identical to before.
// ⚠️ Both are driven by the SAME per-frame hash the grain uses (fxVideoFrameSeed), never a
// linear ramp: CLAUDE.md §12 records that a linear step near-repeats and produces a visible
// periodic pulse, which on a POSITIONAL offset would read as a rhythmic judder rather than weave.
uniform vec2 vidWeave;   // sub-pixel source offset, in uv
uniform float vidBreath; // per-frame exposure multiplier, 1.0 = none
vec2 vidUV(vec2 u){
  u=(srcUvXf*vec3(u,1.0)).xy;
  if(srcFlipY>0.5)u.y=1.0-u.y;
  vec2 c=u-0.5;
  return vec2(srcXf.x*c.x+srcXf.y*c.y,srcXf.z*c.x+srcXf.w*c.y)+0.5;
}
// Basic adjustments (applied AFTER the LUT, BEFORE film FX — so halation/bloom react to
// the edited image, as real film would). adjOn gates the whole block (default 0 = bypass,
// byte-identical to before). exposure in stops; contrast/temp/tint/tone/sat/vib in -1..1.
uniform float adjOn,adjExp,adjCon,adjHi,adjSh,adjWh,adjBl,adjTemp,adjTint,adjVib,adjSat,adjSharp,adjSharpDetail,adjSharpRadius,adjSharpMask,adjSharpMaskPreview,adjClarity,adjSkin,adjDehaze,adjTexture;
uniform float adjWavelet1,adjWavelet2,adjWavelet3,adjWaveletResidual;
uniform float useVlog;   // input transform: 1 = source is Panasonic V-Log (convert to Rec.709 first)
// CHR-262 film negative: out = fnOut * (in / base)^-p per channel, applied to every source tap (fnTex).
// fnOn=0 (default) is an exact identity and never evaluates log/exp. fnBW=1 collapses the result to luma.
uniform float fnOn,fnOut,fnBW;
uniform vec3 fnRef,fnExp;
// ROADMAP.md R1: lets basicAdjust's exposure/contrast/tonal-zone clamps pass real >1.0 values
// through to the (now-float, when this is on — see FXR._initBufs) "lut" FBO instead of clipping
// them here, so the comp shader's tonemapShoulder has genuine headroom to roll off. Deliberately
// scoped to basicAdjust ONLY — curves/HSL/masks still clamp to [0,1] even under this flag (a
// stated limit, not an oversight: extending it there is real additional work per stage, same
// "small, scoped version" tradeoff this file already makes for the gamut-warning diagnostic).
uniform float useTonemap;
uniform float useHlg;    // 1 = source is unconverted HLG (see hlg2rec709; engine-dependent)
uniform float hlgLw;     // HLG nominal peak luminance in nits (default 400; drives the BT.2408 system gamma)
// Tone curves: 256x1 RGBA table baked on the CPU (master composed with per-channel point curves,
// monotone cubic). Sampled at texel centers so an identity table is byte-identical passthrough.
uniform sampler2D curveTex;uniform float useCurve;
// HSL color mixer: a 33^3 LUT baked on the CPU from applyHSL (8 hue bands x hue/sat/lum),
// applied right after the look LUT. Gated off (and never baked) when every band is zero.
uniform sampler3D hslLut;uniform float useHsl;
// CHR-259 Point Colour "Show selection": a 33^3 R8 cube of the SELECTED range's weight (pcWeight),
// baked on the same grid and input space as hslLut and sampled at the same point. Preview-only:
// pcShowSel is forced to 0 unless render() gets the private preview token.
uniform sampler3D pcSelLut;uniform float pcShowSel;
// LOCAL ADJUSTMENTS: up to 4 ANALYTIC masks (radial ellipse / linear gradient) evaluated in
// GLOBAL image uv (uvOffL/uvScaleL) so they are resolution-independent and land identically in
// the preview, the 1:1 loupe and every export tile. Per mask: exposure/contrast/temp/sat plus
// an optional luminance-range gate and invert. Applied after basicAdjust, before the curves.
uniform float mskN;
uniform vec4 mskA[8];  // radial: cx,cy,rx,ry | linear: x0,y0 -> x1,y1 (full effect at p0, none past p1)
uniform vec4 mskB[8];  // type (0 radial / 1 linear), feather 0..1, invert 0/1, isTexture 0/1
uniform vec4 mskC[8];  // exposure (stops), contrast, temp, sat  (each -1..1-ish, pre-scaled in JS)
uniform vec4 mskD[8];  // lumLo, lumHi (0..1 range gate), highlights, shadows (tonal, -1..1)
uniform vec4 mskE[8];  // x: composition op (0 none, 1 subtract, 2 intersect, 3 add, 4 operand minus self, 5 pass operand through)
                        // (this mask's shape combined with the shape resolved by mskO), y: tint,
                        // z: hue(deg), w: Amount 0..1 — one master scale on the whole
                        // mask, so it can be dialled back without rescaling all eight sliders
uniform vec4 mskF[8];  // x: Color-paint target hue, y: amount, z: radial rotation, w: colour saturation gate
uniform vec4 mskO[8];  // x: resolved composition operand slot, y: graph-valid flag, z: true-shape aspect (0 = legacy)
uniform float mskTopo[8]; // mask slots in dependency-first order, packed by the CPU for bounded evaluation
// SKIN TONE / COLOUR RANGE (see colRangeWeight + the uniformity block in the mask loop).
// mskG gates the mask by COLOUR (which pixels), mskH/mskI say where those pixels move TO.
uniform vec4 mskG[8];  // x: number of colour samples (0 = gate off), y: CHROMA gate range 0..1
                        // (independent of hue — skin varies far more in hue/shade than in chroma,
                        // so a shared slider either over-widens chroma or under-widens hue), z
                        // unused, w: HUE gate range 0..1
// Colour-gate SAMPLES, 8 per mask, two packed per vec4 as (h0,s0,h1,s1). Mask i reads mskCS[i*4..i*4+3].
// Skin is not a ball in hue/sat space — sheen pushes lit skin toward magenta —
// so one centre cannot cover a whole body without a range so wide it swallows everything else.
// The gate is the UNION (max) of the per-sample kernels, i.e. a locus traced by several picks.
uniform vec4 mskCS[32];   // 8 masks x 8 samples, 2 per vec4 => 4 vec4 per mask (mask i: i*4 .. i*4+3)
uniform vec4 mskH[8];  // x,y,z: hue/sat/lum UNIFORMITY strength 0..1, w: "preserve modeling" 0..1 (lum only)
uniform vec4 mskI[8];  // x,y,z: target hue 0..1 / sat 0..1 / value 0..1, w: measured mean value of the gated pixels
uniform float mskShowSel; // >=0: render mask #n's EFFECTIVE selection weight in the preview display mode
uniform float mskShowSelOp;      // Selection-view overlay opacity, 0.1..1.0 (UI-only, never exported)
uniform float mskShowSelOutline; // Selection-view: >0.5 draws only the boundary of w (edge-detect), not a fill
uniform float mskShowSelMode;    // 0 colour on B&W, 1 colour on image, 2 white-on-black, 3 image on B&W, 4 image on black, 5 image on white
uniform vec3 mskShowSelColor;    // UI-only overlay colour for modes 0 and 1
uniform float mskAnyTex;  // 1 when any mask has a nonzero Texture, so the source high-pass is computed
uniform float mskAnyClarity;  // same idea for per-mask Clarity, which needs a WIDER tap set
uniform float mskAnySharp; // 1 when any mask has nonzero local Sharpen, so srcHP is computed
uniform float mskAnySharpMask; // 1 when any locally sharpened mask protects smooth areas
// Quarter-res blurred luminance of this render's own source (see progs.lumdown + two blur passes).
// Sampled in LOCAL uv, not global: the buffer is built from the same tile that is being rendered,
// and renderTiled's halo guarantees the neighbourhood the blur needed is present.
uniform sampler2D skinLum;uniform float useSkinLum;
// 4x4 box-averaged COLOUR of the source, used to evaluate the colour-range gate (see lumdown).
uniform sampler2D skinCol;uniform float useSkinCol;
uniform vec4 mskJ[8];     // x: Texture (-1..1, source high-pass gain; negative softens)
                          // z: Tan one-way (0/1) — see skinUniformity
                          // y: EXCLUDE flag — this mask applies nothing itself and is instead
                          //    subtracted from every other mask. Unlike the older "subtract prev"
                          //    (which reaches back exactly one slot, so only ONE region could ever
                          //    be excluded) any number of masks can be erasers, and order stops
                          //    mattering. z,w free.
uniform float mskAnyNR;  // 1 when any mask has nonzero Noise Reduction, so the bilateral tap ring is computed
uniform vec4 mskK[8];     // x: Noise Reduction strength 0..1 (unipolar — see srcNR block in main()).
                          // Unlike Texture/Clarity there is no "negative" reading: this operator only
                          // smooths, so 0 is simply off. y: Whites (-1..1), z: Blacks (-1..1),
                          // w: local Dehaze (-1..1).
uniform vec4 mskL[8];     // x: local Sharpen amount (-1..1); y: smooth-area protection (0..1); zw reserved.
uniform float mskShowSharpMask; // selected mask edge-protection preview index, -1 when inactive
uniform vec2 uvOffL,uvScaleL;
// CHR-289 Retinex DRC: drcMap is a per-photo R16F map of d = (log illumination - log anchor), read in GLOBAL uv so preview, loupe and tiled export agree. drcOn gates everything; shadows/highlights are strengths 0..1.
uniform sampler2D drcMap;uniform float drcOn,drcSh,drcHl;
// ROADMAP R7 — Depth Range gate (colRangeWeight's sibling): x: gate on 0/1, y: depLo, z: depHi
// (0..1, same range-gate convention as mskD's lumLo/lumHi); w: signed local Vibrance (-1..1).
// depthTx is the per-photo
// relative-depth map (0=far,1=near — see vendor/depth/README.md), uploaded ONCE per photo
// (FXR.setDepthTex), sampled here in the same photo-space "uv" skinCol already uses (NOT the
// masked-space "gm", since depth is a property of the pixel itself, not the mask's own space).
uniform vec4 mskDep[8];uniform sampler2D depthTx;uniform float useDepthTx;
// Painted/sky masks: up to 8 raster masks packed one-per-channel into TWO RGBA textures (slots
// 0-3 -> maskTex, slots 4-7 -> maskTex2), authored in JS (brush strokes or the sky heuristic) at a
// fixed resolution independent of image size, sampled here in the SAME global uv as the analytic
// masks so it lines up identically in preview/loupe/every export tile.
uniform sampler2D maskTex;
uniform sampler2D maskTex2;
uniform sampler2D mskCrvTex; // 256x8: row i = mask i's tone curve (R,G,B columns), used when mskL[i].z>0.5
uniform vec2 texSize;
float s2lp(float c){return c<=0.04045?c/12.92:pow((c+0.055)/1.055,2.4);}
float l2sp(float c){return c<=0.0031308?c*12.92:1.055*pow(max(c,0.0),1.0/2.4)-0.055;}
// V-Log (Lumix/Panasonic) -> Rec.709 input transform. Inverse V-Log EOTF constants b/c/d from
// the Panasonic V-Log/V-Gamut whitepaper (cut2 = 0.181 = 5.6*0.01+0.125); then the exact
// V-Gamut -> Rec.709 primaries matrix (both D65, derived from the published chromaticities),
// clamp, and sRGB-encode (the app's working space). 18% grey: V-Log 0.423 -> linear 0.18.
float vlogInv(float v){return v<0.181?(v-0.125)/5.6:pow(10.0,(v-0.598206)/0.241514)-0.00873;}