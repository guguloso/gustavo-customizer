//! Visuais: um script (JavaScript num arquivo .visual) que muda o dock, a barra e a ilha. Roda isolado (sem arquivo, sem rede, com limite de tempo e memoria)
//! e so por cima das opcoes: tirou o visual, tudo volta ao que era.
use crate::ajustes::dados;
use rquickjs::{CatchResultExt, Context, Runtime};
use serde_json::{json, Map, Value};
use std::{cell::Cell, path::{Path, PathBuf}, rc::Rc, time::{Instant, SystemTime}};

/// Nao e .js de proposito: dois cliques num .js fazem o Windows rodar o arquivo fora do nosso isolamento.
pub const EXT: &str = "visual";
pub enum Tp { B, N(i64, i64), S(&'static [&'static str]), Cor, Fino }
use Tp::*;
pub const ICONES: &[&str] = &["iOS", "Escuro", "Vidro", "Mangá", "Rosa", "Azul", "Lilás", "Menta", "Pêssego", "Pink", "Fogo", "Preto e branco"];
/// O que um visual pode mudar: nome no script, opcao no config e o que aceita. Nada fora daqui passa.
pub const MAPA: &[(&str, &str, Tp)] = &[
    ("dock.mostrar", "mostra_dock", B), ("dock.tamanho", "dock_tam", N(30, 72)), ("dock.zoom", "dock_zoom", N(0, 100)), ("dock.espaco", "dock_vao", N(0, 24)), ("dock.cantos", "dock_canto", N(0, 100)), ("dock.distancia", "dock_baixo", N(0, 40)),
    ("dock.esconder", "dock_esconder", S(&["nunca", "inteligente", "sempre"])), ("dock.nomes", "dock_nomes", B), ("dock.programas", "dock_programas", B), ("dock.lixeira", "dock_lixeira", B), ("dock.musica", "musica_no_dock", B),
    ("dock.cor", "dock_cor", Cor), ("dock.cor2", "dock_cor2", Cor), ("dock.borda", "dock_borda", Cor), ("dock.opacidade", "dock_opac", Fino), ("dock.ponto", "dock_ponto", Cor), ("dock.lado", "dock_lado", S(&["baixo", "cima", "esquerda", "direita"])), ("dock.mouse", "dock_mouse", S(&["lupa", "subir", "luz", "girar", "nada"])), ("dock.abrindo", "dock_pulo", S(&["pular", "crescer", "girar", "piscar", "tremer", "nada"])),
    ("dock.forma", "dock_forma", S(&["pilula", "liquida"])), ("dock.onda", "dock_onda", B), ("dock.relogio", "dock_hora", B),
    ("barra.mostrar", "mostra_barra", B), ("barra.relogio", "relogio_barra", B), ("barra.data", "ver_data", B), ("barra.segundos", "ver_segundos", B), ("barra.uso", "ver_uso", B), ("barra.rede", "ver_rede", B), ("barra.titulo", "ver_titulo", B), ("barra.som", "ver_som", B), ("barra.busca", "ver_busca", B), ("barra.central", "ver_central", B), ("barra.wifi", "ver_rede_botao", B), ("barra.setinha", "ver_bandeja", B),
    ("barra.cor", "barra_cor", Cor), ("barra.cor2", "barra_cor2", Cor), ("barra.opacidade", "barra_opac", Fino), ("barra.texto_cor", "barra_texto", Cor), ("barra.borda", "barra_borda", Cor), ("barra.altura", "barra_alt", N(24, 52)), ("barra.forma", "barra_forma", S(&["inteira", "flutuante"])), ("barra.folga", "barra_folga", N(2, 24)), ("barra.cantos", "barra_canto", N(0, 100)),
    ("ilha.mostrar", "mostra_ilha", B), ("ilha.formato", "ilha_forma", S(&["pilula", "notch"])), ("ilha.fundo", "ilha_cor", S(&["musica", "vidro", "preta", "propria"])), ("ilha.cor", "ilha_tinta", Cor), ("ilha.cor2", "ilha_tinta2", Cor), ("ilha.borda", "ilha_borda", Cor), ("ilha.texto_cor", "ilha_texto", Cor), ("ilha.opacidade", "ilha_opac", N(20, 100)), ("ilha.largura", "ilha_larg", N(260, 600)), ("ilha.lugar", "ilha_lugar", S(&["topo", "dock"])), ("ilha.mostra", "ilha_mostra", S(&["musica", "hora", "pc", "avisos"])), ("ilha.letra", "letra", B), ("ilha.clima", "clima", B),
    ("janelas.animacao", "anim_janelas", B), ("janelas.estilo", "anim_estilo", S(crate::anima::IDS)), ("janelas.abrir", "anim_abre", S(crate::anima::IDS)), ("janelas.fechar", "anim_fecha", S(crate::anima::IDS)), ("janelas.transparente", "transp", B), ("janelas.transparencia", "transp_forca", N(40, 100)),
    ("tema.acento", "acento", Cor), ("tema.modo", "modo", S(&["escuro", "claro"])), ("tema.icones", "tema_icones", S(ICONES)), ("tema.vidro", "vidro", B), ("tema.forca", "forca", N(0, 100)), ("tema.vidro_tipo", "vidro_tipo", S(&["fosco", "lente"])), ("tema.lente", "vidro_lente", N(0, 200)), ("tema.desfoque", "vidro_borrao", N(0, 24)), ("central.forma", "central_forma", S(&["grade", "cartoes"])), ("central.opacidade", "central_opac", Fino), ("tema.ritmo", "anim_ritmo", N(40, 250)), ("tema.balanco", "anim_mola", N(0, 100)), ("tema.fonte_tamanho", "fonte_tam", N(80, 125)),
    ("paineis.cor", "painel_cor", Cor), ("paineis.borda", "painel_borda", Cor), ("paineis.opacidade", "painel_opac", Fino), ("paineis.cantos", "painel_canto", N(0, 180)),
    ("programas.formato", "prog_forma", S(&["tela", "esquerda", "direita", "menu", "janela", "lista"])), ("programas.passar", "prog_passa", S(&["lado", "baixo"])), ("programas.grade", "prog_grade", S(&["auto", "3x3", "4x3", "4x4", "5x4", "6x4", "7x5", "8x5"])), ("programas.icone", "prog_tam", N(32, 96)), ("programas.colunas", "prog_colunas", N(0, 14)), ("programas.largura", "prog_larg", N(300, 700)), ("programas.lista", "prog_linhas", B), ("programas.cor", "prog_cor", Cor), ("programas.opacidade", "prog_opac", Fino),
];
const NOMES_COR: &[&str] = &["Azul", "Roxo", "Rosa", "Laranja", "Verde", "Gelo", "Grafite"];
fn cor_boa(s: &str) -> bool { s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit()) }
fn serve(t: &Tp, k: &str, v: &Value) -> Result<Value, String> {
    let ruim = |q: &str| Err(format!("{k} aceita {q}"));
    match t {
        B => if v.is_boolean() { Ok(v.clone()) } else { ruim("true ou false") },
        N(a, b) => match v.as_f64() { Some(x) if x.is_finite() => Ok(json!((x.round() as i64).clamp(*a, *b))), _ => ruim(&format!("um número de {a} a {b}")) },
        Fino => match v.as_f64() { Some(x) if x.is_finite() => Ok(json!(x.clamp(0.0, 1.0))), _ => ruim("um número de 0 a 1") },
        S(l) => match v.as_str().and_then(|s| l.iter().find(|x| x.eq_ignore_ascii_case(s))) { Some(x) => Ok(json!(x)), None => ruim(&l.join(", ")) },
        Cor => match v.as_str() { Some(s) if cor_boa(s) || k == "tema.acento" && NOMES_COR.contains(&s) => Ok(json!(s)), _ => ruim("uma cor como \"#ff4f8b\"") },
    }
}
const BASE: &str = r##"
const _o={},_f={};
const _mk=m=>new Proxy({},{set(a,k,v){const n=m+'.'+String(k);if(_FN.includes(n)){if(typeof v!=='function')throw Error(n+' precisa ser uma função');_f[n]=v}else if(_NM.includes(n)){_o[n]=v}else throw Error(n+' não existe');return true},get(a,k){return _o[m+'.'+String(k)]}});
const dock=_mk('dock'),barra=_mk('barra'),ilha=_mk('ilha'),janelas=_mk('janelas'),tema=_mk('tema'),paineis=_mk('paineis'),programas=_mk('programas');
const pc={cpu:0,memoria:0,baixando:0,enviando:0,},musica={titulo:'',artista:'',tocando:false},hora={h:0,m:0,s:0,dia:1,mes:1,ano:2026,semana:0};
let t=0;const {sin,cos,abs,min,max,floor,round,sqrt,pow,PI,random}=Math;
const mistura=(a,b,x)=>{const p=c=>[1,3,5].map(i=>parseInt(c.slice(i,i+2),16));const q=p(a),r=p(b);return '#'+q.map((v,i)=>round(v+(r[i]-v)*min(1,max(0,x))).toString(16).padStart(2,'0')).join('')};
const cor=(h,s=100,l=60)=>{h=((h%360)+360)%360;s/=100;l/=100;const f=n=>{const k=(n+h/30)%12;return round(255*(l-s*min(l,1-l)*max(-1,min(k-3,9-k,1)))).toString(16).padStart(2,'0')};return '#'+f(0)+f(8)+f(4)};
const _dados=(p,m,h)=>{Object.assign(pc,p);Object.assign(musica,m);Object.assign(hora,h)};
const _z=v=>typeof v==='number'&&isFinite(v);
const _icones=(tt,l)=>{t=tt;const f=_f['dock.icone'];return JSON.stringify(l.map((i,n)=>{const r=f({n,total:l.length,nome:i[0],aberto:!!i[1],frente:!!i[2],mouse:i[3]})||{};return[_z(r.x)?r.x:0,_z(r.y)?r.y:0,_z(r.tamanho)?r.tamanho:1,_z(r.giro)?r.giro:0,_z(r.opacidade)?r.opacidade:1,typeof r.brilho==='string'?r.brilho:'']}))};
const _fundo=tt=>{t=tt;const r=_f['dock.fundo']()||{};return JSON.stringify([r.cor||'',r.cor2||'',r.borda||''])};
const _texto=tt=>{t=tt;return String(_f['barra.texto']()??'')};
"##;
pub fn pasta() -> PathBuf { let p = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("visuais"))).unwrap_or_else(|| dados().join("visuais")); if !p.is_dir() { let _ = std::fs::create_dir_all(&p); semear(&p); } p }
/// Exemplos que vem junto. Sao da pessoa: ela pode mudar e apagar.
const PRONTOS: &[(&str, &str)] = &[("Onda", include_str!("../res/visuais/Onda.js")), ("Neon", include_str!("../res/visuais/Neon.js")), ("Minimalista", include_str!("../res/visuais/Minimalista.js")), ("Vidro claro", include_str!("../res/visuais/Vidro claro.js")), ("Painel do PC", include_str!("../res/visuais/Painel do PC.js"))];
fn semear(p: &Path) { for (n, s) in PRONTOS { let _ = std::fs::write(p.join(format!("{n}.{EXT}")), s); } }
pub fn trazer_prontos() { let p = pasta(); for (n, s) in PRONTOS { let a = p.join(format!("{n}.{EXT}")); if !a.exists() { let _ = std::fs::write(a, s); } } }

#[derive(Clone, Default)] pub struct Ficha { pub nome: String, pub sobre: String, pub op: Map<String, Value>, pub anima: bool, pub texto: bool, pub erro: String }
/// Le os comentarios do alto: "// nome: ...", "// autor: ...", "// sobre: ...".
pub fn cabeca(s: &str, k: &str) -> String { s.lines().take(12).filter_map(|l| l.trim().strip_prefix("//")).find_map(|l| { let (a, b) = l.split_once(':')?; a.trim().eq_ignore_ascii_case(k).then(|| b.trim().chars().take(if k == "sobre" { 140 } else { 40 }).collect()) }).unwrap_or_default() }
/// Roda uma vez, so para saber o que ele muda (previa e conferencia). Nao aplica nada.
pub fn conferir(s: &str) -> Ficha {
    let mut f = Ficha { nome: cabeca(s, "nome"), sobre: cabeca(s, "sobre"), ..Default::default() };
    match Motor::novo(s) { Ok(m) => { f.anima = m.tem("dock.icone") || m.tem("dock.fundo"); f.texto = m.tem("barra.texto"); f.op = m.op.clone(); if m.tem("dock.fundo") { if let Ok(l) = m.pedir("_fundo(1)".into()).and_then(|s| serde_json::from_str::<Vec<String>>(&s).map_err(|e| e.to_string())) { for (k, c) in ["dock_cor", "dock_cor2", "dock_borda"].iter().zip(l) { if cor_boa(&c) { f.op.insert(k.to_string(), json!(c)); } } } } } Err(e) => f.erro = e }
    f
}
pub struct Motor { cx: Context, _rt: Runtime, fim: Rc<Cell<f64>>, pub op: Map<String, Value>, fn_: Vec<String> }
impl Motor {
    pub fn novo(s: &str) -> Result<Motor, String> {
        if s.len() > 60_000 { return Err("o script passa de 60 KB".into()); }
        let rt = Runtime::new().map_err(|e| e.to_string())?;
        rt.set_memory_limit(16 << 20);
        rt.set_max_stack_size(256 << 10);
        let fim = Rc::new(Cell::new(crate::som::agora() + 0.4));
        let f = fim.clone();
        rt.set_interrupt_handler(Some(Box::new(move || crate::som::agora() > f.get())));
        let cx = Context::full(&rt).map_err(|e| e.to_string())?;
        let nm: Vec<&str> = MAPA.iter().map(|m| m.0).collect();
        let r = cx.with(|c| -> Result<(String, String), String> {
            c.eval::<(), _>(format!("const _NM={},_FN=[\"dock.icone\",\"dock.fundo\",\"barra.texto\"];{BASE}", json!(nm))).catch(&c).map_err(|e| e.to_string())?;
            c.eval::<(), _>(s).catch(&c).map_err(|e| limpar_erro(&e.to_string(), true))?;
            Ok((c.eval::<String, _>("JSON.stringify(_o)").catch(&c).map_err(|e| e.to_string())?, c.eval::<String, _>("Object.keys(_f).join(' ')").catch(&c).map_err(|e| e.to_string())?))
        })?;
        let mut op = Map::new();
        for (k, v) in serde_json::from_str::<Map<String, Value>>(&r.0).unwrap_or_default() { if let Some(m) = MAPA.iter().find(|m| m.0 == k) { op.insert(m.1.into(), serve(&m.2, m.0, &v)?); } }
        Ok(Motor { cx, _rt: rt, fim, op, fn_: r.1.split(' ').filter(|s| !s.is_empty()).map(|s| s.to_string()).collect() })
    }
    pub fn tem(&self, f: &str) -> bool { self.fn_.iter().any(|x| x == f) }
    fn pedir(&self, s: String) -> Result<String, String> { self.fim.set(crate::som::agora() + 0.05); self.cx.with(|c| c.eval::<String, _>(s).catch(&c).map_err(|e| limpar_erro(&e.to_string(), false))) }
    pub fn dados(&self, pc: &Value, mus: &Value, hora: &Value) { let _ = self.pedir(format!("_dados({pc},{mus},{hora});''")); }
}
/// `cru`: o erro veio ao carregar, entao a linha da pessoa e a de fora; numa funcao dela, e a de dentro.
pub fn limpar_erro(e: &str, cru: bool) -> String {
    let a = e.lines().next().unwrap_or("erro").trim_start_matches("Error: ").to_string();
    let l: Vec<&str> = e.match_indices("eval_script:").filter_map(|(i, m)| e[i + m.len()..].split(|c: char| !c.is_ascii_digit()).next().filter(|s| !s.is_empty())).collect();
    let a = if a.contains("interrupted") { "demorou demais para responder".into() } else { a };
    match if cru { l.last() } else { l.first() } { Some(n) => format!("linha {n}: {a}"), None => a }
}

// o visual em uso, dentro da barra ----------------------------------------------------
#[derive(Clone, Default, PartialEq)] pub struct Pose { pub x: f32, pub y: f32, pub k: f32, pub giro: f32, pub op: f32, pub brilho: Option<u32> }
#[derive(Default)] pub struct Visual { arq: String, hora: Option<SystemTime>, m: Option<Motor>, ini: Option<Instant>, ult: Option<Instant>, pub poses: Vec<Pose>, pub fundo: [Option<u32>; 3], igual: u32, falhas: u32 }
pub fn hex(s: &str) -> Option<u32> { cor_boa(s).then(|| u32::from_str_radix(&s[1..], 16).ok()).flatten().map(|c| if c == 0 { 1 } else { c }) }
fn dizer(arq: &str, e: &str) { let p = dados().join("visual_erro.json"); if e.is_empty() { let _ = std::fs::remove_file(p); } else { let _ = std::fs::write(p, json!({"arq": arq, "erro": e}).to_string()); } }
pub fn erro(arq: &str) -> Option<String> { let v: Value = serde_json::from_str(&std::fs::read_to_string(dados().join("visual_erro.json")).ok()?).ok()?; (v["arq"] == arq).then(|| v["erro"].as_str().unwrap_or("").to_string()) }
impl Visual {
    /// Carrega o arquivo escolhido se ele mudou. Devolve as opcoes novas, para por em cima das da pessoa.
    pub fn ver(&mut self, arq: &str) -> Option<Map<String, Value>> {
        let p = pasta().join(format!("{arq}.{EXT}"));
        let h = if arq.is_empty() { None } else { std::fs::metadata(&p).and_then(|m| m.modified()).ok() };
        if arq == self.arq && h == self.hora { return None; }
        let antes = self.arq == arq && self.m.is_some();
        (self.arq, self.hora, self.falhas) = (arq.into(), h, 0);
        if h.is_none() { *self = Visual { arq: arq.into(), ..Default::default() }; dizer("", ""); return Some(Map::new()); }
        match std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|s| Motor::novo(&s)) {
            Ok(m) => { dizer("", ""); let o = m.op.clone(); (self.m, self.ini, self.ult, self.poses, self.fundo, self.igual) = (Some(m), Some(Instant::now()), None, vec![], [None; 3], 0); Some(o) }
            Err(e) => { dizer(arq, &e); if antes { None } else { self.m = None; self.poses.clear(); self.fundo = [None; 3]; Some(Map::new()) } } // salvou com erro: continua o ultimo que funcionava
        }
    }
    fn t(&self) -> f64 { self.ini.map_or(0.0, |i| i.elapsed().as_secs_f64()) }
    fn falhou(&mut self, e: &str) { self.falhas += 1; if self.falhas == 1 { dizer(&self.arq, e); } if self.falhas >= 5 { if let Some(m) = &mut self.m { m.fn_.clear(); } self.poses.clear(); self.fundo = [None; 3]; } }
    pub fn dados(&self, pc: &Value, mus: &Value, hora: &Value) { if let Some(m) = &self.m { if !m.fn_.is_empty() { m.dados(pc, mus, hora); } } }
    pub fn texto(&mut self) -> String { let Some(m) = self.m.as_ref().filter(|m| m.tem("barra.texto")) else { return String::new() }; match m.pedir(format!("_texto({:.3})", self.t())) { Ok(s) => s.chars().filter(|c| !c.is_control()).take(80).collect(), Err(e) => { self.falhou(&e); String::new() } } }
    /// Hora de pedir mais um passo da animacao? 30 por segundo; parado, 4.
    pub fn quer(&self) -> bool { self.m.as_ref().is_some_and(|m| m.tem("dock.icone") || m.tem("dock.fundo")) && self.ult.is_none_or(|u| u.elapsed().as_millis() >= if self.igual > 12 { 250 } else { 30 }) }
    pub fn anima(&self) -> bool { self.igual <= 12 && self.m.as_ref().is_some_and(|m| m.tem("dock.icone") || m.tem("dock.fundo")) }
    /// `l`: nome, aberto, na frente, quanto o mouse esta perto. Devolve se mudou algo.
    pub fn passo(&mut self, l: &[(String, bool, bool, f32)]) -> bool {
        self.ult = Some(Instant::now());
        let t = self.t();
        let Some(m) = &self.m else { return false };
        let mut mudou = false;
        let mut ruim = None;
        if m.tem("dock.icone") {
            match m.pedir(format!("_icones({t:.3},{})", json!(l))) {
                Ok(s) => { let v: Vec<(f32, f32, f32, f32, f32, String)> = serde_json::from_str(&s).unwrap_or_default(); let n: Vec<Pose> = v.into_iter().map(|p| Pose { x: p.0.clamp(-40.0, 40.0), y: p.1.clamp(-60.0, 20.0), k: p.2.clamp(0.2, 1.6), giro: p.3 % 360.0, op: p.4.clamp(0.0, 1.0), brilho: hex(&p.5) }).collect(); if n != self.poses { self.poses = n; mudou = true; } }
                Err(e) => ruim = Some(e),
            }
        }
        if m.tem("dock.fundo") { match m.pedir(format!("_fundo({t:.3})")) { Ok(s) => { let v: Vec<String> = serde_json::from_str(&s).unwrap_or_default(); let n = [0, 1, 2].map(|i| v.get(i).and_then(|s| hex(s))); if n != self.fundo { self.fundo = n; mudou = true; } } Err(e) => ruim = Some(e) } }
        if let Some(e) = ruim { self.falhou(&e); }
        self.igual = if mudou { 0 } else { self.igual + 1 };
        mudou
    }
}
/// O visual de agora escrito como script, para guardar ou compartilhar.
pub fn do_atual(c: &crate::barra::Cfg, nome: &str, autor: &str) -> String {
    let mut o = format!("// nome: {nome}\n// autor: {autor}\n// sobre: \n\n");
    let mut g = "";
    for (n, k, _) in MAPA { if let Some(v) = c.v.get(*k) { let p = n.split('.').next().unwrap(); if p != g { if !g.is_empty() { o += "\n"; } g = p; } o += &format!("{n} = {v};\n"); } }
    o + "\n// Movimento (tire as barras para testar):\n// dock.icone = (i) => ({ y: sin(t * 3 + i.n * 0.5) * 3 });\n// barra.texto = () => musica.tocando ? musica.titulo : 'CPU ' + pc.cpu + '%';\n"
}
