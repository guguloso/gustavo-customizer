//! Paineis que descem da barra (central e som) e os menus.
use crate::casca::*;
use crate::monitores::{self as mon, Som};
use crate::{ic, ui::*, win};
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

fn sombra(u: &Ui, q: R, z: f32, n: i32, a: f32) { for k in 0..n { let k = k as f32; u.ret(r(q.x - k, q.y - k + 2.0, q.w + 2.0 * k, q.h + 2.0 * k), z + k, Cor(1, a)); } }
/// Clique fora ou Esc, mesmo quando o foco e de outro programa.
fn fora(f: &Folha, nasceu: Instant) -> bool {
    let a = |v: i32| unsafe { GetAsyncKeyState(v) } as u16 & 0x8001 != 0;
    let (m, e) = (a(1) | a(2) | a(4), a(0x1b));
    if nasceu.elapsed().as_millis() < 180 { return false; } // esquece o clique que abriu
    let p = cursor();
    e || m && !(p.0 >= f.x && p.0 < f.x + f.w && p.1 >= f.y && p.1 < f.y + f.a)
}
pub struct Painel { pub f: Folha, pub tipo: u8, x: i32, y: i32, ab: Fis, saindo: bool, pend: Option<&'static str>, tq: Toque, ap: Option<&'static str>, nasceu: Instant, tela: RECT, preso: Option<usize>, tocou: Instant }
impl Painel {
    pub fn novo(tipo: u8, x: i32, y: i32, tela: RECT) -> Painel { let mut f = Folha::nova("Painel", false); f.op = 0.0; f.vis = true; for v in [1, 2, 4, 0x1b] { unsafe { GetAsyncKeyState(v); } } let mut ab = Fis::nova(0.0, 520.0, 40.0); ab.alvo = 1.0; Painel { f, tipo, x, y, ab, saindo: false, pend: None, tq: Toque::novo(0.93), ap: None, nasceu: Instant::now(), tela, preso: None, tocou: Instant::now() } }
    pub fn fechar(&mut self) { if !self.saindo { self.saindo = true; self.ab.alvo = 0.0; self.f.suja = true; } }
}
const BL: [(&str, char, &str, &str); 4] = [("rede", ic::WIFI_B, "Rede", "Ver redes"), ("avisos", ic::SINO, "Notificações", "Abrir central"), ("bandeja", ic::BANDEJA, "Bandeja", "Barra do Windows"), ("ajustes", ic::ENGRENAGEM, "Ajustes", "Personalizar")];
fn rets() -> Vec<(R, &'static str)> { let mut v: Vec<_> = BL.iter().enumerate().map(|(k, b)| (r(18.0 + (k % 2) as f32 * 154.0, 18.0 + (k / 2) as f32 * 66.0, 146.0, 58.0), b.0)).collect(); v.extend([(r(18.0, 150.0, 300.0, 82.0), "tarefas"), (r(18.0, 240.0, 146.0, 34.0), "bloquear"), (r(172.0, 240.0, 146.0, 34.0), "energia")]); v }
pub fn quadro(c: &mut Casca) -> bool {
    let a = menu_quadro(c);
    let Some(p) = &mut c.painel else { return a };
    if fora(&p.f, p.nasceu) { p.fechar(); }
    if !p.f.suja { return a; }
    let dt = p.f.dt();
    let mut vivo = p.ab.passo(dt, 0.004) | p.tq.f.passo(dt, 0.002);
    if p.saindo && p.ab.v < 0.04 { let (t, n) = (p.tipo, p.pend); c.painel = None; c.painel_fechou(t); if let Some(n) = n { c.fazer(n); } return true; }
    let n = c.apps.len().min(7);
    let bj = if p.tipo == 3 { crate::bandeja::lista() } else { vec![] };
    let (w, h) = if p.tipo == 3 { crate::bandeja::tamanho(bj.len()) } else if p.tipo == 1 { (336.0, 292.0) } else { (340.0, 166.0 + n.max(1) as f32 * 40.0) };
    let e = p.f.esc();
    let (pw, ph) = ((w * e) as i32, (h * e) as i32);
    let x = (p.x - pw / 2).clamp(p.tela.left + 2, p.tela.right - pw - 2); // nasce embaixo do icone clicado
    p.f.por(x, p.y + 2 - ((1.0 - p.ab.v) * 10.0 * e) as i32, pw, ph);
    p.f.op = p.ab.v.clamp(0.0, 1.0);
    let (tipo, k, ap, bap) = (p.tipo, p.tq.f.v, p.ap, p.preso);
    let (uso, vol) = (c.uso, mon::VOL.load(Relaxed));
    let mut linhas: Vec<(String, String, i32)> = vec![];
    if tipo == 2 { for (e, v) in c.apps.iter().take(7) { let n = win::nome_app(e); linhas.push((c.tiles.icone(&mut c.ui, &c.cfg, e, &n, "", Some("iOS")).to_string_lossy().into(), n, *v)); } }
    p.f.pintar(&mut c.ui, dt, |u, w, h| {
        let q = r(8.0, 8.0, w - 16.0, h - 16.0);
        sombra(u, q, 18.0, 8, 0.027);
        u.ret(q, 18.0, Cor(0x1c1c1f, 0.97)); u.borda(q, 18.0, Cor(BR, 0.13), 1.0);
        let hv = |u: &Ui, q: R| Cor(BR, if q.tem(u.mouse) { 0.12 } else { 0.067 });
        if tipo == 3 { return crate::bandeja::desenhar(u, &bj, bap, w, h); }
        if tipo == 1 {
            let rs = rets();
            for ((q, n), (_, i, t, s)) in rs.iter().zip(BL) {
                if ap == Some(*n) { u.escala(q.x + q.w / 2.0, q.y + q.h / 2.0, k); }
                u.ret(*q, 13.0, hv(u, *q)); u.bola(q.x + 27.0, q.y + q.h / 2.0, 15.0, Cor(acento(), 1.0)); u.ico(q.x + 27.0, q.y + q.h / 2.0, 16.0, i, Cor(if luz(acento()) > 0.7 { 1 } else { 0xfffffe }, 1.0));
                u.txt(r(q.x + 50.0, q.y + 12.0, 94.0, 17.0), t, 12.0, 600, Cor(BR, 0.94), Al::E); u.txt(r(q.x + 50.0, q.y + 29.0, 94.0, 15.0), s, 10.0, 500, Cor(BR, 0.53), Al::E);
                u.escala(0.0, 0.0, 1.0);
            }
            let st = rs[4].0;
            u.ret(st, 13.0, hv(u, st));
            for (k, (t, v, c)) in [("CPU", uso.cpu, 0x0a84ff), ("RAM", uso.ram, 0x30d158), ("Disco", uso.disco, 0xff9f0a)].into_iter().enumerate() { let x = 68.0 + k as f32 * 100.0; u.anel(x, 183.0, 20.0, 4.5, v / 100.0, Cor(c, 1.0)); u.txt(r(x - 20.0, 163.0, 40.0, 40.0), &format!("{v:.0}"), 12.0, 600, Cor(BR, 0.94), Al::C); u.txt(r(x - 40.0, 209.0, 80.0, 16.0), t, 10.0, 500, Cor(BR, 0.55), Al::C); }
            for ((q, n), (i, t)) in rs[5..].iter().zip([(ic::TRANCA, "Bloquear"), (ic::ENERGIA, "Energia")]) { if ap == Some(*n) { u.escala(q.x + q.w / 2.0, q.y + q.h / 2.0, k); } u.ret(*q, 13.0, hv(u, *q)); u.ico(q.x + 41.0, q.y + q.h / 2.0, 14.0, i, Cor(BR, 0.86)); u.txt(r(q.x + 55.0, q.y, 90.0, 34.0), t, 12.0, 600, Cor(BR, 0.92), Al::E); u.escala(0.0, 0.0, 1.0); }
            u.mao = rs.iter().any(|r| r.0.tem(u.mouse));
        } else {
            u.txt(r(28.0, 20.0, 200.0, 22.0), "Som", 14.0, 700, Cor(BR, 0.96), Al::E);
            u.ico(41.0, 62.0, 18.0, if vol == 0 { ic::SOM_M } else if vol < 40 { ic::SOM_B } else { ic::SOM }, Cor(BR, 0.88));
            regua(u, r(56.0, 50.0, 214.0, 24.0), vol);
            u.txt(r(272.0, 50.0, 38.0, 24.0), &vol.to_string(), 12.0, 600, Cor(BR, 0.78), Al::D);
            u.ret(r(28.0, 86.0, 284.0, 1.0), 0.0, Cor(BR, 0.09));
            u.txt(r(28.0, 92.0, 200.0, 18.0), "Programas", 11.0, 600, Cor(BR, 0.5), Al::E);
            if linhas.is_empty() { u.txt(r(28.0, 112.0, 284.0, 40.0), "Nenhum programa com som agora", 12.0, 500, Cor(BR, 0.47), Al::E); }
            for (k, (p, n, v)) in linhas.iter().enumerate() { let y = 112.0 + k as f32 * 40.0; u.foto(p, r(28.0, y + 6.0, 28.0, 28.0), 0.0); u.txt(r(63.0, y, 86.0, 40.0), n, 12.0, 500, Cor(BR, 0.92), Al::E); regua(u, r(150.0, y + 8.0, 132.0, 24.0), *v); u.txt(r(278.0, y, 32.0, 40.0), &v.to_string(), 11.0, 500, Cor(BR, 0.55), Al::D); }
            let m = r(20.0, h - 48.0, 300.0, 32.0);
            u.ret(m, 10.0, hv(u, m)); u.txt(m, "Saída e microfone...", 12.0, 600, Cor(BR, 0.9), Al::C);
            u.mao = u.mouse.1 > 46.0;
        }
    });
    if tipo == 2 && c.apps.len().min(7) != n { vivo = true; }
    p.f.suja = vivo;
    vivo || a
}
fn regua(u: &Ui, q: R, v: i32) { let (w, y) = (q.w - 18.0, q.y + q.h / 2.0); let x = q.x + 9.0 + w * v as f32 / 100.0; u.ret(r(q.x + 9.0, y - 2.0, w, 4.0), 2.0, Cor(BR, 0.157)); u.ret(r(q.x + 9.0, y - 2.0, x - q.x - 9.0, 4.0), 2.0, Cor(acento(), 1.0)); u.bola(x, y + 0.8, 9.0, Cor(1, 0.17)); u.bola(x, y, 8.5, Cor(0xfffffe, 1.0)); }
pub fn entrada(c: &mut Casca, e: Ent, p: (f32, f32)) {
    let napps = c.apps.len().min(7);
    let Some(q) = &mut c.painel else { return };
    if q.saindo { return; }
    if q.tipo == 3 {
        let l = crate::bandeja::lista();
        let k = crate::bandeja::sob(&l, p);
        match e {
            Ent::Baixa(Bt::E) => q.preso = k,
            Ent::Sobe(b) => { let a = q.preso.take(); if let Some(k) = k { if b != Bt::E || a == Some(k) { if crate::bandeja::toque(&l, k, b) { q.fechar(); } } } }
            _ => {}
        }
        return;
    }
    if q.tipo == 1 {
        let n = rets().into_iter().find(|r| r.0.tem(p)).map(|r| r.1);
        match e { Ent::Baixa(Bt::E) => { q.ap = n; if n.is_some() { q.tq.apertar(); } } Ent::Sobe(Bt::E) => { q.tq.soltar(); if n.is_some() && n == q.ap { q.pend = n; c.em(90, |c| if let Some(p) = &mut c.painel { p.fechar(); }); } } _ => {} } // deixa o toque aparecer antes de fechar
        return;
    }
    let v = |x0: f32, w: f32| (((p.0 - x0 - 9.0) / (w - 18.0)).clamp(0.0, 1.0) * 100.0).round() as i32;
    match e {
        Ent::Baixa(Bt::E) => { q.preso = if r(56.0, 46.0, 214.0, 32.0).tem(p) { Some(0) } else { (0..napps).find(|k| r(150.0, 112.0 + *k as f32 * 40.0, 132.0, 40.0).tem(p)).map(|k| k + 1) }; }
        Ent::Sobe(Bt::E) => { if q.preso.take().is_some() { return; } if p.1 > q.f.a as f32 / q.f.esc() - 48.0 { q.pend = Some("som_windows"); q.fechar(); } else if r(26.0, 46.0, 30.0, 32.0).tem(p) { mon::som(Som::Mudo); } return; }
        Ent::Move => {}
        Ent::Roda(d) => { let v = (mon::VOL.load(Relaxed) + (d * 4.0) as i32).clamp(0, 100); mon::som(Som::Por(v)); return; }
        _ => return,
    }
    match q.preso { Some(0) => mon::som(Som::Por(v(56.0, 214.0))), Some(k) => { let v = v(150.0, 132.0); if let Some(a) = c.apps.get_mut(k - 1) { if a.1 != v { a.1 = v; let e = a.0.clone(); mon::som(Som::App(e, v)); } } } None => {} }
    if let Some(q) = &mut c.painel { q.tocou = Instant::now(); }
}

// menu -------------------------------------------------------------------------
pub struct Menu { pub f: Folha, l: Vec<(String, Option<Acao>)>, w: f32, h: f32, ab: Fis, nasceu: Instant, sel: Option<usize>, saindo: Option<usize> }
fn alt(t: &str) -> f32 { if t.is_empty() { 11.0 } else { 28.0 } }
impl Menu {
    pub fn novo(u: &mut Ui, x: i32, y: i32, cima: bool, l: Vec<(String, Option<Acao>)>) -> Menu {
        let mut f = Folha::nova("Menu", false);
        let w = l.iter().map(|i| u.larg(&i.0, 13.0, 500)).fold(120.0, f32::max) + 52.0 + 16.0;
        let h = l.iter().map(|i| alt(&i.0)).sum::<f32>() + 10.0 + 16.0;
        let (e, t) = (f.esc(), win::principal());
        let (pw, ph) = ((w * e) as i32, (h * e) as i32);
        let m = (8.0 * e) as i32;
        f.por((x - m).clamp(t.left, t.right - pw), if cima { (y - ph + m).max(t.top) } else { (y - m + 2).min(t.bottom - ph) }, pw, ph);
        f.op = 0.0; f.vis = true;
        for v in [1, 2, 4, 0x1b] { unsafe { GetAsyncKeyState(v); } }
        let mut ab = Fis::nova(0.0, 700.0, 48.0); ab.alvo = 1.0;
        Menu { f, l, w, h, ab, nasceu: Instant::now(), sel: None, saindo: None }
    }
}
fn menu_quadro(c: &mut Casca) -> bool {
    let Some(m) = &mut c.menu else { return false };
    if m.saindo.is_none() && fora(&m.f, m.nasceu) { m.saindo = Some(usize::MAX); m.ab.alvo = 0.0; m.f.suja = true; }
    if !m.f.suja { return false; }
    let dt = m.f.dt();
    let vivo = m.ab.passo(dt, 0.004);
    if m.saindo.is_some() && m.ab.v < 0.06 { let k = m.saindo.unwrap(); let mut m = c.menu.take().unwrap(); if k < m.l.len() { if let Some(a) = m.l.remove(k).1 { a(c); } } return true; }
    m.f.op = m.ab.v.clamp(0.0, 1.0);
    let (l, w, h) = (&m.l, m.w, m.h);
    let mut sel = None;
    m.f.pintar(&mut c.ui, dt, |u, _, _| {
        let q = r(8.0, 8.0, w - 16.0, h - 16.0);
        sombra(u, q, 10.0, 8, 0.03);
        u.ret(q, 10.0, Cor(0x1c1c1f, 0.98)); u.borda(q, 10.0, Cor(BR, 0.13), 1.0);
        let mut y = q.y + 5.0;
        for (k, (t, a)) in l.iter().enumerate() {
            let i = r(q.x + 5.0, y, q.w - 10.0, alt(t));
            if t.is_empty() { u.ret(r(i.x + 5.0, y + 5.0, i.w - 10.0, 1.0), 0.0, Cor(BR, 0.1)); } else {
                let s = a.is_some() && i.tem(u.mouse);
                if s { sel = Some(k); u.ret(i, 6.0, Cor(acento(), 1.0)); }
                u.txt(r(i.x + 12.0, y, i.w - 20.0, i.h), t.trim_start_matches('\u{1}'), 13.0, 500, if s { Cor(if luz(acento()) > 0.7 { 1 } else { 0xfffffe }, 1.0) } else { Cor(BR, if a.is_some() { 0.92 } else { 0.43 }) }, Al::E);
            }
            y += alt(t);
        }
    });
    m.sel = sel;
    m.f.suja = vivo;
    vivo
}
pub fn entrada_menu(c: &mut Casca, e: Ent, _: (f32, f32)) { if let (Some(m), Ent::Sobe(_)) = (&mut c.menu, e) { if m.saindo.is_none() && m.sel.is_some() { m.saindo = m.sel; m.ab.alvo = 0.0; } } }
