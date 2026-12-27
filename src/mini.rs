//! Paineis que nascem da barra de baixo: o player inteiro e o calendario, sem depender da ilha.
use crate::central::{self, Tela};
use crate::midia::{self, Est};
use crate::{ic, reforco, ui::*};
use std::sync::{atomic::{AtomicI32, Ordering::Relaxed}, Mutex};
use windows::Win32::System::SystemInformation::GetLocalTime;

pub const PLAYER: u8 = 4;
pub const CALENDARIO: u8 = 5;
pub fn tamanho(tipo: u8) -> (f32, f32) { if tipo == PLAYER { (376.0, 312.0) } else { (300.0, 318.0) } }
/// Meses de diferenca do calendario aberto para o de hoje.
static MES: AtomicI32 = AtomicI32::new(0);
/// Para onde a pessoa esta arrastando a musica.
static POS: Mutex<Option<f32>> = Mutex::new(None);
pub fn abriu() { MES.store(0, Relaxed); *POS.lock().unwrap() = None; }
const X: f32 = 26.0;
const L: f32 = 324.0;
fn trilho() -> R { r(X, 122.0, L, 5.0) }
fn volume() -> R { r(X + 34.0, 218.0, L - 82.0, 18.0) }
fn toque(n: usize) -> R { [r(X + 72.0, 160.0, 44.0, 44.0), r(X + L / 2.0 - 26.0, 156.0, 52.0, 52.0), r(X + L - 116.0, 160.0, 44.0, 44.0)][n] }
fn botao(n: usize) -> R { let w = (L - 16.0) / 3.0; r(X + (w + 8.0) * n as f32, 254.0, w, 34.0) }
pub fn sob(tipo: u8, p: (f32, f32)) -> Option<&'static str> {
    if tipo == CALENDARIO { return if r(212.0, 82.0, 32.0, 32.0).tem(p) { Some("mes_ant") } else if r(244.0, 82.0, 32.0, 32.0).tem(p) { Some("mes_prox") } else { None }; }
    if trilho().dentro(-9.0).tem(p) { return Some("pos"); }
    if volume().dentro(-5.0).tem(p) { return Some("vol"); }
    if r(X, 212.0, 30.0, 30.0).tem(p) { return Some("mudo"); }
    for (k, n) in ["ant", "tocar", "prox"].into_iter().enumerate() { if toque(k).tem(p) { return Some(n); } }
    for (k, n) in ["boost", "eq", "som"].into_iter().enumerate() { if botao(k).tem(p) { return Some(n); } }
    None
}
/// Arrastando a musica ou o volume.
pub fn puxar(n: &str, p: (f32, f32)) {
    if n == "pos" { let q = trilho(); *POS.lock().unwrap() = Some(((p.0 - q.x) / q.w).clamp(0.0, 1.0)); }
    if n == "vol" { let q = volume(); reforco::por_volume((((p.0 - q.x - 9.0) / (q.w - 18.0)).clamp(0.0, 1.0) * 100.0).round() as i32); }
}
pub fn soltar(c: &mut crate::casca::Casca) { if let Some(v) = POS.lock().unwrap().take() { let t = c.ilha.duracao() * v as f64; if t >= 0.0 { c.ilha.ir(t); midia::manda(midia::Cmd::Ir(t)); } } }
/// Um botao foi clicado.
pub fn tocar(c: &mut crate::casca::Casca, n: &str) {
    match n {
        "ant" => midia::manda(midia::Cmd::Ant), "prox" => midia::manda(midia::Cmd::Prox), "tocar" => midia::manda(midia::Cmd::Tocar),
        "mudo" => reforco::mudo(),
        "boost" | "eq" => c.fazer(n),
        "som" => { c.dock.da_musica(); let x = c.topo.centro(7); c.abrir_painel(2, x); }
        "mes_ant" => { MES.fetch_sub(1, Relaxed); } "mes_prox" => { MES.fetch_add(1, Relaxed); }
        _ => {}
    }
}
fn min(s: f64) -> String { let s = s.max(0.0) as i64; format!("{}:{:02}", s / 60, s % 60) }
fn dentro(u: &Ui, q: R, s: bool) { u.ret(q, 13.0, Cor(BR, if s { 0.17 } else { 0.1 })); let b = u.tinta((0.0, q.y), (0.0, q.y + q.h), &[(0.0, Cor(BR, 0.17)), (1.0, Cor(BR, 0.05))], 1.0); u.borda_com(q, 13.0, b.as_ref(), 1.0); }
pub fn pintar(u: &mut Ui, tipo: u8, t: &Tela, eq: &str, w: f32, h: f32) {
    let q = r(8.0, 8.0, w - 16.0, h - 16.0);
    central::fundo(u, q, t);
    if tipo == CALENDARIO { return calendario(u); }
    let ac = acento();
    let sobre = if luz(ac) > 0.7 { 1 } else { 0xfffffe };
    let mo = u.mouse;
    if let (Some(c), Some(_)) = (t.tinta, &t.mu) { let b = u.tinta((0.0, q.y), (0.0, q.y + q.h), &[(0.0, Cor(c, 0.36)), (1.0, Cor(c, 0.03))], 1.0); u.ret_com(q, 26.0, b.as_ref()); }
    let g = r(X, 28.0, 76.0, 76.0);
    let x = g.x + g.w + 16.0;
    let lt = X + L - x;
    let (dur, pos, toca) = match &t.mu { Some((f, _, _)) => (f.dur, f.pos(), f.est == Est::Toca), None => (0.0, 0.0, false) };
    match &t.mu {
        Some((f, v, c)) => {
            for k in 0..6 { let k = k as f32; u.ret(r(g.x - k, g.y + 2.0 - k * 0.4, g.w + 2.0 * k, g.h + k), 17.0 + k, Cor(1, 0.03)); }
            if let Some(c) = c { let p = u.tinta_foto(c, g, 1.0); u.ret_com(g, 16.0, p.as_ref()); } else { u.ret(g, 16.0, Cor(BR, 0.13)); u.ico_c(g.x + 38.0, g.y + 38.0, 30.0, ic::L_NOTA, Cor(BR, 0.7)); }
            u.borda(g, 16.0, Cor(BR, 0.16), 1.0);
            u.txt(r(x, 32.0, lt, 21.0), &f.titulo, 16.0, 700, Cor(BR, 0.98), Al::E);
            u.txt(r(x, 54.0, lt, 18.0), &f.artista, 13.0, 500, Cor(BR, 0.7), Al::E);
            if !v.is_empty() { u.txt(r(x, 80.0, lt, 18.0), v, 12.0, 600, Cor(BR, 0.88), Al::E); }
        }
        None => { u.ret(g, 16.0, Cor(BR, 0.1)); u.ico_c(g.x + 38.0, g.y + 38.0, 30.0, ic::L_NOTA, Cor(BR, 0.5)); u.txt(r(x, 28.0, lt, 76.0), "Nada tocando", 15.0, 600, Cor(BR, 0.7), Al::E); }
    }
    // tempo
    let b = trilho();
    let v = POS.lock().unwrap().unwrap_or(if dur > 1.0 { (pos / dur).min(1.0) as f32 } else { 0.0 });
    u.ret(b, 2.5, Cor(BR, 0.18));
    u.ret(r(b.x, b.y, (b.w * v).max(5.0), b.h), 2.5, Cor(BR, 0.95));
    if t.ap == Some("pos") || b.dentro(-9.0).tem(mo) { u.bola(b.x + b.w * v, b.y + 2.5, 6.5, Cor(0xfffffe, 1.0)); }
    u.txt(r(b.x, b.y + 9.0, 80.0, 16.0), &min(dur * v as f64), 11.0, 600, Cor(BR, 0.62), Al::E);
    u.txt(r(b.x + b.w - 80.0, b.y + 9.0, 80.0, 16.0), &format!("-{}", min(dur - dur * v as f64)), 11.0, 600, Cor(BR, 0.62), Al::D);
    // botoes
    for (k, (n, i)) in [("ant", ic::VOLTA), ("tocar", if toca { ic::PAUSE } else { ic::PLAY }), ("prox", ic::AVANCA)].into_iter().enumerate() {
        let q = toque(k);
        let (x, y, s) = (q.x + q.w / 2.0, q.y + q.h / 2.0, q.tem(mo));
        if t.ap == Some(n) { u.escala(x, y, t.k); }
        if k == 1 { u.bola(x, y, if s { 26.5 } else { 25.0 }, Cor(ac, 1.0)); u.ico_c(x, y, 25.0, i, Cor(sobre, 1.0)); } else { if s { u.bola(x, y, 21.0, Cor(BR, 0.13)); } u.ico_c(x, y, 24.0, i, Cor(BR, 0.96)); }
        u.escala(0.0, 0.0, 1.0);
    }
    // volume
    let v = reforco::volume(); // so da musica; o do PC fica no botao de som da barra
    let q = volume();
    let cy = q.y + q.h / 2.0;
    u.ico_c(X + 13.0, cy, 21.0, if v == 0 { ic::L_SOM_M } else if v < 40 { ic::L_SOM_B } else { ic::L_SOM }, Cor(BR, 0.92));
    u.ret(q, 9.0, Cor(BR, 0.16));
    let xv = q.x + 9.0 + (q.w - 18.0) * v as f32 / 100.0;
    u.ret(r(q.x, q.y, xv + 9.0 - q.x, q.h), 9.0, Cor(ac, 1.0));
    u.bola(xv, cy + 0.6, 8.2, Cor(1, 0.16)); u.bola(xv, cy, 7.6, Cor(0xfffffe, 1.0));
    u.txt(r(X + L - 44.0, q.y - 4.0, 44.0, 26.0), &format!("{v}%"), 12.0, 600, Cor(BR, 0.85), Al::D);
    let ga = reforco::GANHO.load(Relaxed);
    for (k, (n, i, s, on)) in [("boost", ic::L_SOM, if ga > 100 { format!("+{}%", ga - 100) } else { "Boost".into() }, ga > 100), ("eq", ic::L_SONS, eq.to_string(), eq != "Normal"), ("som", ic::L_TAREFAS, "Mixer".into(), false)].into_iter().enumerate() {
        let q = botao(k);
        if t.ap == Some(n) { u.escala(q.x + q.w / 2.0, q.y + q.h / 2.0, t.k); }
        if on { u.ret(q, 13.0, Cor(ac, 0.95)); } else { dentro(u, q, q.tem(mo)); }
        let c = if on { sobre } else { BR };
        let l = u.larg(&s, 12.0, 600);
        let x = q.x + (q.w - l - 23.0) / 2.0;
        u.ico_c(x + 8.0, q.y + q.h / 2.0, 17.0, i, Cor(c, 0.95));
        u.txt(r(x + 23.0, q.y, l + 6.0, q.h), &s, 12.0, 600, Cor(c, 0.95), Al::E);
        u.escala(0.0, 0.0, 1.0);
    }
    u.mao = sob(PLAYER, mo).is_some();
}
fn semana(a: i32, m: i32, d: i32) -> i32 { let (y, m) = if m < 3 { (a - 1, m + 12) } else { (a, m) }; let h = (d + 13 * (m + 1) / 5 + y + y / 4 - y / 100 + y / 400) % 7; (h + 6) % 7 }
fn calendario(u: &mut Ui) {
    const M: [&str; 12] = ["Janeiro", "Fevereiro", "Março", "Abril", "Maio", "Junho", "Julho", "Agosto", "Setembro", "Outubro", "Novembro", "Dezembro"];
    const S: [&str; 7] = ["domingo", "segunda", "terça", "quarta", "quinta", "sexta", "sábado"];
    let n = unsafe { GetLocalTime() };
    u.txt(r(26.0, 24.0, 150.0, 34.0), &format!("{:02}:{:02}", n.wHour, n.wMinute), 30.0, 700, Cor(BR, 0.98), Al::E);
    u.txt(r(26.0, 58.0, 240.0, 18.0), &format!("{}, {} de {}", S[n.wDayOfWeek as usize % 7], n.wDay, M[(n.wMonth as usize).clamp(1, 12) - 1].to_lowercase()), 12.5, 500, Cor(BR, 0.72), Al::E);
    let t = n.wYear as i32 * 12 + n.wMonth as i32 - 1 + MES.load(Relaxed);
    let (a, m) = (t.div_euclid(12), t.rem_euclid(12) + 1);
    u.txt(r(26.0, 88.0, 180.0, 20.0), &format!("{} {a}", M[m as usize - 1]), 13.5, 700, Cor(BR, 0.96), Al::E);
    for (x, d) in [(228.0, -1.0f32), (260.0, 1.0)] { let q = r(x - 16.0, 82.0, 32.0, 32.0); if q.tem(u.mouse) { u.bola(x, 98.0, 14.0, Cor(BR, 0.14)); } u.risco((x - 2.5 * d, 93.0), (x + 2.5 * d, 98.0), Cor(BR, 0.9), 1.8); u.risco((x + 2.5 * d, 98.0), (x - 2.5 * d, 103.0), Cor(BR, 0.9), 1.8); }
    let l = 248.0 / 7.0;
    for (k, s) in ["D", "S", "T", "Q", "Q", "S", "S"].iter().enumerate() { u.txt(r(26.0 + l * k as f32, 118.0, l, 18.0), s, 11.0, 600, Cor(BR, 0.5), Al::C); }
    let dias = match m { 2 => if a % 4 == 0 && a % 100 != 0 || a % 400 == 0 { 29 } else { 28 }, 4 | 6 | 9 | 11 => 30, _ => 31 };
    let ini = semana(a, m, 1);
    let ac = acento();
    for d in 1..=dias {
        let k = ini + d - 1;
        let q = r(26.0 + l * (k % 7) as f32, 140.0 + 26.0 * (k / 7) as f32, l, 26.0);
        let hoje = d == n.wDay as i32 && MES.load(Relaxed) == 0;
        if hoje { u.bola(q.x + q.w / 2.0, q.y + 13.0, 12.5, Cor(ac, 1.0)); }
        u.txt(q, &d.to_string(), 12.5, if hoje { 700 } else { 500 }, Cor(if hoje { if luz(ac) > 0.7 { 1 } else { 0xfffffe } } else { BR }, if k % 7 == 0 && !hoje { 0.6 } else { 0.95 }), Al::C);
    }
    u.mao = sob(CALENDARIO, u.mouse).is_some();
}
#[cfg(test)] mod t { #[test] fn dia() { assert_eq!(super::semana(2026, 12, 27), 0); assert_eq!(super::semana(2027, 1, 1), 5); } }
