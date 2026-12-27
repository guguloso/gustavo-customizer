//! Central de controle em cartoes: conexoes, som, brilho, musica e os botoes que a pessoa escolher.
use crate::central::{self, Tela};
use crate::midia::Est;
use crate::monitores as mon;
use crate::{ic, ui::*};
use std::sync::{atomic::Ordering::Relaxed, Mutex};

const X: f32 = 24.0;
const L: f32 = 340.0;
const V: f32 = 10.0;
/// Botoes que podem ir na central: nome, simbolo, rotulo.
pub const BOTOES: &[(&str, char, &str)] = &[("perturbe", ic::L_LUA, "Silêncio"), ("apps_fundo", ic::SETA_CIMA, "Apps"), ("sons", ic::L_SONS, "Sons"), ("print", ic::L_PRINT, "Print"), ("gravar", ic::L_GRAVAR, "Gravar"), ("papel", ic::IMAGEM, "Papel"), ("ajustes", ic::L_AJUSTES, "Ajustes"), ("energia", ic::L_ENERGIA, "Energia"),
    ("versoes", ic::L_PALETA, "Versões"), ("tarefas", ic::L_TAREFAS, "Tarefas"), ("calc", ic::L_CALC, "Calcular"), ("baixados", ic::L_BAIXAR, "Downloads"), ("tela", ic::L_TELA, "Tela"), ("projetar", ic::L_PROJETAR, "Transmitir"), ("aviao", ic::L_AVIAO, "Avião"), ("bloquear", ic::L_CADEADO, "Bloquear")];
const PADRAO: usize = 8;
pub fn em_uso(c: &crate::barra::Cfg) -> bool { c.s("central_forma", "grade") == "cartoes" }
/// Os escolhidos, na ordem da pessoa.
pub fn botoes(c: &crate::barra::Cfg) -> Vec<&'static str> {
    match c.g("central_botoes").and_then(|v| v.as_array()) { Some(l) => l.iter().filter_map(|v| BOTOES.iter().find(|b| Some(b.0) == v.as_str())).map(|b| b.0).collect(), None => BOTOES[..PADRAO].iter().map(|b| b.0).collect() }
}
#[derive(Clone, Default)] struct Planta { rede: Option<R>, bt: Option<R>, sil: Option<R>, caixa: Option<R>, vol: Option<R>, bri: Option<R>, mus: Option<R>, bot: Vec<(&'static str, R)>, h: f32 }
static PLANTA: Mutex<Option<Planta>> = Mutex::new(None);
fn planta() -> Planta { PLANTA.lock().unwrap().clone().unwrap_or_default() }
/// Arruma os pedacos conforme o que esta ligado e devolve o tamanho.
pub fn medir(c: &crate::barra::Cfg) -> (f32, f32) {
    let mut p = Planta::default();
    let mut y = 24.0;
    if c.b("cen_rede", true) {
        let w = (L - V) / 2.0;
        p.rede = Some(r(X, y, w, 60.0));
        let q = r(X + w + V, y, w, 60.0);
        if central::conexoes().1 < 0 { p.sil = Some(q); } else { p.bt = Some(q); } // PC sem Bluetooth: o lugar vira algo que funciona
        y += 60.0 + V;
    }
    let (v, b) = (c.b("cen_som", true), c.b("cen_brilho", true));
    if v || b {
        let y0 = y;
        y += 8.0;
        if v { p.vol = Some(r(X + 48.0, y, 232.0, 42.0)); y += 42.0; }
        if b { p.bri = Some(r(X + 48.0, y, 232.0, 42.0)); y += 42.0; }
        y += 8.0;
        p.caixa = Some(r(X, y0, L, y - y0));
        y += V;
    }
    if c.b("cen_musica", true) { p.mus = Some(r(X, y, L, 82.0)); y += 82.0 + V; }
    let l = botoes(c);
    let l: Vec<_> = l.into_iter().filter(|b| *b != "perturbe" || p.sil.is_none()).collect(); // nao repete
    let n = if l.len() < 4 { l.len().max(1) } else { 4 };
    for (j, f) in l.chunks(n).enumerate() { let w = (L - V * (f.len() as f32 - 1.0)) / f.len() as f32; for (k, b) in f.iter().enumerate() { p.bot.push((b, r(X + k as f32 * (w + V), y + j as f32 * (68.0 + V), w, 68.0))); } } // a ultima fila se estica, sem buraco
    if !l.is_empty() { y += l.len().div_ceil(n) as f32 * (68.0 + V); }
    p.h = (y - V + 24.0).max(80.0);
    let h = p.h;
    *PLANTA.lock().unwrap() = Some(p);
    (L + X * 2.0, h)
}
fn toques(m: R) -> [(&'static str, R); 3] { let y = m.y + 14.0; [("ant", r(m.x + m.w - 122.0, y, 36.0, 40.0)), ("tocar", r(m.x + m.w - 86.0, y, 40.0, 40.0)), ("prox", r(m.x + m.w - 46.0, y, 36.0, 40.0))] }
pub fn sob(q: (f32, f32)) -> Option<&'static str> {
    let p = planta();
    for (r, n) in [(p.rede, "rede"), (p.bt, "bt"), (p.sil, "perturbe"), (p.vol, "vol"), (p.bri, "bri")] { if r.is_some_and(|r| r.tem(q)) { return Some(n); } }
    if let Some(t) = p.mus.and_then(|m| toques(m).into_iter().find(|t| t.1.tem(q))) { return Some(t.0); }
    p.bot.iter().find(|b| b.1.tem(q)).map(|b| b.0)
}
/// Arrastando o som ou o brilho.
pub fn puxar(n: &str, p: (f32, f32)) {
    let pl = planta();
    let Some(q) = (if n == "vol" { pl.vol } else { pl.bri }) else { return };
    let v = (((p.0 - q.x - 12.0) / (q.w - 24.0)).clamp(0.0, 1.0) * 100.0).round() as i32;
    if n == "vol" { mon::som(mon::Som::Por(v)); } else { central::por_brilho(v); }
}

pub fn pintar(u: &mut Ui, t: &Tela, w: f32, h: f32) {
    central::fundo(u, r(8.0, 8.0, w - 16.0, h - 16.0), t);
    let p = planta();
    let ac = acento();
    let sobre = if luz(ac) > 0.7 { 1 } else { 0xfffffe };
    let mo = u.mouse;
    let caixa = |u: &Ui, q: R, s: bool| { u.ret(q, 18.0, Cor(BR, if s { 0.16 } else { 0.095 })); let b = u.tinta((0.0, q.y), (0.0, q.y + q.h), &[(0.0, Cor(BR, 0.16)), (1.0, Cor(BR, 0.05))], 1.0); u.borda_com(q, 18.0, b.as_ref(), 1.0); };
    // conexoes
    let (rede, bt) = central::conexoes();
    for (q, i, n, d, on, a) in [(p.rede, ic::L_REDE, "Rede", if rede { "Conectada" } else { "Sem conexão" }, rede, "rede"), (p.bt, ic::L_BT, "Bluetooth", if bt == 1 { "Ligado" } else { "Desligado" }, bt == 1, "bt"), (p.sil, ic::L_LUA, "Silêncio", if t.quieto { "Ligado" } else { "Desligado" }, t.quieto, "perturbe")] {
        let Some(q) = q else { continue };
        if t.ap == Some(a) { u.escala(q.x + q.w / 2.0, q.y + q.h / 2.0, t.k); }
        caixa(u, q, q.tem(mo));
        u.bola(q.x + 30.0, q.y + 30.0, 18.5, if on { Cor(ac, 1.0) } else { Cor(BR, 0.15) });
        u.ico_c(q.x + 30.0, q.y + 30.0, 20.0, i, if on { Cor(sobre, 1.0) } else { Cor(BR, 0.95) });
        u.txt(r(q.x + 58.0, q.y + 12.5, q.w - 64.0, 18.0), n, 13.0, 600, Cor(BR, 0.98), Al::E);
        u.txt(r(q.x + 58.0, q.y + 30.0, q.w - 64.0, 16.0), d, 11.0, 500, Cor(BR, 0.64), Al::E);
        u.escala(0.0, 0.0, 1.0);
    }
    // som e brilho
    if let Some(q) = p.caixa { caixa(u, q, false); }
    let (v, b) = (mon::VOL.load(Relaxed), central::brilho_agora());
    for (q, v, i, n) in [(p.vol, v, if v == 0 { ic::L_SOM_M } else if v < 40 { ic::L_SOM_B } else { ic::L_SOM }, "vol"), (p.bri, b, ic::L_SOL, "bri")] {
        let Some(q) = q else { continue };
        let cy = q.y + q.h / 2.0;
        u.ico_c(X + 27.0, cy, 21.0, i, Cor(BR, if v < 0 { 0.4 } else { 0.95 }));
        let g = r(q.x, cy - 10.0, q.w, 20.0);
        u.ret(g, 10.0, Cor(BR, 0.15));
        if v < 0 { u.txt(g, "Este monitor não deixa mudar", 10.5, 500, Cor(BR, 0.6), Al::C); continue; }
        let x = q.x + 10.0 + (q.w - 20.0) * v as f32 / 100.0;
        u.ret(r(g.x, g.y, x + 10.0 - g.x, g.h), 10.0, Cor(ac, 1.0));
        let z = if t.ap == Some(n) || q.tem(mo) { 9.0 } else { 8.0 };
        u.bola(x, cy + 0.7, z + 0.6, Cor(1, 0.16)); u.bola(x, cy, z, Cor(0xfffffe, 1.0));
        u.txt(r(X + L - 56.0, q.y, 42.0, q.h), &format!("{v}%"), 12.0, 600, Cor(BR, 0.85), Al::D);
    }
    // musica, com um banho da cor da capa
    if let Some(m) = p.mus {
        caixa(u, m, false);
        if let (Some(c), Some(_)) = (t.tinta, &t.mu) { let b = u.tinta((m.x, 0.0), (m.x + m.w, 0.0), &[(0.0, Cor(c, 0.34)), (1.0, Cor(c, 0.04))], 1.0); u.ret_com(m, 18.0, b.as_ref()); }
        let g = r(m.x + 12.0, m.y + 12.0, 46.0, 46.0);
        let lt = m.w - 122.0 - 76.0;
        match &t.mu {
            Some((f, _, c)) => {
                if let Some(c) = c { let p = u.tinta_foto(c, g, 1.0); u.ret_com(g, 11.0, p.as_ref()); } else { u.ret(g, 11.0, Cor(BR, 0.13)); u.ico_c(g.x + 23.0, g.y + 23.0, 21.0, ic::L_NOTA, Cor(BR, 0.75)); }
                u.txt(r(g.x + 57.0, m.y + 17.0, lt, 18.0), &f.titulo, 13.5, 700, Cor(BR, 0.98), Al::E);
                u.txt(r(g.x + 57.0, m.y + 35.5, lt, 16.0), &f.artista, 11.5, 500, Cor(BR, 0.66), Al::E);
                let b = r(m.x + 12.0, m.y + m.h - 14.0, m.w - 24.0, 3.0);
                u.ret(b, 1.5, Cor(BR, 0.17));
                if f.dur > 1.0 { u.ret(r(b.x, b.y, (b.w * (f.pos() / f.dur).min(1.0) as f32).max(3.0), 3.0), 1.5, Cor(BR, 0.92)); }
            }
            None => { u.ret(g, 11.0, Cor(BR, 0.1)); u.ico_c(g.x + 23.0, g.y + 23.0, 21.0, ic::L_NOTA, Cor(BR, 0.5)); u.txt(r(g.x + 57.0, m.y, lt, m.h - 10.0), "Sem música", 13.0, 600, Cor(BR, 0.6), Al::E); }
        }
        let (tem, toca) = (t.mu.is_some(), t.mu.as_ref().is_some_and(|m| m.0.est == Est::Toca));
        for ((n, q), i) in toques(m).into_iter().zip([ic::VOLTA, if toca { ic::PAUSE } else { ic::PLAY }, ic::AVANCA]) {
            let (x, y) = (q.x + q.w / 2.0, q.y + q.h / 2.0);
            if t.ap == Some(n) { u.escala(x, y, t.k); }
            if n == "tocar" { u.bola(x, y, if q.tem(mo) && tem { 19.0 } else { 18.0 }, Cor(ac, if tem { 1.0 } else { 0.35 })); u.ico_c(x, y, 18.0, i, Cor(sobre, 1.0)); }
            else { if q.tem(mo) && tem { u.bola(x, y, 16.0, Cor(BR, 0.14)); } u.ico_c(x, y, 17.0, i, Cor(BR, if tem { 0.95 } else { 0.35 })); }
            u.escala(0.0, 0.0, 1.0);
        }
    }
    // botoes
    for (n, q) in &p.bot {
        let Some((_, i, rot)) = BOTOES.iter().find(|b| b.0 == *n) else { continue };
        let on = *n == "perturbe" && t.quieto;
        if t.ap == Some(*n) { u.escala(q.x + q.w / 2.0, q.y + q.h / 2.0, t.k); }
        if on { u.ret(*q, 18.0, Cor(ac, 1.0)); } else { caixa(u, *q, q.tem(mo)); }
        let c = if on { sobre } else { BR };
        u.ico_c(q.x + q.w / 2.0, q.y + 27.0, 22.0, *i, Cor(c, 0.97));
        u.txt(r(q.x + 2.0, q.y + 44.0, q.w - 4.0, 16.0), rot, 10.5, 600, Cor(c, if on { 0.95 } else { 0.8 }), Al::C);
        u.escala(0.0, 0.0, 1.0);
    }
    u.mao = sob(mo).is_some();
}
