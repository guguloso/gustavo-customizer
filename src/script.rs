//! Scripts que vem dentro das cenas (relogio, cores, movimento). Rodam isolados: sem arquivo, sem rede, com limite de tempo.
use rquickjs::{CatchResultExt, Context, Function, Runtime};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub struct Motor { cx: Context, _rt: Runtime, tem: RefCell<HashSet<String>>, ruins: RefCell<HashSet<String>>, fim: Rc<std::cell::Cell<f64>>, quadro: std::cell::Cell<f64>, pub sujo: RefCell<Vec<(String, Value)>>, pub novas: std::cell::Cell<bool>, ouve: std::cell::Cell<bool> }
const BASE: &str = r#"
class Vec2{constructor(x,y){if(typeof x==='object'&&x){this.x=x.x;this.y=x.y}else{this.x=x||0;this.y=y===undefined?(x||0):y}}
 _(o,f){return typeof o==='object'?new Vec2(f(this.x,o.x),f(this.y,o.y)):new Vec2(f(this.x,o),f(this.y,o))}
 add(o){return this._(o,(a,b)=>a+b)}subtract(o){return this._(o,(a,b)=>a-b)}multiply(o){return this._(o,(a,b)=>a*b)}divide(o){return this._(o,(a,b)=>a/b)}
 length(){return Math.hypot(this.x,this.y)}lengthSqr(){return this.x*this.x+this.y*this.y}normalize(){const l=this.length()||1;return this.divide(l)}dot(o){return this.x*o.x+this.y*o.y}mix(o,t){return this._(o,(a,b)=>a+(b-a)*t)}copy(){return new Vec2(this)}min(o){return this._(o,Math.min)}max(o){return this._(o,Math.max)}abs(){return new Vec2(Math.abs(this.x),Math.abs(this.y))}equals(o){return this.x===o.x&&this.y===o.y}toString(){return this.x+' '+this.y}}
class Vec3{constructor(x,y,z){if(typeof x==='string'){const p=x.split(' ').map(Number);this.x=p[0]||0;this.y=p[1]||0;this.z=p[2]||0}else if(typeof x==='object'&&x){this.x=x.x;this.y=x.y;this.z=x.z===undefined?(y||0):x.z}else{this.x=x||0;this.y=y===undefined?(x||0):y;this.z=z===undefined?(y===undefined?(x||0):0):z}}
 get r(){return this.x}set r(v){this.x=v}get g(){return this.y}set g(v){this.y=v}get b(){return this.z}set b(v){this.z=v}
 _(o,f){return typeof o==='object'?new Vec3(f(this.x,o.x),f(this.y,o.y),f(this.z,o.z===undefined?0:o.z)):new Vec3(f(this.x,o),f(this.y,o),f(this.z,o))}
 add(o){return this._(o,(a,b)=>a+b)}subtract(o){return this._(o,(a,b)=>a-b)}multiply(o){return this._(o,(a,b)=>a*b)}divide(o){return this._(o,(a,b)=>a/b)}
 length(){return Math.hypot(this.x,this.y,this.z)}lengthSqr(){return this.x*this.x+this.y*this.y+this.z*this.z}normalize(){const l=this.length()||1;return this.divide(l)}dot(o){return this.x*o.x+this.y*o.y+this.z*o.z}cross(o){return new Vec3(this.y*o.z-this.z*o.y,this.z*o.x-this.x*o.z,this.x*o.y-this.y*o.x)}mix(o,t){return this._(o,(a,b)=>a+(b-a)*t)}copy(){return new Vec3(this)}min(o){return this._(o,Math.min)}max(o){return this._(o,Math.max)}abs(){return new Vec3(Math.abs(this.x),Math.abs(this.y),Math.abs(this.z))}equals(o){return this.x===o.x&&this.y===o.y&&this.z===o.z}toString(){return this.x+' '+this.y+' '+this.z}}
const Vec4=Vec3;
const WEMath={smoothStep:(a,b,x)=>{x=Math.min(1,Math.max(0,(x-a)/(b-a)));return x*x*(3-2*x)},mix:(a,b,t)=>a+(b-a)*t,clamp:(v,a,b)=>Math.min(b,Math.max(a,v)),deg2rad:Math.PI/180,rad2deg:180/Math.PI};
const WEVector={angleVector2:a=>new Vec2(Math.cos(a*Math.PI/180),Math.sin(a*Math.PI/180)),vectorAngle2:v=>Math.atan2(v.y,v.x)*180/Math.PI};
const WEColor={hsv2rgb:h=>{const f=n=>{const k=(n+h.x*6)%6;return h.z-h.z*h.y*Math.max(0,Math.min(k,4-k,1))};return new Vec3(f(5),f(3),f(1))},rgb2hsv:c=>{const M=Math.max(c.x,c.y,c.z),m=Math.min(c.x,c.y,c.z),d=M-m;let h=0;if(d){h=M===c.x?((c.y-c.z)/d+6)%6:M===c.y?(c.z-c.x)/d+2:(c.x-c.y)/d+4}return new Vec3(h/6,M?d/M:0,M)},normalizeColor:c=>c.divide?c.divide(255):new Vec3(c.x/255,c.y/255,c.z/255),expandColor:c=>new Vec3(c.x*255,c.y*255,c.z*255)};
const nada=()=>{};const console={log:nada,error:nada,warn:nada};
const shared={};const _guardado={};const localStorage={LOCATION_GLOBAL:0,LOCATION_SCREEN:1,get:k=>_guardado[k],set:(k,v)=>{_guardado[k]=v},delete:k=>{delete _guardado[k]},clear:nada};
const _bufs=[];const _tempos=[];
const engine={runtime:0,frametime:0.016,timeOfDay:0,screenResolution:new Vec2(1920,1080),canvasSize:new Vec2(1920,1080),userProperties:{},AUDIO_RESOLUTION_16:16,AUDIO_RESOLUTION_32:32,AUDIO_RESOLUTION_64:64,
 registerAudioBuffers:n=>{const b={left:new Array(n).fill(0),right:new Array(n).fill(0),average:new Array(n).fill(0)};_bufs.push([n,b]);return b},isDesktopDevice:()=>true,isMobileDevice:()=>false,isWallpaper:()=>true,isScreensaver:()=>false,isRunningInEditor:()=>false,isPortrait:()=>false,isLandscape:()=>true,openUserShortcut:nada,
 setTimeout:(f,ms)=>{const x={f,t:engine.runtime+ms/1000,r:0};_tempos.push(x);return()=>{x.f=null}},setInterval:(f,ms)=>{const x={f,t:engine.runtime+ms/1000,r:ms/1000};_tempos.push(x);return()=>{x.f=null}}};
const input={cursorScreenPosition:new Vec2(0,0),cursorWorldPosition:new Vec3(0,0,0),cursorLeftDown:false};
const MediaPlaybackEvent={PLAYBACK_STOPPED:0,PLAYBACK_PLAYING:1,PLAYBACK_PAUSED:2};
let _sujo=null;const _marca=(k,v)=>{(_sujo||(_sujo={}))[k]=v&&typeof v==='object'?(v.z===undefined?[v.x,v.y]:[v.x,v.y,v.z]):v};
const _copia=v=>v&&typeof v==='object'?v.copy():v;
class _Anim{constructor(c,k,d){this._k=c.id+'.anim.'+k;this.name=d.name||'';this._r=d.rate;this._b=d.blend;this._v=d.visible;this.fps=d.fps||30;this.frameCount=d.n||1;this._t=true}
 get rate(){return this._r}set rate(v){if(v!==this._r){this._r=v;if(this._t)_marca(this._k+'.rate',v)}}get blend(){return this._b}set blend(v){if(v!==this._b){this._b=v;_marca(this._k+'.blend',v)}}get visible(){return this._v}set visible(v){this._v=v;_marca(this._k+'.visible',!!v)}
 play(){this._t=true;_marca(this._k+'.rate',this._r)}pause(){this._t=false;_marca(this._k+'.rate',0)}stop(){this.pause();this.setFrame(0)}isPlaying(){return this._t}setFrame(f){_marca(this._k+'.frame',f)}getFrame(){return 0}addEndedCallback(){}}
const _solta=()=>({rate:1,blend:1,visible:true,frame:0,frameCount:1,fps:30,play:nada,pause:nada,stop:nada,isPlaying:()=>true,setFrame:nada,getFrame:()=>0,addEndedCallback:nada});
class _Camada{constructor(d){this.id=d.id;this.name=d.name;this._v={visible:d.visible,alpha:d.alpha,origin:new Vec3(d.origin),scale:new Vec3(d.scale),angles:new Vec3(d.angles),color:new Vec3(d.color),text:d.text||'',volume:d.volume||0,size:new Vec2(d.size[0],d.size[1])};this._a=(d.anims||[]).map((a,k)=>new _Anim(this,k,a));this._n=d.ossos||0;this._o=[];this._pai=d.pai;this._toca=!d.mudo}
 getBoneCount(){return this._n}getLocalBoneAngles(i){_ossos[this.id]=1;const z=this._o[i]||0;return new Vec3(0,0,z)}setLocalBoneAngles(i,a){_marca(this.id+'.osso.'+i,a.z)}getBoneIndex(){return -1}getLocalBoneOrigin(){return new Vec3(0,0,0)}setLocalBoneOrigin(){}
 getAnimationLayer(k){if(typeof k==='string')return this._a.find(a=>a.name===k)||_solta();return this._a[k]||_solta()}getAnimationLayerCount(){return this._a.length}createAnimationLayer(){return _solta()}playSingleAnimation(){return _solta()}
 getTextureAnimation(){return _solta()}getAnimation(){return _solta()}getVideoTexture(){return _solta()}getEffect(){return{visible:true,getMaterial:()=>({})}}getEffectCount(){return 0}getMaterial(){return{}}getTransformMatrix(){return null}getAttachmentOrigin(){return this.origin}getAttachmentIndex(){return -1}
 getParent(){return _cams.find(c=>c.id===this._pai)}getChildren(){return _cams.filter(c=>c._pai===this.id)}setParent(){}getInitialLayerConfig(){return{}}
 play(){this._toca=true;_marca(this.id+'.volume',this._v.volume)}pause(){this._toca=false;_marca(this.id+'.volume',0)}stop(){this.pause()}isPlaying(){return this._toca}}
for(const p of['visible','alpha','origin','scale','angles','color','text','volume','size'])Object.defineProperty(_Camada.prototype,p,{get(){return _copia(this._v[p])},set(v){if(p!=='visible'&&p!=='alpha'&&p!=='text'&&p!=='volume'&&typeof v!=='object')v=new Vec3(v);this._v[p]=v;if(p==='volume'&&!this._toca)return;_marca(this.id+'.'+p,v)}});
let _cams=[];const _ossos={};
const _vazia=()=>new _Camada({id:-1,name:'',visible:true,alpha:1,origin:[0,0,0],scale:[1,1,1],angles:[0,0,0],color:[1,1,1],size:[1,1]});
function _montar(l){_cams=l.map(d=>{for(const k of['origin','scale','angles','color'])d[k]=d[k].join(' ');return new _Camada(d)})}
function _giros(o){for(const c of _cams)if(o[c.id])c._o=o[c.id]}
const thisScene={getLayer:n=>_cams.find(typeof n==='number'?(c=>c===_cams[n]):(c=>c.name===n))||null,getLayerByID:n=>_cams.find(c=>c.id==n)||null,enumerateLayers:()=>_cams.slice(),getLayerCount:()=>_cams.length,createLayer:_vazia,destroyLayer:nada,sortLayer:nada,getLayerIndex:c=>_cams.indexOf(typeof c==='string'?_cams.find(x=>x.name===c):c),getInitialLayerConfig:()=>({}),getCameraTransforms:()=>({eye:new Vec3(0,0,1),center:new Vec3(0,0,0),up:new Vec3(0,1,0),zoom:1}),setCameraTransforms:nada,on:nada,bloom:false,cameraparallax:false,clearcolor:new Vec3(0,0,0)};
function createScriptProperties(){const o={};const p={finish:()=>o};for(const k of['Slider','Checkbox','Text','Combo','Color','File','Directory'])p['add'+k]=c=>{let v=c.value;if(k==='Combo'&&v===undefined)v=c.options&&c.options[0]&&c.options[0].value;if(k==='Color'&&typeof v==='string')v=new Vec3(v);o[c.name]=v;return p};return p}
const _s={};let _up='';let _md=null,_bt=false;
function _carregar(k,f,ps){const c=_cams.find(c=>c.id==k.split('.')[0])||_vazia();const m=f(c,c);m.c=c;m.p=k.split('.').slice(1).join('.');for(const n in ps||{}){let v=ps[n];if(v&&typeof v==='object'&&'value'in v)v=v.user&&engine.userProperties[v.user]!==undefined?engine.userProperties[v.user]:v.value;if(m.scriptProperties&&n in m.scriptProperties)m.scriptProperties[n]=m.scriptProperties[n]instanceof Vec3?new Vec3(v):v}_s[k]=m}
function _todos(n,e){for(const k in _s){const m=_s[k];if(m.i&&m[n])try{m[n](e)}catch(x){}}}
function _midia(e){const a=_md||{};_md=e;if(a.state!==e.state)_todos('mediaPlaybackChanged',{state:e.state});if(a.title!==e.title||a.artist!==e.artist)_todos('mediaPropertiesChanged',e);if(a.hasThumbnail!==e.hasThumbnail||a.title!==e.title)_todos('mediaThumbnailChanged',e);_todos('mediaTimelineChanged',e)}
function _botao(b){if(b===_bt)return;_bt=b;input.cursorLeftDown=b;const e={button:0,worldPosition:input.cursorWorldPosition,screenPosition:input.cursorScreenPosition};if(b)_todos('cursorDown',e);else{_todos('cursorUp',e);_todos('cursorClick',e)}}
function _quadro(t,dt,up,au,rx,ry,w,h){engine.runtime=t;engine.frametime=dt;if(up){const us=JSON.stringify(up);const v=engine.userProperties,d={};for(const n in up)if(JSON.stringify(v[n])!==JSON.stringify(up[n]))d[n]=up[n];engine.userProperties=up;const pri=!_up;_up=us;if(!pri)_todos('applyUserProperties',d)}engine.screenResolution=new Vec2(w,h);engine.canvasSize=new Vec2(w,h);const d=new Date();engine.timeOfDay=(d.getHours()*3600+d.getMinutes()*60+d.getSeconds())/86400;input.cursorScreenPosition=new Vec2(rx*w,ry*h);input.cursorWorldPosition=new Vec3(rx*w,(1-ry)*h,0);
 if(au)for(const[n,b]of _bufs){const q=64/n;for(let i=0;i<n;i++){let l=0,r=0;for(let k=0;k<q;k++){l=Math.max(l,au[i*q+k]);r=Math.max(r,au[64+i*q+k])}b.left[i]=l;b.right[i]=r;b.average[i]=(l+r)/2}}
 for(let i=_tempos.length-1;i>=0;i--){const x=_tempos[i];if(!x.f){_tempos.splice(i,1);continue}if(t>=x.t){const f=x.f;if(x.r)x.t=t+x.r;else _tempos.splice(i,1);f()}}}
function _rodar(k,s){const m=_s[k];let v=JSON.parse(s);if(Array.isArray(v)){v=v.length>2?new Vec3(v[0],v[1],v[2]):v.length===2?new Vec2(v[0],v[1]):v[0]}
 let r;if(!m.i){m.i=1;if(m.init){const q=m.init(v);if(q!==undefined)v=q}if(m.applyUserProperties)m.applyUserProperties(engine.userProperties);if(_md){if(m.mediaStatusChanged)m.mediaStatusChanged({enabled:true});if(m.mediaPlaybackChanged)m.mediaPlaybackChanged(_md);if(m.mediaPropertiesChanged)m.mediaPropertiesChanged(_md);if(m.mediaThumbnailChanged)m.mediaThumbnailChanged(_md)}m.v=v}
 if(!m.update)r=m.v===undefined?v:m.v;else{r=m.update(m.u===undefined?v:m.u);if(r===undefined)r=v;m.u=r}
 if(m.p in m.c._v&&r!==null&&r!==undefined)m.c._v[m.p]=r;
 if(r&&typeof r==='object')r=r.z===undefined?[r.x,r.y]:[r.x,r.y,r.z];const q=_sujo;_sujo=null;return JSON.stringify(q?{r,s:q}:{r})}
"#;
impl Motor {
    pub fn novo(w: f32, h: f32) -> Option<Motor> {
        let rt = Runtime::new().ok()?;
        rt.set_memory_limit(48 << 20);
        rt.set_max_stack_size(512 << 10);
        let fim = Rc::new(std::cell::Cell::new(f64::MAX));
        let f = fim.clone();
        rt.set_interrupt_handler(Some(Box::new(move || crate::som::agora() > f.get())));
        let cx = Context::full(&rt).ok()?;
        cx.with(|c| c.eval::<(), _>(format!("{BASE}\nengine.screenResolution=new Vec2({w},{h});"))).ok()?;
        Some(Motor { cx, _rt: rt, tem: RefCell::default(), ruins: RefCell::default(), fim, quadro: std::cell::Cell::new(-1.0), sujo: RefCell::default(), novas: std::cell::Cell::new(true), ouve: std::cell::Cell::new(false) })
    }
    /// Avisa os scripts: lista de camadas, musica tocando, botao do mouse, giros dos ossos.
    pub fn chamar(&self, f: &str, v: &Value) { self.fim.set(crate::som::agora() + 0.25); let _ = self.cx.with(|c| c.eval::<(), _>(format!("{f}({v})")).catch(&c).map_err(|e| { if std::env::args().any(|a| a == "--foto") { eprintln!("{f}: {e}"); } })); }
    /// Camadas cujos ossos algum script le.
    pub fn quer_ossos(&self) -> Vec<i64> { self.cx.with(|c| c.eval::<String, _>("Object.keys(_ossos).join(' ')").unwrap_or_default()).split(' ').filter_map(|x| x.parse().ok()).collect() }
    #[allow(clippy::too_many_arguments)]
    pub fn rodar(&self, k: &str, src: &str, ps: &Value, v: &Value, t: f64, props: &HashMap<String, Value>, au: &[f32], rato: [f32; 2]) -> Option<Value> {
        if self.ruins.borrow().contains(k) { return None; }
        let kj = serde_json::to_string(k).ok()?;
        self.fim.set(crate::som::agora() + 0.25);
        let r = self.cx.with(|c| -> Result<Option<String>, String> {
            let ev = |s: String| c.eval::<(), _>(s).catch(&c).map_err(|e| e.to_string());
            if self.quadro.get() != t {
                let dt = if self.quadro.get() < 0.0 { 0.016 } else { (t - self.quadro.get()).clamp(0.0, 0.25) };
                self.quadro.set(t);
                ev(format!("_quadro({t},{dt},{},{},{},{},engine.screenResolution.x,engine.screenResolution.y)", if self.novas.replace(false) { serde_json::to_string(props).unwrap_or("{}".into()) } else { "null".into() }, if self.ouve.get() { serde_json::to_string(au).unwrap_or("null".into()) } else { "null".into() }, rato[0], rato[1]))?;
            }
            if self.tem.borrow_mut().insert(k.into()) {
                if src.contains("registerAudioBuffers") { self.ouve.set(true); }
                // os modulos deles viram uma funcao que devolve o que exportam
                let mut s = String::new();
                for l in src.replace('\u{a0}', " ").lines() { let x = l.trim_start(); if x.starts_with("import ") { continue; } let y = x.strip_prefix("export default ").or_else(|| x.strip_prefix("export ")); s += y.unwrap_or(l); s.push('\n'); }
                ev(format!("_carregar({kj},function(thisLayer,thisObject){{'use strict';\n{s}\nreturn{{update:typeof update==='undefined'?null:update,init:typeof init==='undefined'?null:init,applyUserProperties:typeof applyUserProperties==='undefined'?null:applyUserProperties,mediaPlaybackChanged:typeof mediaPlaybackChanged==='undefined'?null:mediaPlaybackChanged,mediaPropertiesChanged:typeof mediaPropertiesChanged==='undefined'?null:mediaPropertiesChanged,mediaThumbnailChanged:typeof mediaThumbnailChanged==='undefined'?null:mediaThumbnailChanged,mediaTimelineChanged:typeof mediaTimelineChanged==='undefined'?null:mediaTimelineChanged,mediaStatusChanged:typeof mediaStatusChanged==='undefined'?null:mediaStatusChanged,cursorDown:typeof cursorDown==='undefined'?null:cursorDown,cursorUp:typeof cursorUp==='undefined'?null:cursorUp,cursorClick:typeof cursorClick==='undefined'?null:cursorClick,scriptProperties:typeof scriptProperties==='undefined'?null:scriptProperties}}}},{})", if ps.is_null() { "{}".into() } else { ps.to_string() }))?;
            }
            let f: Function = c.globals().get("_rodar").map_err(|e| e.to_string())?;
            f.call::<_, Option<String>>((k, v.to_string())).catch(&c).map_err(|e| e.to_string())
        });
        match r { Ok(s) => { let mut v: Value = s.and_then(|s| serde_json::from_str(&s).ok())?; if let Some(o) = v["s"].as_object() { self.sujo.borrow_mut().extend(o.iter().map(|(k, v)| (k.clone(), v.clone()))); } let r = v["r"].take(); (!r.is_null()).then_some(r) } Err(e) => { if std::env::args().any(|a| a == "--foto") { eprintln!("script {k}: {e}"); } self.ruins.borrow_mut().insert(k.into()); None } }
    }
}
