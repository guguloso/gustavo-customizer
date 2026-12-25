//! Barra de menus do topo.
use crate::barra::Cfg;
use crate::casca::*;
use crate::monitores::{self as mon, Som};
use crate::{acoes, ic, ui::*};
use std::sync::atomic::Ordering::Relaxed;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

static MED: (std::sync::atomic::AtomicU32, std::sync::atomic::AtomicU32) = (std::sync::atomic::AtomicU32::new(32), std::sync::atomic::AtomicU32::new(0));
pub fn medidas(alt: u32, folga: u32) { MED.0.store(alt.clamp(24, 52), Relaxed); MED.1.store(folga.min(24), Relaxed); }
/// Altura da barra e, se ela flutua, a distancia das bordas.
pub fn alt() -> f32 { MED.0.load(Relaxed) as f32 }
pub fn folga() -> f32 { MED.1.load(Relaxed) as f32 }
const DIAS: [&str; 7] = ["dom", "seg", "ter", "qua", "qui", "sex", "sáb"];
const MES: [&str; 12] = ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"];
pub const CTRL: usize = 9;
const VOL: usize = 7;
struct Peca { ico: Option<char>, t: String, peso: u32, clica: bool, cor: Option<u32>, larg: Fis, op: Fis, m: Fis, tq: Toque, max: f32, vis: bool, x: f32, medir: bool }
impl Peca { fn n(ico: Option<char>, t: &str, peso: u32, clica: bool) -> Peca { Peca { ico, t: t.into(), peso, clica, cor: None, larg: Fis::nova(18.0, 460.0, 32.0), op: Fis::nova(1.0, 260.0, 32.0), m: Fis::nova(0.0, 520.0, 30.0), tq: Toque::novo(0.86), max: 9999.0, vis: true, x: 0.0, medir: true } }
    fn por(&mut self, t: &str, surgir: bool) { if t != self.t { if surgir { self.op.v = 0.0; self.op.vel = 0.0; } self.t = t.into(); self.medir = true; } } }
pub struct Topo { pub f: Folha, p: Vec<Peca>, c0: Option<u32>, c1: Option<u32>, mix: f32, pub luz: f32, ap: Option<usize>, pri: bool, plug: Vec<String> }
pub fn vel(b: f64) -> String { if b >= 1048576.0 { format!("{:.1} MB/s", b / 1048576.0).replace('.', ",") } else { format!("{:.0} KB/s", b / 1024.0) } }
impl Topo {
    pub fn novo() -> Topo {
        let p = vec![Peca::n(Some(ic::JANELAS), "", 500, true), Peca::n(None, "Área de trabalho", 700, false), Peca::n(None, "", 500, false), // 0 inicio, 1 app, 2 titulo
            Peca::n(Some(ic::REDE), "", 500, false), Peca::n(None, "CPU", 600, true), Peca::n(None, "RAM", 600, true), Peca::n(Some(ic::WIFI_B), "", 500, true), Peca::n(Some(ic::SOM), "", 500, true), Peca::n(Some(ic::LUPA_B), "", 500, true), Peca::n(Some(ic::CENTRAL), "", 500, true), Peca::n(None, " ", 600, true), Peca::n(Some(ic::SETA_CIMA), "", 500, true), Peca::n(None, "", 500, false), Peca::n(Some(ic::SINO), "", 500, true)]; // 13 sino, 12 texto do script; 3 rede .. 10 hora, 11 setinha dos apps abertos
        Topo { f: Folha::nova("Barra", false), p, c0: None, c1: None, mix: 1.0, luz: -9999.0, ap: None, pri: true, plug: vec![] }
    }
    /// Texto que o visual escreve na barra.
    pub fn roteiro(&mut self, t: &str) { if t != self.p[12].t { self.p[12].por(t, false); self.f.suja = true; } }
    pub fn quantos(&self) -> usize { self.plug.len() }
    /// Itens que os plugins querem na barra: nome, texto, cor e icone.
    pub fn plugins(&mut self, l: Vec<(String, String, Option<u32>, Option<char>)>) {
        let nomes: Vec<String> = l.iter().map(|x| x.0.clone()).collect();
        if nomes != self.plug { self.p.truncate(14); self.plug = nomes; self.ap = None; for _ in &l { self.p.push(Peca::n(None, "", 600, true)); } }
        for (k, (_, t, c, i)) in l.into_iter().enumerate() { let p = &mut self.p[14 + k]; if p.ico != i { p.ico = i; p.medir = true; } p.cor = c; p.por(&t, false); }
        self.f.suja = true;
    }
    pub fn medir(&mut self) { for p in &mut self.p { p.medir = true; } }
    /// Troca a cor da barra aos poucos (`None` volta ao vidro neutro).
    pub fn tingir(&mut self, c: Option<u32>) { if c != self.c1 { self.c0 = self.c1; self.c1 = c; self.mix = 0.0; self.f.suja = true; } }
    pub fn centro(&self, i: usize) -> f32 { self.p[i].x + self.p[i].larg.v / 2.0 }
    pub fn relogio(&mut self, c: &Cfg) {
        let n = unsafe { GetLocalTime() };
        let mut t = if c.b("ver_data", true) { format!("{}. {} de {}.  ", DIAS[n.wDayOfWeek as usize % 7], n.wDay, MES[(n.wMonth as usize).clamp(1, 12) - 1]) } else { String::new() };
        t += &if c.b("ver_segundos", false) { format!("{:02}:{:02}:{:02}", n.wHour, n.wMinute, n.wSecond) } else { format!("{:02}:{:02}", n.wHour, n.wMinute) };
        if t != self.p[10].t { self.p[10].por(&t, false); self.f.suja = true; }
    }
    pub fn janela(&mut self, app: &str, t: &str) {
        if app != self.p[1].t { self.p[1].por(app, true); self.f.suja = true; }
        let t = if t.trim().eq_ignore_ascii_case(app) { "" } else { t.strip_suffix(&format!(" - {app}")).unwrap_or(t) };
        if t != self.p[2].t { self.p[2].por(t, true); self.f.suja = true; }
    }
    fn sob(&self, x: f32) -> Option<usize> { self.p.iter().position(|p| p.vis && p.clica && x >= p.x && x < p.x + p.larg.v) }
}
/// Itens da direita, do canto para o meio, com os nomes usados no config.
pub const ITENS: &[(&str, &str, usize)] = &[("relogio", "Relógio", 10), ("central", "Central de controle", 9), ("sino", "Sino", 13), ("busca", "Busca", 8), ("som", "Som", 7), ("rede", "Rede", 6), ("setinha", "Setinha dos apps", 11), ("ram", "Memória", 5), ("cpu", "Processador", 4), ("velocidade", "Velocidade da internet", 3), ("texto", "Texto do visual", 12), ("plugins", "Plugins", 99)];
pub fn ordem_nomes(c: &Cfg) -> Vec<String> { let mut o: Vec<String> = c.g("barra_ordem").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|v| v.as_str()).filter(|s| ITENS.iter().any(|i| i.0 == *s)).map(|s| s.to_string()).collect(); for i in ITENS { if !o.iter().any(|x| x == i.0) { o.push(i.0.into()); } } o }
fn ordem(c: &Cfg, plug: usize) -> Vec<usize> { ordem_nomes(c).iter().flat_map(|n| match ITENS.iter().find(|i| i.0 == n).unwrap().2 { 99 => (14..14 + plug).collect(), i => vec![i] }).collect() }
pub fn quadro(c: &mut Casca) -> bool {
    let t = &mut c.topo;
    let dt = if t.f.suja { t.f.dt() } else { return false };
    if !t.f.vis { t.f.suja = false; return false; }
    let v = mon::VOL.load(Relaxed);
    t.p[VOL].ico = Some(if v == 0 { ic::SOM_M } else if v < 40 { ic::SOM_B } else { ic::SOM });
    let g = |k: &str, d: bool| c.cfg.b(k, d);
    for (i, on) in [(2, g("ver_titulo", true)), (3, g("ver_rede", false)), (4, g("ver_uso", true)), (5, g("ver_uso", true)), (13, g("ver_sino", true)), (6, g("ver_rede_botao", true)), (7, g("ver_som", true)), (8, g("ver_busca", true)), (9, g("ver_central", true)), (10, g("relogio_barra", false)), (11, g("ver_bandeja", true) && !crate::bandeja::lista().is_empty()), (12, !t.p[12].t.is_empty())] { t.p[i].vis = on; }
    if t.p[3].vis { t.p[3].por(&vel(c.uso.desce), false); }
    let anel = |i: usize| match i { 4 => Some(c.uso.cpu), 5 => Some(c.uso.ram), _ => None };
    let w = t.f.w as f32 / t.f.esc();
    let mut vivo = false;
    let sob = if t.f.mouse.0 >= 0.0 { t.sob(t.f.mouse.0) } else { None };
    for i in 0..t.p.len() {
        let max = if i == 12 { (w / 2.0 - 420.0).max(80.0) } else if i == 2 { (w / 2.0 - 330.0 - t.p[1].larg.alvo).max(60.0) } else { 9999.0 };
        let p = &mut t.p[i];
        if p.medir || p.max != max { p.medir = false; p.max = max; let mut n = 18.0 + if p.ico.is_some() { 16.0 } else { 0.0 } + if p.ico.is_some() && !p.t.is_empty() { 6.0 } else { 0.0 }; if !p.t.is_empty() { n += c.ui.larg(&p.t, if anel(i).is_some() { 11.0 } else { 13.0 }, p.peso) + 1.0; } if anel(i).is_some() { n += 22.0; } p.larg.alvo = n.min(max); if t.pri { p.larg.para(p.larg.alvo); } }
        p.m.alvo = (sob == Some(i)) as u8 as f32;
        p.op.alvo = 1.0;
        vivo |= p.larg.passo(dt, 0.2) | p.op.passo(dt, 0.01) | p.m.passo(dt, 0.004) | p.tq.f.passo(dt, 0.002);
    }
    t.pri = false;
    if t.mix < 1.0 { t.mix = (t.mix + dt / 0.7).min(1.0); vivo = true; }
    let mut x = 8.0;
    for i in 0..3 { if t.p[i].vis { t.p[i].x = x; x += t.p[i].larg.v + 2.0; } }
    let mut x = w - 8.0;
    let ordem = ordem(&c.cfg, t.plug.len());
    for i in ordem { if t.p[i].vis { x -= t.p[i].larg.v; t.p[i].x = x; x -= 2.0; } }
    let (fosco, forca) = (g("vidro", true) && !solido(), (20.0 + c.cfg.n("forca", 45) as f32 * 2.1).min(235.0) / 255.0);
    let (bc, bc2, bo) = (crate::visual::hex(&c.cfg.s("barra_cor", "")), crate::visual::hex(&c.cfg.s("barra_cor2", "")), if solido() { 1.0 } else { c.cfg.f("barra_opac", 0.9) as f32 });
    let zb = if folga() > 0.0 { alt() * c.cfg.n("barra_canto", 70) as f32 / 200.0 } else { 0.0 };
    let bor = crate::visual::hex(&c.cfg.s("barra_borda", ""));
    let opv = c.cfg.g("barra_opac").and_then(|v| v.as_f64()).map(|v| v as f32).filter(|_| !solido()).or(solido().then_some(1.0));
    let (p, c0, c1, mix, luz) = (&t.p, t.c0, t.c1, 1.0 - (1.0 - t.mix).powi(3), t.luz);
    t.f.pintar(&mut c.ui, dt, |u, w, h| {
        if let Some(x) = bc { u.ret(r(0.0, 0.0, w, h), zb, Cor(x, bo)); if let Some(y) = bc2 { let b = u.tinta((0.0, 0.0), (w, 0.0), &[(0.0, Cor(y, 0.0)), (1.0, Cor(y, bo))], 1.0); u.ret_com(r(0.0, 0.0, w, h), zb, b.as_ref()); } } else { u.ret(r(0.0, 0.0, w, h), zb, Cor(0x1c1c1f, opv.unwrap_or(if fosco && zb == 0.0 { forca } else { 0.92 }))); }
        if !claro() && bc.is_none() { for (c, f) in [(c0, 1.0 - mix), (c1, mix)] { if let (Some(c), true) = (c, f > 0.01) {
            let l: Vec<(f32, Cor)> = [(0.3, 185.0), (0.62, 160.0), (0.36, 175.0), (0.62, 160.0), (0.3, 185.0)].iter().enumerate().map(|(k, (e, a))| (k as f32 / 4.0, Cor(mistura(c, 0, *e), a / 255.0 * f * opv.unwrap_or(1.0)))).collect();
            let b = u.tinta((0.0, 0.0), (w, 0.0), &l, 1.0); u.ret_com(r(0.0, 0.0, w, h), zb, b.as_ref());
        } } }
        if luz > -200.0 { let b = u.tinta((luz, 0.0), (luz + 150.0, 40.0), &[(0.0, Cor(0xfffffe, 0.0)), (0.5, Cor(0xfffffe, if claro() { 0.59 } else { 0.23 })), (1.0, Cor(0xfffffe, 0.0))], 1.0); u.ret_com(r(luz - 14.0, 0.0, 184.0, h), 0.0, b.as_ref()); }
        match bor { Some(b) if folga() > 0.0 => u.borda(r(0.0, 0.0, w, h), zb, Cor(b, 0.9), 1.2), Some(b) => u.ret(r(0.0, h - 1.2, w, 1.2), 0.0, Cor(b, 0.9)), None if folga() > 0.0 => u.borda(r(0.0, 0.0, w, h), zb, Cor(BR, 0.12), 1.0), None if opv.is_none_or(|o| o > 0.05) => u.ret(r(0.0, h - 1.0, w, 1.0), 0.0, Cor(BR, 0.063)), _ => {} }
        let tx0 = estilo().barra_txt.unwrap_or(BR);
        for (i, p) in p.iter().enumerate().filter(|p| p.1.vis) {
            let l = p.larg.v;
            let tx = p.cor.unwrap_or(tx0);
            if p.clica { u.escala(p.x + l / 2.0, h / 2.0, p.tq.f.v); }
            if p.m.v > 0.01 { let k = 0.72 + 0.28 * p.m.v; let (a, b) = (l * k.min(1.0), (alt() - 8.0) * k.min(1.06)); u.ret(r(p.x + (l - a) / 2.0, (alt() - b) / 2.0, a, b), b / 2.0, Cor(BR, 0.14 * p.m.v.min(1.0))); }
            let mut x = p.x + 9.0;
            if let Some(i) = p.ico { u.ico(x + 8.0, alt() / 2.0, if i == ic::SETA_CIMA { 13.0 } else { 16.0 }, i, Cor(tx, 1.0)); x += 22.0; }
            if let Some(v) = anel(i) { // nome e um anel que enche
                let t = u.larg(&p.t, 11.0, p.peso);
                u.txt(r(x, 0.0, t + 4.0, alt()), &p.t, 11.0, p.peso, Cor(tx, 0.9), Al::E);
                u.anel(x + t + 13.0, alt() / 2.0, 6.5, 2.4, v / 100.0, Cor(if v > 85.0 { 0xff453a } else { tx }, 0.95));
            } else if !p.t.is_empty() { u.txt(r(x, 0.0, (p.x + p.larg.alvo - x - 6.0).max(0.0), alt()), &p.t, 13.0, p.peso, Cor(tx, 0.96 * p.op.v.clamp(0.0, 1.0)), Al::E); }
            if p.clica { u.escala(0.0, 0.0, 1.0); }
        }
        u.mao = sob.is_some();
    });
    t.f.suja = vivo;
    vivo
}
pub fn entrada(c: &mut Casca, e: Ent, p: (f32, f32)) {
    let i = c.topo.sob(p.0);
    match e {
        Ent::Baixa(Bt::E) => { c.topo.ap = i; if let Some(i) = i { c.topo.p[i].tq.apertar(); } }
        Ent::Sobe(Bt::E) => {
            let a = c.topo.ap.take();
            if let Some(a) = a { c.topo.p[a].tq.soltar(); }
            if a.is_none() || a != i { return; }
            let (x, y) = (c.topo.f.x, c.topo.f.y + c.topo.f.a);
            match a.unwrap() {
                k if k >= 14 => { let n = c.topo.plug.get(k - 14).cloned().unwrap_or_default(); crate::plugins::clicar(c, &n); }
                4 | 5 => crate::tarefas::abrir(c), 13 => c.fazer("avisos"),
                0 => c.menu_principal(x + 8, y, false, "barra"), 6 => { acoes::abrir("ms-availablenetworks:", ""); } 7 => { let x = c.topo.centro(7); c.abrir_painel(2, x); } 8 => c.buscar(), 9 => { let x = c.topo.centro(9); c.abrir_painel(1, x); } 11 => { let x = c.topo.centro(11); c.abrir_painel(3, x); }
                10 => crate::win::teclas(&[VK_LWIN, VIRTUAL_KEY(0x41)]), _ => {}
            }
        }
        Ent::Sobe(Bt::M) if i == Some(VOL) => mon::som(Som::Mudo),
        Ent::Sobe(Bt::D) => { let q = cursor(); let y = c.topo.f.y + c.topo.f.a; c.menu_principal(q.0, y, false, "barra"); }
        Ent::Roda(d) if c.topo.sob(c.topo.f.mouse.0) == Some(VOL) => { let v = (mon::VOL.load(Relaxed) + (d * 4.0) as i32).clamp(0, 100); mon::som(Som::Por(v)); crate::ilha::avisar(c, crate::ilha::Tipo::Volume(v), 1400); }
        _ => {}
    }
}
