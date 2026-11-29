const mat3 AGX_INSET=mat3(
  vec3(0.856627153315983,0.137318972929847,0.11189821299995),
  vec3(0.0951212405381588,0.761241990602591,0.0767994186031903),
  vec3(0.0482516061458583,0.101439036467562,0.811302368396859)
);
const mat3 AGX_OUTSET=mat3(
  vec3(1.1271005818144368,-0.1413297634984383,-0.14132976349843826),
  vec3(-0.11060664309660323,1.157823702216272,-0.11060664309660294),
  vec3(-0.016493938717834573,-0.016493938717834257,1.2519364065950405)
);
const mat3 AGX_SRGB_TO_REC2020=mat3(
  vec3(0.6274,0.0691,0.0164),
  vec3(0.3293,0.9195,0.0880),
  vec3(0.0433,0.0113,0.8956)
);
const mat3 AGX_REC2020_TO_SRGB=mat3(
  vec3(1.6605,-0.1246,-0.0182),
  vec3(-0.5876,1.1329,-0.1006),
  vec3(-0.0728,-0.0083,1.1187)
);
vec3 agxContrastApprox(vec3 x){ // iolite-engine.com/blog_posts/minimal_agx_implementation, mean err^2 3.67e-6
  vec3 x2=x*x,x4=x2*x2;
  return 15.5*x4*x2-40.14*x4*x+31.96*x4-6.868*x2*x+0.4298*x2+0.1191*x-0.00232;
}
vec3 agxToneMap(vec3 lin){
  const float AGX_MIN_EV=-12.47393,AGX_MAX_EV=4.026069; // log2(2^-10 * 0.18) .. log2(2^6.5 * 0.18)
  vec3 c=AGX_INSET*(AGX_SRGB_TO_REC2020*lin);
  c=log2(max(c,vec3(1e-10)));
  c=clamp((c-AGX_MIN_EV)/(AGX_MAX_EV-AGX_MIN_EV),0.0,1.0);
  c=agxContrastApprox(c);
  c=AGX_OUTSET*c;
  c=pow(max(vec3(0.0),c),vec3(2.2));
  return clamp(AGX_REC2020_TO_SRGB*c,0.0,1.0);
}
float h21(vec2 p){p=fract(p*vec2(127.1,311.7));p+=dot(p,p+45.32);return fract(p.x*p.y);}
// VALUE noise for film grain: lattice hash + smooth interp → CLUMPS of a controllable size.
// ⚠️ Use hash12 (Dave Hoskins), NOT h21 — h21's 127.1 multiplier has a 0.1 fractional residue, so
// adjacent lattice cells barely differ → a REPEATING tiled pattern (visible streaks/"organized
// grid", the v1 grain bug). hash12 decorrelates cleanly. Quintic interp + 3 octaves ROTATED
// between each other so no axis-aligned grid survives. Unit std ≈ 0.157 (baked into grK).
float hash12(vec2 p){vec3 p3=fract(vec3(p.xyx)*0.1031);p3+=dot(p3,p3.yzx+33.33);return fract((p3.x+p3.y)*p3.z);}
float vlat(vec2 P){vec2 i=floor(P),f=fract(P);f=f*f*f*(f*(f*6.-15.)+10.);
  float a=hash12(i),b=hash12(i+vec2(1,0)),c=hash12(i+vec2(0,1)),d=hash12(i+vec2(1,1));
  return mix(mix(a,b,f.x),mix(c,d,f.x),f.y)-0.5;}
float vnoise(vec2 P){mat2 R=mat2(0.80,-0.60,0.60,0.80);vec2 P1=R*P,P2=R*P1;
  return 0.6*vlat(P1+10.0)+0.3*vlat(P2*2.04+50.0)+0.18*vlat(P*8.33+90.0);}
void main(){
  vec3 base_s=texture(base,uv).rgb;
  vec3 rawH=texture(hGlow,uv).rgb;
  vec3 rawB=texture(bGlow,uv).rgb;
  // HIGH-PASS GLOW: keep only the part of the blur that spread BEYOND the local
  // emission (max(blur(emit) - emit, 0)). In a flat colored block blur(emit) ~=
  // emit so the glow ~= 0 (no interior flooding -> fixes the red-bar-turns-orange
  // bug for every color); at gaps/edges blur(emit) > local emit so the halo is
  // full. emit is the scalar pre-blur source (replicated in hEmit.rgb).
  // PER-CHANNEL high-pass: hEmit carries (emitR, emitG) so each channel subtracts its OWN local
  // emission — red and green high-pass at their own scale, keeping the warm/yellow blend smooth.
  // halHP (default 1) = high-pass strength. No-remjet film (no anti-halation backing) floods
  // interiors too, so it lowers halHP → less local emit is subtracted → the wide blur survives
  // across flat regions (bold, smoothly-flooded no-remjet glow instead of a carved dark ring).
  vec3 emv=texture(hEmit,uv).rgb;
  rawH=max(rawH-emv*halHP,0.0);
  // Warm film glow uses the channel-split emission (σ_R wide red, σ_G narrow green → yellow band).
  // White glow (B&W photos): the emission only writes .rg, so a channel-split glow can never be
  // neutral (its blue is always 0 → yellow). Instead drive ALL THREE channels from the neutral
  // brightness backing (rawH.r = emitR, which fires for every bright source) so the glow is a true
  // grey — works identically for standard, no-remjet and extreme.
  vec3 hg=(halWhite>0.5)?vec3(rawH.r*halR):rawH*vec3(halR,halG,halB);
  // SHADOW PROTECT (user slider, default 0 = calibrated Dehancer behavior): attenuate
  // the halation glow RECEIVED by dark pixels so small dark features fully surrounded
  // by bright emitters (eyes, nostrils) do not flood red. halProt is the linear-light
  // luminance below which protection ramps in (0 disables).
  if(halProt>0.0){
    float bl=dot(S2L(base_s),vec3(.2126,.7152,.0722));
    hg*=smoothstep(0.0,halProt,bl);
  }
  vec3 bg=rawB*blmA;                   // source-colored bloom
  // ---- diagnostic views ----
  if(debug>0.5){
    if(debug<1.5){o=vec4(clamp(rawH*3.,0.,1.),1.);return;}   // halation raw RGB
    if(debug<2.5){o=vec4(clamp(rawB*3.,0.,1.),1.);return;}   // bloom raw RGB
    o=vec4(L2S(clamp(hg,0.,1.)),1.);return;                   // halation gain-applied
  }
  // ---- real composite in LINEAR light ----
  vec3 lin=S2L(base_s);
  lin=screen(lin, bg);   // bloom first (source-colored)
  lin=screen(lin, hg);   // halation: warm backing via channel-split σ
  // ROADMAP.md R4: tonemapStyle 2 ("Film stock (native)") only changes the LUT PASS's own
  // per-channel replacement above white (stockShoulderTex) -- this comp-stage knee/AgX choice
  // for the REST of the composite (halation/bloom highlights etc.) has no native-stock
  // equivalent, so 2 falls through to the same BT.2390 knee as the default (0). Only exactly 1
  // (AgX) takes the agxToneMap branch -- a plain "tonemapStyle&gt;0.5" test here would have
  // wrongly routed native's 2 into AgX too.
  vec3 res=L2S(useTonemap>0.5?((tonemapStyle>0.5&&tonemapStyle<1.5)?agxToneMap(max(lin,0.0)):tonemapShoulder(max(lin,0.0))):clamp(lin,0.,1.));
  // ---- FILM GRAIN — in the NEGATIVE (before print). Value-noise CLUMPS (not 1px white noise),
  //      per-channel signal-dependent σ = grA·grK·v^grPowG·highlightGate, with a shared+
  //      independent mix (corr≈0.4). Calibrated to Dehancer per film format (FXR.CAL.grain).
  if(grA>0.){
    vec2 guv=uvOff+uv*uvScale;          // global image uv (continuous across tiles / 1:1 loupe)
    vec2 P=guv*grFreq+vec2(seed);       // grFreq = clump-cells across the image (fixed-pixel grain)
    float nS=vnoise(P);                  // shared luminance-correlated component
    vec3 nC=vec3(vnoise(P+11.1),vnoise(P+23.7),vnoise(P+37.3));  // per-channel independent
    vec3 v=clamp(res,0.,1.);
    vec3 gate=1.0-smoothstep(vec3(grHi.x),vec3(grHi.y),v);       // grain rolls off in highlights
    vec3 sig=grA*grK*pow(v,vec3(grPowG))*gate;
    res+=(grWi*nC+grWs*nS)*sig;          // mix preserves unit variance, gives the measured ~0.4 corr
  }
  // ---- FILM ARTIFACTS — negative defects, applied BEFORE the print (like grain). All coords are
  //      IMAGE-RELATIVE (q = fraction of image height, aspect-corrected) so the preview, the 1:1
  //      loupe and the tiled export all place identical artifacts; fxSeed is stable per image
  //      (user "Reshuffle" re-rolls it), so export always matches preview.
  if(dustA>0.||scrA>0.||leakA>0.){
    vec2 g2=uvOff+uv*uvScale;
    vec2 q=vec2(g2.x*artAsp,g2.y);
    if(dustA>0.){
      // sparse dust: one candidate per 0.02-height cell; center kept 0.2 from the cell edge so a
      // speck (max r 0.16 cell) never clips at a cell border. Rare cells become elongated hairs.
      vec2 Pd=q/0.02;vec2 idc=floor(Pd);
      if(hash12(idc+fxSeed)<dustA*0.10){
        vec2 ctr=idc+0.2+0.6*vec2(hash12(idc+7.31+fxSeed),hash12(idc+13.77+fxSeed));
        vec2 dv=Pd-ctr;
        float hh=hash12(idc+3.7+fxSeed);
        if(hh>0.86){float an=hh*40.0;vec2 dr=vec2(cos(an),sin(an));dv=vec2(dot(dv,dr)*0.22,dot(dv,vec2(-dr.y,dr.x)));}
        float rr=0.06+0.10*hash12(idc+21.13+fxSeed);
        float spot=smoothstep(rr,rr*0.35,length(dv));
        float liteR=step(0.3,hash12(idc+31.7+fxSeed));            // 70% light (dust on the neg prints white)
        float lite=dustMode<0.5?liteR:(dustMode<1.5?0.0:1.0);     // dustMode forces all-black or all-white specks
        float op=(0.45+0.5*hash12(idc+41.3+fxSeed))*clamp(dustA*2.0,0.,1.);
        res=mix(res,vec3(lite>0.5?0.93:0.06),spot*op);
      }
    }
    if(scrA>0.){
      // thin vertical scratches: one candidate per 0.08-height column, wobbling x via value noise,
      // faded in/out along y (lifetime gating) so they never run the full frame edge to edge.
      float sxc=q.x/0.08;float sid=floor(sxc);
      if(hash12(vec2(sid,fxSeed*3.7))<scrA*0.45){
        float xl=(sid+0.15+0.7*hash12(vec2(sid,fxSeed+9.1)))*0.08+0.002*vlat(vec2(q.y*12.0,sid*7.7+fxSeed));
        float line=smoothstep(0.0011,0.0002,abs(q.x-xl));
        float vis=smoothstep(0.05,0.35,0.5+vlat(vec2(sid*13.1+fxSeed,q.y*5.0)));
        float lop=(0.25+0.35*hash12(vec2(sid,fxSeed+17.3)))*clamp(scrA*1.6,0.,1.);
        res=mix(res,vec3(0.88),line*vis*lop);
      }
    }
    if(leakA>0.){
      // warm light leak from a random left/right edge: wide orange blob + hotter red core,
      // screen-blended in LINEAR light (a leak EXPOSES the negative), gently noise-modulated.
      float side=step(0.5,hash12(vec2(fxSeed,1.71)));
      vec2 lc=vec2(side*artAsp,0.25+0.5*hash12(vec2(fxSeed,2.93)));
      float dl=length(q-lc);
      float R=0.45+0.25*hash12(vec2(fxSeed,4.13));
      float blob=exp(-dl*dl/(R*R))*(0.75+0.25*vlat(q*3.0+fxSeed));
      vec3 leak=vec3(1.0,0.30,0.05)*blob*leakA;
      leak+=vec3(0.9,0.05,0.02)*exp(-dl*dl/(R*R*0.25))*leakA*0.5;
      vec3 l2=S2L(res);l2=1.-(1.-l2)*(1.-clamp(leak,0.,1.));res=L2S(l2);
    }
  }
  // ---- print profile (Kodak/Fuji): 2nd 3D LUT applied AFTER film + halation + GRAIN — Dehancer
  //      order (negative+grain → print), so the print stock modulates the grain as on real film.
  if(usePrint>.5){float psc=32./33.,pof=.5/33.;res=texture(printLut,clamp(res,0.,1.)*psc+pof).rgb;}
  // SATURATION / VIBRANCE applied AFTER the print stage (matches Dehancer's grade-after-print
  // order). Moving them here means desaturating actually neutralizes the print's neutral tint
  // (print maps grey -> a warm/cool cast; pulling saturation to 0 must collapse the PRINTED
  // pixel to its luma, not re-tint an already-grey pixel). Identity when both are 0 (default).
  if(adjSat2!=0.0||adjVib2!=0.0){
    float sl=dot(res,vec3(.2126,.7152,.0722));
    res=mix(vec3(sl),res,1.0+adjSat2);
    float smx=max(res.r,max(res.g,res.b)),smn=min(res.r,min(res.g,res.b)),ssv=smx>0.0?(smx-smn)/smx:0.0;
    res=mix(vec3(sl),res,1.0+adjVib2*(1.0-ssv));
    res=clamp(res,0.0,1.0);
  }
  // VIGNETTE — applied last (post-grain), darkens corners in display space
  if(vigAmt>0.){vec2 vc=uv*2.-1.;float vd=dot(vc,vc);res*=1.-smoothstep(0.3,1.5,vd)*vigAmt;}
  // TPDF (triangular) dither: sum of two independent uniforms in [0,1) minus 1 gives a
  // triangular distribution in [-1,1); scaled to +/-1 LSB at 8-bit. Masks banding from a hard
  // S-curve/LUT on a low-bit-depth (4:2:0 video) source hitting an 8-bit canvas. Off by default
  // (useDither=0) so every still golden is untouched — see the JS call site for why.
  if(useDither>0.5){
    float d=hash12(gl_FragCoord.xy+ditherSeed)+hash12(gl_FragCoord.xy*1.37+ditherSeed+7.0)-1.0;
    // useDither 2 = still export: HALF-LSB amplitude, so a value that is already an exact 8-bit level (identity / untouched
    // pixels) always rounds back to itself while smooth gradients still get their band edges broken up. 1 = video, full +/-1 LSB.
    res+=d*(useDither>1.5?0.5:1.0)/255.0;
  }
  // GAMUT WARNING — preview-only diagnostic overlay (item 8), same "never in export" contract as
  // the mask Selection view: only preview render() call sites ever pass gamutWarn=1 (see the JS
  // opts.gamutWarn plumbing), so this branch is dead code on every export/render-tiled path by
  // construction, not by a runtime check here. Flags any pixel about to clip on ANY channel at
  // this, the FINAL display clamp, with a diagonal zebra stripe (the standard video-scope
  // convention for "this would clip") — verified in isolation (a synthetic WebGL2 program fed a
  // deliberately out-of-range vec3 through this exact branch) to actually zebra rather than emit
  // the clamped colour.
  // render() now forces hdrIntermediate whenever opts.gamutWarn is set (see the _initBufs call
  // site), so the "lut" FBO is RGBA16F while this toggle is on and basicAdjust/curves/masks
  // clipping is caught here too, not just clipping introduced after the lut pass. Falls back to
  // the old 8-bit-only scope silently on hardware without EXT_color_buffer_float (_hdrSupported()).
  if(gamutWarn>0.5&&gamutWarn<3.5){
    bool cHi=gamutWarn>1.5&&any(greaterThanEqual(res,vec3(0.998)));
    bool cLo=(gamutWarn<1.5||gamutWarn>2.5)&&all(lessThanEqual(res,vec3(0.004)));
    if(cHi){o=vec4(1.0,0.23,0.12,1.0);return;}
    if(cLo){o=vec4(0.25,0.45,1.0,1.0);return;}
  }
  if(gamutWarn>3.5&&(any(lessThan(res,vec3(0.0)))||any(greaterThan(res,vec3(1.0))))){
    float stripe=mod(floor((gl_FragCoord.x+gl_FragCoord.y)/4.0),2.0);
    o=vec4(vec3(stripe),1.0);return;
  }
  o=vec4(clamp(res,0.,1.),1.);
}`);

    // ROADMAP R7 — depth-driven lens blur / tilt-shift composite. Takes the comp pass's finished
    // frame (dofSrc) plus 3 progressively-blurred copies of it (dofL1<dofL2<dofL3, built with
    // `blur` at increasing sigma — see render()'s dofOn block) and continuously blends between
    // the two layers adjacent to a per-pixel defocus amount `a`, exactly the math validated in
    // plain Node BEFORE this shader was written (no jump at a layer boundary, monotonic in `a` —
    // see the depth_blend_validate script referenced from CLAUDE.md's R7 entry). Two selectable
    // weight sources share this one compositor: real depth (a per-photo map from
    // vendor/depth/README.md's model, `dofMode=0`) or a plain vertical-position band for
    // miniature-style tilt-shift (`dofMode=1`, no model needed — the standard real technique for
    // that look is a focus band around one image row, not depth). ⚠️ `dofBand`/`dofFalloff` are
    // measured in the SAME 0..1 space as the value being gated (depth 0..1, or global image-
    // relative uv.y via uvOffL/uvScaleL so a tile/export composes identically to every other
    // local-adjust mask in this file).
    this.progs.dof=this._prog(VS,`#version 300 es
precision highp float;
precision highp sampler2D;
in vec2 uv;out vec4 o;
uniform sampler2D dofSrc,dofL1,dofL2,dofL3,depthTx;
uniform float dofMode;      // 0 = depth blur, 1 = tilt-shift (vertical band)
uniform float dofFocus;     // depth mode: focus depth 0..1 (0=far,1=near). tilt-shift: focus uv.y
uniform float dofBand;      // half-width of the sharp band (0..1) — 0 for depth mode
uniform float dofFalloff;   // distance beyond the band over which blur ramps to max (>0)
uniform float dofR1,dofR2,dofR3; // blur radii driving dofL1/L2/L3 — MUST match the sigmas used to build them
uniform vec2 uvOffL,uvScaleL;
void main(){
  vec3 c0=texture(dofSrc,uv).rgb;
  float val;
  if(dofMode>0.5){vec2 gm=uvOffL+uv*uvScaleL;val=gm.y;}
  else{val=texture(depthTx,uv).r;}
  float dist=max(0.0,abs(val-dofFocus)-dofBand);
  float a=clamp(dist/max(dofFalloff,1e-4),0.0,1.0);
  float target=a*dofR3;
  vec3 c1=texture(dofL1,uv).rgb,c2=texture(dofL2,uv).rgb,c3=texture(dofL3,uv).rgb;
  vec3 outc;
  if(target<=dofR1){float t=dofR1>0.0?target/dofR1:0.0;outc=mix(c0,c1,t);}
  else if(target<=dofR2){float t=(target-dofR1)/max(dofR2-dofR1,1e-4);outc=mix(c1,c2,t);}
  else{float t=clamp((target-dofR2)/max(dofR3-dofR2,1e-4),0.0,1.0);outc=mix(c2,c3,t);}
  o=vec4(outc,1.0);
}`);
  }
  // float16: allocate RGBA16F instead of RGBA8 (see the `lut` FBO's use of this at _initBufs).
  // Requires EXT_color_buffer_float to be RENDERABLE in WebGL2 (linear-filterable half-float
  // sampling is core, but using one as a framebuffer colour attachment is not) — callers must
  // check _hdrSupported() first; this method assumes the caller already downgraded to false.
  // Buffers are pooled by name+size+format: a size/glow-scale/resource change parks the old set
  // here instead of deleting it, so drag start/end (screen draft <-> settled size), the 1:1 crop
  // and the coarse underlay each get their buffers back instead of reallocating ~10 textures.
  // Idle (parked) bytes are LRU-capped by _bufPoolBudget().
  _allocTex(n,tw,th,float16){
    const key=n+'|'+tw+'x'+th+'|'+(float16?1:0),pool=this._bufPool||(this._bufPool=new Map());
    const hit=pool.get(key);
    if(hit){pool.delete(key);this.txs[n]=hit.t;this.fbs[n]=hit.f;this._bufLive[n]=hit;return;}
    this._newTex(n,tw,th,float16);
    this._bufLive[n]={t:this.txs[n],f:this.fbs[n],key,bytes:tw*th*(float16?8:4)};
    this._bufAllocCount=(this._bufAllocCount||0)+1;
  }
  _bufPoolBudget(){
    if(FXR.BUF_POOL_BYTES!=null)return FXR.BUF_POOL_BYTES;
    const constrained=typeof isMemoryConstrained==='function'&&isMemoryConstrained();
    // Desktop preview renderer: a 9 MP settle set (RGBA16F lut + scratch) is >1/6 of the 256 MB budget, so it was freed on
    // every draft<->settle switch and re-allocated at the next settle (measured live, Intel Iris: settle 800-1300 ms vs 400 ms
    // with the set kept; draft after settle 95-215 ms vs 35-50 ms). Keep up to 768 MB (the full all-effects 9 MP set measured 606 MB; at 512 MB the LRU evicted part of it and the settle stayed 700-950 ms, at 768 MB 510-560 ms / 90 ms with the lut stage cached) parked for FX only.
    if(this._previewPool&&!constrained)return 768e6;
    return constrained?48e6:256e6;
  }
  _bufTrim(budget){const gl=this.gl,pool=this._bufPool;if(!pool)return;
    let idle=0;pool.forEach(e=>{idle+=e.bytes;});
    for(const[k,e]of pool){if(idle<=budget)break;gl.deleteFramebuffer(e.f);gl.deleteTexture(e.t);idle-=e.bytes;pool.delete(k);}
  }
  _bufStats(){let live=0,idle=0;Object.values(this._bufLive||{}).forEach(e=>{live+=e.bytes;});
    if(this._bufPool)this._bufPool.forEach(e=>{idle+=e.bytes;});
    return{liveBytes:live,idleBytes:idle,totalBytes:live+idle,pooled:this._bufPool?this._bufPool.size:0,allocs:this._bufAllocCount||0};}
  _newTex(n,tw,th,float16){const gl=this.gl;
    const t=gl.createTexture();gl.bindTexture(gl.TEXTURE_2D,t);
    if(float16)gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA16F,tw,th,0,gl.RGBA,gl.HALF_FLOAT,null);
    else gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA8,tw,th,0,gl.RGBA,gl.UNSIGNED_BYTE,null);
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);
    this.txs[n]=t;const f=gl.createFramebuffer();gl.bindFramebuffer(gl.FRAMEBUFFER,f);
    gl.framebufferTexture2D(gl.FRAMEBUFFER,gl.COLOR_ATTACHMENT0,gl.TEXTURE_2D,t,0);this.fbs[n]=f;
    // WebGL must hand out zeroed textures; left to itself ANGLE (WKWebView) zero-fills a new render target
    // on the CPU at its first draw (CpuSwizzleBlt in the GPU process, ~300 ms for a 9 MP set on the Intel
    // Mac, stalling every later GL call). A full clear marks it initialised and zeroes it on the GPU.
    gl.clearColor(0,0,0,0);gl.clear(gl.COLOR_BUFFER_BIT);
  }
  // Cached feature probe for rendering to an RGBA16F framebuffer (the `lut` FBO holds the fully
  // graded base — see CLAUDE.md §12's "RGBA8 intermediate problem": an 8-bit source through a
  // hard S-curve and two 3D LUTs into an 8-bit buffer bands in skies, and video starts from
  // 8-bit 4:2:0 rather than a still's 12-14-bit source, so it can't rely on grain-as-dither to
  // hide it the way stills do). Feature-detected and cached; falls back to RGBA8 silently.
  _hdrSupported(){
    if(this._hdrSupportedCache==null)this._hdrSupportedCache=!!this.gl.getExtension('EXT_color_buffer_float');
    return this._hdrSupportedCache;
  }
  // glowScale (gs) downsamples ONLY the halation/bloom blur buffers. The blur is
  // low-frequency, so computing it at 1/gs resolution and bilinearly upsampling in the
  // composite is visually identical — but cuts the 6 scratch buffers to 1/gs² of their
  // memory. The full-res `lut` base + the full-res composite/grain are untouched, so the
  // EXPORTED IMAGE stays at native resolution. This is what lets a 24MP photo export on
  // iOS (≈860MB → ≈430MB of GPU memory at gs=2) without the tab being killed.
  _initBufs(w,h,gs,hdrIntermediate,resources){gs=gs||1;hdrIntermediate=!!hdrIntermediate&&this._hdrSupported();resources=resources||{};
    const resourceKey=[resources.lens?1:0,resources.nr?1:0,resources.deconv?1:0,resources.dof?1:0,resources.glow?1:0].join('');
    // The canvas follows the render size even when the buffers are reused (presentTiles may have
    // resized it for a composite since the last render at this size). An offscreen render
    // (opts.outFb) leaves the on-screen canvas alone.
    if(!resources.offscreen){if(this.cv.width!==w)this.cv.width=w;if(this.cv.height!==h)this.cv.height=h;}
    if(this.w===w&&this.h===h&&this.gs===gs&&this.hdrIntermediate===hdrIntermediate&&this._resourceKey===resourceKey)return;
    // Park the current set (most recently used last), keep stockShoulder (a LUT-like texture
    // that only lives in txs, not a scratch buffer — deleting it here used to leave the shoulder
    // pass bound to the photo after any size change).
    // A single buffer bigger than 1/6 of the budget (a 24MP export-size target) is freed at once:
    // it is a one-off, and parking it would evict the preview-sized sets the pool is for.
    const pool=this._bufPool||(this._bufPool=new Map()),live=this._bufLive||{},gl=this.gl,maxEntry=this._bufPoolBudget()/6;
    Object.values(live).forEach(e=>{pool.delete(e.key);
      if(e.bytes>maxEntry){gl.deleteFramebuffer(e.f);gl.deleteTexture(e.t);}else pool.set(e.key,e);});
    const keepShoulder=this.txs.stockShoulder;
    this.fbs={};this.txs={};this._bufLive={};
    if(keepShoulder)this.txs.stockShoulder=keepShoulder;
    if(w*h>(this._previewPool&&this._bufPoolBudget()>256e6?16e6:8e6))this._bufTrim(0); // export-size frame: give it all the memory, as before pooling (the desktop preview renderer keeps its 9 MP settle set parked)
    const w2=Math.max(1,Math.ceil(w/gs)),h2=Math.max(1,Math.ceil(h/gs));
    this._allocTex('lut',w,h,hdrIntermediate);                            // full-res graded base — RGBA16F only when requested+supported
    if(resources.lens)this._allocTex('lens',w,h);                         // lens-corrected source (only used when Lens on)
    if(resources.nr)this._allocTex('nr',w,h);                             // denoised source (only used when NR on)
    // ROADMAP.md R6 — deconvolution sharpening scratch chain: dcEstA/dcEstB ping-pong the RL
    // estimate across iterations, dcBlurH/dcBlurV are the separable-Gaussian reblur-of-estimate
    // scratch (reuses progs.blur, same shader the halation/skin chains use), deconvOut is the
    // final Amount-blended result the `lut` pass samples from. Full-res like lens/nr (only paid
    // for when Deconvolution amount>0 — see render()'s dcOn gate).
    if(resources.deconv)['dcEstA','dcEstB','dcBlurH','dcBlurV','deconvOut'].forEach(n=>this._allocTex(n,w,h));
    // ROADMAP R7 — depth blur / tilt-shift scratch: dofSrc holds the comp pass's finished frame
    // when the feature is on (instead of comp writing straight to outFb); dofHtmp is reused as
    // the horizontal-blur scratch for all three radii in turn (they run sequentially, never
    // concurrently, so one scratch buffer suffices — same reuse-across-sequential-passes idea as
    // the halation chain's own scratch buffers); dofL1/L2/L3 hold the three progressively-blurred
    // full-res layers progs.dof blends between. Full-res like lens/nr above — only ever WRITTEN
    // when P.depthBlur/P.tiltShift is enabled (render()'s dofOn gate), so this is idle memory,
    // not idle GPU time, when the feature is off.
    if(resources.dof)['dofSrc','dofHtmp','dofL1','dofL2','dofL3'].forEach(n=>this._allocTex(n,w,h));
    // ROADMAP.md R1: hemitF/the halation-bloom scratch chain also need to be float when the
    // scene-referred tonemap is active, or a >1.0 highlight from the (now-float) `lut` FBO gets
    // clamped right back to 8-bit the moment the emission pass writes it — same reasoning as
    // `lut` above, just extended down the rest of the chain the comp shader's tonemapShoulder
    // ultimately reads from.
    if(resources.glow){
      this._allocTex('hemitF',w,h,hdrIntermediate);                       // FULL-res halation emit (for a sharp high-pass)
      ['bsrc','bglow_h','bglow_v','hsrc','hglow_h','hglow_v'].forEach(n=>this._allocTex(n,w2,h2,hdrIntermediate)); // reduced-res glow
    }
    // Quarter-res luminance ping-pong for the skin-tone frequency separation (see progs.lumdown).
    const w4=Math.max(1,Math.ceil(w/4)),h4=Math.max(1,Math.ceil(h/4));
    // The LUT pass always binds these texture units, even when no skin luminance gate is active.
    // Keep the tiny quarter-res targets allocated so a disabled gate never leaves an undefined
    // texture bound; the resource flag only controls whether the expensive luminance pass runs.
    ['sklo_a','sklo_b'].forEach(n=>this._allocTex(n,w4,h4));
    this._allocTex('skbox',w4,h4);
    this.w=w;this.h=h;this.w2=w2;this.h2=h2;this.w4=w4;this.h4=h4;this.gs=gs;this.hdrIntermediate=hdrIntermediate;this._resourceKey=resourceKey;
    this._bufTrim(this._bufPoolBudget());
  }
  // Free every parked (idle) buffer — e.g. before a big export or when the photo closes.
  releaseBufferPool(){this._bufTrim(0);}
  // Strip-wise background upload of img._rgbaSrc into a fresh texture (img._preTx) so the later setImage()
  // adopts it instead of pushing ~96MB in one texImage2D (which stalls WebKit's GPU process / next frame commit).
  // Same bytes + same FLIP_Y orientation as setImage: strip of source rows [y,y+n) lands at texture rows [H-y-n,H-y).
  // Each strip is fenced; the next is sent only after the previous signalled (never a blocking wait).
  // Free a preupload that will never be adopted (photo left before its full frame was swapped in).
  dropPreupload(img){if(img&&img._preTx){try{this.gl.deleteTexture(img._preTx);}catch(_){}img._preTx=null;img._preSrc=null;}}
  preuploadImage(img){
    const gl=this.gl,src=img&&img._rgbaSrc;
    if(!src||src.data.length!==src.w*src.h*4||img._sceneLinearPresent||!gl||gl.isContextLost())return Promise.resolve(false);
    const W=src.w,H=src.h,STRIP=256,tx=gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D,tx);
    gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,W,H,0,gl.RGBA,gl.UNSIGNED_BYTE,null);
    // Strips are partial uploads, so ANGLE would zero the whole texture on the CPU before the first one
    // (~135 ms per photo in the GPU process). A full GPU clear marks it initialised instead.
    {const zf=gl.createFramebuffer();gl.bindFramebuffer(gl.FRAMEBUFFER,zf);gl.framebufferTexture2D(gl.FRAMEBUFFER,gl.COLOR_ATTACHMENT0,gl.TEXTURE_2D,tx,0);
      gl.clearColor(0,0,0,0);gl.clear(gl.COLOR_BUFFER_BIT);gl.bindFramebuffer(gl.FRAMEBUFFER,null);gl.deleteFramebuffer(zf);gl.bindTexture(gl.TEXTURE_2D,tx);}
    let y=0,fence=null,fenceAt=0;
    return new Promise(resolve=>{
      const fail=()=>{try{gl.deleteTexture(tx);}catch(_){}resolve(false);};
      const step=()=>{
        try{
          if(gl.isContextLost())return fail();
          // Hidden window (another app in front, screen locked): WebKit throttles timers and may not
          // signal fences until the page is shown again, so strip mode would never finish and the photo
          // would never reach full quality (export then refuses). Nothing is on screen to stutter, so
          // send all remaining rows at once. Same for a fence that hasn't signalled within 400ms.
          const rush=document.hidden||(fence&&performance.now()-fenceAt>400);
          if(fence){
            if(!gl.getQueryParameter(fence,gl.QUERY_RESULT_AVAILABLE)&&!rush){setTimeout(step,6);return;}
            gl.deleteQuery(fence);fence=null;
          }
          if(y>=H){
            gl.bindTexture(gl.TEXTURE_2D,tx);
            gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.LINEAR);
            gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);
            tx._csDims=W+'x'+H;
            if(img._preTx&&img._preTx!==tx){try{gl.deleteTexture(img._preTx);}catch(_){}}
            img._preTx=tx;img._preSrc=src;
            return resolve(true);
          }
          const n=rush?H-y:Math.min(STRIP,H-y);
          gl.bindTexture(gl.TEXTURE_2D,tx);
          gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL,true);
          gl.texSubImage2D(gl.TEXTURE_2D,0,0,H-y-n,W,n,gl.RGBA,gl.UNSIGNED_BYTE,src.data.subarray(y*W*4,(y+n)*W*4));
          gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL,false);
          y+=n;
          if(y>=H){step();return;} // last rows sent: finish now, no fence wait
          // Completion marker: an empty occlusion query, not fenceSync (synchronous in WebKit and ~60-150 ms
          // per call here while the GPU is busy — see fxGpuIdle); its availability tracks the same completion.
          fence=gl.createQuery();gl.beginQuery(gl.ANY_SAMPLES_PASSED_CONSERVATIVE,fence);gl.endQuery(gl.ANY_SAMPLES_PASSED_CONSERVATIVE);fenceAt=performance.now();gl.flush();
          setTimeout(step,0);
        }catch(_){fail();}
      };
      step();
    });
  }
  setImage(img){const gl=this.gl;if(this.cv&&this.cv.id==='fx-canvas')this._lastSetImg=img; // only the on-screen renderer keeps it (for context restore); export renderers must not pin big canvases
    // A real image change while a working texture is parked (pushTempImage whose render threw
    // before popTempImage): the parked frame is stale now — free it rather than restore it later.
    if(this._parkedImg&&!this._pushingTemp){const pt=this._parkedImg.tx;if(pt&&pt!==this.vidTx&&pt!==this.imgTx)gl.deleteTexture(pt);this._parkedImg=null;}
    // vidTx is a PERSISTENT texture reused across video frames (see setVideoFrame) — never
    // delete it here, only the one-shot photo texture. Without this guard, loading a photo
    // right after grading a video would delete the still-live video texture out from under it.
    // Same-size 8-bit re-upload (export tiles, a promoted frame replacing one of equal size, a
    // geometry re-bake): keep the texture's storage and overwrite it with texSubImage2D instead
    // of delete + reallocate. The pixels written are identical either way.
    if(img&&img._preTx&&img._rgbaSrc&&img._preSrc===img._rgbaSrc&&img._preTx._csDims===img._rgbaSrc.w+'x'+img._rgbaSrc.h&&!(img._sceneLinearPresent&&img._sceneLinear&&this._hdrSupported())){
      const pt=img._preTx,src=img._rgbaSrc;img._preTx=null;img._preSrc=null;
      if(this.imgTx&&this.imgTx!==this.vidTx&&this.imgTx!==pt)gl.deleteTexture(this.imgTx);
      this.imgTx=pt;this.usingSceneLinear=false;
      this.imgW=src.w;this.imgH=src.h;img._rgbaSrc=null; // one-shot, same as the direct upload below
      gl.bindTexture(gl.TEXTURE_2D,pt);
      gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);
      this.imgTx._csSrc=(typeof WeakRef==='function')?new WeakRef(img):null;
      this._ensureLutTx();return;
    }
    const rgbaSrc=img&&img._rgbaSrc,sl0=!!(img&&img._sceneLinearPresent&&img._sceneLinear&&this._hdrSupported());
    const nw=rgbaSrc&&rgbaSrc.data.length===rgbaSrc.w*rgbaSrc.h*4?rgbaSrc.w:(img&&(img.naturalWidth||img.width)),nh=rgbaSrc&&rgbaSrc.data.length===rgbaSrc.w*rgbaSrc.h*4?rgbaSrc.h:(img&&(img.naturalHeight||img.height));
    const reuse=!sl0&&this.imgTx&&this.imgTx!==this.vidTx&&this.imgTx._csDims===nw+'x'+nh;
    if(!reuse){
      if(this.imgTx&&this.imgTx!==this.vidTx)gl.deleteTexture(this.imgTx);
      this.imgTx=gl.createTexture();
    }
    gl.bindTexture(gl.TEXTURE_2D,this.imgTx);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL,true);
    // ROADMAP.md R1: a RAW with real measured headroom (img._sceneLinearPresent — the SAME
    // hrOut>12 signal that already gates the HDR gain-map export toggle) uploads the genuine
    // extended-range float buffer instead of the always-8-bit canvas ImageData, so a real
    // blown sky/window survives onto the GPU as e.g. 3.0 rather than being clamped to 1.0
    // before this call ever runs. Falls back to the ordinary 8-bit path for every other image
    // (PNG/JPEG, or a RAW with no measured headroom) — those never carry `_sceneLinear` at all,
    // so `this.usingSceneLinear` stays false and nothing downstream changes for them.
    this.usingSceneLinear=!!(img&&img._sceneLinearPresent&&img._sceneLinear&&this._hdrSupported());
    if(this.usingSceneLinear){
      const{data,w,h}=img._sceneLinear;
      const rgba=new Float32Array(w*h*4);
      for(let i=0,j=0;i<w*h;i++,j+=4){rgba[j]=data[3*i];rgba[j+1]=data[3*i+1];rgba[j+2]=data[3*i+2];rgba[j+3]=1;}
      gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA16F,w,h,0,gl.RGBA,gl.FLOAT,rgba);
      this.imgW=w;this.imgH=h;this.imgTx._csDims=null;
    }else{
      // Full-frame native-cache canvases carry their source RGBA (img._rgbaSrc): uploading that typed array
      // takes ~70ms where a 24MP canvas upload costs 400-600ms (WebKit read-back + flip), same bytes (alpha is 255).
      const src=rgbaSrc;
      if(src&&src.data.length===src.w*src.h*4){
        if(reuse)gl.texSubImage2D(gl.TEXTURE_2D,0,0,0,src.w,src.h,gl.RGBA,gl.UNSIGNED_BYTE,src.data);
        else gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,src.w,src.h,0,gl.RGBA,gl.UNSIGNED_BYTE,src.data);
        img._rgbaSrc=null; // one-shot: don't pin ~96MB beside the canvas' own copy
        this.imgW=src.w;this.imgH=src.h;
      }else{
        if(reuse)gl.texSubImage2D(gl.TEXTURE_2D,0,0,0,gl.RGBA,gl.UNSIGNED_BYTE,img);
        else gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,img);
        this.imgW=img.naturalWidth||img.width;this.imgH=img.naturalHeight||img.height;
      }
      this.imgTx._csDims=this.imgW+'x'+this.imgH;
    }
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL,false);
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);
    // Which object this texture holds (pushTempCrop only copies from the texture when it IS the
    // caller's source — an export through FX leaves its own source/tile here).
    this.imgTx._csSrc=(img&&typeof WeakRef==='function')?new WeakRef(img):null;
    this._ensureLutTx();
  }
  // Loupe / full-res crop / crop-mode renders upload a small crop for one render and used to
  // restore with setImage(fxWork) — deleting and re-uploading the whole working frame (a 24MP
  // canvas upload is 400-600ms in WebKit) on every loupe pan settle. Park the working texture
  // instead and put it back untouched.
  pushTempImage(img){
    if(!this._parkedImg)this._parkedImg={tx:this.imgTx,w:this.imgW,h:this.imgH,sl:this.usingSceneLinear};
    else if(this.imgTx&&this.imgTx!==this.vidTx&&this.imgTx!==this._parkedImg.tx)this.gl.deleteTexture(this.imgTx);
    this.imgTx=null; // setImage must not delete the parked texture
    this._pushingTemp=true;try{this.setImage(img);}finally{this._pushingTemp=false;}
  }
  // pushTempImage for a sub-rect (sx,sy,sw,sh, top-left origin, source px) of the CURRENT
  // working texture, copied on the GPU (blit) instead of drawImage into a canvas + re-upload —
  // a zoomed-out crisp crop covers most of a 24MP frame, and that canvas round trip was most of
  // its cost. Same 8-bit pixels, same flipped orientation as setImage(crop). Returns false (caller
  // uses the canvas path) for a float/video/missing source or an out-of-range rect.
  pushTempCrop(img,sx,sy,sw,sh){const gl=this.gl,src=this.imgTx;
    if(this._parkedImg||!src||!img||!src._csSrc||src._csSrc.deref()!==img||src===this.vidTx||this.usingSceneLinear||typeof gl.blitFramebuffer!=='function'||src._csDims!==this.imgW+'x'+this.imgH)return false;
    if(sx<0||sy<0||sw<1||sh<1||sx+sw>this.imgW||sy+sh>this.imgH)return false;
    if(!this._imgReadFb)this._imgReadFb=gl.createFramebuffer();
    const t=gl.createTexture();gl.bindTexture(gl.TEXTURE_2D,t);
    gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,sw,sh,0,gl.RGBA,gl.UNSIGNED_BYTE,null);
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);
    const dst=gl.createFramebuffer();
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER,this._imgReadFb);gl.framebufferTexture2D(gl.READ_FRAMEBUFFER,gl.COLOR_ATTACHMENT0,gl.TEXTURE_2D,src,0);
    gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER,dst);gl.framebufferTexture2D(gl.DRAW_FRAMEBUFFER,gl.COLOR_ATTACHMENT0,gl.TEXTURE_2D,t,0);
    const y0=this.imgH-(sy+sh); // texture rows are bottom-up (uploaded with UNPACK_FLIP_Y)
    gl.blitFramebuffer(sx,y0,sx+sw,y0+sh,0,0,sw,sh,gl.COLOR_BUFFER_BIT,gl.NEAREST);
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER,null);gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER,null);gl.deleteFramebuffer(dst);
    this._parkedImg={tx:this.imgTx,w:this.imgW,h:this.imgH,sl:this.usingSceneLinear};
    t._csDims=sw+'x'+sh;this.imgTx=t;this.imgW=sw;this.imgH=sh;this.usingSceneLinear=false;
    return true;
  }
  popTempImage(){
    const p=this._parkedImg;if(!p)return false;this._parkedImg=null;
    if(this.imgTx&&this.imgTx!==this.vidTx&&this.imgTx!==p.tx)this.gl.deleteTexture(this.imgTx);
    this.imgTx=p.tx;this.imgW=p.w;this.imgH=p.h;this.usingSceneLinear=p.sl;
    return !!p.tx;
  }
  // Lazy neutral-passthrough 3D LUT init, shared by setImage and setVideoFrame — was originally
  // inlined at the end of setImage only; hoisted out so both source paths initialize it exactly
  // once on first use, instead of silently depending on which one happened to run first.
  _ensureLutTx(){const gl=this.gl;
  if (!this.lutTx) {
    this.lutTx = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_3D, this.lutTx);
    gl.texParameteri(gl.TEXTURE_3D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_3D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_3D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_3D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_3D, gl.TEXTURE_WRAP_R, gl.CLAMP_TO_EDGE);

    // 2x2x2 neutral passthrough LUT data
    const idData = new Uint8Array([
      0,0,0,255,   255,0,0,255,   0,255,0,255,   255,255,0,255,
      0,0,255,255, 255,0,255,255, 0,255,255,255, 255,255,255,255
    ]);

    gl.texImage3D(gl.TEXTURE_3D, 0, gl.RGBA, 2, 2, 2, 0, gl.RGBA, gl.UNSIGNED_BYTE, idData);
  }
  }
  // setVideoFrame(src,w,h) — sibling to setImage for VideoFrame/canvas sources drawn from a
  // decoded video sample. Uses a PERSISTENT texture (this.vidTx) reallocated only when the
  // frame size changes (texImage2D), and texSubImage2D otherwise — the cheap upload path a
  // fixed-size video clip should always hit after its first frame. imgTx is aliased to vidTx
  // so the rest of the pipeline (the `img` sampler binding, basicAdjust, masks, etc.) needs
  // zero changes to grade a video frame exactly like a photo.
  // ⚠️ CORRECTED: the original comment here claimed skipping UNPACK_FLIP_Y_WEBGL was needed to
  // preserve a zero-copy blit path for a raw VideoFrame upload — but this method never uploads a
  // raw VideoFrame, only a plain 2D canvas that mediabunny's sample.draw() already rendered onto
  // (see loadFXVideoFile/fxVideoSeekTo/fxVideoExportSmall). A canvas source needs EXACTLY the
  // same flip setImage() already applies to photo canvases, or every video frame uploads
  // vertically mirrored — this was shipping as "the export comes out upside down" until fixed.
  // flipY=false: `src` is a raw RGBA buffer already stored bottom-up (videodecode.rs's native export frames).
  setVideoFrame(src,w,h,flipY=true){const gl=this.gl;
    const needAlloc=!this.vidTx||this.vidW!==w||this.vidH!==h;
    if(needAlloc){
      if(this.vidTx)gl.deleteTexture(this.vidTx);
      this.vidTx=gl.createTexture();gl.bindTexture(gl.TEXTURE_2D,this.vidTx);
      gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);
      gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL,true);
      gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,w,h,0,gl.RGBA,gl.UNSIGNED_BYTE,null);
      gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL,false);
      this.vidW=w;this.vidH=h;
    }else{
      gl.bindTexture(gl.TEXTURE_2D,this.vidTx);
    }
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL,!!flipY);
    gl.texSubImage2D(gl.TEXTURE_2D,0,0,0,w,h,gl.RGBA,gl.UNSIGNED_BYTE,src);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL,false);
    // Delete a stale one-shot photo texture before aliasing over it (mirrors setImage's own guard).
    if(this.imgTx&&this.imgTx!==this.vidTx)gl.deleteTexture(this.imgTx);
    this.imgTx=this.vidTx;
    this.imgW=w;this.imgH=h;this._vidBase={w,h};
    this._ensureLutTx();
  }
  // setVideoElement(v,lw,lh) — live-playback sibling of setVideoFrame: uploads the CURRENT frame of a playing
  // <video> straight into the persistent vidTx (hardware-decoded, no JS decode, no 2D-canvas hop). Measured on a
  // 4K HEVC clip in WKWebView: ~15 ms, against ~150 ms for decode -> 2D canvas -> texture. lw/lh are the LOGICAL
  // size (the proxy canvas dims the shader constants were tuned against); the texture itself keeps the video's
  // native size, so sampling it is a plain LINEAR minify.
  setVideoElement(v,lw,lh){const gl=this.gl;const vw=v.videoWidth,vh=v.videoHeight;
    const needAlloc=!this.vidTx;
    if(needAlloc){
      this.vidTx=gl.createTexture();gl.bindTexture(gl.TEXTURE_2D,this.vidTx);
      gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);
    }else gl.bindTexture(gl.TEXTURE_2D,this.vidTx);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL,true);
    // ⚠️ texImage2D EVERY frame, never texSubImage2D: WebKit only takes its fast GPU path for texImage2D(video)
    // (measured on a playing 4K HEVC clip: texImage2D 16 ms, texSubImage2D 140 ms - it falls back to a CPU copy).
    gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,v);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL,false);
    if(this.imgTx&&this.imgTx!==this.vidTx)gl.deleteTexture(this.imgTx);
    this.imgTx=this.vidTx;this.vidW=vw;this.vidH=vh;this.imgW=lw;this.imgH=lh;this._vidBase={w:lw,h:lh};
    this.usingSceneLinear=false;this.vidTx._csDims=null;this.vidTx._csSrc=null;
    this._ensureLutTx();
  }
  setLUT(lut){const gl=this.gl;if(this.lutTx)gl.deleteTexture(this.lutTx);
    this._lutSnapshot=lut?new Float32Array(lut):null;
    const d=new Uint8Array(SZ*SZ*SZ*3);
    for(let r=0;r<SZ;r++)for(let g=0;g<SZ;g++)for(let b=0;b<SZ;b++){
      const s=li(r,g,b),ds=(b*S2+g*SZ+r)*3;
      d[ds]=lut[s]*255+.5|0;d[ds+1]=lut[s+1]*255+.5|0;d[ds+2]=lut[s+2]*255+.5|0;
    }
    this.lutTx=gl.createTexture();gl.bindTexture(gl.TEXTURE_3D,this.lutTx);
    // RGB8/UNSIGNED_BYTE at width 33 → rows are 33*3=99 bytes. WebGL's default
    // UNPACK_ALIGNMENT is 4, which expects rows padded to 100 and reads past our
    // buffer → texImage3D throws INVALID_OPERATION, leaving the LUT texture incomplete
    // (every sample reads black → blank preview AND export). Force tight packing.
    gl.pixelStorei(gl.UNPACK_ALIGNMENT,1);
    gl.texImage3D(gl.TEXTURE_3D,0,gl.RGB8,SZ,SZ,SZ,0,gl.RGB,gl.UNSIGNED_BYTE,d);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT,4);
    gl.texParameteri(gl.TEXTURE_3D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);gl.texParameteri(gl.TEXTURE_3D,gl.TEXTURE_MAG_FILTER,gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_3D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);gl.texParameteri(gl.TEXTURE_3D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);gl.texParameteri(gl.TEXTURE_3D,gl.TEXTURE_WRAP_R,gl.CLAMP_TO_EDGE);
  }
  // Print-profile 3D LUT (Kodak/Fuji print), applied in the comp pass AFTER halation.
  // Pass null to clear. Mirrors setLUT's tight-packing fix.
  setPrintLUT(lut){const gl=this.gl;if(this.printTx){gl.deleteTexture(this.printTx);this.printTx=null;}
    this._printLutSnapshot=lut?new Float32Array(lut):null;
    if(!lut)return;
    const d=new Uint8Array(SZ*SZ*SZ*3);
    for(let r=0;r<SZ;r++)for(let g=0;g<SZ;g++)for(let b=0;b<SZ;b++){
      const s=li(r,g,b),ds=(b*S2+g*SZ+r)*3;
      d[ds]=lut[s]*255+.5|0;d[ds+1]=lut[s+1]*255+.5|0;d[ds+2]=lut[s+2]*255+.5|0;
    }
    this.printTx=gl.createTexture();gl.bindTexture(gl.TEXTURE_3D,this.printTx);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT,1);
    gl.texImage3D(gl.TEXTURE_3D,0,gl.RGB8,SZ,SZ,SZ,0,gl.RGB,gl.UNSIGNED_BYTE,d);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT,4);
    gl.texParameteri(gl.TEXTURE_3D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);gl.texParameteri(gl.TEXTURE_3D,gl.TEXTURE_MAG_FILTER,gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_3D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);gl.texParameteri(gl.TEXTURE_3D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);gl.texParameteri(gl.TEXTURE_3D,gl.TEXTURE_WRAP_R,gl.CLAMP_TO_EDGE);
  }
  // HSL-mixer 3D LUT: takes PRE-PACKED bytes (SZ³·3, x=r fastest — same layout setLUT builds).
  setHslLUT(d){const gl=this.gl;this._hslSnapshot=new Uint8Array(d);if(!this.hslTx)this.hslTx=gl.createTexture();
    gl.bindTexture(gl.TEXTURE_3D,this.hslTx);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT,1);
    gl.texImage3D(gl.TEXTURE_3D,0,gl.RGB8,SZ,SZ,SZ,0,gl.RGB,gl.UNSIGNED_BYTE,d);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT,4);
    gl.texParameteri(gl.TEXTURE_3D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);gl.texParameteri(gl.TEXTURE_3D,gl.TEXTURE_MAG_FILTER,gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_3D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);gl.texParameteri(gl.TEXTURE_3D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);gl.texParameteri(gl.TEXTURE_3D,gl.TEXTURE_WRAP_R,gl.CLAMP_TO_EDGE);}
  // CHR-259 Point Colour selection-view cube: SZ^3 single-channel weight bytes, same layout as setHslLUT.
  setPcSelLUT(d){const gl=this.gl;this._pcSelSnapshot=new Uint8Array(d);if(!this.pcSelTx)this.pcSelTx=gl.createTexture();
    gl.bindTexture(gl.TEXTURE_3D,this.pcSelTx);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT,1);
    gl.texImage3D(gl.TEXTURE_3D,0,gl.R8,SZ,SZ,SZ,0,gl.RED,gl.UNSIGNED_BYTE,d);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT,4);
    gl.texParameteri(gl.TEXTURE_3D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);gl.texParameteri(gl.TEXTURE_3D,gl.TEXTURE_MAG_FILTER,gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_3D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);gl.texParameteri(gl.TEXTURE_3D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);gl.texParameteri(gl.TEXTURE_3D,gl.TEXTURE_WRAP_R,gl.CLAMP_TO_EDGE);}
  // Tone-curve table: 256x1 RGBA8 (R/G/B columns = the three baked per-channel curves).
  // Per-mask tone curves: 256x8 RGBA8, row i = mask i. Rebuilt only when a curve actually changes.
  setMaskCurves(MK){const gl=this.gl;
    const sig=MK.map(m=>m.crv&&m.crv.length>1?JSON.stringify(m.crv):'').join('|');
    if(this._mskCrvSig===sig&&this.mskCrvTx)return;
    this._mskCrvSig=sig;
    const d=new Uint8Array(256*8*4);
    for(let r=0;r<8;r++){
      const pts=MK[r]&&MK[r].crv&&MK[r].crv.length>1?MK[r].crv:null,f=pts?curveEval(pts):null;
      for(let i=0;i<256;i++){const v=f?Math.min(1,Math.max(0,f(i/255))):i/255,b=(r*256+i)*4,q=v*255+.5|0;d[b]=q;d[b+1]=q;d[b+2]=q;d[b+3]=255;}
    }
    if(!this.mskCrvTx)this.mskCrvTx=gl.createTexture();
    gl.activeTexture(gl.TEXTURE0+10);gl.bindTexture(gl.TEXTURE_2D,this.mskCrvTx);
    gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,256,8,0,gl.RGBA,gl.UNSIGNED_BYTE,d);
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);}
  setCurveTex(d){const gl=this.gl;this._curveSnapshot=new Uint8Array(d);if(!this.curveTx)this.curveTx=gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D,this.curveTx);
    gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,256,1,0,gl.RGBA,gl.UNSIGNED_BYTE,d);
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);}
  // ROADMAP.md R4 — native film-stock highlight shoulder: 256x1 RGB8 (R/G/B columns = the three
  // baked per-channel roll-off curves, u in [0,1] -> 0..4 stops above white). Same shape/upload
  // convention as setCurveTex above but RGB (not RGBA) since the source .bin is tightly packed
  // 256*3 bytes — UNPACK_ALIGNMENT must drop to 1 or the last row of a non-4-multiple width
  // upload reads garbage/throws (256*3=768 is div-by-4 actually, but keep this defensive since a
  // future stock could bake a non-256 width). Stored on this.txs.stockShoulder (generic bucket)
  // so the existing binding fallback (`this.txs[name]`) picks it up with no new special-case.
  setStockShoulderTex(d){const gl=this.gl;this._stockShoulderSnapshot=new Uint8Array(d);if(!this.txs.stockShoulder)this.txs.stockShoulder=gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D,this.txs.stockShoulder);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT,1);
    gl.texImage2D(gl.TEXTURE_2D,0,gl.RGB,256,1,0,gl.RGB,gl.UNSIGNED_BYTE,d);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT,4);
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);}
  // Painted/sky raster masks: up to 8 packed one-per-channel (slot i -> channel i) into TWO
  // RGBA textures (slots 0-3 -> maskTex, slots 4-7 -> maskTex2), authored in JS at a fixed
  // resolution (mskTexDims) independent of image size. FLIP_Y to match imgTx's convention so it
  // samples correctly in the same global uv (uvOffL/uvScaleL) the analytic radial/linear masks
  // already use.
  setMaskTex(data,w,h){const gl=this.gl;if(!this.maskTx)this.maskTx=gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D,this.maskTx);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL,true);
    gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA8,w,h,0,gl.RGBA,gl.UNSIGNED_BYTE,data);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL,false);
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);}
  setMaskTex2(data,w,h){const gl=this.gl;if(!this.maskTx2)this.maskTx2=gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D,this.maskTx2);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL,true);
    gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA8,w,h,0,gl.RGBA,gl.UNSIGNED_BYTE,data);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL,false);
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);}
  // ROADMAP R7 — one single-channel relative-depth map per photo (0=far,255=near — see
  // vendor/depth/README.md), consumed by BOTH the Depth Range mask gate (colRangeWeight's sibling
  // in the lut pass) and the depth-blur compositor (progs.dof) above. Uploaded ONCE per photo
  // (like setMaskTex), never recomputed per mask/per frame — the same "compute once, reuse many"
  // rule CLAUDE.md §5b's `srcV` uniform already follows. R8 (single channel) keeps this a quarter
  // the bytes of an RGBA upload for the same resolution.
  setDepthTex(data,w,h,sourceIdentity=data){const gl=this.gl;const snapshot={data:new Uint8Array(data),w,h,identity:sourceIdentity,version:(this._depthMapVersion||0)+1};this._depthMapVersion=snapshot.version;this._depthSnapshot=snapshot;this._depthSourceIdentity=sourceIdentity;this._mskDepthCoverageCache=null;if(!this.depthTx)this.depthTx=gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D,this.depthTx);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL,true);
    gl.texImage2D(gl.TEXTURE_2D,0,gl.R8,w,h,0,gl.RED,gl.UNSIGNED_BYTE,data);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL,false);
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);
    this.hasDepthTx=true;}
  // CHR-289: per-photo Retinex illumination map (R16F, d = log illumination - log anchor), uploaded once per
  // photo/geometry like the depth map; strengths are uniforms, so slider moves never re-upload it.
  setDrcTex(d,w,h,identity=d){const gl=this.gl;this._drcSnapshot={d:new Float32Array(d),w,h,identity};this._drcIdentity=identity;if(!this.drcTx)this.drcTx=gl.createTexture();
    this.drcTx.__v=(this.drcTx.__v||0)+1;
    gl.bindTexture(gl.TEXTURE_2D,this.drcTx);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL,true);
    gl.texImage2D(gl.TEXTURE_2D,0,gl.R16F,w,h,0,gl.RED,gl.FLOAT,d);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL,false);
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);}
  clearDrcTex(){if(this.drcTx){this.gl.deleteTexture(this.drcTx);this.drcTx=null;}this._drcSnapshot=null;this._drcIdentity=null;}
  clearDepthTex(){if(this.depthTx){this.gl.deleteTexture(this.depthTx);this.depthTx=null;}this._depthSnapshot=null;this._depthSourceIdentity=null;this._depthMapVersion=(this._depthMapVersion||0)+1;this._mskDepthCoverageCache=null;this.hasDepthTx=false;}
  resetTextureSnapshotFrom(source){
    if(source._lutSnapshot)this.setLUT(source._lutSnapshot);
    else{if(this.lutTx)this.gl.deleteTexture(this.lutTx);this.lutTx=null;this._ensureLutTx();this._lutSnapshot=null;}
    this.setPrintLUT(source._printLutSnapshot);
    if(source._hslSnapshot)this.setHslLUT(source._hslSnapshot);
    else{if(this.hslTx)this.gl.deleteTexture(this.hslTx);this.hslTx=null;this._hslSnapshot=null;}
    if(source._pcSelSnapshot)this.setPcSelLUT(source._pcSelSnapshot);
    else{if(this.pcSelTx)this.gl.deleteTexture(this.pcSelTx);this.pcSelTx=null;this._pcSelSnapshot=null;}
    if(source._curveSnapshot)this.setCurveTex(source._curveSnapshot);
    else{if(this.curveTx)this.gl.deleteTexture(this.curveTx);this.curveTx=null;this._curveSnapshot=null;}
    if(source._stockShoulderSnapshot)this.setStockShoulderTex(source._stockShoulderSnapshot);
    else{if(this.txs.stockShoulder)this.gl.deleteTexture(this.txs.stockShoulder);this.txs.stockShoulder=null;this._stockShoulderSnapshot=null;}
    this.clearDepthTex();
    if(source._drcSnapshot){const q=source._drcSnapshot;this.setDrcTex(q.d,q.w,q.h,q.identity);}else this.clearDrcTex();
  }
  _pass(prog,fb,uniforms,bindings,vp){
    const gl=this.gl;gl.bindFramebuffer(gl.FRAMEBUFFER,fb);gl.viewport(0,0,vp?vp[0]:this.w,vp?vp[1]:this.h);gl.useProgram(prog);
    bindings.forEach(([unit,name,is3d])=>{gl.activeTexture(gl.TEXTURE0+unit);if(is3d){gl.bindTexture(gl.TEXTURE_3D,name==='hsl'?(this.hslTx||this.lutTx):name==='pcSel'?(this.pcSelTx||this.lutTx):this.lutTx)}else if(name==='img'){gl.bindTexture(gl.TEXTURE_2D,this.imgTx)}else if(name==='curve'){gl.bindTexture(gl.TEXTURE_2D,this.curveTx||this.imgTx)}else if(name==='maskTex'){gl.bindTexture(gl.TEXTURE_2D,this.maskTx||this.imgTx)}else if(name==='maskTex2'){gl.bindTexture(gl.TEXTURE_2D,this.maskTx2||this.imgTx)}else if(name==='stockShoulder'){gl.bindTexture(gl.TEXTURE_2D,this.txs.stockShoulder||this.imgTx)}else if(name==='depthTx'){gl.bindTexture(gl.TEXTURE_2D,this.depthTx||this.imgTx)}else if(name==='drcTx'){gl.bindTexture(gl.TEXTURE_2D,this.drcTx||this.imgTx)}else if(name==='mskCrv'){gl.bindTexture(gl.TEXTURE_2D,this.mskCrvTx||this.imgTx)}else{gl.bindTexture(gl.TEXTURE_2D,this.txs[name])}});
    // CRITICAL: sampler uniforms need uniform1i (texture-unit index); ALL other scalars
    // are `uniform float` in GLSL and MUST use uniform1f — even when the value is an
    // integer like mode=1 or norm=0. The old code keyed off Number.isInteger(v), which
    // wrongly set float uniforms (mode/useLut/thr/norm) with uniform1i → INVALID_OPERATION,
    // leaving them stuck at 0. That silently broke mode switching (bloom/outer halation
    // never ran) and LUT toggling. Distinguish by sampler-name instead.
    const SAMPLERS={img:1,lut3:1,base:1,hGlow:1,bGlow:1,curveTex:1,hslLut:1,pcSelLut:1,maskTex:1,maskTex2:1,mskCrvTex:1,skinLum:1,skinCol:1,stockShoulderTex:1,drcMap:1,obs:1,est:1,reblur:1,depthTx:1};
    Object.entries(uniforms).forEach(([k,v])=>{
    const loc = gl.getUniformLocation(prog,k);

    if (v instanceof Float32Array) {
        if(k==='mskTopo[0]')gl.uniform1fv(loc,v); // scalar dependency-order array; other packed masks are vec4 arrays
        else gl.uniform4fv(loc, v);          // vec4 uniform arrays (local-adjust masks)
    } else if (Array.isArray(v)) {
        if (v.length === 2) gl.uniform2f(loc, v[0], v[1]);
        else if (v.length === 3) gl.uniform3f(loc, v[0], v[1], v[2]);
        else if (v.length === 9) gl.uniformMatrix3fv(loc, false, v); // srcUvXf (video geometry)
    } else if (SAMPLERS[k]) {
        gl.uniform1i(loc, v);
    } else {
        gl.uniform1f(loc, v);
    }
});   // <-- this was lost

gl.bindBuffer(gl.ARRAY_BUFFER,this.qb);
const al=gl.getAttribLocation(prog,'a');
gl.enableVertexAttribArray(al);
gl.vertexAttribPointer(al,2,gl.FLOAT,false,0,0);
gl.drawArrays(gl.TRIANGLE_STRIP,0,4);
  }
  // opts.glowScale (gs): downsample factor for the halation/bloom blur buffers (1 = full,
  //   2 = half-res glow → ~4× less scratch memory, visually identical).
  // opts.scOverride: force the sigma-scale (=fullImageWidth/REF) — used by the tiled path so
  //   a tile blurs with the WHOLE image's radius, not the tile's.
  // opts.uvOff/uvScale: map this render's local uv → global image uv (grain continuity for tiles).
  // opts.srcGeo (video only, from FXR.geomUvXf): the clip's geometry is applied by the lut pass as a source-uv transform, and the
  // logical image size (texSize, sharpen radii...) becomes the geometry output size, as it was when applyGeomTo ran on a 2D canvas.
  render(P,w,h,opts){this._rc=(this._rc||0)+1;const gl=this.gl;const gs=(opts&&opts.glowScale)||1;
    const srcGeo=(opts&&opts.srcGeo)||null;
    if(this.imgTx&&this.imgTx===this.vidTx&&this._vidBase){this.imgW=srcGeo?srcGeo.w:this._vidBase.w;this.imgH=srcGeo?srcGeo.h:this._vidBase.h;}
    // ROADMAP.md R1: the scene-referred tonemap needs the SAME float intermediate video already
    // uses (opts.hdrIntermediate) — OR'd in here rather than requiring every still call site to
    // remember to pass it, since "tonemap is on" already implies "float FBOs are needed" by
    // construction. P.tonemap is false by default everywhere, so this is a no-op for every
    // existing call site (identical to `opts&&opts.hdrIntermediate` alone).
    // this.usingSceneLinear (set by setImage, ROADMAP.md R1): a RAW with real measured headroom
    // forces the float chain + shoulder on its own — the manual P.tonemap flag stays available
    // for testing/demo purposes independent of real source data.
    const tonemapOn=P.tonemap||this.usingSceneLinear;
    // 3.1.5 fix: the gamut-warning overlay reads the `lut` FBO after basicAdjust/curves/masks —
    // if that FBO is 8-bit those stages' clipping is already GPU-clamped before the check ever
    // runs, so the toggle could never catch anything but post-lut clipping. Force the float
    // intermediate whenever gamutWarn is requested; _initBufs still falls back to RGBA8 on
    // hardware without EXT_color_buffer_float, so this is a silent no-op there, not a crash.
    const lns0=P.lens||{},nr0=P.nr||{},dc0=P.deconv||{},db0=P.depthBlur||{},ts0=P.tiltShift||{};
    const masks0=P.masks||[],anyGate0=masks0.some(m=>m.crOn&&m.crSamples&&m.crSamples.length);
    this._initBufs(w,h,gs,(opts&&(opts.hdrIntermediate||opts.gamutWarn))||tonemapOn,{
      lens:!!(lns0.dist||lns0.vig||lns0.ca||lns0.defringe||lns0.pv||lns0.ph||lns0.rot||lns0.asp||lns0.ox||lns0.oy||(lns0.scale!=null&&lns0.scale!==1)),
      nr:!!(nr0.luma>0||nr0.color>0||nr0.hlDesat>0),
      deconv:!!(dc0.amount>0),
      dof:!!((db0&&db0.enabled)||(ts0&&ts0.enabled)),
      glow:!!((P.halation&&P.halation.enabled)||(P.bloom&&P.bloom.enabled)||P.debug),
      offscreen:!!(opts&&opts.outFb),
      skinGate:anyGate0,
      skinLum:anyGate0&&masks0.some(m=>m.crOn&&m.uL),
    });
    const w2=this.w2,h2=this.h2;
    const iw2=1/w2,ih2=1/h2;          // texel step in the REDUCED-res glow buffers
    // ── CALIBRATED CONSTANTS (measured from Dehancer targets, ref width 2400px) ──
    // Halation v6: channel-split σ_R=6.14 σ_G=2.62 σ_B=1.0 px; gain_R=6.89 gain_G=0.109 @amount70
    // Bloom v6:    source-coloured; σ=12.42 gain=0.111 @amount40
    const C=FXR.CAL;
    const REF=C.refWidth, sc=(opts&&opts.scOverride)||(w/REF);
    // Preview only: emulate the export's kernel truncation at this render's scale (see the blur passes). opts.truncRefW = the
    // width the export will render at; the tap cap shrinks by sc / (truncRefW/REF) (per reduced-res texel: / gs). 0 = no emulation.
    const capK=(opts&&opts.truncRefW>0)?Math.max(0.02,sc/(opts.truncRefW/REF)/gs):0; // >=1 => the shader's plain 64-tap cap
    const H=C.halation, B=C.bloom;
    // sliders: Amount scales gain; Radius scales sigma; (bloom) Threshold sets thr.
    const dbg=P.debug||0;
    const hOn=P.halation.enabled||dbg>0, bOn=P.bloom.enabled||dbg>0;
    // No-remjet film (no anti-halation backing) halates much more strongly AND shows a bright
    // yellow edge band (boosted green) fading to orange/red — PER-CHANNEL calibration in
    // FXR.CAL.halation.noRemjet (see tools/calib/optimize_noremjet.py). "Extreme" multiplies the
    // no-remjet gains further (≈×5–6 of standard) for a stylised look; it implies no-remjet.
    const wantNR=!!(P.halation.noRemjet||P.halation.extreme);
    const NR=(wantNR&&H.noRemjet)?H.noRemjet:null;
    const ext=(P.halation.extreme&&H.extremeScale)?H.extremeScale:1;
    const amtH=hOn?(P.halation.amount/H.defAmount):0;
    const bGain=bOn?B.gain*(P.bloom.amount/B.defAmount):0;
    const halWhite=!!P.halation.white;   // neutral/white glow (B&W photos) instead of warm film glow
    // per-channel gains (at amount=defAmount): no-remjet overrides R/G/B; ext scales up.
    const gainR=(NR?NR.gainR:H.gainR)*ext, gainG=(NR?NR.gainG:H.gainG)*ext, gainB=(NR?(NR.gainB||0):H.gainB)*ext;
    // Halation: radius slider scales σ_R; σ_G,σ_B track the calibrated ratio. No-remjet widens
    // each channel by its own scale (σ_G scale vs σ_R sets the yellow-band width).
    const sSR=NR?NR.sigmaScaleR:1, sSG=NR?NR.sigmaScaleG:1;
    const hSigR=Math.max(0.5,(P.halation.radius||H.sigmaR)*sSR*sc);
    // White mode: equalise the per-channel blur so the glow is neutral grey (no red fringe).
    const hSigG=halWhite?hSigR:Math.max(0.3,hSigR*(H.sigmaG/H.sigmaR)*(sSG/sSR));
    const hSigB=halWhite?hSigR:Math.max(0.2,hSigR*(H.sigmaB/H.sigmaR));
    const bSig=Math.max(0.5, (P.bloom.radius? P.bloom.radius : B.sigma)*sc);
    const bThr=(P.bloom.threshold!=null)?P.bloom.threshold:B.thr;
    // Glow runs in the reduced buffers: each reduced texel spans `gs` full-res pixels, so the
    // blur sigma must be divided by gs to keep the SAME spatial spread (and it costs fewer taps).
    const RG=[w2,h2]; // reduced viewport for every emit/blur pass
    const hSigR2=Math.max(0.4,hSigR/gs),hSigG2=Math.max(0.3,hSigG/gs),hSigB2=Math.max(0.2,hSigB/gs),bSig2=Math.max(0.4,bSig/gs);

    // Pass 1: LUT grade + basic adjustments -> lut (sRGB), FULL resolution (the export base)
    const A=P.adjust||{};
    // Local-adjust masks: pack up to 4 masks into vec4 uniform arrays; global-uv mapped via
    // uvOffL/uvScaleL (same opts mapping the comp pass uses) so tiles/loupe place them identically.
    const allMasks=P.masks||[];_mskEnsureIds(allMasks);
    const MK=allMasks.length?allMasks.slice(0,MSK_MAX):[];
    // Mask groups: a component applies no adjustment of its own; the group's last slot applies the
    // root's adjustments to the combined shape (see _mskGroups).
    const MKG=_mskGroups(MK),MSK_NOADJ={};
    if(MK.length)this.setMaskCurves(MK.map((m,i)=>MKG.adj[i]>=0?MK[MKG.adj[i]]:MSK_NOADJ));
    const mskRef=this._maskReferenceSize,md=mskTexDims(this===FX?undefined:(mskRef&&mskRef.w||this.imgW),this===FX?undefined:(mskRef&&mskRef.h||this.imgH));
    // Preserve the native GPU depth comparison as the exact zero-refinement baseline.
    // Build a derived raster only when Feather/Edge actually modifies that selection.
    const depthMaskSources=MK.map(m=>((Number(m.refineFeather)||0)||(Number(m.refineEdge)||0))?mskDepthCoverageSource(this,m,md.w,md.h):null);
    // These uniform-staging arrays are allocated ONCE per renderer and zero-filled per
    // frame, not reallocated. render() is the hottest function in the app (every preview tick,
    // every export tile), and eleven fresh typed arrays per call was pure allocator churn for
    // buffers whose size never changes.
    const U=this._mskU||(this._mskU={
      mA:new Float32Array(32),mB:new Float32Array(32),mC:new Float32Array(32),mD:new Float32Array(32),
      mE:new Float32Array(32),mF:new Float32Array(32),mG:new Float32Array(32),mH:new Float32Array(32),
      mI:new Float32Array(32),
      mS:new Float32Array(128),  // colour-gate samples: 8 masks x 8 samples x (h,s) = 32 vec4
      mJ:new Float32Array(32),   // per-mask detail: x = Texture
      mK:new Float32Array(32),   // per-mask detail: x = Noise Reduction (bilateral) strength 0..1
      mL:new Float32Array(32),   // per-mask local Sharpen amount, identity at zero
      mO:new Float32Array(32),   // x = resolved operand slot, y = valid graph node
      mTopo:new Float32Array(8), // dependency-first order; adjustments still apply in user list order
      mDep:new Float32Array(32)});// ROADMAP R7: x = Depth Range gate on/off, y = depLo, z = depHi
    const mA=U.mA,mB=U.mB,mC=U.mC,mD=U.mD,mE=U.mE,mF=U.mF,mG=U.mG,mH=U.mH,mI=U.mI,mS=U.mS,mJ=U.mJ,mK=U.mK,mL=U.mL,mO=U.mO,mTopo=U.mTopo,mDep=U.mDep;
    // ⚠️ MUST clear: the packing loop below only writes slots for masks that EXIST, so a stale
    // value from a previous frame with more masks would otherwise linger in an unused slot.
    mA.fill(0);mB.fill(0);mC.fill(0);mD.fill(0);mE.fill(0);mF.fill(0);mG.fill(0);mH.fill(0);mI.fill(0);mS.fill(0);mJ.fill(0);mK.fill(0);mL.fill(0);mO.fill(0);mTopo.fill(-1);mDep.fill(0);
    const composePlan=_mskCompositionPlan(MK);
    composePlan.order.forEach((slot,rank)=>{mTopo[rank]=slot;});
    const _grpRestore=_mskGrpOffApply(MK);
    try{MK.forEach((m,i)=>{const o=i*4,ai=MKG.adj[i],a=ai>=0?MK[ai]:MSK_NOADJ;
      if(m.type==='brush'){mB[o+3]=1;}                                              // raster (painted/sky) mask — mA unused
      else if(m.type==='none'){mB[o]=2;if(depthMaskSources[i])mB[o+3]=1;} // shapeless range mask; depth source is rasterized when ready
      else if(m.type==='linear'){mA[o]=m.x0;mA[o+1]=m.y0;mA[o+2]=m.x1;mA[o+3]=m.y1;mB[o]=1;}
      else{mA[o]=m.cx;mA[o+1]=m.cy;mA[o+2]=m.rx;mA[o+3]=m.ry;mB[o]=0;}
      mB[o+1]=m.feather!=null?m.feather:0.5;mB[o+2]=m.invert?1:0;
      mC[o]=a.exp||0;mC[o+1]=a.con||0;mC[o+2]=a.temp||0;mC[o+3]=a.sat||0;
      mD[o]=m.lumLo!=null?m.lumLo:0;mD[o+1]=m.lumHi!=null?m.lumHi:1;
      mD[o+2]=a.hi||0;mD[o+3]=a.sh||0;
      // ROADMAP R7 — Depth Range gate, same on/off + floor/ceiling shape as the luminance gate
      // just above. depOn stays false (mDep[o]=0) for every mask created before this feature and
      // for every mask that never turned it on, so this is a pure no-op for them.
      mDep[o]=m.depOn&&!depthMaskSources[i]?1:0;mDep[o+1]=m.depLo!=null?m.depLo:0;mDep[o+2]=m.depHi!=null?m.depHi:1;
      mDep[o+3]=a.vibrance||0; // local Vibrance: signed normalized saturation-aware adjustment
      const op=m.compositionMigrated?m.composeOp:(m.composeOp||(m.intersect?'intersect':m.subtract?'subtract':''));
      const operand=op?MK.findIndex(x=>x.id===m.operandId):-1;
      // 4 = group component subtract: the running group result minus this shape (Lightroom order).
      // 5 = a hidden (muted) group component: passes the group result through unchanged.
      mE[o]=MKG.shared[i]&&m.muted?5:op==='add'?3:op==='intersect'?2:op==='subtract'?(MKG.shared[i]?4:1):0;
      mO[o]=operand>=0?operand:-1;mO[o+1]=composePlan.valid[i]&&!mskIsEmptyColorRange(m)?1:0; // an unpicked Colour Range selects nothing (Lightroom)mO[o+2]=(m.type==='radial'||m.type==='linear')&&m.ar>0?m.ar:0;
      mE[o+1]=a.tint||0;mE[o+2]=a.hue||0;
      // Amount, default 1 => identity for masks saved before it existed. Muting rides the same
      // slot (amount 0) rather than dropping the mask from the array, because removing it would
      // renumber shader slots and force every stored operand ID to resolve again.
      // Solo (UI-only, never persisted — see mskSolo) rides the same slot: every non-eraser mask
      // except the soloed one is zeroed, exactly like mute, so isolating a mask's contribution
      // costs nothing new in the shader.
      const soloedOut=(typeof mskSolo!=='undefined'&&mskSolo!=null&&MKG.root[i]!==(MKG.root[mskSolo]>=0?MKG.root[mskSolo]:mskSolo)&&!m.isExclude);
      const hiddenAll=!!(opts&&opts.previewOnly===MSK_PREVIEW_RENDER_TOKEN&&opts.hideMasks); // eye icon: preview-only, never in an export
      mE[o+3]=(ai<0||a.muted||soloedOut||hiddenAll)?0:(a.amount!=null?a.amount:100)/100; // a = the group root: muting it mutes the group
      mF[o]=a.colHue||0;mF[o+1]=a.colAmt||0;mF[o+2]=m.rot||0;mF[o+3]=a.colSat!=null?a.colSat:0.65;
      mJ[o]=(a.tex||0)/100;   // Texture: -1..1 gain on the source high-pass
      mJ[o+1]=m.isExclude?1:0;// eraser: subtracted from every other mask, applies nothing itself
      // 0..1 strength of the one-way clamp (was a hard boolean) — see tanOneWayAmt's doc comment.
      mJ[o+2]=(a.tanOneWayAmt!=null?a.tanOneWayAmt:(a.tanOneWay?100:0))/100;
      mJ[o+3]=(a.clarity||0)/100;  // Clarity: -1..1 gain on the WIDE source high-pass (see srcHPW)
      mK[o]=(a.nr||0)/100;    // Noise Reduction: 0..1 unipolar mix toward the bilateral-filtered source
      mK[o+1]=a.wh||0;        // Whites: signed -1..1, identity for legacy masks
      mK[o+2]=a.bl||0;        // Blacks: signed -1..1, identity for legacy masks
      mK[o+3]=a.dehaze||0;    // Dehaze: signed -1..1, identity for legacy masks
      mL[o]=(a.sharp||0)/100; // Sharpen: -1..1 signed local edge gain
      mL[o+1]=(a.sharpMask||0)/100; // Sharpen Mask: 0..1 smooth-area protection, identity when absent
      mL[o+2]=(a.crv&&a.crv.length>1)?1:0; // per-mask tone curve present
      // Colour-range gate + skin uniformity. The TARGET (where gated pixels move to) is resolved
      // on the CPU by mskSkinTarget() — it folds the target mode (match-pick / MST swatch /
      // custom colour) and the Tan sliders into one hsv triple, so the shader stays dumb.
      const CS=(m.crOn&&m.crSamples)?m.crSamples.slice(0,CR_MAX_SAMPLES):[];
      mG[o]=CS.length;mG[o+3]=(m.crRange!=null?m.crRange:35)/100;
      // Chroma range defaults to following the hue range (crRangeC null) so an untouched mask
      // behaves exactly as it did with one shared slider; setting it independently narrows/widens
      // ONLY the colour-purity axis, e.g. to exclude wood/sand without also shrinking valid skin
      // hue variation.
      mG[o+1]=(m.crRangeC!=null?m.crRangeC:(m.crRange!=null?m.crRange:35))/100;
      // Two samples per vec4, 4 vec4 per mask (16 floats/mask): mskCS[i*4]=(h0,s0,h1,s1), etc.
      CS.forEach((p,k)=>{const q=i*16+k*2;mS[q]=p.h||0;mS[q+1]=p.s||0;});
      mH[o]=(a.uH||0)/100;mH[o+1]=(a.uS||0)/100;mH[o+2]=(a.uL||0)/100;
      mH[o+3]=(a.preserve!=null?a.preserve:70)/100;
      const tgt=mskSkinTarget(ai>=0?a:m);
      mI[o]=tgt.h;mI[o+1]=tgt.s;mI[o+2]=tgt.v;
      // srcV: mean value of the gated pixels, measured ONCE in JS (mskMeasureSrcV) and passed in.
      // Must be identical for preview, loupe and every export tile — re-measuring per tile would
      // make each tile converge to a different level and show as blocks.
      mI[o+3]=(ai>=0?a:m).srcV!=null?(ai>=0?a:m).srcV:tgt.v;});}finally{_grpRestore();}
    if(MK.some(m=>m.type==='brush'||(m.origin==='depth'&&m.depOn)))mskBuildTex(this,MK);
    const uvOffL=(opts&&opts.uvOff)||[0,0],uvScaleL=(opts&&opts.uvScale)||[1,1];
    // LENS CORRECTION: runs FIRST on the raw source into fbs.lens (manual distortion/vignette/
    // CA — see the lens shader). Chain: img -> [lens] -> [nr] -> lut, each stage conditionally
    // skipped (reading straight from the previous stage's output name) so the default
    // no-correction path never touches these buffers.
    const lnsP=P.lens, lnsOn=!!(lnsP&&(lnsP.dist||lnsP.vig||lnsP.ca||lnsP.defringe||lnsP.pv||lnsP.ph||lnsP.rot||lnsP.asp||lnsP.ox||lnsP.oy||(lnsP.scale!=null&&lnsP.scale!==1)));
    if(lnsOn){
      this._stagePass('lens',
        {img:0,lnsDist:lnsP.dist||0,lnsVig:lnsP.vig||0,lnsCA:lnsP.ca||0,lnsDefr:lnsP.defringe||0,
         lnsPV:lnsP.pv||0,lnsPH:lnsP.ph||0,lnsRot:lnsP.rot||0,lnsScale:lnsP.scale!=null?lnsP.scale:1,lnsAsp:lnsP.asp||0,lnsOff:[lnsP.ox||0,lnsP.oy||0],
         texSize:[1/this.imgW,1/this.imgH],
         aspect:this.imgW>=this.imgH?[1,this.imgH/this.imgW]:[this.imgW/this.imgH,1]},[[0,'img',false]],'img',opts);
    }
    const srcAfterLens=lnsOn?'lens':'img';
    // NOISE REDUCTION: denoise into fbs.nr, then the lut pass samples that instead of imgTx.
    // Runs at render resolution (so on export tiles it is full-res/tile-res and correct; the
    // preview is approximate, same as sharpen/grain — the 1:1 loupe is true).
    const nrP=P.nr, nrOn=!!(nrP&&(nrP.luma>0||nrP.color>0||nrP.hlDesat>0));
    if(nrOn){
      // Wider + genuinely stronger than v1: step scales 1x(off)→4x(full amount) instead of
      // 0.75x→1.5x, and the Gaussian sigma (nrChromaSig, in the shader) now tracks the step
      // directly so a bigger step is a wider blur, not just sparser taps of the same size.
      const nrChromaStep=Math.max(1,sc)*(1.0+nrP.color*3.0);
      const nrChromaSig=nrChromaStep*1.2;
      this._stagePass('nr',
        {img:0,nrLuma:nrP.luma,nrColor:nrP.color,nrDetail:nrP.detail!=null?nrP.detail:0.5,nrContrast:nrP.contrast||0,
         nrColorDetail:nrP.colorDetail||0,nrColorSmooth:nrP.colorSmooth||0,
         nrScale:sc,nrChromaStep,nrChromaSig,nrHlDesat:nrP.hlDesat||0,
         texSize:[1/this.imgW,1/this.imgH]},[[0,srcAfterLens,false]],srcAfterLens,opts);
    }
    let lutSrc=nrOn?'nr':srcAfterLens;
    // ROADMAP.md R6 — DECONVOLUTION SHARPENING. Runs on the same "source so far" (post lens/NR,
    // pre-LUT) stage as noise reduction, right before the lut pass consumes it — see the
    // progs.deconvUpdate/deconvMix comment above for the algorithm. Zero-cost when amount<=0:
    // the whole block (and its 3*2+1 extra draw calls) is skipped and lutSrc is left untouched,
    // which is what keeps every export golden byte-identical by construction, not just by a
    // no-op blend.
    const dcP=P.deconv,dcAmt=(dcP&&dcP.amount)||0;
    if(dcAmt>0){
      // Radius is specified in reference-image (REF-width) pixels, same convention as the
      // halation sigmas, so it scales correctly across preview/export/tile resolutions.
      const dcSigma=Math.max(0.4,Math.min(8,(dcP.radius!=null?dcP.radius:1.5)))*sc;
      const dcIters=3;                    // real-time budget — see the Node validation
      const dcDampT=0.06,dcMaxStep=0.35;  // damped-RL constants, tuned in the Node validation
      let curEst=lutSrc;                  // RL est_0 = the observed image itself
      const names=['dcEstA','dcEstB'];
      for(let it=0;it<dcIters;it++){
        this._pass(this.progs.blur,this.fbs.dcBlurH,{img:0,dir:[1/this.w,0],sig:dcSigma},[[0,curEst,false]]);
        this._pass(this.progs.blur,this.fbs.dcBlurV,{img:0,dir:[0,1/this.h],sig:dcSigma},[[0,'dcBlurH',false]]);
        const outName=names[it%2];
        this._pass(this.progs.deconvUpdate,this.fbs[outName],{obs:0,est:1,reblur:2,dampT:dcDampT,maxStep:dcMaxStep},
          [[0,lutSrc,false],[1,curEst,false],[2,'dcBlurV',false]]);
        curEst=outName;
      }
      this._pass(this.progs.deconvMix,this.fbs.deconvOut,{obs:0,est:1,amount:Math.min(1,dcAmt)},[[0,lutSrc,false],[1,curEst,false]]);
      lutSrc='deconvOut';
    }
    // SKIN FREQUENCY SEPARATION — build a quarter-res, heavily blurred luminance of this render's
    // own source, BEFORE the lut pass that consumes it. Only when a mask actually uses lightness
    // uniformity, so the default path pays nothing. Sigma is a fixed fraction of the FULL image
    // width (scOverride carries that through for tiles and the loupe, exactly as the halation
    // sigmas do), which is what keeps the low-frequency estimate identical at every render size.
    const anyGate=MK.some(m=>m.crOn&&m.crSamples&&m.crSamples.length);
    const skinLumOn=anyGate&&MK.some(m=>m.crOn&&m.uL);
    const RQ=[this.w4,this.h4];
    if(anyGate){
      // Box pass: 4x4-averaged colour + its luminance. Cheap (quarter res) and it is what makes the
      // gate robust to per-pixel chroma noise in rock and foliage.
      this._pass(this.progs.lumdown,this.fbs.skbox,{img:0,texSize:[1/this.imgW,1/this.imgH]},[[0,lutSrc,false]],RQ);
    }
    if(skinLumOn){
      const sigQ=Math.max(1.5,Math.min(24,FXR.CAL.skinBlurFrac*REF*sc/4));  // /4 = the quarter-res buffer
      this._pass(this.progs.blur,this.fbs.sklo_b,{img:0,dir:[1/this.w4,0],sig:sigQ},[[0,'skbox',false]],RQ);
      this._pass(this.progs.blur,this.fbs.sklo_a,{img:0,dir:[0,1/this.h4],sig:sigQ},[[0,'sklo_b',false]],RQ);
    }
    // ROADMAP.md R4 — native film-stock shoulder. Only wanted when tonemapStyle==2 ('Film
    // stock (native)') AND the active look is one of the 16 baked spektra_* keys; otherwise
    // this whole path is inert (useShoulderNow stays 0) and falls back to whatever tonemapStyle
    // the comp-pass branch already applies (BT.2390 default) — the sel-tonemap UI's own
    // fallback-to-BT.2390 behaviour lives here, not as a shader branch, so the shader never has
    // to guard against a missing/stale texture.
    const shoulderRawKey=(P.lutKey||'').replace(/^p:/,'');
    const shoulderWanted=P.tonemapStyle===2&&SPEKTRA_SHOULDER_KEYS.has(shoulderRawKey);
    const useShoulderNow=shoulderWanted&&this._shoulderKey===shoulderRawKey;
    if(shoulderWanted&&this._shoulderKey!==shoulderRawKey&&this._shoulderPending!==shoulderRawKey){
      this._shoulderPending=shoulderRawKey;
      stockShoulderBytes(shoulderRawKey).then(b=>{
        if(this._shoulderPending!==shoulderRawKey)return; // superseded by a newer selection
        this._shoulderPending=null;
        if(b){this.setStockShoulderTex(b);this._shoulderKey=shoulderRawKey;
          if(typeof renderPreview==='function')renderPreview();}
      }).catch(()=>{if(this._shoulderPending===shoulderRawKey)this._shoulderPending=null;});
    }
    const lutU={img:0,lut3:1,useLut:P.lut?1:0,lutMix:(P.lutMix!=null?P.lutMix:1),useVlog:P.input==='vlog'?1:0,useTonemap:tonemapOn?1:0,
      useHlg:P.hlg&&P.hlg.enabled?1:0,
      hlgLw:(P.hlg&&P.hlg.lw!=null)?P.hlg.lw:400.0,
      srcUvXf:srcGeo?srcGeo.m:FXR.GEO_IDENT,srcFlipY:(P.video&&P.video.flipY)?1:0,srcXf:FXR.rotXf((P.video&&P.video.rotation)||0),
      vidWeave:(P.filmMotion&&P.filmMotion.weave)||[0,0],
      vidBreath:(P.filmMotion&&P.filmMotion.breath!=null)?P.filmMotion.breath:1.0,
      curveTex:2,useCurve:(P.curves&&this.curveTx)?1:0,
      hslLut:3,useHsl:(P.hsl&&this.hslTx)?1:0,
      // CHR-259: Point Colour selection view — preview token only, so export/tile renders never show it.
      pcSelLut:11,pcShowSel:(opts&&opts.previewOnly===MSK_PREVIEW_RENDER_TOKEN&&opts.showPcSel&&this.pcSelTx)?1:0,
      useCDL:P.cdl?1:0,cdlSlope:(P.cdlSOP||{slope:[1,1,1]}).slope,cdlOffset:(P.cdlSOP||{offset:[0,0,0]}).offset,cdlPower:(P.cdlSOP||{power:[1,1,1]}).power,
      maskTex:4,maskTex2:7,mskCrvTex:10,
      stockShoulderTex:8,useStockShoulder:useShoulderNow?1:0,
      mskN:MK.length,'mskA[0]':mA,'mskB[0]':mB,'mskC[0]':mC,'mskD[0]':mD,'mskE[0]':mE,'mskF[0]':mF,'mskO[0]':mO,'mskTopo[0]':mTopo,
      'mskG[0]':mG,'mskH[0]':mH,'mskI[0]':mI,'mskCS[0]':mS,'mskJ[0]':mJ,'mskK[0]':mK,'mskL[0]':mL,'mskDep[0]':mDep,
      mskAnyTex:MK.some(m=>m.tex)?1:0,
      mskAnyClarity:MK.some(m=>m.clarity)?1:0,
      mskAnySharp:MK.some(m=>m.sharp)?1:0,
      mskAnySharpMask:MK.some(m=>m.sharp>0&&m.sharpMask)?1:0,
      mskAnyNR:MK.some(m=>m.nr)?1:0,
      skinLum:5,useSkinLum:skinLumOn?1:0,skinCol:6,useSkinCol:anyGate?1:0,
      // ROADMAP R7 — depthTx bound whenever a real map has been uploaded for THIS photo (via
      // FXR.setDepthTex); useDepthTx off means every mask's Depth Range gate is skipped, so a
      // photo with no computed map yet (the common case until a user actually opens the mask
      // panel — see fxEnsureDepthMap) is byte-identical to before this feature existed.
      depthTx:9,useDepthTx:this.depthTx?1:0,
       // Selection display is preview-only. The private token cannot be reconstructed from
       // recipe/snapshot data, so ordinary and export/tile calls always bind the identity path.
       mskShowSel:(opts&&opts.previewOnly===MSK_PREVIEW_RENDER_TOKEN&&opts.showSel!=null)?opts.showSel:-1,
       mskShowSelOp:(opts&&opts.previewOnly===MSK_PREVIEW_RENDER_TOKEN&&opts.showSelOpacity!=null)?opts.showSelOpacity:0.75,
       mskShowSelOutline:(opts&&opts.previewOnly===MSK_PREVIEW_RENDER_TOKEN&&opts.showSelOutline)?1:0,
       mskShowSelMode:(opts&&opts.previewOnly===MSK_PREVIEW_RENDER_TOKEN&&opts.showSelMode!=null)?opts.showSelMode:0,
       mskShowSelColor:(opts&&opts.previewOnly===MSK_PREVIEW_RENDER_TOKEN&&opts.showSelColor)?opts.showSelColor:[1,.15,.15],
       mskShowSharpMask:(opts&&opts.previewOnly===MSK_PREVIEW_RENDER_TOKEN&&opts.showSharpMask!=null)?opts.showSharpMask:-1,
      uvOffL,uvScaleL,
      adjOn:A.enabled?1:0,adjExp:A.exposure||0,adjCon:A.contrast||0,adjHi:A.highlights||0,
      adjSh:A.shadows||0,adjWh:A.whites||0,adjBl:A.blacks||0,adjTemp:A.temp||0,
      // saturation/vibrance moved to the comp pass (applied AFTER the print stage, Dehancer
      // grade-after-print order) — zero them here so they aren't applied twice.
      adjTint:A.tint||0,adjVib:0,adjSat:0,
      adjSharp:A.sharpness||0,adjSharpDetail:(A.sharpDetail==null?0.5:A.sharpDetail),adjSharpRadius:(A.sharpRadius==null?1:A.sharpRadius),adjSharpMask:A.sharpMask||0,adjSharpMaskPreview:_adjSharpMaskPreview?1:0,adjClarity:A.clarity||0,adjSkin:A.skin||0,adjDehaze:A.dehaze||0,adjTexture:A.texture||0,
      drcMap:12,drcOn:(A.enabled&&A.drc&&(A.drc.shadows||A.drc.highlights)&&this.drcTx)?1:0,drcSh:(A.drc&&A.drc.shadows)||0,drcHl:(A.drc&&A.drc.highlights)||0,
      adjWavelet1:(A.wavelet&&A.wavelet.fine)||0,adjWavelet2:(A.wavelet&&A.wavelet.small)||0,
      adjWavelet3:(A.wavelet&&A.wavelet.medium)||0,adjWaveletResidual:(A.wavelet&&A.wavelet.residual)||0,
      ...rtColourUniforms(A.rtColour,A.enabled),
      fnOn:(P.filmNeg&&P.filmNeg.enabled&&P.filmNeg.domain!=='camera-linear16-v1')?1:0,fnOut:P.filmNeg?P.filmNeg.out:0.02,fnBW:(P.filmNeg&&P.filmNeg.bw)?1:0,
      fnRef:P.filmNeg?P.filmNeg.ref:[1,1,1],fnExp:P.filmNeg?P.filmNeg.exp:[1,1,1],
      texSize:[1/this.imgW,1/this.imgH]};
    this._stagePass('lut',lutU,[[0,lutSrc,false],[1,'',true],[2,'curve',false],[3,'hsl',true],[4,'maskTex',false],[5,'sklo_a',false],[6,'skbox',false],[7,'maskTex2',false],[8,'stockShoulder',false],[9,'depthTx',false],[10,'mskCrv',false],[11,'pcSel',true],[12,'drcTx',false]],lutSrc,opts,anyGate);

    // EMISSION IS COMPUTED AT FULL RES only when a glow effect is active, then DOWNSAMPLED into
    // buffers. Computing emit ON a downsampled base (the old gs>1 path) is wrong: the
    // threshold smoothstep is nonlinear, so a 1–2px bright line averaged with its dark
    // neighbours falls below thr and emits NOTHING — fine-line halation vanished on phones
    // (gs=2). emit-then-downsample is linear in the emission, so thin-line energy survives.
    // The downsample is the normalized blur prog with dir=[0,0]: every tap lands on the same
    // uv, weights cancel → an exact bilinear-filtered copy (at gs=1 it's an EXACT copy, so
    // desktop output is byte-identical to before).
    const DS={img:0,dir:[0,0],sig:1};
    const glowOn=hOn||bOn;
    // BLOOM: emit (neutral, lum^power) FULL-res → hemitF (scratch) → downsample → blur (h,v)
    // (mode=1 path ignores powL/kW/kC/aG/bP — pass harmless defaults)
    if(glowOn){
      this._pass(this.progs.src,this.fbs.hemitF,
        {img:0,thr:bThr,knee:B.knee,power:B.power,bluesupp:0.0,mode:1.0,powL:1.0,kW:0.0,kC:0.0,aG:0.0,bP:0.0,powLg:1.0,gA:0.0,gB:1.0},[[0,'lut',false]]);
      this._pass(this.progs.blur,this.fbs.bsrc,DS,[[0,'hemitF',false]],RG);
      // The blur kernels are capped (blur r<=48 taps, blur_hal r<=64), so on a wide image (sigma scales with render width) the
      // EXPORT's glow is a truncated Gaussian: that tighter halo is the look. A smaller render must reproduce the same SHAPE, so
      // capK scales the tap cap by (this render's sigma scale / the export's): see opts.truncRefW. capK=0 => the plain cap (export).
      this._pass(this.progs.blur,this.fbs.bglow_h,{img:0,dir:[iw2,0],sig:bSig2,capScale:capK},[[0,'bsrc',false]],RG);
      this._pass(this.progs.blur,this.fbs.bglow_v,{img:0,dir:[0,ih2],sig:bSig2,capScale:capK},[[0,'bglow_h',false]],RG);
    }

    // HALATION emit (rule-based; powL,kW,kC,aG,bP; bluesupp doubles as bB — see CAL.halation).
    // Full-res into hemitF (kept for the composite's high-pass subtraction, which must be
    // sharp so flat interiors null exactly), then downsampled into hsrc (the wide-blur input).
    // NOTE: this overwrites the bloom emit in hemitF — bloom is done with it by here.
    // No-remjet lowers the luminance curve (powL/powLg) and threshold so dim greys halate too.
    const emPowL=(NR&&NR.powL!=null)?NR.powL:H.powL, emPowLg=(NR&&NR.powLg!=null)?NR.powLg:H.powLg;
    const emitU={img:0,thr:(NR&&NR.thr!=null)?NR.thr:H.thr,knee:H.knee,power:H.power,bluesupp:H.bluesupp,mode:0.0,
      powL:emPowL,kW:H.kW,kC:H.kC,aG:H.aG,bP:H.bP,powLg:emPowLg,gA:H.gA,gB:H.gB};
    if(glowOn){
      this._pass(this.progs.src,this.fbs.hemitF,emitU,[[0,'lut',false]]);   // FULL res
      this._pass(this.progs.blur,this.fbs.hsrc,DS,[[0,'hemitF',false]],RG); // downsampled blur input
      this._pass(this.progs.blur_hal,this.fbs.hglow_h,{img:0,dir:[iw2,0],sigR:hSigR2,sigG:hSigG2,sigB:hSigB2,capScale:capK},[[0,'hsrc',false]],RG);
      this._pass(this.progs.blur_hal,this.fbs.hglow_v,{img:0,dir:[0,ih2],sigR:hSigR2,sigG:hSigG2,sigB:hSigB2,capScale:capK},[[0,'hglow_h',false]],RG);
    }

    // FINAL composite (linear screen) + grain — FULL resolution; samples the reduced glow
    // buffers with LINEAR filtering → free bilinear upscale of the (smooth) glow.
    const outFb=(opts&&opts.outFb!==undefined)?opts.outFb:null;
    const ovp=(opts&&opts.outVp)||[w,h];
    // ROADMAP R7 — depth blur / tilt-shift: OFF by default (P.depthBlur/P.tiltShift both undefined
    // on every existing call site), in which case this is a no-op and comp writes straight to
    // outFb exactly as before — the identity path that keeps every golden byte-exact. When ON,
    // comp instead writes into the full-res `dofSrc` scratch buffer so the blur/composite passes
    // below can run on its output before the FINAL result reaches outFb/ovp.
    const DB=P.depthBlur,TS=P.tiltShift;
    const dofOn=!!((DB&&DB.enabled)||(TS&&TS.enabled));
    gl.bindFramebuffer(gl.FRAMEBUFFER,dofOn?this.fbs.dofSrc:outFb);
    gl.viewport(0,0,dofOn?w:ovp[0],dofOn?h:ovp[1]);
    gl.useProgram(this.progs.comp);
    // hEmit = hsrc (pre-blur scalar emit) — needed for the high-pass glow subtraction.
    [['base','lut'],['hGlow',glowOn?'hglow_v':'lut'],['bGlow',glowOn?'bglow_v':'lut'],['hEmit',glowOn?'hemitF':'lut']].forEach(([u,n],i)=>{
      gl.activeTexture(gl.TEXTURE0+i);gl.bindTexture(gl.TEXTURE_2D,this.txs[n]);
      gl.uniform1i(gl.getUniformLocation(this.progs.comp,u),i);
    });
    const cp=this.progs.comp,ul=k=>gl.getUniformLocation(cp,k);
    // Print profile: bind the print 3D LUT on its own texture unit (after the 4 2D maps).
    const prOn=!!(P.print&&this.printTx);
    gl.activeTexture(gl.TEXTURE0+4);gl.bindTexture(gl.TEXTURE_3D,prOn?this.printTx:this.lutTx);
    gl.uniform1i(ul('printLut'),4);gl.uniform1f(ul('usePrint'),prOn?1:0);
    gl.uniform1f(ul('useTonemap'),tonemapOn?1:0); // ROADMAP.md R1 — see getFXParams' comment and render()'s tonemapOn
    // ROADMAP.md R2/R4 — 0=BT.2390 (default), 1=AgX, 2=native film-stock shoulder. Was
    // `P.tonemapStyle?1:0` (a boolean coercion) before R4 — harmless while only 0/1 existed, but
    // it would have collapsed R4's 2 down to 1 (AgX) here even though the comp-shader branch
    // above was separately fixed to treat 2 as BT.2390 — pass the numeric value through exactly.
    gl.uniform1f(ul('tonemapStyle'),Number(P.tonemapStyle)||0);
    // White mode: equal gains tuned to the Rec.709 luminance of the warm gain vector, so the
    // neutral glow carries the same visual weight as the warm one at a given Amount.
    const gW=0.2126*gainR+0.7152*gainG+0.0722*gainB; // luminance of the active gain vector
    gl.uniform1f(ul('halR'),(halWhite?gW:gainR)*amtH);
    gl.uniform1f(ul('halG'),(halWhite?gW:gainG)*amtH);
    gl.uniform1f(ul('halB'),(halWhite?gW:gainB)*amtH);
    gl.uniform1f(ul('halWhite'),halWhite?1:0);   // neutral glow: drive all 3 channels from rawH.r
    gl.uniform1f(ul('halProt'),(P.halation.enabled&&P.halation.protect)?P.halation.protect:0);
    gl.uniform1f(ul('halHP'),(NR&&NR.hp!=null)?NR.hp:1.0);   // high-pass strength (no-remjet floods → <1)
    // saturation/vibrance applied here (post-print) instead of in the lut pass — see comp shader.
    gl.uniform1f(ul('adjSat2'),(A.enabled?A.saturation:0)||0);
    gl.uniform1f(ul('adjVib2'),(A.enabled?A.vibrance:0)||0);
    gl.uniform1f(ul('blmA'),bGain);
    // FILM GRAIN (value-noise, per-channel signal-dependent — see FXR.CAL.grain). Film format
    // (8/16/35/65mm) sets clump cell size + strength; Amount = intensity (with headroom past
    // Dehancer's max); Size = fine multiplier on the format's clump size.
    {const G=C.grain,fmt=G.formats[P.grain.format]||G.formats['35mm'];
     const amtNorm=(P.grain.enabled?P.grain.amount/100:0)*G.amountSpan;   // 0..~1.5 (headroom)
     const amtScale=amtNorm>0?Math.pow(amtNorm,G.powA):0;
     const grA=P.grain.enabled?amtScale*fmt.scale:0;
     const sizeMul=(P.grain.size||5)/5;                                   // slider 5 = format-accurate
     // Clump cell = a fixed PIXEL size in the OUTPUT (so it's visible in the preview AND matches
     // Dehancer at export). grFreq = cells across the FULL image = fullOutputW / cellPx. Divide by
     // uvScale so a tile/loupe (which renders a sub-region) keeps the SAME global cell grid.
     const uvSx=(opts&&opts.uvScale)?opts.uvScale[0]:1;
     const cellPx=fmt.cellPx*sizeMul;
     // Preview: the cell grid is defined against the EXPORT width (opts.truncRefW), not this render's, so a Fit preview shows the
     // export's grain (same cell grid, same seed => same pattern) instead of clumps 2.5x coarser/stronger once shrunk to the screen.
     const grFreq=((opts&&opts.truncRefW>0)?opts.truncRefW:(w/uvSx))/Math.max(cellPx,0.5);
     // A render coarser than the export (Fit, or zoomed between Fit and 1:1) point-samples several grain cells per pixel, which keeps
     // their FULL amplitude, while the export viewed at that size averages them — so Fit showed grain ~2.3x stronger than the
     // export does at the same size. Attenuate by (export px per render px)^-0.8 — fitted at two Fit widths (3x: 0.42, 5x: 0.27) so Fit matches a box-downsampled export (test/zoom_effect_parity.mjs).
     const grDown=(opts&&opts.truncRefW>0)?opts.truncRefW/Math.max(1,w/uvSx):1,grAtt=grDown>1?Math.pow(grDown,-((typeof window!=='undefined'&&window.__grAttP!=null)?window.__grAttP:0.8)):1;
     gl.uniform1f(ul('grA'),grA*grAtt);
     gl.uniform1f(ul('grFreq'),grFreq);
     gl.uniform3f(ul('grK'),G.kR,G.kG,G.kB);
     gl.uniform1f(ul('grPowG'),G.powG);
     gl.uniform2f(ul('grHi'),G.hiLo,G.hiHi);
     gl.uniform1f(ul('grWi'),G.wi);gl.uniform1f(ul('grWs'),G.ws);}
    // FILM ARTIFACTS (dust/scratches/light leak) — image-relative coords + a stable per-image
    // seed (fxState.artSeed via P.artifacts.seed) so preview, loupe, tiles and export all match.
    {const AR=P.artifacts||{},aOn=AR.enabled?1:0;
     const uvSy=(opts&&opts.uvScale)?opts.uvScale[1]:1;
     const uvSx2=(opts&&opts.uvScale)?opts.uvScale[0]:1;
     gl.uniform1f(ul('dustA'),aOn?(AR.dust||0)/100:0);
     gl.uniform1f(ul('scrA'),aOn?(AR.scratch||0)/100:0);
     gl.uniform1f(ul('leakA'),aOn?(AR.leak||0)/100:0);
     gl.uniform1f(ul('dustMode'),AR.dustMode||0);
     gl.uniform1f(ul('fxSeed'),(AR.seed!=null)?AR.seed:7.7);
     gl.uniform1f(ul('artAsp'),((w/uvSx2)/(h/uvSy))||1);}
    const seedForFrame=(opts&&opts.seed!=null)?opts.seed:Math.random()*100;
    gl.uniform1f(ul('seed'),seedForFrame);
    gl.uniform1f(ul('debug'),P.debug||0);
    gl.uniform1f(ul('vigAmt'),P.vignette||0);
    gl.uniform1f(ul('gamutWarn'),(opts&&opts.gamutWarn)?(opts.gamutWarn===true?4:+opts.gamutWarn):0);
    // TPDF dither at final quantization — masks 8-bit banding from a hard S-curve/LUT on
    // low-bit-depth (4:2:0 video) source. Off by default (useDither=0 → the shader adds
    // nothing) so every still golden is untouched; keyed on the SAME per-frame seed as grain
    // so it changes frame to frame rather than fixing a static dither pattern to the screen.
    gl.uniform1f(ul('useDither'),(opts&&opts.dither===2)?2:(opts&&opts.dither)?1:0);
    gl.uniform1f(ul('ditherSeed'),seedForFrame);
    const uvOff=(opts&&opts.uvOff)||[0,0],uvScale=(opts&&opts.uvScale)||[1,1];
    gl.uniform2f(ul('uvOff'),uvOff[0],uvOff[1]);gl.uniform2f(ul('uvScale'),uvScale[0],uvScale[1]);
    gl.bindBuffer(gl.ARRAY_BUFFER,this.qb);const al=gl.getAttribLocation(cp,'a');gl.enableVertexAttribArray(al);gl.vertexAttribPointer(al,2,gl.FLOAT,false,0,0);gl.drawArrays(gl.TRIANGLE_STRIP,0,4);

    // ROADMAP R7 — depth blur / tilt-shift: 3 progressively-blurred copies of the just-finished
    // frame (dofSrc), each built with the SAME separable `blur` program the halation/bloom chains
    // already use, then blended per-pixel by progs.dof. Radii scale with `sc` (=fullImageWidth/REF,
    // opts.scOverride-aware) exactly like the halation sigmas above, so a tile/loupe/export blurs
    // at the SAME pixel scale as the full image — not the tile's own smaller scale.
    if(dofOn){
      const eff=DB&&DB.enabled?DB:TS;             // whichever is active carries Amount/focus/etc.
      const amt=(eff.amount!=null?eff.amount:60)/100;         // 0..1, UI default 60
      const r3=Math.max(0.1,amt*24*sc);           // max blur radius in px at THIS render's scale
      const r1=r3*0.15,r2=r3*0.45;
      const mkBlur=(srcName,dstName,sig)=>{
        this._pass(this.progs.blur,this.fbs.dofHtmp,{img:0,dir:[1/w,0],sig},[[0,srcName,false]]);
        this._pass(this.progs.blur,this.fbs[dstName],{img:0,dir:[0,1/h],sig},[[0,'dofHtmp',false]]);
      };
      mkBlur('dofSrc','dofL1',r1);
      mkBlur('dofSrc','dofL2',r2);
      mkBlur('dofSrc','dofL3',r3);
      gl.bindFramebuffer(gl.FRAMEBUFFER,outFb);gl.viewport(0,0,ovp[0],ovp[1]);gl.useProgram(this.progs.dof);
      [['dofSrc','dofSrc'],['dofL1','dofL1'],['dofL2','dofL2'],['dofL3','dofL3'],['depthTx','depthTx']].forEach(([u,n],i)=>{
        gl.activeTexture(gl.TEXTURE0+i);
        gl.bindTexture(gl.TEXTURE_2D,n==='depthTx'?(this.depthTx||this.txs.dofSrc):this.txs[n]);
        gl.uniform1i(gl.getUniformLocation(this.progs.dof,u),i);
      });
      const dp=this.progs.dof,dul=k=>gl.getUniformLocation(dp,k);
      const tiltMode=!!(TS&&TS.enabled&&!(DB&&DB.enabled));
      gl.uniform1f(dul('dofMode'),tiltMode?1:0);
      if(tiltMode){
        gl.uniform1f(dul('dofFocus'),eff.focus!=null?eff.focus:0.5);       // image-relative uv.y, 0.5 = centre band
        gl.uniform1f(dul('dofBand'),Math.max(0,(eff.band!=null?eff.band:12)/100/2));
        gl.uniform1f(dul('dofFalloff'),Math.max(0.02,(eff.falloff!=null?eff.falloff:35)/100));
      }else{
        gl.uniform1f(dul('dofFocus'),eff.focus!=null?eff.focus:0.7);       // depth 0..1, 1=nearest
        gl.uniform1f(dul('dofBand'),Math.max(0,(eff.band!=null?eff.band:6)/100/2));
        gl.uniform1f(dul('dofFalloff'),Math.max(0.02,(eff.falloff!=null?eff.falloff:30)/100));
      }
      gl.uniform1f(dul('dofR1'),r1);gl.uniform1f(dul('dofR2'),r2);gl.uniform1f(dul('dofR3'),r3);
      gl.uniform2f(dul('uvOffL'),uvOff[0],uvOff[1]);gl.uniform2f(dul('uvScaleL'),uvScale[0],uvScale[1]);
      gl.bindBuffer(gl.ARRAY_BUFFER,this.qb);const al2=gl.getAttribLocation(dp,'a');gl.enableVertexAttribArray(al2);gl.vertexAttribPointer(al2,2,gl.FLOAT,false,0,0);gl.drawArrays(gl.TRIANGLE_STRIP,0,4);
    }
  }
  // Reads the on-screen canvas. Its size equals the last render's (this.w/h) except after
  // presentTiles, which composites cached 1:1 tiles at a different size — so read the canvas size.
  getPixels(){const gl=this.gl,W=this.cv.width,H=this.cv.height,px=new Uint8Array(W*H*4);
    gl.bindFramebuffer(gl.FRAMEBUFFER,null);
    gl.readPixels(0,0,W,H,gl.RGBA,gl.UNSIGNED_BYTE,px);
    const row=W*4,tmp=new Uint8Array(row);
    for(let y=0;y<H>>1;y++){const y2=H-1-y;tmp.set(px.subarray(y*row,y*row+row));px.copyWithin(y*row,y2*row,y2*row+row);px.set(tmp,y2*row)}
    return{px,w:W,h:H};
  }
  // Same pixels as getPixels(), but the main thread doesn't sit inside readPixels while the GPU
  // finishes a full-resolution export render (2-3 s for 24MP on this Mac — the export's longest
  // "not responding" stretch): read into a pixel-pack buffer behind a fence, poll the fence from
  // timers, then copy out. Falls back to the synchronous read where fences aren't available.
  async getPixelsAsync(){const gl=this.gl;
    if(typeof gl.fenceSync!=='function'||typeof gl.getBufferSubData!=='function')return this.getPixels();
    const W=this.cv.width,H=this.cv.height;
    // Wait (without blocking) for the render itself to finish BEFORE issuing the read: WebKit's
    // readPixels-into-buffer call blocks the main thread until every earlier GPU command is done,
    // so issued straight after the render it sat 2-4 s inside one call (the "readback" time that
    // wasn't gpuWait/copyOut in the real-app EXPORT_DIAG). Polled from timers, that wait is free.
    const pollFence=async()=>{const f=gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE,0);gl.flush();
      try{for(;;){const s=gl.clientWaitSync(f,0,0);
        if(s===gl.ALREADY_SIGNALED||s===gl.CONDITION_SATISFIED)return;
        if(s===gl.WAIT_FAILED||gl.isContextLost())throw new Error('GPU readback failed');
        await new Promise(r=>setTimeout(r,8));}}finally{gl.deleteSync(f);}};
    const tR=performance.now();await pollFence();const gpuRender=performance.now()-tR;
    gl.bindFramebuffer(gl.FRAMEBUFFER,null);
    const tI=performance.now();
    const pbo=gl.createBuffer();gl.bindBuffer(gl.PIXEL_PACK_BUFFER,pbo);gl.bufferData(gl.PIXEL_PACK_BUFFER,W*H*4,gl.STREAM_READ);
    let sync=null;
    try{
      gl.readPixels(0,0,W,H,gl.RGBA,gl.UNSIGNED_BYTE,0);
      sync=gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE,0);gl.flush();
      gl.bindBuffer(gl.PIXEL_PACK_BUFFER,null);
      const t0=performance.now(),issue=t0-tI;
      for(;;){const s=gl.clientWaitSync(sync,0,0);
        if(s===gl.ALREADY_SIGNALED||s===gl.CONDITION_SATISFIED)break;
        if(s===gl.WAIT_FAILED||gl.isContextLost())throw new Error('GPU readback failed');
        await new Promise(r=>setTimeout(r,8));}
      const t1=performance.now();
      const px=new Uint8Array(W*H*4);
      gl.bindBuffer(gl.PIXEL_PACK_BUFFER,pbo);gl.getBufferSubData(gl.PIXEL_PACK_BUFFER,0,px);
      const t2=performance.now();
      const row=W*4,tmp=new Uint8Array(row);
      for(let y=0;y<H>>1;y++){const y2=H-1-y;tmp.set(px.subarray(y*row,y*row+row));px.copyWithin(y*row,y2*row,y2*row+row);px.set(tmp,y2*row)}
      this._lastReadTimes={gpuRender,readIssue:issue,gpuWait:t1-t0,copyOut:t2-t1,flip:performance.now()-t2};
      return{px,w:W,h:H};
    }finally{if(sync)gl.deleteSync(sync);gl.bindBuffer(gl.PIXEL_PACK_BUFFER,null);gl.deleteBuffer(pbo);}
  }
  // ── Offscreen targets + tile presentation (the Full-res 1:1 tile cache, see fxTiles*) ──
  // RGBA8 texture+framebuffer; NEAREST so a blit or a sample never resamples.
  newTarget(w,h){const gl=this.gl,t=gl.createTexture();gl.bindTexture(gl.TEXTURE_2D,t);
    gl.texStorage2D(gl.TEXTURE_2D,1,gl.RGBA8,w,h);
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.NEAREST);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);
    const f=gl.createFramebuffer();gl.bindFramebuffer(gl.FRAMEBUFFER,f);
    gl.framebufferTexture2D(gl.FRAMEBUFFER,gl.COLOR_ATTACHMENT0,gl.TEXTURE_2D,t,0);
    gl.bindFramebuffer(gl.FRAMEBUFFER,null);
    return{t,f,w,h,bytes:w*h*4};
  }
  freeTarget(o){if(!o)return;const gl=this.gl;gl.deleteFramebuffer(o.f);gl.deleteTexture(o.t);o.t=o.f=null;}
  // Exact pixel copy (bottom-left origin, like every GL framebuffer). src/dst null = the canvas.
  copyTarget(src,sx,sy,w,h,dst,dx,dy){const gl=this.gl;
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER,src?src.f:null);gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER,dst?dst.f:null);
    gl.blitFramebuffer(sx,sy,sx+w,sy+h,dx,dy,dx+w,dy+h,gl.COLOR_BUFFER_BIT,gl.NEAREST);
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER,null);gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER,null);
  }
  // Resize the canvas to w×h and blit each {tile,x,y} (x/y = its bottom-left in canvas px).
  presentTiles(w,h,list){const gl=this.gl;
    if(this.cv.width!==w)this.cv.width=w;if(this.cv.height!==h)this.cv.height=h;
    gl.bindFramebuffer(gl.FRAMEBUFFER,null);gl.viewport(0,0,w,h);
    gl.clearColor(0,0,0,0);gl.clear(gl.COLOR_BUFFER_BIT);
    list.forEach(({tile,x,y})=>this.copyTarget(tile,0,0,tile.w,tile.h,null,x,y));
  }
}