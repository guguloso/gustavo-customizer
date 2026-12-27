//! Ilha: musica, clima, calendario e sistema.
//! O visual de vidro (capa desfocada no fundo, borda clara, reflexo que passa) e o arranjo do player
//! foram adaptados do SQL OS, de trippinginmylaces (licenca MIT, em LICENCA-SQL-OS.txt).
use crate::casca::*;
use crate::midia::{self, Cmd, Est, Faixa};
use crate::monitores::Tempo;
use crate::topo::vel;
use crate::{ic, ui::*, win::{self, Foto}};
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Direct2D::{Common::*, ID2D1Bitmap};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows_numerics::Vector2 as P2;

const MESES: [&str; 12] = ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"];
const SEM: [&str; 7] = ["Dom", "Seg", "Ter", "Qua", "Qui", "Sex", "Sáb"];
const TAM: [(f32, f32); 5] = [(460.0, 160.0), (360.0, 150.0), (290.0, 232.0), (340.0, 128.0), (460.0, 246.0)]; // musica, clima, calendario, sistema, equalizador
const LARG: f32 = 640.0;
const ALT: f32 = 290.0;
fn h0() -> f32 { crate::topo::alt() }
const W: u32 = 0xffffff;
fn br(a: f32) -> Cor { Cor(W, a / 255.0) }
#[derive(Clone)] pub enum Tipo { App { app: String, titulo: String, texto: String }, Volume(i32), Caps(bool) }
#[derive(Clone)] enum Bot { Tocar, Prox, Ant, Ir, Som(i32), Boost, AbreEq, Estilo(usize), Faixa(usize), Aviso(String) }
pub struct Ilha {
    pub f: Folha, fx: Faixa, linha: i32, capa: Option<Foto>, vidro: Option<Foto>, bcapa: Option<ID2D1Bitmap>, bvidro: Option<ID2D1Bitmap>, tinta: Option<u32>, pub tempo: Option<Tempo>, hora: String,
    pub aberta: bool, pag: usize, aviso: Option<(Tipo, Instant)>, w: Fis, h: Fis, op: Fis, rol: Fis, tq: Toque, ap: Option<R>, chave: String, fase: f32, bots: Vec<(R, Bot)>, luz: f32, conta: u32, fecha: Option<Instant>, abre: Option<Instant>, roda: Instant, caps: bool, ult_eq: Instant, puxa: Option<(R, f32)>, eqz: Option<(usize, R)>,
    fundo: f32, desce: f32, // onde o dock do alto termina, e quanto a ilha aberta desce para nao ficar atras dele
    onde: u8, modo: u8, disc: bool, pode: bool, some: Fis, // `onde`: 0 alto da tela, 1 em cima da barra liquida, 2 embaixo dela. `modo`: 0 musica, 1 hora, 2 PC. `disc`: so aparece quando tem o que dizer
}
impl Ilha {
    pub fn nova() -> Ilha { Ilha { f: Folha::nova("Ilha", false), fx: Default::default(), linha: -1, capa: None, vidro: None, bcapa: None, bvidro: None, tinta: None, tempo: None, hora: String::new(), aberta: false, pag: 0, aviso: None, w: Fis::nova(130.0, 460.0, 32.0), h: Fis::nova(h0(), 460.0, 32.0), op: Fis::nova(1.0, 260.0, 32.0), rol: Fis::nova(0.0, 170.0, 24.0), tq: Toque::novo(0.78), ap: None, chave: String::new(), fase: 0.0, bots: vec![], luz: -1.0, conta: 0, fecha: None, abre: None, roda: Instant::now(), caps: caps(), ult_eq: Instant::now(), puxa: None, eqz: None, fundo: 0.0, desce: 0.0, onde: 0, modo: 0, disc: false, pode: false, some: Fis::nova(0.0, 420.0, 36.0) } }
    /// `dock`: onde a barra liquida termina e se a ilha fica por cima dela. `mostra`: o que ela traz quando esta parada.
    pub fn posicionar(&mut self, dock: Option<(i32, bool)>, mostra: &str, alto: Option<i32>) {
        let (t, e) = (win::principal(), self.f.esc()); let w = (LARG * e) as i32;
        let onde = match dock { None => 0, Some((_, true)) => 1, _ => 2 };
        let disc = onde > 0 || mostra == "avisos";
        self.modo = match mostra { "hora" => 1, "pc" => 2, _ => 0 };
        if (self.onde, self.disc) != (onde, disc) { (self.onde, self.disc) = (onde, disc); self.some.para(if disc { 0.0 } else { 1.0 }); self.f.op = 1.0; self.aviso = None; self.aberta = false; self.f.mostrar(self.pode && !disc); }
        let y = match dock { None => t.top + (crate::topo::folga() * e).round() as i32, Some((y, true)) => y - (ALT * e) as i32, Some((y, _)) => y };
        self.fundo = alto.filter(|_| onde == 0).map_or(0.0, |a| ((a - y) as f32 / e - 3.0).max(0.0));
        self.f.por(t.left + (t.right - t.left - w) / 2, y, w, ((ALT + self.fundo) * e) as i32);
    }
    pub fn poder(&mut self, v: bool) { self.pode = v; if !self.disc { self.f.mostrar(v); } else if !v { self.some.para(0.0); self.f.mostrar(false); } }
    fn forma(&self, notch: bool) -> R { let d = if self.disc { (1.0 - self.some.v) * 16.0 } else { 0.0 }; if self.onde == 1 { return r((LARG - self.w.v) / 2.0, ALT - 6.0 - self.h.v + d, self.w.v, self.h.v); } if self.disc { return r((LARG - self.w.v) / 2.0, if notch && self.onde == 0 { 0.0 } else { 4.0 } - d + self.baixa(), self.w.v, self.h.v); } r((LARG - self.w.v) / 2.0, if notch { 0.0 } else { 3.0 } + self.baixa(), self.w.v, self.h.v) }
    /// Com o dock no alto, crescer empurra a ilha para baixo dele.
    fn baixa(&self) -> f32 { let k = ((self.h.v - h0()) / 46.0).clamp(0.0, 1.0); self.desce * k * k * (3.0 - 2.0 * k) }
    /// A area que mantem a ilha aberta: ela e o caminho do mouse da barra ate la.
    fn caminho(&self, notch: bool) -> R { let q = self.forma(notch); if self.baixa() > 0.0 { r(q.x, 0.0, q.w, q.y + q.h) } else { q } }
    pub fn duracao(&self) -> f64 { self.fx.dur }
    pub fn ir(&mut self, t: f64) { self.fx.ir(t); }
    pub fn junto_do_dock(&self) -> bool { self.onde > 0 || self.fundo > 0.0 && self.h.v > h0() + 1.0 }
    fn tem_letra(&self, c: &crate::barra::Cfg) -> bool { self.pag == 0 && self.fx.est != Est::Nada && c.b("letra", true) && self.fx.letra.len() > 1 }
    fn verso(&self) -> &str { if self.linha >= 0 { self.fx.letra.get(self.linha as usize).map_or("", |l| &l.1) } else { "" } }
    fn frase(&self, c: &crate::barra::Cfg) -> String { let v = self.verso(); if c.b("letra", true) && !v.is_empty() { v.into() } else { [self.fx.titulo.as_str(), self.fx.artista.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join("  ·  ") } }
    pub fn cor(&self) -> Option<u32> { if self.fx.est != Est::Nada { self.tinta } else { None } }
    pub fn tocando(&self) -> Option<(&Faixa, &str, Option<&ID2D1Bitmap>)> { (self.fx.est != Est::Nada).then(|| (&self.fx, self.verso(), self.bcapa.as_ref())) }
}
fn caps() -> bool { unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState(0x14) & 1 != 0 } }
fn relogio() -> String { let d = unsafe { GetLocalTime() }; format!("{}, {} de {}   {:02}:{:02}", SEM[d.wDayOfWeek as usize % 7], d.wDay, &MESES[(d.wMonth as usize).clamp(1, 12) - 1][..3], d.wHour, d.wMinute) }
/// Cor viva da capa, clareada para aparecer no escuro. `None` se ela for quase cinza.
pub fn viva(f: &Foto) -> Option<u32> {
    // conta por tom: a media da imagem inteira virava cinza quando ela tinha varias cores
    let q = f.reduzir(64, 64);
    let mut l: Vec<(usize, f32, [f32; 3])> = vec![];
    let mut h = [0f32; 24];
    for p in q.px.chunks_exact(4) {
        let v = [p[2] as f32, p[1] as f32, p[0] as f32];
        let (a, b) = (v.iter().fold(0f32, |a, b| a.max(*b)), v.iter().fold(255f32, |a, b| a.min(*b)));
        let d = a - b;
        let s = d / a.max(1.0);
        if s < 0.16 || a < 28.0 { continue; }
        let t = (if a == v[0] { ((v[1] - v[2]) / d).rem_euclid(6.0) } else if a == v[1] { (v[2] - v[0]) / d + 2.0 } else { (v[0] - v[1]) / d + 4.0 }) * 4.0;
        let (k, m) = (t as usize % 24, s.powf(1.2) * (a / 255.0).powf(0.7));
        h[k] += m; l.push((k, m, v));
    }
    let v = |k: usize| h[(k + 23) % 24] * 0.6 + h[k] + h[(k + 1) % 24] * 0.6;
    let k = (0..24).max_by(|a, b| v(*a).total_cmp(&v(*b)))?;
    if v(k) < q.w as f32 * q.h as f32 * 0.006 { return None; } // preto e branco
    let (mut t, mut s) = ([0f32; 3], 1e-6);
    for (_, m, c) in l.iter().filter(|x| { let d = (x.0 as i32 - k as i32).rem_euclid(24); d <= 1 || d == 23 }) { s += m; for i in 0..3 { t[i] += c[i] * m; } }
    let t = t.map(|v| v / s);
    let (a, b) = (t.iter().fold(1f32, |a, b| a.max(*b)), t.iter().fold(255f32, |a, b| a.min(*b)));
    // clara o bastante para ser vista, com pelo menos 45% de cor
    let g = ((a - b) / a).max(0.45);
    let t = t.map(|v| { let x = (v - b) / (a - b).max(1.0); (232.0 * (1.0 - g + g * x)).min(255.0) });
    Some(t.iter().fold(0, |a, v| a << 8 | v.round() as u32))
}
/// Capa bem desfocada e escurecida, para o fundo da ilha.
fn borrada(f: &Foto) -> Foto {
    let q = f.reduzir(56, 56).embacar(3).embacar(1);
    let mut o = q.px.to_vec();
    for p in o.chunks_exact_mut(4) { let l = p[0] as f32 * 0.114 + p[1] as f32 * 0.587 + p[2] as f32 * 0.299; let z = 0.8 * (88.0 / l.max(1.0)).min(1.0); for c in 0..3 { p[c] = (p[c] as f32 * z) as u8; } }
    Foto { px: o.into(), w: q.w, h: q.h }
}
pub fn midia(c: &mut Casca) {
    let n = midia::faixa();
    let i = &mut c.ilha;
    let nova = n.capa.as_ref().map(|x| x.len()) != i.fx.capa.as_ref().map(|x| x.len()) || n.titulo != i.fx.titulo;
    if n.titulo != i.fx.titulo || n.artista != i.fx.artista { i.linha = -1; }
    // a musica trocou e a capa nova ainda nao chegou: a de antes fica mais um pouco, em vez de piscar um simbolo vazio
    if nova && n.capa.is_none() && n.est != Est::Nada && i.capa.is_some() {
        i.fx = n;
        let t = i.fx.titulo.clone();
        c.em(2600, move |c| if c.ilha.fx.capa.is_none() && c.ilha.fx.titulo == t { let i = &mut c.ilha; (i.capa, i.vidro, i.tinta, i.bcapa, i.bvidro) = (None, None, None, None, None); pintar_barra(c); c.tema(); mudar(c); c.dock.f.suja = true; });
        mudar(c);
        return;
    }
    if nova {
        i.capa = n.capa.as_ref().and_then(|b| c.ui.abrir_pontos(None, b)).and_then(|f| { let q = f.w.min(f.h); f.cortar((f.w - q) / 2, (f.h - q) / 2, q, q) }).map(|f| f.reduzir(160, 160));
        i.tinta = i.capa.as_ref().and_then(viva);
        i.vidro = if i.tinta.is_some() { i.capa.as_ref().map(borrada) } else { None };
        (i.bcapa, i.bvidro) = (None, None);
    }
    i.fx = n;
    pintar_barra(c);
    c.tema();
    mudar(c);
}
pub fn letra(c: &mut Casca) {
    c.ilha.fx = midia::faixa();
    let n = c.ilha.fx.linha();
    c.ilha.linha = n;
    let r = &mut c.ilha.rol;
    if (n as f32 - r.v).abs() > 4.0 { r.v = n as f32; }
    r.alvo = n as f32;
    mudar(c);
}
pub fn pintar_barra(c: &mut Casca) { if let Some(t) = c.tema_alvo() { return c.topo.tingir(Some(t)); } let t = if c.cfg.s("ilha_cor", "musica") == "musica" && c.ilha.fx.est != Est::Nada { c.ilha.tinta } else { None }; c.topo.tingir(t); }
pub fn avisar(c: &mut Casca, t: Tipo, ms: u64) { if c.ilha.aberta || matches!(t, Tipo::App { .. }) && !c.cfg.b("avisos", true) { return; } c.ilha.aviso = Some((t, Instant::now() + Duration::from_millis(ms))); mudar(c); }
pub fn mudar(c: &mut Casca) {
    let i = &c.ilha;
    let u = &mut c.ui;
    let (ch, w, mut h) = match &i.aviso {
        Some((Tipo::App { titulo, texto, .. }, _)) => (format!("app{titulo}{texto}"), 400.0, 86.0),
        Some((Tipo::Volume(_), _)) => ("volume".into(), 250.0, h0()), Some((Tipo::Caps(_), _)) => ("caps".into(), 250.0, h0()),
        None if i.aberta => { let (w, h) = TAM[i.pag]; (format!("pag{}", i.pag), w, h + if i.tem_letra(&c.cfg) { 84.0 } else { 0.0 }) }
        None if i.modo == 2 => ("pc".into(), 236.0, h0()),
        None if i.modo == 0 && i.fx.est != Est::Nada => { let t = i.frase(&c.cfg); let l = u.larg(&t, 12.0, 600) + 128.0; (format!("letra{t}"), l.clamp(230.0, c.cfg.n("ilha_larg", 520) as f32), h0()) }
        None => ("tempo".into(), u.larg(&relogio(), 13.0, 600) + if i.tempo.is_some() && c.cfg.b("clima", true) { 92.0 } else { 34.0 }, h0()),
    };
    if c.cfg.s("ilha_forma", "pilula") != "notch" && h == h0() { h -= 6.0; }
    let i = &mut c.ilha;
    if ch != i.chave { i.op.v = 0.0; i.op.vel = 0.0; i.chave = ch; }
    i.op.alvo = 1.0; i.w.alvo = w; i.h.alvo = h;
    let (k, a) = if h > i.h.v { (460.0, 32.0) } else { (560.0, 45.0) };
    for f in [&mut i.w, &mut i.h] { f.k = k; f.c = a; }
    i.f.suja = true;
}
fn abrir(c: &mut Casca, v: bool) { if v != c.ilha.aberta { c.ilha.aberta = v; if v { c.ilha.aviso = None; c.ilha.pag = if c.ilha.modo == 2 { 3 } else if c.ilha.modo == 0 && c.ilha.fx.est != Est::Nada { 0 } else if c.ilha.tempo.is_some() { 1 } else { 2 }; } mudar(c); } }
/// Abre direto numa pagina (0 musica, 2 calendario), ou fecha se ja estava nela.
pub fn abrir_na(c: &mut Casca, pag: usize) { if c.ilha.aberta && c.ilha.pag == pag { return abrir(c, false); } c.ilha.aberta = true; c.ilha.aviso = None; c.ilha.fecha = None; c.ilha.pag = pag; mudar(c); }
fn sobre(c: &Casca) -> bool { crate::jeitos::liquida(&c.cfg) && c.dock.em_cima() || c.ilha.f.vis && c.ilha.caminho(c.cfg.s("ilha_forma", "pilula") == "notch").dentro(-3.0).tem(c.ilha.f.cursor()) }
pub fn conferir(c: &mut Casca) {
    let t = relogio();
    if t != c.ilha.hora { c.ilha.hora = t; mudar(c); }
    let k = caps();
    if k != c.ilha.caps { c.ilha.caps = k; avisar(c, Tipo::Caps(k), 1500); }
    c.ilha.conta += 1;
    if c.ilha.conta % 150 == 20 && c.cfg.s("ilha_cor", "musica") != "preta" && c.ilha.f.vis && !c.ilha.disc { c.ilha.luz = 0.0; c.ilha.f.suja = true; } // reflexo de luz a cada 30 segundos: a barra inteira redesenha enquanto ele passa
    if c.ilha.aberta && c.ilha.fecha.is_none() && c.ilha.puxa.is_none() && c.ilha.eqz.is_none() && !sobre(c) { c.ilha.fecha = Some(Instant::now() + Duration::from_millis(200)); }
}
pub fn entrada(c: &mut Casca, e: Ent, p: (f32, f32)) {
    match e {
        Ent::Move if c.ilha.puxa.is_some() => { let q = c.ilha.puxa.unwrap().0; c.ilha.puxa = Some((q, ((p.0 - q.x) / q.w).clamp(0.0, 1.0))); c.ilha.fecha = None; c.ilha.f.suja = true; }
        Ent::Move if c.ilha.eqz.is_some() => { let (k, q) = c.ilha.eqz.unwrap(); por_faixa(c, k, 12.0 - ((p.1 - q.y) / q.h).clamp(0.0, 1.0) * 24.0); c.ilha.fecha = None; }
        Ent::Move => { c.ilha.fecha = None; if !c.ilha.aberta && c.ilha.abre.is_none() && !c.ilha.disc { c.ilha.abre = Some(Instant::now() + Duration::from_millis(35)); } }
        Ent::Sai => { c.ilha.fecha = Some(Instant::now() + Duration::from_millis(260)); c.ilha.abre = None; }
        Ent::Baixa(Bt::E) if c.ilha.fx.dur > 2.0 && c.ilha.bots.iter().any(|b| matches!(b.1, Bot::Ir) && b.0.tem(p)) => { let q = c.ilha.bots.iter().find(|b| matches!(b.1, Bot::Ir)).unwrap().0; c.ilha.puxa = Some((q, ((p.0 - q.x) / q.w).clamp(0.0, 1.0))); c.ilha.f.suja = true; }
        Ent::Sobe(Bt::E) if c.ilha.puxa.is_some() => { let (_, v) = c.ilha.puxa.take().unwrap(); let t = c.ilha.fx.dur * v as f64; c.ilha.fx.ir(t); midia::manda(Cmd::Ir(t)); c.ilha.f.suja = true; }
        Ent::Baixa(Bt::E) if faixa_em(&c.ilha.bots, p).is_some() => { let (k, q) = faixa_em(&c.ilha.bots, p).unwrap(); let q = q.dentro(10.0); c.ilha.eqz = Some((k, q)); por_faixa(c, k, 12.0 - ((p.1 - q.y) / q.h).clamp(0.0, 1.0) * 24.0); }
        Ent::Sobe(Bt::E) if c.ilha.eqz.is_some() => { c.ilha.eqz = None; guardar_eq(c); }
        Ent::Baixa(Bt::E) => { win::no_topo(c.ilha.f.h); c.ilha.ap = c.ilha.bots.iter().find(|b| b.0.tem(p)).map(|b| b.0); c.ilha.tq.apertar(); }
        Ent::Sobe(Bt::E) => {
            c.ilha.tq.soltar();
            if let Some((_, b)) = c.ilha.bots.iter().find(|b| b.0.tem(p)).cloned() { match b {
                Bot::Tocar => midia::manda(Cmd::Tocar), Bot::Prox => midia::manda(Cmd::Prox), Bot::Ant => midia::manda(Cmd::Ant),
                Bot::Ir => {}
                Bot::AbreEq => { c.ilha.pag = 4; mudar(c); } Bot::Faixa(_) => {}
                Bot::Estilo(k) => { c.gravar(&[("eq_nome", serde_json::json!(crate::reforco::ESTILOS[k].0))]); c.mudou("eq_nome"); c.ilha.f.suja = true; }
                Bot::Som(d) => crate::reforco::mais(d), Bot::Boost => { crate::reforco::proximo(); c.ilha.f.suja = true; }
                Bot::Aviso(a) => { c.ilha.aviso = None; mudar(c); c.ativar(&a); }
            } }
        }
        Ent::Sobe(Bt::D) => {
            let q = cursor();
            let pg = |p: &'static str| -> Option<Acao> { Some(Box::new(move |c: &mut Casca| c.pagina(p))) };
            c.abrir_menu(q.0, q.1, false, vec![("Ajustar a ilha".into(), pg("ilha")), ("Letra da música".into(), pg("letras")), ("Papel de cada música".into(), pg("musicas")), (String::new(), None), ("Todos os ajustes".into(), pg("inicio"))]);
        }
        Ent::Roda(d) if c.ilha.aberta && faixa_em(&c.ilha.bots, c.ilha.f.cursor()).is_some() => { let k = faixa_em(&c.ilha.bots, c.ilha.f.cursor()).unwrap().0; let v = crate::reforco::eq()[k]; por_faixa(c, k, v + d.signum()); guardar_eq(c); }
        Ent::Roda(d) if c.ilha.aberta && zona_som(&c.ilha.bots).is_some_and(|q| q.tem(c.ilha.f.cursor())) => crate::reforco::mais(if d > 0.0 { 5 } else { -5 }),
        Ent::Roda(d) if c.ilha.aberta && c.ilha.roda.elapsed().as_millis() > 220 => { c.ilha.roda = Instant::now(); c.ilha.pag = (c.ilha.pag as i32 + if d < 0.0 { 1 } else { 4 }) as usize % 5; mudar(c); }
        _ => {}
    }
}
fn faixa_em(b: &[(R, Bot)], p: (f32, f32)) -> Option<(usize, R)> { b.iter().find_map(|b| match b.1 { Bot::Faixa(k) if b.0.tem(p) => Some((k, b.0)), _ => None }) }
fn por_faixa(c: &mut Casca, k: usize, v: f32) { let mut e = crate::reforco::eq(); e[k] = if v.abs() < 0.6 { 0.0 } else { v.clamp(-12.0, 12.0) }; crate::reforco::por_eq(&e); c.ilha.f.suja = true; }
fn guardar_eq(c: &mut Casca) { let e = crate::reforco::eq(); c.gravar(&[("eq_nome", serde_json::json!("meu")), ("eq", serde_json::json!(e.map(|v| (v * 10.0).round() / 10.0)))]); c.ilha.f.suja = true; }
/// Do botao de diminuir ate o de aumentar: a rodinha do mouse vale aqui.
fn zona_som(b: &[(R, Bot)]) -> Option<R> { let f = |s: bool| b.iter().find(|b| matches!(b.1, Bot::Som(d) if (d > 0) == s)).map(|b| b.0); let (a, z) = (f(false)?, f(true)?); Some(r(a.x, a.y, z.x + z.w - a.x, a.h)) }
fn mmss(s: f64) -> String { format!("{}:{:02}", s as i64 / 60, s as i64 % 60) }
pub fn quadro(c: &mut Casca) -> bool {
    let ag = Instant::now();
    if c.ilha.h.v <= h0() + 1.0 { c.ilha.desce = if c.dock.oculto { 0.0 } else { c.ilha.fundo }; } // decide antes de abrir
    // a capa vira imagem aqui, mesmo com a ilha escondida: o dock e os widgets tambem usam
    if c.ilha.bcapa.is_none() && c.ui.pronta() { if let Some(b) = c.ilha.capa.as_ref().and_then(|f| c.ui.de_pontos(&f.px, f.w, f.h)) { c.ilha.bcapa = Some(b); c.dock.f.suja = true; if let Some(p) = &mut c.painel { p.f.suja = true; } } }
    if c.ilha.disc { // some e aparece: o texto so sai depois que ela apagou
        let i = &mut c.ilha;
        let fica = i.pode && (i.aberta || i.aviso.as_ref().is_some_and(|a| a.1 > ag));
        i.some.alvo = fica as u8 as f32;
        if fica && !i.f.vis { i.some.v = 0.0; i.w.para(i.w.alvo); i.h.para(i.h.alvo); let _ = i.f.dt(); i.f.op = 0.0; i.f.mostrar(true); }
        if !fica && i.f.vis && i.some.v < 0.03 { i.aviso = None; i.f.mostrar(false); i.some.para(0.0); }
        if i.f.vis && i.some.v != i.some.alvo { i.f.suja = true; } else if let (true, Some(a)) = (i.f.vis && !i.aberta, &i.aviso) { let ms = a.1.saturating_duration_since(ag).as_millis() as u64 + 5; c.em_breve(ms); }
    } else if c.ilha.aviso.as_ref().is_some_and(|a| a.1 <= ag) { c.ilha.aviso = None; mudar(c); }
    if c.ilha.puxa.is_none() && c.ilha.eqz.is_none() && c.ilha.fecha.is_some_and(|t| t <= ag) { c.ilha.fecha = None; if !sobre(c) { abrir(c, false); } }
    if c.ilha.abre.is_some_and(|t| t <= ag) { c.ilha.abre = None; if sobre(c) { abrir(c, true); } }
    crate::reforco::VENDO.store(c.ilha.aberta && (c.ilha.pag == 0 || c.ilha.pag == 4) && c.ilha.f.vis || c.painel.as_ref().is_some_and(|p| p.tipo == crate::mini::PLAYER), std::sync::atomic::Ordering::Relaxed);
    let espera = c.ilha.fecha.is_some() || c.ilha.abre.is_some();
    if c.ilha.aberta && c.ilha.pag == 0 && c.ilha.tem_letra(&c.cfg) != (c.ilha.h.alvo > 200.0) { mudar(c); } // a letra chegou com o painel ja aberto
    // as ondinhas e a barra de tempo pedem poucos quadros, nao todos
    let eq = c.ilha.f.vis && c.ilha.fx.est == Est::Toca && c.ilha.aviso.is_none() && (!c.ilha.aberta || c.ilha.pag == 0);
    if eq && !c.ilha.f.suja && c.ilha.roda_eq() { c.ilha.f.suja = true; }
    if !c.ilha.f.suja { if eq { c.em_breve(33); } return espera; }
    let tema = c.tema_cor().filter(|_| c.cfg.s("tema_segue", "nada") == "papel" || c.ilha.fx.est == Est::Nada);
    let i = &mut c.ilha;
    let dt = i.f.dt();
    if !i.f.vis { i.f.suja = false; i.luz = -1.0; return false; }
    if eq { i.fase += dt; }
    if i.disc { i.some.passo(dt, 0.004); i.f.op = i.some.v.clamp(0.0, 1.0); }
    let mut vivo = (i.disc && i.some.v != i.some.alvo) | i.w.passo(dt, 0.05) | i.h.passo(dt, 0.05) | i.op.passo(dt, 0.015) | i.rol.passo(dt, 0.01) | i.tq.f.passo(dt, 0.002);
    let notch = c.cfg.s("ilha_forma", "pilula") == "notch";
    let modo = c.cfg.s("ilha_cor", "musica");
    if i.luz >= 0.0 {
        i.luz += dt / 2.3;
        let t = win::principal(); let e = i.f.esc();
        let v = i.luz.min(1.0); let s = 0.5 - 0.5 * (std::f32::consts::PI * v).cos();
        let lw = (t.right - t.left) as f32 / e;
        let x = -160.0 + (lw + 320.0) * s;
        if i.luz >= 1.0 { i.luz = -1.0; c.topo.luz = -9999.0; } else { c.topo.luz = x; vivo = true; }
        c.topo.f.suja = true;
    }
    let lx = if i.luz >= 0.0 { c.topo.luz - (i.f.x - win::principal().left) as f32 / i.f.esc() } else { -999.0 };
    let q = i.forma(notch);
    let mut bots = vec![];
    let cfg = &c.cfg;
    let uso = c.uso;
    let (mut bc, mut bv) = (i.bcapa.take(), i.bvidro.take());
    let fp: *mut Folha = &mut i.f; // a folha e os dados da ilha sao partes separadas
    let i2 = &*i;
    unsafe { &mut *fp }.pintar(&mut c.ui, dt, |u, _, _| {
        u.fixo = true;
        if bc.is_none() { bc = i2.capa.as_ref().and_then(|f| u.de_pontos(&f.px, f.w, f.h)); }
        if bv.is_none() { bv = i2.vidro.as_ref().and_then(|f| u.de_pontos(&f.px, f.w, f.h)); }
        let d = Des { i: i2, cfg, capa: bc.as_ref(), op: i2.op.v.clamp(0.0, 1.0), cor: tema.or(i2.tinta).unwrap_or(W), uso };
        if q.h > h0() + 12.0 { for k in 0..7 { let k = k as f32; if let Some(g) = contorno(u, r(q.x - k * 1.6, q.y, q.w + k * 3.2, q.h + k * 2.0), notch) { u.encher(&g, Cor(0, 0.035)); } } } // sombra so quando aberta
        let Some(g) = contorno(u, q, notch) else { return };
        let op = if solido() { 1.0 } else { cfg.n("ilha_opac", 100) as f32 / 100.0 };
        let pr = crate::visual::hex(&cfg.s("ilha_tinta", "")).filter(|_| modo == "propria");
        if modo == "preta" { u.encher(&g, Cor(0, op)); } else if let Some(p) = pr { match crate::visual::hex(&cfg.s("ilha_tinta2", "")) { Some(p2) => { let t = u.tinta((q.x, q.y), (q.x + q.w, q.y + q.h), &[(0.0, Cor(p, op)), (1.0, Cor(p2, op))], 1.0); u.encher_com(&g, t.as_ref()); } None => u.encher(&g, Cor(p, op)) } } else {
            let ab = if solido() { 1.0 } else { (0.62 + 0.35 * ((q.h - 26.0) / 50.0).clamp(0.0, 1.0)) * op };
            if let (Some(b), "musica", true) = (&bv, modo.as_str(), i2.fx.est != Est::Nada && tema.is_none()) { let t = u.tinta_foto(b, r(q.x, q.y + (q.h - q.w) / 2.0, q.w, q.w), ab); u.encher_com(&g, t.as_ref()); }
            else { let c = if let (Some(t), "musica") = (tema, modo.as_str()) { t } else if modo == "musica" && i2.fx.est != Est::Nada { i2.tinta.unwrap_or(0x84848c) } else { 0x84848c }; let t = u.tinta((q.x, q.y), (q.x + q.w / 2.0, q.y + q.h), &[(0.0, Cor(mistura(c, 0, 0.55), 1.0)), (1.0, Cor(mistura(c, 0, 0.82), 1.0))], ab); u.encher_com(&g, t.as_ref()); }
            if let Some(g) = contorno(u, q.dentro(0.5), notch) { let l = u.tinta((q.x, q.y), (q.x, q.y + q.h), &[(0.0, br(125.0)), (1.0, br(28.0))], 1.0); u.tracar_com(&g, l.as_ref(), 1.0); }
        }
        if let (Some(b), Some(g)) = (crate::visual::hex(&cfg.s("ilha_borda", "")), contorno(u, q.dentro(0.6), notch)) { u.tracar(&g, Cor(b, 0.95), 1.3); }
        u.camada(Some(&g), 1.0, |u| {
            if lx > -160.0 && lx < LARG + 60.0 { let b = u.tinta((lx, 0.0), (lx + 90.0, 34.0), &[(0.0, br(0.0)), (0.5, br(70.0)), (1.0, br(0.0))], 1.0); u.ret_com(q, 0.0, b.as_ref()); }
            if i2.aviso.is_some() { d.aviso(u, q, &mut bots); }
            else if i2.aberta {
                let a = r((LARG - i2.w.alvo) / 2.0, q.y, i2.w.alvo, i2.h.alvo);
                match i2.pag { 0 => d.musica(u, a, &mut bots), 1 => d.clima(u, a), 2 => d.calendario(u, a), 4 => d.equalizador(u, a, &mut bots), _ => d.sistema(u, a) }
                for k in 0..5 { u.bola(a.x + a.w / 2.0 + (k as f32 - 2.0) * 9.0, a.y + a.h - 8.0, 2.0, d.b(if k == i2.pag { 220.0 } else { 60.0 })); }
            } else { d.mini(u, q); }
        });
        u.mao = bots.iter().any(|b: &(R, Bot)| b.0.tem(u.mouse));
        u.fixo = false;
    });
    (i.bcapa, i.bvidro, i.bots) = (bc, bv, bots);
    i.f.suja = vivo;
    i.ult_eq = Instant::now();
    if eq && !vivo { c.em_breve(33); }
    vivo || espera
}
impl Ilha { fn roda_eq(&self) -> bool { self.ult_eq.elapsed().as_millis() >= 32 } }
fn contorno(u: &Ui, q: R, notch: bool) -> Option<windows::Win32::Graphics::Direct2D::ID2D1PathGeometry> {
    let t = ((q.h - h0()) / 90.0).clamp(0.0, 1.0);
    let p = |x: f32, y: f32| P2 { X: x, Y: y };
    let cu = |a: P2, b: P2, c: P2| D2D1_BEZIER_SEGMENT { point1: a, point2: b, point3: c };
    let (l, d, b) = (q.x, q.x + q.w, q.y + q.h);
    u.forma(|g| unsafe {
        if !notch {
            let (z, k) = ((q.h / 2.0).min(13.0 + 17.0 * t), 0.448);
            g.BeginFigure(p(l + z, q.y), D2D1_FIGURE_BEGIN_FILLED);
            g.AddLine(p(d - z, q.y)); g.AddBezier(&cu(p(d - z * k, q.y), p(d, q.y + z * k), p(d, q.y + z)));
            g.AddLine(p(d, b - z)); g.AddBezier(&cu(p(d, b - z * k), p(d - z * k, b), p(d - z, b)));
            g.AddLine(p(l + z, b)); g.AddBezier(&cu(p(l + z * k, b), p(l, b - z * k), p(l, b - z)));
            g.AddLine(p(l, q.y + z)); g.AddBezier(&cu(p(l, q.y + z * k), p(l + z * k, q.y), p(l + z, q.y)));
        } else {
            let (z, s) = (11.0 + 15.0 * t, 7.0 + 5.0 * t); // canto de baixo e curva que encosta na borda da tela
            g.BeginFigure(p(l - s, 0.0), D2D1_FIGURE_BEGIN_FILLED);
            g.AddBezier(&cu(p(l - s * 0.33, 0.0), p(l, s * 0.33), p(l, s)));
            g.AddLine(p(l, b - z)); g.AddBezier(&cu(p(l, b - z * 0.42), p(l + z * 0.42, b), p(l + z, b)));
            g.AddLine(p(d - z, b)); g.AddBezier(&cu(p(d - z * 0.42, b), p(d, b - z * 0.42), p(d, b - z)));
            g.AddLine(p(d, s)); g.AddBezier(&cu(p(d, s * 0.33), p(d + s * 0.33, 0.0), p(d + s, 0.0)));
        }
        g.EndFigure(D2D1_FIGURE_END_CLOSED);
    })
}
struct Des<'a> { i: &'a Ilha, cfg: &'a crate::barra::Cfg, capa: Option<&'a ID2D1Bitmap>, op: f32, cor: u32, uso: crate::monitores::Uso }
impl Des<'_> {
    fn b(&self, a: f32) -> Cor { Cor(estilo().ilha_txt.unwrap_or(W), a / 255.0 * self.op) }
    fn arte(&self, u: &mut Ui, q: R, z: f32) { match self.capa { Some(b) => { let t = u.tinta_foto(b, q, self.op); u.ret_com(q, z, t.as_ref()); } None => { u.ret(q, z, Cor(0x3a3a3e, self.op)); u.ico(q.x + q.w / 2.0, q.y + q.h / 2.0, q.w * 0.55, ic::NOTAS, self.b(200.0)); } } }
    fn ondas(&self, u: &Ui, x: f32, y: f32, h: f32, l: f32, esp: f32) {
        let t = self.i.fase;
        for k in 0..4 { let k = k as f32; let f = if self.i.fx.est == Est::Toca { 0.22 + 0.78 * ((t * (5.1 + k * 1.37) + k * 1.9).sin() * (t * (2.3 + k * 0.6) + k).sin()).abs() } else { 0.2 }; let a = (h * f).max(l); u.ret(r(x + k * esp, y - a / 2.0, l, a), l / 2.0, Cor(self.cor, self.op)); }
    }
    fn mini(&self, u: &mut Ui, q: R) {
        let cy = q.y + q.h / 2.0;
        let h = &self.i.hora;
        if self.i.modo == 2 { // CPU, memoria e hora
            for (k, (n, v)) in [("CPU", self.uso.cpu), ("RAM", self.uso.ram)].into_iter().enumerate() {
                let x = q.x + 12.0 + k as f32 * 76.0;
                u.anel(x + 6.0, cy, 6.0, 2.4, v / 100.0, if v > 85.0 { Cor(0xff453a, self.op) } else { self.b(235.0) });
                u.txt(r(x + 17.0, q.y, 56.0, q.h), &format!("{n} {v:.0}%"), 11.5, 600, self.b(235.0), Al::E);
            }
            u.txt(r(q.x + q.w - 62.0, q.y, 48.0, q.h), h.get(h.len().saturating_sub(5)..).unwrap_or(""), 12.5, 600, self.b(245.0), Al::D);
            return;
        }
        if self.i.modo == 0 && self.i.fx.est != Est::Nada {
            self.arte(u, r(q.x + 6.0, cy - 9.0, 18.0, 18.0), 5.0);
            u.txt(r(q.x + 32.0, q.y, q.w - 114.0, q.h), &self.i.frase(self.cfg), 12.0, 600, self.b(240.0), Al::C);
            u.txt(r(q.x + q.w - 78.0, q.y, 42.0, q.h), h.get(h.len().saturating_sub(5)..).unwrap_or(""), 12.0, 600, self.b(225.0), Al::D);
            self.ondas(u, q.x + q.w - 28.0, cy, 12.0, 2.6, 4.6);
            return;
        }
        let mut z = q;
        if let (Some(t), true) = (&self.i.tempo, self.cfg.b("clima", true)) { u.ico(q.x + 20.0, cy, 16.0, t.icone, self.b(235.0)); u.txt(r(q.x + 31.0, q.y, 40.0, q.h), &t.temp, 12.0, 600, self.b(215.0), Al::E); z = r(q.x + 58.0, q.y, q.w - 58.0, q.h); }
        u.txt(z, h, 13.0, 600, self.b(245.0), Al::C);
    }
    fn aviso(&self, u: &mut Ui, q: R, bots: &mut Vec<(R, Bot)>) {
        let cy = q.y + q.h / 2.0;
        match &self.i.aviso.as_ref().unwrap().0 {
            Tipo::Volume(v) => {
                u.ico(q.x + 19.5, cy, 15.0, if *v == 0 { ic::SOM_M } else if *v < 34 { ic::SOM_B } else { ic::SOM }, self.b(255.0));
                let b = r(q.x + 40.0, cy - 2.0, q.w - 98.0, 4.0);
                u.ret(b, 2.0, self.b(50.0)); u.ret(r(b.x, b.y, b.w * *v as f32 / 100.0, 4.0), 2.0, self.b(245.0));
                u.txt(r(q.x + q.w - 54.0, q.y, 42.0, q.h), &if *v > 0 { format!("{v}%") } else { "Mudo".into() }, 12.0, 600, self.b(255.0), Al::D);
            }
            Tipo::Caps(on) => { u.ico(q.x + 19.5, cy, 15.0, if *on { ic::CAPS1 } else { ic::CAPS0 }, self.b(255.0)); u.txt(r(q.x + 40.0, q.y, q.w - 54.0, q.h), if *on { "Caps Lock ligado" } else { "Caps Lock desligado" }, 12.0, 600, self.b(255.0), Al::D); }
            Tipo::App { app, titulo, texto } => {
                let (x, y, l) = (q.x + 16.0, q.y + 23.0, q.w - 88.0);
                u.ret(r(x, y, 40.0, 40.0), 12.0, self.b(34.0)); u.ico(x + 20.0, y + 20.0, 18.0, ic::SINO, self.b(255.0));
                let t = if titulo.is_empty() { app } else { titulo };
                u.txt(r(x + 54.0, q.y + 14.0, l, 16.0), app, 11.0, 500, self.b(155.0), Al::E);
                u.txt(r(x + 54.0, q.y + 31.0, l, 18.0), t, 14.0, 600, self.b(255.0), Al::E);
                u.txt(r(x + 54.0, q.y + 51.0, l, 18.0), texto, 12.0, 500, self.b(195.0), Al::E);
                bots.push((q, Bot::Aviso(app.clone())));
            }
        }
    }
    fn botao(&self, u: &mut Ui, x: f32, y: f32, i: char, t: f32, b: Bot, bots: &mut Vec<(R, Bot)>) {
        let q = r(x - t * 0.9, y - t * 0.9, t * 1.8, t * 1.8);
        if self.i.ap.is_some_and(|a| a.tem((x, y))) { u.escala(x, y, self.i.tq.f.v); }
        if q.tem(u.mouse) { u.bola(x, y, t * 0.9, self.b(30.0)); }
        u.ico(x, y, t, i, self.b(255.0));
        u.escala(0.0, 0.0, 1.0);
        bots.push((q, b));
    }
    fn musica(&self, u: &mut Ui, q: R, bots: &mut Vec<(R, Bot)>) {
        let (x, y, f) = (q.x + 18.0, q.y + 16.0, &self.i.fx);
        self.arte(u, r(x, y, 62.0, 62.0), 14.0);
        if f.est == Est::Nada { u.txt(r(x + 78.0, y, 280.0, 62.0), "Nada tocando", 15.0, 600, self.b(170.0), Al::E); return; }
        u.txt(r(x + 78.0, y + 11.0, q.w - 160.0, 20.0), &f.titulo, 15.0, 600, self.b(255.0), Al::E);
        u.txt(r(x + 78.0, y + 33.0, q.w - 160.0, 18.0), &f.artista, 12.0, 500, self.b(170.0), Al::E);
        self.ondas(u, q.x + q.w - 48.0, y + 31.0, 22.0, 4.0, 6.4);
        let mut yb = y + 78.0;
        if self.i.tem_letra(self.cfg) { self.letra(u, r(q.x + 20.0, y + 64.0, q.w - 40.0, 82.0)); yb += 84.0; }
        let b = r(x + 42.0, yb - 2.5, q.w - 120.0, 5.0);
        let p = match self.i.puxa { Some((_, v)) => f.dur * v as f64, None => f.pos() };
        let perto = self.i.puxa.is_some() || r(b.x - 6.0, b.y - 11.0, b.w + 12.0, 27.0).tem(u.mouse) && f.dur > 2.0;
        let b = if perto { r(b.x, b.y - 1.0, b.w, 7.0) } else { b }; // engrossa para mostrar que da para puxar
        let v = if f.dur > 0.0 { (p / f.dur).min(1.0) as f32 } else { 0.0 };
        u.ret(b, b.h / 2.0, self.b(50.0));
        u.ret(r(b.x, b.y, (b.w * v).max(if v > 0.0 { b.h } else { 0.0 }), b.h), b.h / 2.0, Cor(self.cor, self.op));
        if perto { u.bola(b.x + b.w * v, b.y + b.h / 2.0, 7.0, Cor(W, self.op)); }
        u.txt(r(x, yb - 8.0, 38.0, 16.0), &mmss(p), 11.0, 500, self.b(150.0), Al::E);
        if f.dur > 0.0 { u.txt(r(q.x + q.w - 56.0, yb - 8.0, 38.0, 16.0), &mmss(f.dur), 11.0, 500, self.b(150.0), Al::D); bots.push((r(b.x, b.y - 10.0, b.w, 27.0), Bot::Ir)); }
        let (cx, cy) = (q.x + q.w / 2.0, yb + 28.0);
        self.botao(u, cx - 60.0, cy, ic::VOLTA, 19.0, Bot::Ant, bots);
        self.botao(u, cx, cy, if f.est == Est::Toca { ic::PAUSE } else { ic::PLAY }, 24.0, Bot::Tocar, bots);
        self.botao(u, cx + 60.0, cy, ic::AVANCA, 19.0, Bot::Prox, bots);
        if self.cfg.b("ilha_som", true) { self.volume(u, q, cy, bots); }
    }
    /// Volume so da musica, de um lado, e o Boost, do outro.
    fn volume(&self, u: &mut Ui, q: R, cy: f32, bots: &mut Vec<(R, Bot)>) {
        use std::sync::atomic::Ordering::Relaxed;
        let v = match crate::reforco::VOLM.load(Relaxed) { -1 => crate::monitores::VOL.load(Relaxed), v => v };
        let x = q.x + 18.0;
        for (k, d) in [(0.0, -5), (78.0, 5)] {
            let c = (x + 13.0 + k, cy);
            let b = r(c.0 - 13.0, c.1 - 13.0, 26.0, 26.0);
            if self.i.ap.is_some_and(|a| a.tem(c)) { u.escala(c.0, c.1, self.i.tq.f.v); }
            u.bola(c.0, c.1, 13.0, self.b(if b.tem(u.mouse) { 44.0 } else { 24.0 }));
            u.ret(r(c.0 - 5.0, c.1 - 0.9, 10.0, 1.8), 0.9, self.b(240.0));
            if d > 0 { u.ret(r(c.0 - 0.9, c.1 - 5.0, 1.8, 10.0), 0.9, self.b(240.0)); }
            u.escala(0.0, 0.0, 1.0);
            bots.push((b, Bot::Som(d)));
        }
        u.txt(r(x + 27.0, cy - 12.0, 50.0, 16.0), &if v == 0 { "Mudo".into() } else { format!("{v}%") }, 12.0, 600, self.b(235.0), Al::C);
        let t = r(x + 34.0, cy + 7.0, 36.0, 3.0);
        u.ret(t, 1.5, self.b(45.0));
        if v > 0 { u.ret(r(t.x, t.y, (t.w * v as f32 / 100.0).max(3.0), t.h), 1.5, Cor(self.cor, self.op)); }
        // tres reguinhas: abre o equalizador
        let c = (q.x + q.w - 18.0 - 84.0 - 21.0, cy);
        let (b, on) = (r(c.0 - 13.0, c.1 - 13.0, 26.0, 26.0), crate::reforco::usa_eq());
        if self.i.ap.is_some_and(|a| a.tem(c)) { u.escala(c.0, c.1, self.i.tq.f.v); }
        u.bola(c.0, c.1, 13.0, if on { Cor(self.cor, self.op) } else { self.b(if b.tem(u.mouse) { 44.0 } else { 24.0 }) });
        let tx = if on { self.sobre_cor() } else { self.b(230.0) };
        for (k, y) in [(-4.5, 2.0), (0.0, -2.5), (4.5, 0.5)] { u.ret(r(c.0 + k - 0.7, c.1 - 5.5, 1.4, 11.0), 0.7, Cor(tx.0, tx.1 * 0.55)); u.bola(c.0 + k, c.1 + y, 2.0, tx); }
        u.escala(0.0, 0.0, 1.0);
        bots.push((b, Bot::AbreEq));
        self.boost(u, q, cy, bots);
    }
    fn sobre_cor(&self) -> Cor { let c = self.cor; Cor(if (c >> 16 & 255) * 299 + (c >> 8 & 255) * 587 + (c & 255) * 114 > 140_000 { 0x101014 } else { W }, self.op) }
    fn equalizador(&self, u: &mut Ui, q: R, bots: &mut Vec<(R, Bot)>) {
        use crate::{limitador::FREQ, reforco::*};
        u.txt(r(q.x + 22.0, q.y + 16.0, 200.0, 24.0), "Equalizador", 15.0, 600, self.b(255.0), Al::E);
        self.boost(u, q, q.y + 28.0, bots);
        let nome = self.cfg.s("eq_nome", "normal");
        let l = (q.w - 36.0 - 5.0 * 6.0) / 6.0;
        for (k, e) in ESTILOS.iter().enumerate() {
            let b = r(q.x + 18.0 + k as f32 * (l + 6.0), q.y + 52.0, l, 26.0);
            let on = nome == e.0;
            u.ret(b, 13.0, if on { Cor(self.cor, self.op) } else { self.b(if b.tem(u.mouse) { 44.0 } else { 24.0 }) });
            u.txt(b, e.1, 11.5, 600, if on { self.sobre_cor() } else { self.b(215.0) }, Al::C);
            bots.push((b, Bot::Estilo(k)));
        }
        let v = eq();
        let p = (q.w - 36.0) / v.len() as f32;
        let (y0, h) = (q.y + 98.0, 96.0);
        u.ret(r(q.x + 24.0, y0 + h / 2.0 - 0.5, q.w - 48.0, 1.0), 0.0, self.b(26.0));
        for (k, v) in v.into_iter().enumerate() {
            let x = q.x + 18.0 + p * (k as f32 + 0.5);
            let meu = self.i.eqz.is_some_and(|e| e.0 == k);
            let z = r(x - p / 2.0, y0 - 10.0, p, h + 20.0);
            let s = meu || self.i.eqz.is_none() && z.tem(u.mouse);
            u.ret(r(x - 2.0, y0, 4.0, h), 2.0, self.b(38.0));
            let y = y0 + h * (0.5 - v / 24.0);
            let m = y0 + h / 2.0;
            u.ret(r(x - 2.0, y.min(m), 4.0, (y - m).abs().max(0.1)), 2.0, Cor(self.cor, self.op));
            u.bola(x, y + 0.8, if s { 9.0 } else { 7.5 }, Cor(0, 0.22 * self.op));
            u.bola(x, y, if s { 8.5 } else { 7.0 }, Cor(W, self.op));
            let f = FREQ[k];
            let t = if s { format!("{v:+.0}").replace("+0", "0").replace("-0", "0") } else if f >= 1000.0 { format!("{}k", f / 1000.0).replace('.', ",") } else { format!("{f:.0}") };
            u.txt(r(x - p / 2.0, y0 + h + 11.0, p, 16.0), &t, 11.0, if s { 700 } else { 500 }, self.b(if s { 255.0 } else { 150.0 }), Al::C);
            bots.push((z, Bot::Faixa(k)));
        }
    }
    fn boost(&self, u: &mut Ui, q: R, cy: f32, bots: &mut Vec<(R, Bot)>) {
        let g = crate::reforco::GANHO.load(std::sync::atomic::Ordering::Relaxed);
        let b = r(q.x + q.w - 18.0 - 84.0, cy - 13.0, 84.0, 26.0);
        if self.i.ap.is_some_and(|a| a.tem((b.x + b.w / 2.0, cy))) { u.escala(b.x + b.w / 2.0, cy, 0.5 + 0.5 * self.i.tq.f.v); }
        let on = g > 100;
        u.ret(b, 13.0, if on { Cor(self.cor, self.op * if b.tem(u.mouse) { 0.86 } else { 1.0 }) } else { self.b(if b.tem(u.mouse) { 44.0 } else { 24.0 }) });
        let tx = if on { self.sobre_cor() } else { self.b(210.0) };
        u.ico(b.x + 17.0, cy, 14.0, ic::SOM, tx);
        u.txt(r(b.x + 27.0, b.y, 50.0, 26.0), &if on { format!("+{}%", g - 100) } else { "Boost".into() }, 12.0, 600, tx, Al::C);
        u.escala(0.0, 0.0, 1.0);
        bots.push((b, Bot::Boost));
    }
    /// Verso atual em destaque, com os vizinhos rolando atras.
    fn letra(&self, u: &mut Ui, q: R) {
        u.recortar(q);
        let (v, l) = (self.i.rol.v, &self.i.fx.letra);
        for k in (v as i32 - 2).max(0)..(v as i32 + 4).min(l.len() as i32) {
            let d = k as f32 - v;
            let p = (1.0 - d.abs()).max(0.0);
            let a = (0.30 + 0.70 * p - (d.abs() - 1.0).max(0.0) * 0.22).max(0.0);
            let t = &l[k as usize].1;
            u.txt(r(q.x, q.y + q.h / 2.0 - 13.0 + d * 26.0, q.w, 26.0), if t.is_empty() { "♪" } else { t }, 13.0 + (2.0 * p).round(), 600, self.b(255.0 * a), Al::C);
        }
        u.soltar();
    }
    fn clima(&self, u: &mut Ui, q: R) {
        let (x, y) = (q.x + 24.0, q.y + 26.0);
        let Some(t) = &self.i.tempo else { u.txt(r(x, y, 280.0, 50.0), "Buscando o clima...", 13.0, 500, self.b(150.0), Al::E); return };
        u.txt(r(x, y - 2.0, 210.0, 20.0), t.cidade.split(',').next().unwrap_or(""), 14.0, 600, self.b(255.0), Al::E);
        u.txt(r(x, y + 18.0, 210.0, 18.0), t.desc, 12.0, 500, self.b(150.0), Al::E);
        u.txt(r(q.x + q.w - 124.0, y - 6.0, 100.0, 44.0), &t.temp, 36.0, 500, self.b(255.0), Al::D);
        let l = (q.w - 48.0) / t.horas.len().max(1) as f32;
        for (k, (h, g, i)) in t.horas.iter().enumerate() { let a = r(x + k as f32 * l, y + 48.0, l, 15.0); u.txt(a, h, 10.0, 500, self.b(130.0), Al::C); u.ico(a.x + l / 2.0, y + 73.0, 18.0, *i, self.b(230.0)); u.txt(r(a.x, a.y + 36.0, l, 15.0), g, 11.0, 600, self.b(255.0), Al::C); }
    }
    fn calendario(&self, u: &mut Ui, q: R) {
        let d = unsafe { GetLocalTime() };
        let (x, y, l) = (q.x + 22.0, q.y + 22.0, (q.w - 44.0) / 7.0);
        let m = MESES[(d.wMonth as usize).clamp(1, 12) - 1];
        u.txt(r(x + 6.0, y, 200.0, 20.0), &format!("{}{} {}", m[..1].to_uppercase(), &m[1..], d.wYear), 14.0, 600, self.b(255.0), Al::E);
        for (k, s) in ["D", "S", "T", "Q", "Q", "S", "S"].iter().enumerate() { u.txt(r(x + k as f32 * l, y + 27.0, l, 14.0), s, 10.0, 600, self.b(110.0), Al::C); }
        let bi = d.wYear % 4 == 0 && d.wYear % 100 != 0 || d.wYear % 400 == 0;
        let dias = match d.wMonth { 2 => if bi { 29 } else { 28 }, 4 | 6 | 9 | 11 => 30, _ => 31 };
        let ini = (d.wDayOfWeek as i32 - (d.wDay as i32 - 1)).rem_euclid(7);
        for n in 1..=dias { let k = ini + n - 1; let (c, s) = ((k % 7) as f32, (k / 7) as f32); let a = r(x + c * l, y + 45.0 + s * 23.5, l, 22.0); let hoje = n == d.wDay as i32; if hoje { u.bola(a.x + l / 2.0, a.y + 11.0, 11.0, Cor(acento(), self.op)); } u.txt(a, &n.to_string(), 12.0, if hoje { 600 } else { 500 }, self.b(if hoje { 255.0 } else if c == 0.0 || c == 6.0 { 130.0 } else { 215.0 }), Al::C); }
    }
    fn sistema(&self, u: &mut Ui, q: R) {
        let (n, y) = (self.uso, q.y + 54.0);
        for (k, (t, v, c)) in [("CPU", n.cpu, 0x0a84ff), ("RAM", n.ram, 0x30d158), ("Disco", n.disco, 0xff9f0a)].into_iter().enumerate() { let x = q.x + 50.0 + k as f32 * 70.0; u.anel(x, y, 21.0, 4.5, v / 100.0, Cor(c, self.op)); u.txt(r(x - 21.0, y - 21.0, 42.0, 42.0), &format!("{v:.0}"), 12.0, 600, self.b(255.0), Al::C); u.txt(r(x - 35.0, y + 27.0, 70.0, 16.0), t, 11.0, 500, self.b(150.0), Al::C); }
        let x = q.x + q.w - 104.0;
        for (k, (i, v)) in [(ic::DESCE, n.desce), (ic::SOBE, n.sobe)].into_iter().enumerate() { let y = y - 8.0 + k as f32 * 24.0; u.ico(x + 6.0, y, 12.0, i, self.b(130.0)); u.txt(r(x + 18.0, y - 9.0, 82.0, 18.0), &vel(v), 12.0, 600, self.b(255.0), Al::E); }
    }
}
