import UIKit
import WebKit

/// Runs the shipped web app (served from the checkout by the workflow) and takes the files its "Save edit to
/// original in Photos" hands to the native side. Only the Capacitor bridge is replaced.
@MainActor
final class WebApp: NSObject, WKScriptMessageHandler {
    private var note: (String) -> Void = { _ in }
    private var finish: (([String: Any]) -> Void)?
    func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) {
        guard message.name == "done" else { note("web app: \(message.body)"); return }
        finish?(message.body as? [String: Any] ?? ["failed": "no result"])
        finish = nil
    }

    struct Output { let still: Data, clip: Data, recipe: Data, info: String }

    private static let bridge = """
    localStorage.setItem('chromasmith-tour-seen-v1','1');localStorage.setItem('cs_install_seen','1');
    window.files={};window.saved=null;
    // Say how far a render got: WebKit's codecs can stall without any error.
    window.tell=t=>webkit.messageHandlers.note.postMessage(String(t).slice(0,300));
    for(const k of ['error','warn']){const f=console[k];console[k]=(...a)=>{tell(k+': '+a.map(x=>x?.stack||x).join(' '));f.apply(console,a);};}
    addEventListener('error',e=>tell('error: '+e.message));addEventListener('unhandledrejection',e=>tell('rejected: '+(e.reason?.stack||e.reason)));
    window.calls={};
    for(const [name,methods]of [['VideoDecoder',['decode','flush']],['VideoEncoder',['encode','flush']]])for(const m of methods){
      const proto=window[name]?.prototype,f=proto?.[m];if(!f){tell('no '+name);continue;}
      proto[m]=function(...a){const k=name+'.'+m;calls[k]=(calls[k]||0)+1;const r=f.apply(this,a);r?.then?.(()=>{calls[k+' done']=(calls[k+' done']||0)+1;},()=>{});return r;};
    }
    window.Capacitor={isNativePlatform:()=>true,getPlatform:()=>'ios',convertFileSrc:p=>p,Plugins:{
      App:{addListener:async()=>({remove(){}})},
      Filesystem:{writeFile:async o=>{files[o.path]=o.data;return{uri:o.path};},deleteFile:async()=>{}},
      PhotoPair:{takeShared:async()=>({files:[]}),pick:async()=>({files:window.picked}),readAdjustment:async()=>({recipeJSON:null}),
        saveAdjustment:async o=>{window.saved={still:files[o.renderedPath],clip:files[o.renderedClipPath],recipe:o.recipeJSON};}}}};
    """

    private static let script = """
    const until=async(what,test)=>{const end=Date.now()+180000;for(;;){const v=await test();if(v)return v;if(Date.now()>end)throw Error('timed out: '+what+' | '+(document.querySelector('.phone-dialog-content')?.textContent||''));await new Promise(r=>setTimeout(r,200));}};
    await until('app start',()=>window.MobileLibrary?.isOpen()&&window.MobileUI&&window.MobileExport);
    window.picked=[{path:'data:image/jpeg;base64,'+still,name:'IMG_1.JPG',photosAssetIdentifier:id,livePhoto:true,livePhotoIdentifier:id,pairedVideoPath:'data:video/quicktime;base64,'+movie,pairedVideoName:'IMG_1.MOV'}];
    await MobileLibrary.importPhotos();await until('open',()=>!MobileLibrary.isOpening&&MobileLibrary.currentId);
    const s=document.getElementById('sl-adj-exp');s.value=20;s.dispatchEvent(new Event('input',{bubbles:true}));
    curItem().geom={...defGeom(),crop:{x:.5,y:0,w:.5,h:.5}};updateWork();fxUpdate();
    let seen='';const watch=setInterval(()=>{const now=[document.getElementById('eo-txt')?.textContent||'-',JSON.stringify(calls)].join(' ');if(now!==seen)tell(Math.round((Date.now()-t)/1000)+' s: '+(seen=now));},3000);
    const t=Date.now();MobileLibrary.saveToPhotos();
    (await until('question',()=>document.querySelector('[data-answer=yes]'))).click();
    await until('result',()=>window.saved||document.querySelector('[data-retry]')&&(()=>{throw Error(document.querySelector('.phone-dialog-content').textContent)})());
    clearInterval(watch);
    return{...window.saved,info:'rendered in '+(Date.now()-t)+' ms; '+navigator.userAgent};
    """

    func edit(assetIdentifier: String, still: URL, movie: URL, note: @escaping (String) -> Void) async throws -> Output {
        self.note = note
        let config = WKWebViewConfiguration()
        config.userContentController.add(self, name: "note")
        config.userContentController.add(self, name: "done")
        config.userContentController.addUserScript(WKUserScript(source: Self.bridge, injectionTime: .atDocumentStart, forMainFrameOnly: true))
        let host = UIApplication.shared.connectedScenes.compactMap { ($0 as? UIWindowScene)?.windows.first }.first!
        let web = WKWebView(frame: CGRect(x: 0, y: 120, width: host.bounds.width, height: host.bounds.height - 120), configuration: config)
        host.addSubview(web)
        defer { web.removeFromSuperview() }
        web.load(URLRequest(url: URL(string: "http://127.0.0.1:8123/chromasmith-22.html?mlib=1")!))
        while web.isLoading || web.url == nil { try await Task.sleep(nanoseconds: 200_000_000) }
        note("web app loaded")
        // Not callAsyncJavaScript: its Swift version links libswiftWebKit, which iOS 18 simulators lack, so the app dies at launch.
        // https://developer.apple.com/forums/thread/785964
        let arguments = String(decoding: try JSONSerialization.data(withJSONObject: [
            "id": assetIdentifier, "still": try Data(contentsOf: still).base64EncodedString(), "movie": try Data(contentsOf: movie).base64EncodedString()
        ]), as: UTF8.self)
        let result: [String: Any] = await withCheckedContinuation { done in
            finish = { done.resume(returning: $0) }
            web.evaluateJavaScript("""
            (async({id,still,movie})=>{\(Self.script)})(\(arguments))
              .then(r=>webkit.messageHandlers.done.postMessage(r),e=>webkit.messageHandlers.done.postMessage({failed:String(e?.message||e)}));0
            """, completionHandler: nil)
        }
        if let failed = result["failed"] as? String { throw NSError(domain: failed, code: 1) }
        func bytes(_ key: String) throws -> Data {
            guard let text = result[key] as? String, let data = Data(base64Encoded: text) else { throw CocoaError(.fileReadCorruptFile) }
            return data
        }
        return Output(still: try bytes("still"), clip: try bytes("clip"), recipe: Data((result["recipe"] as! String).utf8), info: result["info"] as! String)
    }
}
