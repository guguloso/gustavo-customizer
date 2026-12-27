//! Plugins: um arquivo `.plugin` (JavaScript) que poe um item na barra, um widget na area de trabalho, ou os dois. O plugin nao desenha nada sozinho:
//! ele devolve uma lista do que quer na tela e nos desenhamos. Roda isolado (sem arquivo, sem programa), e so fala com os sites que declarar no alto.
use crate::win::Foto;
use crate::{acoes, ajustes::dados, casca::*, ic, midia, papel, ui::*, win};
use rquickjs::{CatchResultExt, Context, Runtime};
use serde_json::{json, Map, Value};
use std::{cell::Cell, collections::HashMap, path::PathBuf, rc::Rc, sync::{Arc, Mutex}, time::{Duration, Instant, SystemTime}};
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};

pub const EXT: &str = "plugin";
const PRONTOS: &[(&str, &str)] = &[("Relógio", include_str!("../res/plugins/Relogio.js")), ("Tocando agora", include_str!("../res/plugins/Tocando agora.js")), ("Monitor do PC", include_str!("../res/plugins/Monitor do PC.js")), ("Calendário", include_str!("../res/plugins/Calendario.js")), ("Foco", include_str!("../res/plugins/Foco.js")), ("Dólar", include_str!("../res/plugins/Dolar.js")), ("Hora de vidro", include_str!("../res/plugins/Hora de vidro.js")), ("Clima de vidro", include_str!("../res/plugins/Clima de vidro.js")), ("Calendário de vidro", include_str!("../res/plugins/Calendário de vidro.js")), ("Ponteiros de vidro", include_str!("../res/plugins/Ponteiros de vidro.js")), ("Música de vidro", include_str!("../res/plugins/Música de vidro.js"))];
pub fn pasta() -> PathBuf { let p = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("plugins"))).unwrap_or_else(|| dados().join("plugins")); if !p.is_dir() { let _ = std::fs::create_dir_all(&p); trazer_prontos(&p); } p }
fn trazer_prontos(p: &std::path::Path) { for (n, s) in PRONTOS { let a = p.join(format!("{n}.{EXT}")); if !a.exists() { let _ = std::fs::write(a, s); } } }
/// O guia, em portugues, ao lado dos plugins.
pub fn guia() -> PathBuf { let p = pasta().join("Como fazer.txt"); let _ = std::fs::write(&p, include_str!("../res/plugins/Como.txt").replace("\r\n", "\n").replace('\n', "\r\n")); p }
/// Um dos nossos, se ainda nao estiver na pasta.
pub fn trazer_um(n: &str) { if let Some(p) = PRONTOS.iter().find(|p| p.0 == n) { let a = arquivo(n); if !a.exists() { let _ = std::fs::write(a, p.1); } } }
pub fn trazer() { trazer_prontos(&pasta()); }
pub fn arquivo(n: &str) -> PathBuf { pasta().join(format!("{n}.{EXT}")) }

// o que a pessoa escolheu ------------------------------------------------------
fn guardado() -> PathBuf { dados().join("plugins.json") }
pub fn hora() -> Option<SystemTime> { std::fs::metadata(guardado()).and_then(|m| m.modified()).ok() }
pub fn ler() -> Value { std::fs::read_to_string(guardado()).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).filter(|v| v.is_object()).unwrap_or(json!({})) }
/// Muda uma coisa de um plugin. Rele antes de gravar: a barra e o app escrevem aqui.
pub fn por(n: &str, k: &str, v: Value) { let mut j = ler(); if !j[n].is_object() { j[n] = json!({}); } j[n][k] = v; guardar(&j); }
pub fn guardar(j: &Value) { let t = dados().join("plugins.novo"); if std::fs::write(&t, serde_json::to_string_pretty(j).unwrap()).is_ok() { let _ = std::fs::rename(t, guardado()); } }
pub fn ligado(n: &str) -> bool { ler()[n]["on"] == true }
fn memoria() -> PathBuf { dados().join("plugins_dados.json") }

#[derive(Clone, Default)] pub struct Opcao { pub k: String, pub nome: String, pub tipo: String, pub padrao: Value, pub de: f64, pub ate: f64, pub lista: Vec<String> }
#[derive(Clone, Default)] pub struct Ficha { pub nome: String, pub autor: String, pub sobre: String, pub sites: Vec<String>, pub op: Vec<Opcao>, pub widget: Option<(f32, f32, f32)>, pub barra: bool, pub erro: String, pub previa: Vec<Value> }
fn sites(s: &str) -> Vec<String> { crate::visual::cabeca(s, "internet").split(',').map(|x| x.trim().to_lowercase()).filter(|x| x.contains('.') && !x.starts_with('.') && x.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-') && x.chars().any(|c| c.is_ascii_alphabetic())).take(4).collect() }
/// Roda uma vez para saber o que ele e (nome, opcoes, tamanho) e tirar uma previa. Sem internet.
pub fn conferir(s: &str) -> Ficha {
    let c = |k| crate::visual::cabeca(s, k);
    let mut f = Ficha { nome: c("nome"), autor: c("autor"), sobre: c("sobre"), sites: sites(s), ..Default::default() };
    match Motor::novo(s, &json!({}), &json!({})) {
        Ok(m) => { f.op = m.op.clone(); f.widget = m.widget; f.barra = m.barra; m.dados(&mostra()); if m.widget.is_some() { match m.pedir("_desenhar(3.2)".into()) { Ok(s) => f.previa = serde_json::from_str(&s).unwrap_or_default(), Err(e) => f.erro = e } } if f.erro.is_empty() && m.barra { if let Err(e) = m.pedir("_barra(3.2)".into()) { f.erro = e; } } if f.widget.is_none() && !f.barra { f.erro = "falta chamar widget(...) ou barra(...)".into(); } }
        Err(e) => f.erro = e,
    }
    f
}
fn mostra() -> Value { let n = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }; json!({"pc": {"cpu": 24, "memoria": 58, "baixando": 320, "enviando": 40}, "musica": {"titulo": "Nome da música", "artista": "Artista", "tocando": true, "pos": 64, "dur": 180, "linha": "O verso que toca agora", "proxima": "O verso que vem depois"}, "hora": hora_js(&n), "clima": {"temp": "24°", "desc": "Poucas nuvens", "cidade": "São Paulo"}, "tema": {"acento": format!("#{:06x}", acento()), "claro": claro()}, "mouse": {"x": -1, "y": -1, "dentro": false}}) }
fn hora_js(n: &SYSTEMTIME) -> Value { json!({"h": n.wHour, "m": n.wMinute, "s": n.wSecond, "dia": n.wDay, "mes": n.wMonth, "ano": n.wYear, "semana": n.wDayOfWeek}) }

const BASE: &str = r##"
const _f={},_ped=[],_ac=[],_red={};let _def={},_mud=false,_l=[];
const pc={},musica={},hora={},clima={},tema={},mouse={};let t=0;
const {sin,cos,abs,min,max,floor,round,sqrt,pow,PI,random}=Math;
const mistura=(a,b,x)=>{const p=c=>[1,3,5].map(i=>parseInt(c.slice(i,i+2),16));const q=p(a),r=p(b);return '#'+q.map((v,i)=>round(v+(r[i]-v)*min(1,max(0,x))).toString(16).padStart(2,'0')).join('')};
const cor=(h,s=100,l=60)=>{h=((h%360)+360)%360;s/=100;l/=100;const f=n=>{const k=(n+h/30)%12;return round(255*(l-s*min(l,1-l)*max(-1,min(k-3,9-k,1)))).toString(16).padStart(2,'0')};return '#'+f(0)+f(8)+f(4)};
const opcoes=d=>{_def=d||{}};
const op=new Proxy({},{get(a,k){const d=_def[k];if(!d)return undefined;const v=_val[k];return v===undefined||typeof v!==typeof d.padrao?d.padrao:v}});
const _fn=(n,f)=>{if(typeof f!=='function')throw Error(n+' precisa de uma função');_f[n]=f};
const widget=(m,f)=>{_fn('widget',f);_f.medida=m||{}};
const barra=f=>_fn('barra',f),clique=f=>_fn('clique',f),cliqueBarra=f=>_fn('cliqueBarra',f);
const guardar=(k,v)=>{_mem[k]=v;_mud=true},lembrar=(k,p)=>_mem[k]===undefined?p:_mem[k];
const pedir=(u,min=10)=>{if(!_ped.some(p=>p[0]===u))_ped.push([String(u),+min||10]);return _red[u]===undefined?null:_red[u]};
let _tocou=false;const abrir=u=>{if(_tocou)_ac.push(['abrir',String(u)])},fazer=n=>{if(_tocou)_ac.push(['fazer',String(n)])};
const c={ret:(x,y,l,a,o={})=>{_l.push(['r',x,y,l,a,o.canto||0,o.cor||'#ffffff',o.op??1,o.cor2||'',o.borda||''])},bola:(x,y,r,o={})=>{_l.push(['b',x,y,r,o.cor||'#ffffff',o.op??1])},
linha:(x1,y1,x2,y2,o={})=>{_l.push(['l',x1,y1,x2,y2,o.grossura||2,o.cor||'#ffffff',o.op??1])},anel:(x,y,r,v,o={})=>{_l.push(['a',x,y,r,v,o.grossura||6,o.cor||'acento',o.op??1])},
texto:(s,x,y,o={})=>{_l.push(['t',String(s),x,y,o.tamanho||14,o.peso||500,o.cor||'#ffffff',o.op??1,o.lado||'esquerda',o.largura||0])},icone:(n,x,y,o={})=>{_l.push(['i',String(n),x,y,o.tamanho||18,o.cor||'#ffffff',o.op??1])},
capa:(x,y,l,o={})=>{_l.push(['c',x,y,l,o.canto??10,o.op??1])},fundo:(o={})=>{_l.push(['f',o.cor||'#17171b',o.op??0.72,o.canto??22,o.borda??0.12])},vidro:(x,y,l,a,o={})=>{_l.push(['v',x,y,l,a,o.canto??22,o.cor||'',o.op??0.25])},trilha:(p,o={})=>{_l.push(['p',p,o.grossura||2,o.cor||'acento',o.op??1])}};
const _dados=d=>{Object.assign(pc,d.pc);Object.assign(musica,d.musica);Object.assign(hora,d.hora);Object.assign(clima,d.clima);Object.assign(tema,d.tema);Object.assign(mouse,d.mouse);return ''};
const _desenhar=x=>{t=x;_l=[];_f.widget(c);return JSON.stringify(_l.slice(0,600))};
const _barra=x=>{t=x;let r=_f.barra();if(r===null||r===undefined)r='';if(typeof r!=='object')r={texto:String(r)};return JSON.stringify({texto:String(r.texto??''),cor:r.cor||'',icone:r.icone||''})};
const _tocar=(n,x,y)=>{_tocou=true;try{if(_f[n])_f[n](x,y)}finally{_tocou=false}return ''};
const _sai=()=>{const r=JSON.stringify({p:_ped.splice(0),a:_ac.splice(0),m:_mud?_mem:null});_mud=false;return r};
const _chegou=(u,s)=>{try{_red[u]=JSON.parse(s)}catch(e){_red[u]=s}return ''};
const _ficha=()=>{const m=_f.medida;return JSON.stringify({w:m?[+m.largura||200,+m.altura||100,+m.quadros||1]:null,b:!!_f.barra,o:Object.entries(_def).map(([k,d])=>({k,nome:d.nome||k,padrao:d.padrao,de:+d.de||0,ate:+d.ate||100,lista:d.lista||[],tipo:d.lista?'lista':typeof d.padrao==='boolean'?'chave':typeof d.padrao==='number'?'numero':/^#[0-9a-f]{6}$/i.test(d.padrao)?'cor':'texto'}))})};
"##;
struct Motor { cx: Context, _rt: Runtime, fim: Rc<Cell<f64>>, op: Vec<Opcao>, widget: Option<(f32, f32, f32)>, barra: bool }
impl Motor {
    fn novo(s: &str, val: &Value, mem: &Value) -> Result<Motor, String> {
        if s.len() > 120_000 { return Err("o plugin passa de 120 KB".into()); }
        let rt = Runtime::new().map_err(|e| e.to_string())?;
        rt.set_memory_limit(24 << 20);
        rt.set_max_stack_size(256 << 10);
        let fim = Rc::new(Cell::new(crate::som::agora() + 0.4));
        let f = fim.clone();
        rt.set_interrupt_handler(Some(Box::new(move || crate::som::agora() > f.get())));
        let cx = Context::full(&rt).map_err(|e| e.to_string())?;
        let j = |v: &Value| if v.is_object() { v.to_string() } else { "{}".into() };
        let r = cx.with(|c| -> Result<String, String> {
            c.eval::<(), _>(format!("const _val={},_mem={};{BASE}", j(val), j(mem))).catch(&c).map_err(|e| e.to_string())?;
            c.eval::<(), _>(s).catch(&c).map_err(|e| crate::visual::limpar_erro(&e.to_string(), true))?;
            c.eval::<String, _>("_ficha()").catch(&c).map_err(|e| e.to_string())
        })?;
        let v: Value = serde_json::from_str(&r).map_err(|e| e.to_string())?;
        let n = |v: &Value, d: f64| v.as_f64().unwrap_or(d) as f32;
        let widget = v["w"].is_array().then(|| (n(&v["w"][0], 200.0).clamp(40.0, 1200.0), n(&v["w"][1], 100.0).clamp(30.0, 900.0), n(&v["w"][2], 1.0).clamp(0.1, 30.0)));
        let op = v["o"].as_array().into_iter().flatten().take(20).map(|o| Opcao { k: o["k"].as_str().unwrap_or("").into(), nome: o["nome"].as_str().unwrap_or("").chars().take(60).collect(), tipo: o["tipo"].as_str().unwrap_or("").into(), padrao: o["padrao"].clone(), de: o["de"].as_f64().unwrap_or(0.0), ate: o["ate"].as_f64().unwrap_or(100.0), lista: o["lista"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(|s| s.to_string())).take(6).collect() }).collect();
        Ok(Motor { cx, _rt: rt, fim, op, widget, barra: v["b"] == true })
    }
    fn pedir(&self, s: String) -> Result<String, String> { self.fim.set(crate::som::agora() + 0.05); self.cx.with(|c| c.eval::<String, _>(s).catch(&c).map_err(|e| crate::visual::limpar_erro(&e.to_string(), false))) }
    fn dados(&self, d: &Value) { let _ = self.pedir(format!("_dados({d})")); }
}

// desenho ------------------------------------------------------------------------
fn cor_js(v: &Value, op: &Value) -> Cor { let s = v.as_str().unwrap_or(""); Cor(match s { "acento" => acento(), "texto" => if claro() { 0x141418 } else { 0xfffffe }, _ => crate::visual::hex(s).unwrap_or(0xffffff) }, op.as_f64().unwrap_or(1.0).clamp(0.0, 1.0) as f32) }
fn icone_js(n: &str) -> char { match n { "tocar" => ic::PLAY, "pausar" => ic::PAUSE, "proxima" => ic::AVANCA, "anterior" => ic::VOLTA, "som" => ic::SOM, "mudo" => ic::SOM_M, "nota" => ic::L_NOTA, "sol" => ic::L_SOL, "lua" => ic::L_LUA, "cpu" => ic::CPU, "memoria" => ic::MEMORY, "rede" => ic::L_REDE, "bluetooth" => ic::L_BT, "energia" => ic::L_ENERGIA, "cadeado" => ic::L_CADEADO, "calculadora" => ic::L_CALC, "baixar" => ic::L_BAIXAR, "ajustes" => ic::L_AJUSTES, "paleta" => ic::L_PALETA, "tela" => ic::L_TELA, "sino" => ic::SINO, "lupa" => ic::LUPA_B, "globo" => ic::GLOBO, "coracao" => ic::CORACAO_C, "imagem" => ic::IMAGEM, "lixeira" => ic::TRASH, "varinha" => ic::VARINHA, _ => ic::PILL } }
/// Desenha a lista que o plugin devolveu dentro de `q` (que tem o tamanho dele vezes `k`).
pub fn desenhar(u: &mut Ui, l: &[Value], q: R, k: f32, capa: Option<&ID2D1Bitmap>) { desenhar_com(u, l, q, k, capa, &[]) }
/// `vid`: os vidros ja prontos, na ordem em que aparecem na lista. Sem eles (na previa) o vidro e so um tom claro.
fn desenhar_com(u: &mut Ui, l: &[Value], q: R, k: f32, capa: Option<&ID2D1Bitmap>, vid: &[Option<ID2D1Bitmap>]) {
    let mut nv = 0;
    let fx = std::mem::replace(&mut u.fixo, true);
    u.recortar(q);
    for v in l {
        let n = |i: usize| (v[i].as_f64().unwrap_or(0.0) as f32).clamp(-4000.0, 4000.0);
        let (x, y) = (q.x + n(1) * k, q.y + n(2) * k);
        match v[0].as_str().unwrap_or("") {
            "f" => { let z = n(3) * k; u.ret(q, z, cor_js(&v[1], &v[2])); if n(4) > 0.0 { u.borda(q, z, Cor(0xffffff, n(4).min(1.0)), 1.0); } }
            "r" => { let a = r(x, y, n(3) * k, n(4) * k); let z = (n(5) * k).min(a.h / 2.0).max(0.0); if a.w <= 0.0 || a.h <= 0.0 { continue; } let (c1, c2) = (cor_js(&v[6], &v[7]), v[8].as_str().unwrap_or("")); if c2.is_empty() { u.ret(a, z, c1); } else { u.degrade(a, z, c1, cor_js(&v[8], &v[7]), false); } if v[9].as_str().is_some_and(|s| !s.is_empty()) { u.borda(a, z, cor_js(&v[9], &v[7]), 1.2); } }
            "v" => {
                let a = r(x, y, n(3) * k, n(4) * k);
                if a.w < 4.0 || a.h < 4.0 { continue; }
                let z = (n(5) * k).clamp(0.0, a.h / 2.0);
                match vid.get(nv) { Some(Some(b)) => u.bmp2(b, a, None, 1.0), _ => { let c = v[6].as_str().filter(|s| !s.is_empty()).map_or(Cor(if claro() { 0xffffff } else { 0x24242c }, if claro() { 0.6 } else { 0.5 }), |_| cor_js(&v[6], &json!(0.6))); u.ret(a, z, c); u.borda(a, z, Cor(0xffffff, 0.25), 1.0); } }
                nv += 1;
            }
            "b" => u.bola(x, y, (n(3) * k).max(0.0), cor_js(&v[4], &v[5])),
            "l" => u.trilha(&[(x, y), (q.x + n(3) * k, q.y + n(4) * k)], cor_js(&v[6], &v[7]), n(5) * k),
            "a" => u.anel(x, y, (n(3) * k).max(1.0), n(5) * k, n(4).clamp(0.0, 1.0), cor_js(&v[6], &v[7])),
            "p" => { let p: Vec<(f32, f32)> = v[1].as_array().into_iter().flatten().take(400).map(|p| (q.x + p[0].as_f64().unwrap_or(0.0) as f32 * k, q.y + p[1].as_f64().unwrap_or(0.0) as f32 * k)).collect(); u.trilha(&p, cor_js(&v[3], &v[4]), n(2) * k); }
            "t" => {
                let s: String = v[1].as_str().unwrap_or("").chars().take(300).collect();
                let (x, y, t) = (q.x + n(2) * k, q.y + n(3) * k, (n(4) * k).clamp(4.0, 400.0));
                let lg = if n(9) > 0.0 { n(9) * k } else { 3000.0 };
                let (x, al) = match v[8].as_str() { Some("centro") => (x - lg / 2.0, Al::C), Some("direita") => (x - lg, Al::D), _ => (x, Al::E) };
                u.txt(r(x, y, lg, t * 1.3), &s, t, (n(5) as u32).clamp(100, 900), cor_js(&v[6], &v[7]), al);
            }
            "i" => u.ico(q.x + n(2) * k, q.y + n(3) * k, (n(4) * k).clamp(4.0, 300.0), icone_js(v[1].as_str().unwrap_or("")), cor_js(&v[5], &v[6])),
            "c" => { let a = r(x, y, n(3) * k, n(3) * k); let (z, op) = (n(4) * k, n(5).clamp(0.0, 1.0)); match capa { Some(b) => { let t = u.tinta_foto(b, a, op); u.ret_com(a, z, t.as_ref()); } None => { u.ret(a, z, Cor(0x3a3a3e, op)); u.ico(a.x + a.w / 2.0, a.y + a.h / 2.0, a.w * 0.5, ic::NOTAS, Cor(0xffffff, 0.7 * op)); } } }
            _ => {}
        }
    }
    u.soltar();
    u.fixo = fx;
}

// em uso, dentro da barra --------------------------------------------------------
type Rede = Arc<Mutex<HashMap<String, (Instant, Option<String>, bool)>>>; // quando, resposta que ainda nao foi entregue, pedindo agora
struct Um { nome: String, arq: Option<SystemTime>, val: String, m: Motor, f: Option<Folha>, esc: f32, trava: bool, l: Vec<Value>, ini: Instant, vez: Instant, falhas: u32, sites: Vec<String>, rede: Rede, texto: Value, puxa: Option<((i32, i32), (i32, i32), bool)>, alto: bool, vid: Vec<Option<ID2D1Bitmap>>, chv: String, vivo: Option<(u32, Foto, (i32, i32))> }
#[derive(Default)] pub struct Plugins { v: Vec<Um>, hora: Option<SystemTime>, olhou: Option<Instant>, erros: HashMap<String, String> }
fn mem_de(n: &str) -> Value { std::fs::read_to_string(memoria()).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).map_or(json!({}), |v| v[n].clone()) }
pub fn erros() -> Value { std::fs::read_to_string(dados().join("plugins_erros.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({})) }
impl Plugins {
    fn dizer(&mut self, n: &str, e: &str) { let m = if e.is_empty() { self.erros.remove(n).is_some() } else { self.erros.insert(n.into(), e.into()).as_deref() != Some(e) }; if m { let _ = std::fs::write(dados().join("plugins_erros.json"), json!(self.erros).to_string()); } }
    /// Liga, desliga e recarrega conforme o que foi escolhido e o que mudou nos arquivos.
    fn olhar(&mut self) {
        if self.olhou.is_some_and(|t| t.elapsed().as_millis() < 900) { return; }
        self.olhou = Some(Instant::now());
        let j = ler();
        let quer: Vec<String> = j.as_object().into_iter().flatten().filter(|(_, v)| v["on"] == true).map(|(k, _)| k.clone()).take(24).collect();
        self.v.retain(|u| quer.contains(&u.nome) && arquivo(&u.nome).exists());
        if self.hora.is_none() || hora() != self.hora { self.hora = hora(); for n in self.erros.keys().cloned().collect::<Vec<_>>() { if !quer.contains(&n) { self.dizer(&n, ""); } } }
        for n in quer {
            let Some(h) = std::fs::metadata(arquivo(&n)).and_then(|m| m.modified()).ok() else { continue };
            let c = &j[&n];
            let val = c["op"].to_string();
            let k = self.v.iter().position(|u| u.nome == n);
            if let Some(k) = k { let u = &mut self.v[k]; u.trava = c["trava"] == true; let e = c["tam"].as_f64().unwrap_or(100.0) as f32 / 100.0; if (e - u.esc).abs() > 0.001 { u.esc = e.clamp(0.4, 3.0); u.lugar(c); } else if u.puxa.is_none() && c["x"].is_i64() { u.lugar(c); } if u.arq == Some(h) && u.val == val { continue; } }
            let r = std::fs::read_to_string(arquivo(&n)).map_err(|e| e.to_string()).and_then(|s| Motor::novo(&s, &c["op"], &mem_de(&n)).map(|m| (m, sites(&s))));
            match r {
                Ok((m, sites)) => {
                    self.dizer(&n, "");
                    let velho = k.map(|k| self.v.remove(k));
                    let (f, rede) = match velho { Some(v) => (v.f, v.rede), None => (None, Rede::default()) };
                    for r in rede.lock().unwrap().values_mut() { r.0 = Instant::now() - Duration::from_secs(3600); }
                    let f = m.widget.map(|_| f.unwrap_or_else(|| { let f = Folha::nova("Widget", false); unsafe { let _ = SetWindowPos(f.h, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); let _ = SetWindowPos(f.h, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } f }));
                    let mut u = Um { nome: n.clone(), arq: Some(h), val, m, f, esc: (c["tam"].as_f64().unwrap_or(100.0) as f32 / 100.0).clamp(0.4, 3.0), trava: c["trava"] == true, l: vec![], ini: Instant::now(), vez: Instant::now() - Duration::from_secs(9), falhas: 0, sites, rede, texto: Value::Null, puxa: None, alto: false, vid: vec![], chv: String::new(), vivo: None };
                    u.lugar(c);
                    self.v.push(u);
                }
                Err(e) => { self.dizer(&n, &e); if let Some(k) = k { self.v[k].arq = Some(h); self.v[k].val = val; } } // com erro, segue o ultimo que funcionava
            }
        }
    }
    pub fn itens(&self) -> Vec<(String, String, Option<u32>, Option<char>)> { self.v.iter().filter(|u| u.m.barra && u.falhas < 5).filter_map(|u| { let t: String = u.texto["texto"].as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(60).collect(); let i = u.texto["icone"].as_str().filter(|s| !s.is_empty()).map(icone_js); (!t.is_empty() || i.is_some()).then(|| (u.nome.clone(), t, crate::visual::hex(u.texto["cor"].as_str().unwrap_or("")), i)) }).collect() }
    pub fn dono(&self, h: isize) -> Option<usize> { self.v.iter().position(|u| u.f.as_ref().is_some_and(|f| f.h.0 as isize == h)) }
    /// Rele as escolhas agora, sem esperar a proxima olhada.
    pub fn ja(&mut self) { self.olhou = None; }
    pub fn sumir(&mut self) { for k in 0..self.v.len() { crate::vivo::querer(100 + k as u32, None); } for u in &mut self.v { if let Some(f) = &mut u.f { f.mostrar(false); } } }
}
impl Um {
    fn lugar(&mut self, c: &Value) {
        let (Some((w, h, _)), Some(f)) = (self.m.widget, &mut self.f) else { return };
        let (t, e) = (win::principal(), f.esc());
        let (pw, ph) = ((w * self.esc * e) as i32, (h * self.esc * e) as i32);
        let (x, y) = match (c["x"].as_i64(), c["y"].as_i64()) { (Some(x), Some(y)) => (x as i32, y as i32), _ => { let k = self.nome.bytes().fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32)) % 5; (t.right - pw - 40, t.top + 70 + k as i32 * 130) } };
        f.por(x.clamp(t.left - pw / 2, t.right - pw / 2), y.clamp(t.top, t.bottom - ph / 2), pw, ph);
    }
    fn dados(&self, c: &Casca) -> Value {
        let n = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        let mu = c.ilha.tocando().map_or(json!({"titulo": "", "artista": "", "tocando": false, "pos": 0, "dur": 0, "linha": "", "proxima": ""}), |(f, v, _)| { let p = f.linha(); json!({"titulo": f.titulo, "artista": f.artista, "tocando": f.est == midia::Est::Toca, "pos": f.pos(), "dur": f.dur, "linha": v, "proxima": f.letra.get((p + 1).max(0) as usize).map_or("", |l| &l.1)}) });
        let cl = c.ilha.tempo.as_ref().map_or(json!({"temp": "", "desc": "", "cidade": ""}), |t| json!({"temp": t.temp, "desc": t.desc, "cidade": t.cidade.split(',').next().unwrap_or("")}));
        let m = self.f.as_ref().map_or((-1.0, -1.0), |f| if f.mouse.0 < 0.0 { f.mouse } else { (f.mouse.0 / self.esc, f.mouse.1 / self.esc) });
        json!({"pc": {"cpu": c.uso.cpu.round(), "memoria": c.uso.ram.round(), "baixando": (c.uso.desce / 1024.0).round(), "enviando": (c.uso.sobe / 1024.0).round()}, "musica": mu, "hora": hora_js(&n), "clima": cl, "tema": {"acento": format!("#{:06x}", acento()), "claro": claro()}, "mouse": {"x": m.0, "y": m.1, "dentro": m.0 >= 0.0}})
    }
    /// O que ele pediu na ultima chamada: internet, guardar algo, abrir um site ou uma acao nossa. Devolve as acoes.
    fn colher(&mut self) -> Vec<(String, String)> {
        for (u, r) in self.rede.lock().unwrap().iter_mut() { if let Some(s) = r.1.take() { let _ = self.m.pedir(format!("_chegou({},{})", json!(u), json!(s))); } }
        let Ok(v) = self.m.pedir("_sai()".into()).map(|s| serde_json::from_str::<Value>(&s).unwrap_or(Value::Null)) else { return vec![] };
        for p in v["p"].as_array().into_iter().flatten().take(6) {
            let (u, min) = (p[0].as_str().unwrap_or("").to_string(), p[1].as_f64().unwrap_or(10.0).max(1.0));
            let Some(casa) = u.strip_prefix("https://").map(|r| r.split(['/', '?', '#']).next().unwrap_or("").to_lowercase()) else { continue };
            if !self.sites.contains(&casa) { continue; } // so os sites do cabecalho, que a pessoa viu antes de ligar
            let mut r = self.rede.lock().unwrap();
            if r.len() > 12 && !r.contains_key(&u) { continue; }
            let e = r.entry(u.clone()).or_insert((Instant::now() - Duration::from_secs(86400 / 2), None, false));
            if e.2 || e.0.elapsed().as_secs_f64() < min * 60.0 { continue; }
            (e.0, e.2) = (Instant::now(), true);
            let rede = self.rede.clone();
            std::thread::spawn(move || { let t = papel::pedir("GET", &u, "", &[], 1 << 20, &|_, _| ()).ok().map(|r| String::from_utf8_lossy(&r.corpo).into_owned()); if let Some(e) = rede.lock().unwrap().get_mut(&u) { e.2 = false; match t { Some(t) => e.1 = Some(t), None => e.0 = Instant::now() - Duration::from_secs((min * 60.0) as u64).saturating_sub(Duration::from_secs(45)) } } });
        }
        if v["m"].is_object() && v["m"].to_string().len() < 20_000 { let mut j: Map<String, Value> = std::fs::read_to_string(memoria()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(); j.insert(self.nome.clone(), v["m"].clone()); let _ = std::fs::write(memoria(), json!(j).to_string()); }
        v["a"].as_array().into_iter().flatten().take(3).filter_map(|a| Some((a[0].as_str()?.to_string(), a[1].as_str()?.to_string()))).collect()
    }
}
fn agir(c: &mut Casca, l: Vec<(String, String)>) {
    for (k, v) in l { match k.as_str() {
        "abrir" => if v.starts_with("https://") && v.len() < 2000 { acoes::abrir(&v, ""); },
        "fazer" => match v.as_str() { "tocar" => midia::manda(midia::Cmd::Tocar), "proxima" => midia::manda(midia::Cmd::Prox), "anterior" => midia::manda(midia::Cmd::Ant), "programas" | "central" | "tarefas" | "papel" | "ajustes" | "mudo" | "som" => c.fazer(&v), _ => {} },
        _ => {}
    } }
}
/// Muda quando o vidro precisa ser refeito: o cartao, o lugar dele, o papel de parede ou os ajustes.
fn chave_vidro(l: &[Value], f: &Folha, k: f32, c: &crate::barra::Cfg, vez: u32) -> String {
    let v: Vec<String> = l.iter().filter(|v| v[0] == "v").map(|v| v.to_string()).collect();
    if v.is_empty() { return String::new(); }
    crate::lente::olhar_mesa();
    format!("{vez}|{}|{},{},{},{}|{k}|{}|{}|{}|{}|{}{}{}", v.join(""), f.x, f.y, f.w, f.a, crate::lente::mesa().map_or(0, |m| m.0), claro(), c.n("vidro_lente", 100), solido(), c.s("dock_cor", ""), c.s("dock_cor2", ""), c.f("dock_opac", 0.0))
}
fn vidros(u: &Ui, l: &[Value], f: &Folha, k: f32, c: &crate::barra::Cfg, vivo: Option<&(u32, Foto, (i32, i32))>) -> Vec<Option<ID2D1Bitmap>> {
    let t = win::principal();
    let m = vivo.filter(|v| v.2 == (f.x, f.y)).map(|v| (v.1.clone(), v.2)).or_else(|| crate::lente::mesa().map(|m| (m.1, (t.left, t.top))));
    let e = f.esc();
    l.iter().filter(|v| v[0] == "v").map(|v| {
        let m = m.as_ref()?;
        let n = |i: usize| v[i].as_f64().unwrap_or(0.0) as f32 * k * e;
        let (w, h) = (n(3).round().clamp(0.0, 3000.0) as usize, n(4).round().clamp(0.0, 3000.0) as usize);
        if w < 8 || h < 8 { return None; }
        let cor = crate::visual::hex(v[6].as_str().unwrap_or("")).or_else(|| crate::visual::hex(&c.s("dock_cor", ""))).unwrap_or(if claro() { 0xffffff } else { 0x101016 });
        let cor2 = crate::visual::hex(&c.s("dock_cor2", "")).unwrap_or(cor);
        let op = if solido() { 1.0 } else if claro() { 0.55 } else { (v[7].as_f64().unwrap_or(0.25).clamp(0.0, 1.0) as f32).max(c.f("dock_opac", 0.0) as f32 * if crate::jeitos::liquida(c) { 0.86 } else { 0.0 }) };
        let b = crate::lente::cartao(&m.0, (f.x - m.1.0 + n(1) as i32, f.y - m.1.1 + n(2) as i32), w, h, 1.0, n(5).max(0.0), &crate::lente::Vidro { tinta: (cor, cor2, op), lente: if solido() { 0.0 } else { c.n("vidro_lente", 100) as f32 / 100.0 }, brilho: 1.0, esc: e, sombra: 0.0 });
        u.pronto(&b, w as u32, h as u32)
    }).collect()
}
/// Chamado a cada volta da barra. Cada plugin no seu ritmo.
pub fn quadro(c: &mut Casca) {
    let mut p = std::mem::take(&mut c.plug);
    p.olhar();
    let mut mudou = false;
    let mesa = win::da_mesa(win::frente());
    let coberto = !mesa && unsafe { IsZoomed(win::frente()) }.as_bool(); // janela maximizada por cima: ninguem ve, entao anda devagar
    let mut erros = vec![];
    for (id, u) in p.v.iter_mut().enumerate() {
        let id = 100 + id as u32;
        if let Some(n) = crate::vivo::nova(id) { u.vivo = Some((u.vivo.as_ref().map_or(1, |v| v.0 + 1), n.f, n.o)); u.vez -= Duration::from_secs(60); }
        if let Some(f) = &u.f { // o fundo ao vivo, enquanto nada cobre o widget
            let livre = !coberto && f.vis && crate::jeitos::lente(&c.cfg) && u.l.iter().any(|v| v[0] == "v") && [(4, 2, 2), (4, 1, 1), (4, 3, 1), (4, 1, 3), (4, 3, 3)].iter().all(|(d, a, b)| unsafe { WindowFromPoint(POINT { x: f.x + f.w * a / d, y: f.y + f.a * b / d }) } == f.h);
            crate::vivo::querer(id, livre.then(|| crate::vivo::Pedido { q: RECT { left: f.x, top: f.y, right: f.x + f.w, bottom: f.y + f.a }, raio: 2, deita: None, fora: vec![f.h.0 as isize], ms: 66 }));
        }
        if u.falhas >= 5 { if let Some(f) = &mut u.f { f.mostrar(false); } continue; }
        let q = u.m.widget.map_or(1.0, |w| w.2);
        let puxando = u.puxa.is_some();
        let rato = u.f.as_ref().is_some_and(|f| f.mouse.0 >= 0.0);
        let cada = 1000.0 / if coberto { q.min(0.5) } else if rato { q.max(15.0) } else { q };
        if let Some(f) = &u.f { // Win+D esconde tudo: sobe enquanto a area de trabalho esta na frente
            let m = POINT { x: f.x + f.w / 2, y: f.y + f.a / 2 };
            let quer = mesa && (u.alto || win::da_mesa(unsafe { GetAncestor(WindowFromPoint(m), GA_ROOT) }));
            if quer != u.alto { u.alto = quer; unsafe { let _ = SetWindowPos(f.h, Some(if quer { HWND_TOPMOST } else { HWND_NOTOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); if !quer { let _ = SetWindowPos(f.h, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } } }
        }
        let falta = cada - u.vez.elapsed().as_secs_f32() * 1000.0;
        if falta > 2.0 && !puxando { if q > 4.0 { c.em_breve(falta as u64); } continue; }
        u.vez = Instant::now();
        let t = u.ini.elapsed().as_secs_f64();
        let d = u.dados(c);
        u.m.dados(&d);
        let mut ruim = None;
        if u.m.barra { match u.m.pedir(format!("_barra({t:.3})")) { Ok(s) => { let v = serde_json::from_str(&s).unwrap_or(Value::Null); if v != u.texto { u.texto = v; mudou = true; } } Err(e) => ruim = Some(e) } }
        if let (Some(_), Some(f)) = (u.m.widget, &mut u.f) {
            match u.m.pedir(format!("_desenhar({t:.3})")) {
                Ok(s) => { let l: Vec<Value> = serde_json::from_str(&s).unwrap_or_default();
                    let ch = chave_vidro(&l, f, u.esc, &c.cfg, u.vivo.as_ref().map_or(0, |v| v.0));
                    let novo = ch != u.chv;
                    if novo { u.vid = vidros(&c.ui, &l, f, u.esc, &c.cfg, u.vivo.as_ref()); u.chv = ch; }
                    if novo || l != u.l || f.suja || !f.vis { u.l = l;
                    f.mostrar(true);
                    let (l, k, vid) = (&u.l, u.esc, &u.vid);
                    let capa = c.ilha.tocando().and_then(|x| x.2.cloned());
                    f.pintar(&mut c.ui, 0.016, |ui, w, h| { if !l.is_empty() { ui.ret(r(0.0, 0.0, w, h), 0.0, Cor(1, 0.006)); } desenhar_com(ui, l, r(0.0, 0.0, w, h), k, capa.as_ref(), vid); if ui.mouse.0 >= 0.0 { let (q, em) = (xis(w), xis(w).tem(ui.mouse)); let fx = std::mem::replace(&mut ui.fixo, true); let (x, y) = (q.x + q.w / 2.0, q.y + q.h / 2.0); ui.bola(x, y, 11.0, Cor(if em { 0xff453a } else { 0x1c1c1f }, 0.94)); ui.borda(r(x - 11.0, y - 11.0, 22.0, 22.0), 11.0, Cor(0xffffff, 0.28), 1.0); for s in [-1.0, 1.0] { ui.risco((x - 3.6, y - 3.6 * s), (x + 3.6, y + 3.6 * s), Cor(0xfffffe, 1.0), 1.7); } ui.fixo = fx; } }); // o fundo quase invisivel recebe o mouse
                    f.suja = false;
                } }
                Err(e) => ruim = Some(e),
            }
        }
        if let Some(e) = ruim { u.falhas += 1; if u.falhas == 1 || u.falhas == 5 { erros.push((u.nome.clone(), e)); } } else { u.falhas = 0; }
        u.colher();
        if q > 4.0 && !coberto { c.em_breve(cada as u64); }
    }
    for (n, e) in erros { p.dizer(&n, &e); }
    if mudou || p.v.iter().filter(|u| u.m.barra).count() != c.topo.quantos() { c.topo.plugins(p.itens()); }
    c.plug = p;
}
/// Clique num item que o plugin pos na barra.
pub fn clicar(c: &mut Casca, n: &str) { let mut p = std::mem::take(&mut c.plug); let mut a = vec![]; if let Some(u) = p.v.iter_mut().find(|u| u.nome == n) { let _ = u.m.pedir("_tocar('cliqueBarra',0,0)".into()); u.vez -= Duration::from_secs(60); a = u.colher(); } c.plug = p; agir(c, a); }
/// O X que tira o widget, no canto de cima, enquanto o mouse esta nele.
fn xis(w: f32) -> R { r(w - 34.0, 8.0, 26.0, 26.0) }
/// Tira da tela todos os widgets ligados.
pub fn tirar_todos() -> usize { let mut j = ler(); let mut n = 0; if let Some(o) = j.as_object_mut() { for (_, v) in o.iter_mut() { if v["on"] == true && v["x"].is_number() { v["on"] = json!(false); n += 1; } } } if n > 0 { guardar(&j); } n }
pub fn entrada(c: &mut Casca, k: usize, e: Ent, p: (f32, f32)) {
    let mut g = std::mem::take(&mut c.plug);
    let mut a = vec![];
    let mut menu = None;
    let mut fora = None;
    if let Some(u) = g.v.get_mut(k) { let f = u.f.as_mut().unwrap(); match e {
        Ent::Baixa(Bt::E) => u.puxa = Some((cursor(), (f.x, f.y), false)),
        Ent::Move => {
            let w = f.w as f32 / f.esc();
            if f.mouse.0 < 0.0 || xis(w).tem(f.mouse) != xis(w).tem(p) { f.suja = true; u.vez -= Duration::from_secs(60); }
            f.mouse = p;
            if let Some((ini, de, andou)) = &mut u.puxa { let q = cursor(); let (dx, dy) = (q.0 - ini.0, q.1 - ini.1); if !u.trava && (*andou || dx.abs() + dy.abs() > 6) { *andou = true; let g = 8; let enc = |v: i32| (v + g / 2).div_euclid(g) * g; let (w, a) = (f.w, f.a); f.por(enc(de.0 + dx), enc(de.1 + dy), w, a); f.subir(); } }
        }
        Ent::Sai => { f.mouse = (-1.0, -1.0); f.suja = true; u.vez -= Duration::from_secs(60); }
        Ent::Sobe(Bt::E) => if let Some((_, _, andou)) = u.puxa.take() {
            if andou { if !u.alto { unsafe { let _ = SetWindowPos(f.h, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } } let (n, x, y) = (u.nome.clone(), f.x, f.y); por(&n, "x", json!(x)); por(&n, "y", json!(y)); }
            else if xis(f.w as f32 / f.esc()).tem(p) { fora = Some(u.nome.clone()); }
            else { let _ = u.m.pedir(format!("_tocar('clique',{},{})", p.0 / u.esc, p.1 / u.esc)); u.vez -= Duration::from_secs(60); a = u.colher(); }
        },
        Ent::Sobe(Bt::D) => menu = Some((u.nome.clone(), u.trava)),
        Ent::Roda(d) if !u.trava && unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState(0x11) } < 0 => { let n = u.nome.clone(); let v = ((u.esc * 100.0 + d.signum() * 5.0).round()).clamp(40.0, 300.0); por(&n, "tam", json!(v)); g.olhou = None; }
        _ => {}
    } }
    c.plug = g;
    agir(c, a);
    if let Some(n) = fora { por(&n, "on", json!(false)); c.plug.ja(); c.dizer("Widget tirado. Volta em Versões"); }
    if let Some((n, t)) = menu { let q = cursor(); let (a, b, d) = (n.clone(), n.clone(), n.clone()); c.abrir_menu(q.0, q.1, false, vec![(format!("\u{1}{n}"), None), (String::new(), None), (if t { "Soltar para mover" } else { "Travar no lugar" }.into(), Some(Box::new(move |_| por(&a, "trava", json!(!t))))), ("Opções...".into(), Some(Box::new(move |c: &mut Casca| { let _ = std::fs::write(dados().join("plugin_abrir"), &b); c.pagina("plugins"); }))), (String::new(), None), ("Tirar da tela".into(), Some(Box::new(move |c: &mut Casca| { por(&d, "on", json!(false)); c.plug.ja(); }))), ("Tirar todos os widgets".into(), Some(Box::new(|c: &mut Casca| { tirar_todos(); c.plug.ja(); })))]); }
}
