//! Dock de vidro com zoom, pulo e separador.
use crate::barra::Cfg;
use crate::casca::*;
use crate::{acoes, ic, janelas as jan, midia, tiles, ui::*, win::{self, Foto}};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;

const SOBRA: f32 = 56.0;
const LMUS: f32 = 204.0;
#[derive(Clone, Copy, PartialEq, Debug)] enum T { App, Buscar, Lixeira, Sep, Mus }
#[derive(Clone)] struct Item { t: T, id: u32, nome: String, exe: String, lnk: String, hs: Vec<isize>, png: PathBuf, solto: bool, saindo: bool, pulo: f32, espera: Option<Instant>, z: Fis, e: Fis, dx: Fis, tq: Toque }
impl Item {
    fn n(t: T, nome: &str, exe: &str, lnk: &str) -> Item { static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1); let mut e = Fis::nova(0.0, 320.0, 28.0); if t != T::Mus { e.alvo = 1.0; } Item { t, id: N.fetch_add(1, std::sync::atomic::Ordering::Relaxed), nome: nome.into(), exe: exe.into(), lnk: lnk.into(), hs: vec![], png: PathBuf::new(), solto: false, saindo: false, pulo: 0.0, espera: None, z: Fis::nova(0.0, 700.0, 46.0), e, dx: Fis::nova(0.0, 420.0, 36.0), tq: Toque::novo(0.84) } }
    fn ch(&self) -> String { (if self.lnk.is_empty() { &self.exe } else { &self.lnk }).to_lowercase() }
}
/// Este programa e o mesmo deste icone?
pub fn casa(exe: &str, nome: &str, outro: &str) -> bool {
    if exe.starts_with(':') || exe.is_empty() && nome.is_empty() || outro.is_empty() { return false; }
    let (a, b) = (exe.to_lowercase(), outro.to_lowercase());
    if a == b { return true; }
    let (fa, fb, base) = (a.rsplit('\\').next().unwrap_or(""), b.rsplit('\\').next().unwrap_or(""), win::base(&b));
    if fa == "explorer.exe" && fa == fb { return true; }
    let avo = |p: &str| p.rsplitn(3, '\\').nth(2).unwrap_or("").to_string();
    if fa == "update.exe" || fa.is_empty() || fa == fb && avo(&a) == avo(&b) { return !base.is_empty() && nome.to_lowercase().replace(' ', "").contains(&base); }
    base == "steamwebhelper" && a.ends_with("\\steam.exe")
}
pub struct Dock { pub f: Folha, l: Vec<Item>, mx: Option<f32>, pub oculto: bool, desde: Instant, pub permitido: bool, desl: Fis, mesa: Option<Foto>, fundo: Option<Foto>, coberto: bool, bf: Option<ID2D1Bitmap>, ap: Option<u32>, arr: Option<u32>, px: f32, contei: String, frente: isize, refazer: bool, fo: (i32, i32), lado: u8, ia_fechar: bool, trouxe: Option<u32>, para: Option<(u32, Instant)> }
struct Med { t: f32, zoom: f32, vao: f32, baixo: f32, pil: f32 }
fn med(c: &Cfg) -> Med { let t = c.n("dock_tam", 44) as f32; Med { t, zoom: if c.s("dock_mouse", "lupa") == "lupa" { c.n("dock_zoom", 55) as f32 / 100.0 } else { 0.0 }, vao: c.n("dock_vao", 6) as f32, baixo: c.n("dock_baixo", 7) as f32, pil: t + 18.0 } }
impl Item {
    fn base(&self, m: &Med) -> f32 { match self.t { T::Sep => 15.0, T::Mus => LMUS * self.e.v.max(0.0), _ => m.t + m.vao } }
    fn cel(&self, m: &Med) -> f32 { match self.t { T::Mus => LMUS * self.e.v.max(0.0), T::Sep => 15.0 * self.e.v, _ => (m.t * (1.0 + self.z.v * m.zoom) + m.vao) * self.e.v.max(0.0) } }
    fn pino(&self) -> bool { self.t == T::App && !self.solto }
}
impl Dock {
    /// Nome e desenho do programa dono desta janela, se ele esta no dock.
    pub fn dono(&self, h: isize) -> Option<(String, std::path::PathBuf)> { self.l.iter().find(|i| i.hs.contains(&h)).map(|i| (i.nome.clone(), i.png.clone())) }
    pub fn para_script(&self) -> Vec<(String, bool, bool, f32)> { self.l.iter().filter(|i| !matches!(i.t, T::Sep | T::Mus)).map(|i| (i.nome.clone(), !i.hs.is_empty(), i.hs.contains(&self.frente), i.z.v.clamp(0.0, 1.0))).collect() }
    /// Some na hora, sem animacao; volta sozinho quando for permitido de novo.
    pub fn sumir(&mut self) { self.oculto = true; self.desl.alvo = 90.0; self.desl.v = 90.0; self.f.mostrar(false); }
    pub fn novo() -> Dock { Dock { f: Folha::nova("Dock", false), l: vec![], mx: None, oculto: true, desde: Instant::now(), permitido: true, desl: Fis::nova(200.0, 420.0, 38.0), mesa: None, fundo: None, coberto: false, bf: None, ap: None, arr: None, px: 0.0, contei: String::new(), frente: 0, refazer: false, fo: (0, 0), lado: 0, ia_fechar: false, trouxe: None, para: None } }
    pub fn recarregar(&mut self, c: &Cfg) {
        let velhos = std::mem::take(&mut self.l);
        let lista = |k: &str| c.v.get(k).and_then(|v| v.as_array()).cloned().unwrap_or_default();
        let mut p = vec![Item::n(T::App, "Explorador de Arquivos", &format!("{}\\explorer.exe", std::env::var("WINDIR").unwrap_or("C:\\Windows".into())), "")];
        let d = PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar");
        let mut a: Vec<_> = std::fs::read_dir(d).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk"))).map(|e| (e.metadata().and_then(|m| m.created()).ok(), e.path())).collect();
        a.sort();
        for (_, l) in a {
            let n = l.file_stem().unwrap_or_default().to_string_lossy().to_string();
            let alvo = win::alvo(&l).unwrap_or_default();
            let b = n.to_lowercase();
            if alvo.to_lowercase().ends_with("explorer.exe") || b.starts_with("file explorer") || b.starts_with("explorador de arquivos") { continue; }
            p.push(Item::n(T::App, &n, &alvo, &l.to_string_lossy()));
        }
        for x in lista("dock_fixos") { if let (Some(n), Some(e)) = (x[0].as_str(), x[1].as_str()) { p.push(Item::n(T::App, n, e, "")); } }
        let fora: Vec<String> = lista("dock_fora").iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect();
        p.retain(|i| !fora.contains(&i.ch()));
        let o: Vec<String> = lista("dock_ordem").iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect();
        p.sort_by_key(|i| o.iter().position(|x| *x == i.ch()).unwrap_or(999));
        if c.b("dock_programas", true) { self.l.push(Item::n(T::Buscar, "Programas", ":buscar", "")); }
        self.l.append(&mut p);
        self.l.push(Item::n(T::Sep, "", "", ""));
        self.l.push(Item::n(T::Mus, "Música", "", ""));
        if c.b("dock_lixeira", true) { self.l.push(Item::n(T::Lixeira, "Lixeira", ":lixeira", "")); }
        for i in &mut self.l { if let Some(v) = velhos.iter().find(|v| v.t == i.t && !v.solto && v.ch() == i.ch()) { i.e = v.e; i.hs = v.hs.clone(); i.id = v.id; } }
        self.refazer = true;
        self.f.suja = true;
    }
    pub fn posicionar(&mut self, c: &Cfg) {
        let (t, m, e) = (win::principal(), med(c), self.f.esc());
        self.lado = match c.s("dock_lado", "baixo").as_str() { "esquerda" => 1, "direita" => 2, _ => 0 };
        if self.lado > 0 { // em pe, ao lado da tela, abaixo da barra
            let topo = if c.b("mostra_barra", true) { ((crate::topo::alt() + crate::topo::folga()) * e) as i32 } else { 0 };
            let l = ((m.pil + m.baixo + m.t * m.zoom + 250.0) * e) as i32;
            return self.f.por(if self.lado == 1 { t.left } else { t.right - l }, t.top + topo, l, t.bottom - t.top - topo);
        }
        let l = (t.right - t.left) * 9 / 10; // fixa: redimensionar a janela no meio da animacao engasga
        let a = ((m.pil + m.baixo + m.t * m.zoom + SOBRA) * e) as i32;
        self.f.por(t.left + (t.right - t.left - l) / 2, t.bottom - a, l, a);
    }
    /// Todas as contas sao feitas como se o dock estivesse deitado embaixo: x corre ao longo dele, y cresce ate a borda. Estas trocam para o lugar de verdade.
    fn medida(&self) -> (f32, f32) { let e = self.f.esc(); let (w, h) = (self.f.w as f32 / e, self.f.a as f32 / e); if self.lado == 0 { (w, h) } else { (h, w) } }
    fn real(&self, q: R) -> R { match self.lado { 0 => q, 1 => r(self.medida().1 - q.y - q.h, q.x, q.h, q.w), _ => r(q.y, q.x, q.h, q.w) } }
    fn deitado(&self, p: (f32, f32)) -> (f32, f32) { match self.lado { 0 => p, 1 => (p.1, self.medida().1 - p.0), _ => (p.1, p.0) } }
    fn tela(&self, q: R) -> RECT { let (q, e) = (self.real(q), self.f.esc()); RECT { left: self.f.x + (q.x * e) as i32, top: self.f.y + (q.y * e) as i32, right: self.f.x + ((q.x + q.w) * e) as i32, bottom: self.f.y + ((q.y + q.h) * e) as i32 } }
    fn pilula(&self, m: &Med) -> R { let (w, h) = self.medida(); let l = self.l.iter().map(|i| i.cel(m)).sum::<f32>() + 14.0; r((w - l) / 2.0, h - m.baixo - m.pil + self.desl.v, l, m.pil) }
    /// Foto do que esta atras, tirada com o dock ainda escondido.
    fn fotografar(&mut self) {
        let t = win::principal();
        let q = if self.lado == 0 { RECT { left: t.left, top: self.f.y, right: t.right, bottom: t.bottom } } else { RECT { left: self.f.x, top: t.top, right: self.f.x + self.f.w, bottom: t.bottom } };
        self.fo = (q.left, q.top);
        if let Some(f) = win::foto(q) { let f = f.embacar(9); if !self.coberto { self.mesa = Some(f.clone()); } self.fundo = Some(f); self.bf = None; }
    }
    fn sob(&self, m: &Med, x: f32) -> Option<usize> { let mut p = self.pilula(m).x + 7.0; for (k, i) in self.l.iter().enumerate() { let l = i.cel(m); if x >= p && x < p + l { return (i.t != T::Sep).then_some(k); } p += l; } None }
    fn alto(&self, m: &Med, y: f32) -> bool { y > self.medida().1 - m.baixo - m.pil - 16.0 }
}
pub fn janelas(c: &mut Casca, js: Vec<win::Jan>) {
    let d = &mut c.dock;
    let antes: Vec<Vec<isize>> = d.l.iter().map(|i| i.hs.clone()).collect();
    for i in &mut d.l { i.hs.clear(); }
    for j in js {
        let k = d.l.iter().position(|i| i.t == T::App && !i.saindo && casa(&i.exe, &i.nome, &j.exe)).or_else(|| d.l.iter().position(|i| i.solto && casa(&i.exe, &i.nome, &j.exe)));
        let k = match k { Some(k) => k, None => {
            if j.exe.is_empty() { continue; }
            let b = win::base(&j.exe);
            let mut i = Item::n(T::App, &if b == "applicationframehost" { j.t.clone() } else if b == "steamwebhelper" { "Steam".into() } else { win::nome_app(&j.exe) }, &j.exe, "");
            i.solto = true;
            let p = d.l.iter().position(|i| i.t == T::Sep).unwrap_or(d.l.len());
            d.l.insert(p, i);
            d.refazer = true;
            p
        } };
        d.l[k].hs.push(j.h);
    }
    for i in d.l.iter_mut().filter(|i| i.solto) { i.saindo = i.hs.is_empty(); i.e.alvo = !i.saindo as u8 as f32; } // fechou: encolhe antes de sair
    let f = win::frente().0 as isize;
    if f != d.frente || antes.len() != d.l.len() || d.l.iter().zip(&antes).any(|(i, a)| i.hs != *a) { d.frente = f; d.f.suja = true; }
}
pub fn conferir(c: &mut Casca) {
    let m = med(&c.cfg);
    let d = &mut c.dock;
    let cur = cursor();
    let mut pl = d.pilula(&m); pl.y -= d.desl.v;
    let h = d.medida().1;
    let zona = d.tela(if d.oculto { r(pl.x, h - 2.0, pl.w, 4.0) } else { r(pl.x, pl.y - 8.0, pl.w, h - pl.y + 10.0) });
    let q0 = d.tela(pl);
    let perto = cur.0 >= zona.left && cur.0 < zona.right && cur.1 >= zona.top && cur.1 < zona.bottom;
    let modo = c.cfg.s("dock_esconder", "inteligente");
    let mut cobre = modo == "sempre";
    if modo == "inteligente" {
        let f = win::frente();
        if win::tampa(f) { let q = win::retangulo(f); 
            // encostar nao basta: so sai se a janela tomar boa parte dele. Uma vez fora, volta quando ela liberar quase tudo
            let (l, a) = ((q.right.min(q0.right) - q.left.max(q0.left)).max(0) as f32 / (q0.right - q0.left).max(1) as f32, (q.bottom.min(q0.bottom) - q.top.max(q0.top)).max(0) as f32 / (q0.bottom - q0.top).max(1) as f32);
            let (fundo, longo) = if d.lado == 0 { (a, l) } else { (l, a) };
            cobre = fundo > if d.oculto { 0.3 } else { 0.42 } && longo > 0.12; }
    }
    if perto || !cobre { d.desde = Instant::now(); }
    let quer = !d.permitido || cobre && d.desde.elapsed().as_millis() > 300;
    if quer != d.oculto {
        d.oculto = quer;
        d.desl.alvo = if quer { m.pil + m.baixo + 12.0 } else { 0.0 };
        d.coberto = cobre;
        if !quer { d.fotografar(); d.f.mostrar(true); }
        d.f.suja = true;
    } else if !d.permitido && d.f.vis { d.f.mostrar(false); } else if !cobre && d.coberto && d.mesa.is_some() { d.coberto = false; d.fundo = d.mesa.clone(); d.bf = None; d.f.suja = true; } // a janela que estava atras saiu
}
fn contar(c: &mut Casca) {
    for k in 0..c.dock.l.len() { let i = &c.dock.l[k]; if i.png.as_os_str().is_empty() || c.dock.refazer { if matches!(i.t, T::Sep | T::Mus) { continue; } let (e, n, l) = (i.exe.clone(), i.nome.clone(), i.lnk.clone()); let p = c.tiles.icone(&mut c.ui, &c.cfg, &e, &n, &l, None); c.dock.l[k].png = p; } }
    c.dock.refazer = false;
    // lista para a pagina Icones do app
    let l: Vec<Value> = c.dock.l.iter().filter(|i| !i.solto && !matches!(i.t, T::Sep | T::Mus)).map(|i| json!({"ch": i.ch(), "nome": i.nome, "png": i.png.to_string_lossy()})).collect();
    let t = json!(l).to_string();
    if t != c.dock.contei { let _ = std::fs::write(crate::ajustes::dados().join("icones_dock.json"), &t); c.dock.contei = t; }
}
impl Dock { /// Programa e nome do que esta aberto agora.
    pub fn abertos(&self) -> Vec<(String, String)> { self.l.iter().filter(|i| i.t == T::App && !i.hs.is_empty()).map(|i| (i.exe.clone(), i.nome.clone())).collect() } }
pub fn quadro(c: &mut Casca) -> bool {
    if !c.dock.f.suja { return false; }
    let tinge = c.tinge();
    let dt = c.dock.f.dt();
    if c.dock.refazer { contar(c); }
    let m = med(&c.cfg);
    let mus = c.dock.lado == 0 && c.cfg.b("musica_no_dock", false) && c.ilha.tocando().is_some();
    let d = &mut c.dock;
    if !d.f.vis { d.f.suja = false; return false; }
    let mut vivo = d.desl.passo(dt, 0.05);
    let w = d.medida().0;
    let mut x = (w - d.l.iter().map(|i| i.base(&m)).sum::<f32>()) / 2.0;
    let (mx, arr) = (d.mx, d.arr);
    for i in &mut d.l {
        let l = i.base(&m);
        i.z.alvo = match mx { Some(mx) if !matches!(i.t, T::Sep | T::Mus) && arr.is_none() => { let k = (mx - (x + l / 2.0)).abs() / ((m.t + m.vao) * 2.6); ((k.min(1.0) * std::f32::consts::PI).cos() + 1.0) / 2.0 } _ => 0.0 };
        x += l;
        if i.t == T::Mus { i.e.alvo = mus as u8 as f32; }
        vivo |= i.z.passo(dt, 0.003) | i.e.passo(dt, 0.003) | i.tq.f.passo(dt, 0.003) | i.dx.passo(dt, 0.2);
        if i.pulo > 0.0 { i.pulo = (i.pulo - dt / 1.1).max(0.0); if i.pulo < 0.5 && i.hs.is_empty() && i.espera.is_some_and(|t| t > Instant::now()) { i.pulo = 1.0; } vivo = true; } // segue pulando ate a janela aparecer, como no Mac
    }
    d.l.retain(|i| !(i.saindo && i.e.v < 0.02));
    // lugares para as animacoes de janela
    let pil = d.pilula(&m);
    let e = d.f.esc();
    let px = |x: f32, y: f32, t: f32| d.tela(r(x, y, t, t));
    let ty = if d.oculto { d.medida().1 - 4.0 } else { pil.y + pil.h - 10.0 - m.t };
    let mut x = pil.x + 7.0;
    let mut l = vec![];
    for i in &d.l { let c = i.cel(&m); if i.t == T::App { l.push((i.hs.clone(), i.exe.clone(), i.nome.clone(), px(x + (c - m.t) / 2.0, ty, m.t))); } x += c; }
    *jan::LUGARES.lock().unwrap() = jan::Lugares { l, meio: px(w / 2.0 - m.t / 2.0, ty, m.t) };

    let (nt, tin, est) = { let t = tiles::tema(&tiles::em_uso(&c.cfg)); (t.2, t.1, t.0) };
    let _ = est;
    let fa = (20.0 + c.cfg.n("forca", 45) as f32 * 2.1).min(235.0) / 255.0;
    let vidro = match nt { "branca" => Cor(0xebebf0, fa * 0.66), "preta" => Cor(0x121214, (fa * 1.1).min(1.0)), "icone" => Cor(mistura(tin, 0xffffff, 0.1), fa * 0.92), _ => Cor(if claro() { 0xf6f6f8 } else { 0x1c1c1f }, fa) };
    let cc = |k: &str| crate::visual::hex(&c.cfg.s(k, ""));
    let opa = if solido() { 1.0 } else { c.cfg.f("dock_opac", 0.9) as f32 };
    let (c1, c2, cb, ponto) = (c.vis.fundo[0].or_else(|| cc("dock_cor")).or(tinge), c.vis.fundo[1].or_else(|| cc("dock_cor2")), c.vis.fundo[2].or_else(|| cc("dock_borda")), cc("dock_ponto"));
    let vidro = match c1 { Some(x) => Cor(x, opa), None => if c.cfg.g("dock_opac").is_some() { Cor(vidro.0, opa) } else { vidro } };
    let poses = &c.vis.poses;
    let z = (m.pil * c.cfg.n("dock_canto", 68) as f32 / 200.0).round();
    let (fosco, nomes, letra) = (c.cfg.b("vidro", true) && !solido(), c.cfg.b("dock_nomes", true) && c.menu.is_none(), c.cfg.b("letra", true));
    let toca = c.ilha.tocando().map(|(f, v, b)| (f.titulo.clone(), if letra && !v.is_empty() { v.to_string() } else { f.artista.clone() }, f.est == midia::Est::Toca, b.cloned()));
    let mut bf = d.bf.take();
    let fl: *mut Folha = &mut d.f;
    let d2 = &*d;
    let foco = unsafe { &mut *fl };
    let (dx, dy) = ((d2.f.x - d2.fo.0) as f32 / e, (d2.f.y - d2.fo.1) as f32 / e);
    let (pdeit, pil) = (pil, d2.real(pil)); // deitada para as contas, de verdade para desenhar
    let (rato, salto) = (c.cfg.s("dock_mouse", "lupa"), c.cfg.s("dock_pulo", "pular"));
    let (lado, ac) = (d2.lado, acento());
    foco.pintar(&mut c.ui, dt, |u, _, _| {
        if bf.is_none() { bf = d2.fundo.as_ref().and_then(|f| u.de_pontos(&f.px, f.w, f.h)); }
        u.fixo = true;
        for k in 0..6 { let k = k as f32; u.ret(r(pil.x - k, pil.y - k + 2.0, pil.w + 2.0 * k, pil.h + 2.0 * k - 2.0), z + k, Cor(0, 0.031)); } // sombra leve, no mesmo contorno
        if let (true, Some(b)) = (fosco, &bf) { let (lw, lh) = d2.fundo.as_ref().map_or((1.0, 1.0), |f| (f.w as f32 / e, f.h as f32 / e)); let t = u.tinta_foto(b, r(-dx, -dy, lw, lh), 1.0); u.ret_com(pil, z, t.as_ref()); u.ret(pil, z, vidro); } else { u.ret(pil, z, Cor(vidro.0, if c1.is_some() || solido() { opa } else { 0.88 })); }
        if let Some(c2) = c2 { let g = u.tinta((pil.x, 0.0), (pil.x + pil.w, 0.0), &[(0.0, Cor(c2, 0.0)), (1.0, Cor(c2, opa))], 1.0); u.ret_com(pil, z, g.as_ref()); }
        let l = u.tinta((0.0, pil.y), (0.0, pil.y + pil.h), &[(0.0, Cor(0xffffff, if claro() { 0.43 } else { 0.27 })), (1.0, Cor(0xffffff, if claro() { 0.2 } else { 0.086 }))], 1.0);
        if let Some(cb) = cb { for k in 1..5 { u.borda(pil.dentro(-(k as f32)), z + k as f32, Cor(cb, 0.16 / k as f32), 1.0); } u.borda(pil, z, Cor(cb, 0.95), 1.4); } else { u.borda_com(pil, z, l.as_ref(), 1.0); }
        u.fixo = false;
        let mut x = pdeit.x + 7.0;
        let mut dica = None;
        let mut n = 0;
        for i in &d2.l {
            let l = i.cel(&m);
            match i.t {
                T::Sep => u.ret(d2.real(r(x + l / 2.0 - 0.5, pdeit.y + 12.0, 1.0, pdeit.h - 24.0)), 0.0, Cor(BR, 0.235)),
                T::Mus => if let (Some(t), true) = (&toca, l > 8.0) { musica(u, r(x, pdeit.y, l, pdeit.h), i, t); },
                _ => {
                    let op = i.e.v.clamp(0.0, 1.0);
                    let t = (l - m.vao * i.e.v).max(0.0);
                    let (pu, fase) = ((i.pulo * 1.6).min(1.0), (i.pulo * std::f32::consts::TAU).sin().abs());
                    let y = pdeit.y + pdeit.h - 10.0 - t - if salto == "pular" { fase * m.t * 0.5 * pu } else { 0.0 };
                    let k = i.tq.f.v * if d2.arr == Some(i.id) { 1.08 } else { 1.0 };
                    let sq = if i.pulo > 0.0 && salto == "pular" { 1.0 + 0.10 * (i.pulo * std::f32::consts::PI * 4.0).sin() * i.pulo } else { 1.0 }; // no pulo o icone estica subindo e achata ao tocar o chao
                    let (tx, ty) = (t * k / sq, t * k * sq);
                    let q = r(x + (l - tx) / 2.0 + i.dx.v, y + (t - ty) * if i.pulo > 0.0 { 1.0 } else { 0.5 }, tx, ty);
                    let po = poses.get(n).cloned().unwrap_or(crate::visual::Pose { k: 1.0, op: 1.0, ..Default::default() });
                    n += 1;
                    let mut po = po;
                    match rato.as_str() { "subir" => po.y -= 12.0 * i.z.v, "luz" => { if i.z.v > 0.5 { po.brilho = po.brilho.or(Some(ac)); } po.k *= 1.0 + 0.05 * i.z.v; } "girar" => po.giro += 9.0 * (i.z.v * std::f32::consts::PI).sin() * i.z.v + 6.0 * i.z.v, _ => {} }
                    if i.pulo > 0.0 { match salto.as_str() { "crescer" => po.k *= 1.0 + 0.22 * fase * pu, "girar" => po.giro += 360.0 * (1.0 - i.pulo), "piscar" => po.op *= 1.0 - 0.65 * fase * pu, "tremer" => po.x += (i.pulo * 60.0).sin() * 4.0 * pu, _ => {} } }
                    let (qk, op) = (r(q.x + q.w * (1.0 - po.k) / 2.0 + po.x, q.y + q.h * (1.0 - po.k) + po.y, q.w * po.k, q.h * po.k), op * po.op);
                    let q = d2.real(qk);
                    if let Some(b) = po.brilho { for k in 1..7 { let k = k as f32; u.ret(q.dentro(q.w * 0.08 - k * 1.3), q.w * 0.22 + k, Cor(b, 0.085 * op)); } }
                    if po.giro != 0.0 { u.girar(q.x + q.w / 2.0, q.y + q.h / 2.0, po.giro); }
                    if q.w > 1.0 { u.foto2(&i.png.to_string_lossy(), q, 0.0, op); }
                    if po.giro != 0.0 { u.escala(0.0, 0.0, 1.0); }
                    if i.tq.f.v < 0.995 { if let Some(g) = u.esquilo(r(q.x + q.w * 0.06, q.y + q.h * 0.05, q.w * 0.88, q.h * 0.88)) { u.encher(&g, Cor(1, (1.18 * (1.0 - i.tq.f.v)).min(1.0))); } } // escurece de leve enquanto esta apertado
                    if !i.hs.is_empty() { let fr = i.hs.contains(&d2.frente); let w = if fr { 7.0 } else { 2.0 }; u.ret(d2.real(r(x + l / 2.0 - w + i.dx.v, pdeit.y + pdeit.h - 6.5, w * 2.0, 3.4)), 1.7, Cor(ponto.unwrap_or(BR), if fr { 0.94 } else { 0.51 } * op)); }
                    if let Some(mx) = d2.mx { if mx >= x && mx < x + l { dica = Some((i, x + l / 2.0, y)); } }
                }
            }
            x += l;
        }
        if let (Some((i, cx, y)), true, true) = (dica, nomes, d2.arr.is_none()) { if i.z.v > 0.55 {
            let w = (u.larg(&i.nome, 12.0, 500) + 22.0).min(242.0);
            let c0 = d2.real(r(cx, y - if rato == "subir" { 20.0 } else { 8.0 }, 0.0, 0.0));
            let (q, op) = (match lado { 0 => r(cx - w / 2.0, c0.y - 26.0, w, 25.0), 1 => r(c0.x + 4.0, c0.y - 12.5, w, 25.0), _ => r(c0.x - w - 4.0, c0.y - 12.5, w, 25.0) }, ((i.z.v - 0.55) * 4.0).min(1.0));
            u.ret(q, 7.0, Cor(estilo().painel.unwrap_or(0x1c1c1f), 0.93 * op)); u.borda(q, 7.0, Cor(BR, 0.12 * op), 1.0); u.txt(q.dentro(2.0), &i.nome, 12.0, 500, Cor(BR, 0.94 * op), Al::C);
        } }
        u.mao = d2.mx.is_some_and(|x| d2.sob(&m, x).is_some());
    });
    d.bf = bf;
    d.f.suja = vivo;
    if !vivo && d.oculto { d.f.mostrar(false); }
    vivo
}
/// Capa, nome e verso atual. Clicar pausa ou toca.
fn musica(u: &mut Ui, q: R, i: &Item, t: &(String, String, bool, Option<ID2D1Bitmap>)) {
    let op = (i.e.v * 1.6 - 0.6).clamp(0.0, 1.0);
    u.recortar(q);
    let a = r(q.x + 3.0, q.y + 9.0, LMUS - 8.0, q.h - 18.0);
    u.escala(a.x + a.w / 2.0, a.y + a.h / 2.0, if i.tq.f.v < 1.0 { 0.94 + 0.06 * i.tq.f.v } else { 1.0 });
    u.ret(a, 11.0, Cor(BR, 0.07 * op));
    let k = r(a.x + 5.0, a.y + 5.0, a.h - 10.0, a.h - 10.0);
    match &t.3 { Some(b) => { let b = u.tinta_foto(b, k, op); u.ret_com(k, 7.0, b.as_ref()); } None => u.ret(k, 7.0, Cor(0x505058, op)) }
    if !t.2 { u.ret(k, 7.0, Cor(1, 0.47 * op)); u.ico(k.x + k.w / 2.0, k.y + k.h / 2.0, 14.0, ic::PLAY, Cor(0xfffffe, op)); }
    let (x, l, cy) = (k.x + k.w + 9.0, a.x + a.w - k.x - k.w - 17.0, a.y + a.h / 2.0);
    u.txt(r(x, cy - 16.0, l, 16.0), &t.0, 12.0, 600, Cor(BR, 0.94 * op), Al::E);
    u.txt(r(x, cy, l, 16.0), &t.1, 11.0, 500, Cor(BR, 0.63 * op), Al::E);
    u.escala(0.0, 0.0, 1.0);
    u.soltar();
}
fn abrir(c: &mut Casca, k: usize) {
    let i = &mut c.dock.l[k];
    match i.t {
        T::Buscar => return crate::programas::alternar(c), T::Lixeira => { acoes::abrir("explorer.exe", "shell:RecycleBinFolder"); } T::Mus => midia::manda(midia::Cmd::Tocar), T::Sep => {}
        T::App => { if i.hs.is_empty() { i.pulo = 1.0; i.espera = Some(Instant::now() + Duration::from_secs(9)); } let a = if i.lnk.is_empty() { i.exe.clone() } else { i.lnk.clone() }; std::thread::spawn(move || { unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); } acoes::abrir(&a, ""); }); }
    }
}
fn fixar(c: &mut Casca, id: u32) {
    let Some(i) = c.dock.l.iter().find(|i| i.id == id).cloned() else { return };
    let lista = |c: &Casca, k: &str| c.cfg.v.get(k).and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let (mut fora, mut fixos) = (lista(c, "dock_fora"), lista(c, "dock_fixos"));
    let ch = i.ch();
    if i.solto {
        fora.retain(|x| x != ch.as_str());
        fixos.push(json!([i.nome, i.exe]));
        let mut o: Vec<String> = c.dock.l.iter().filter(|i| i.pino()).map(|i| i.ch()).collect(); o.push(ch);
        c.gravar(&[("dock_ordem", json!(o))]);
        c.dock.l.retain(|x| x.id != id);
    } else if fixos.iter().any(|x| x[1].as_str().is_some_and(|e| e.to_lowercase() == ch)) { fixos.retain(|x| x[1].as_str().is_none_or(|e| e.to_lowercase() != ch)); } else { fora.push(json!(ch)); }
    c.gravar(&[("dock_fora", json!(fora)), ("dock_fixos", json!(fixos))]);
    c.dock.recarregar(&c.cfg);
}
/// Arquivo parado em cima de um programa aberto: a janela dele vem para a frente, como na barra do Windows.
fn pairando(c: &mut Casca) {
    let Some((id, t)) = c.dock.para else { return };
    if t.elapsed().as_millis() < 420 { return c.em_breve(60); }
    let Some(i) = c.dock.l.iter_mut().find(|i| i.id == id) else { c.dock.para = None; return };
    i.hs.retain(|h| win::existe(HWND(*h as *mut _)));
    let hs = i.hs.clone();
    // com varias janelas, continuar parado passa para a proxima
    c.dock.para = (hs.len() > 1).then(|| (id, Instant::now() + Duration::from_millis(700)));
    if let Some(h) = win::proxima(&hs[..]) { win::trazer(h); if win::frente() != h { win::focar(h); } }
}
/// Soltou: abre com o programa ou manda para a lixeira.
fn receber(c: &mut Casca, k: usize, l: Vec<String>) {
    if l.is_empty() { return; }
    let i = &c.dock.l[k];
    match i.t {
        T::App => { let a = if i.lnk.is_empty() { i.exe.clone() } else { i.lnk.clone() }; let arg = l.iter().map(|x| format!("\"{x}\"")).collect::<Vec<_>>().join(" "); if i.hs.is_empty() { let i = &mut c.dock.l[k]; i.pulo = 1.0; i.espera = Some(Instant::now() + Duration::from_secs(9)); } std::thread::spawn(move || { unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); } acoes::abrir(&a, &arg); }); }
        T::Lixeira => { let n = l.len(); let ok = l.iter().filter(|x| acoes::para_lixeira(std::path::Path::new(x))).count(); c.dizer(&if ok == n { if n == 1 { "Foi para a Lixeira".into() } else { format!("{n} arquivos na Lixeira") } } else { "O Windows não deixou apagar tudo".to_string() }); }
        _ => {}
    }
}
pub fn entrada(c: &mut Casca, e: Ent, p: (f32, f32)) {
    if let Ent::Baixa(Bt::E) = e { c.dock.ia_fechar = crate::programas::aberto(c); }
    let m = med(&c.cfg);
    let d = &mut c.dock;
    let p = if p.0 < 0.0 { p } else { d.deitado(p) };
    let k = if d.alto(&m, p.1) { d.sob(&m, p.0) } else { None };
    match e {
        Ent::Arrasta => {
            d.mx = d.alto(&m, p.1).then_some(p.0);
            let i = k.map(|k| &d.l[k]);
            let nosso = |i: &Item| { let b = win::base(&i.exe); b == "explorer" || b.starts_with("gustavocustomizer") };
            crate::arrasta::ACEITA.store(match i { Some(i) if i.t == T::App && !nosso(i) => 1, Some(i) if i.t == T::Lixeira => 2, _ => 0 }, std::sync::atomic::Ordering::Relaxed);
            let q = i.filter(|i| i.t == T::App && !i.hs.is_empty()).map(|i| i.id);
            if d.para.map(|x| x.0) != q { if q.is_none() || d.trouxe != q { d.para = q.map(|q| (q, Instant::now())); } if d.trouxe != q { d.trouxe = None; } }
            if d.para.is_some_and(|x| x.1.elapsed().as_millis() >= 420) { d.trouxe = q; }
            return pairando(c);
        }
        Ent::Solta(l) => { d.para = None; d.trouxe = None; d.mx = None; if let Some(k) = k { receber(c, k, l); } return; }
        Ent::Baixa(Bt::E) => { d.px = p.0; d.ap = k.map(|k| d.l[k].id); if let Some(k) = k { d.l[k].tq.apertar(); } }
        Ent::Move => {
            if let Some(a) = d.ap { if d.arr.is_none() && (p.0 - d.px).abs() > 10.0 && d.l.iter().any(|i| i.id == a && i.pino()) { d.arr = Some(a); } }
            if let Some(a) = d.arr {
                let l = m.t + m.vao;
                let ini = d.pilula(&m).x + 7.0 + d.l.iter().filter(|i| i.t == T::Buscar).map(|i| i.cel(&m)).sum::<f32>();
                let p0 = d.l.iter().position(|i| i.pino()).unwrap_or(0);
                let q = d.l.iter().filter(|i| i.pino()).count();
                let n = (((p.0 - ini) / l) as i32).clamp(0, q as i32 - 1) as usize;
                let at = d.l.iter().position(|i| i.id == a).unwrap() - p0;
                if n != at { let i = d.l.remove(p0 + at); d.l.insert(p0 + n, i); for j in n.min(at)..=n.max(at) { let i = &mut d.l[p0 + j]; if i.id != a { i.dx.v += if n < at { -l } else { l }; } } } // os vizinhos deslizam para o lugar novo
                let i = &mut d.l[p0 + n];
                i.dx.para(p.0 - (ini + (n as f32 + 0.5) * l));
            }
            d.mx = d.alto(&m, p.1).then_some(p.0);
        }
        Ent::Sai => { d.mx = None; d.para = None; d.trouxe = None; if d.arr.is_none() { soltar(d); } }
        Ent::Sobe(b) => {
            if b == Bt::E { soltar(d); }
            if let Some(a) = d.arr.take() { if let Some(i) = d.l.iter_mut().find(|i| i.id == a) { i.dx.alvo = 0.0; } let o: Vec<String> = d.l.iter().filter(|i| i.pino()).map(|i| i.ch()).collect(); c.gravar(&[("dock_ordem", json!(o))]); return; }
            let cur = cursor();
            let cima = c.dock.lado == 0;
            let y = if cima { c.dock.f.y + (c.dock.pilula(&m).y * c.dock.f.esc()) as i32 - 12 } else { cur.1 };
            let Some(k) = k else { if b == Bt::D { c.menu_principal(cur.0, y, cima, "dock"); } return };
            let i = &mut c.dock.l[k];
            match b {
                Bt::E => { i.hs.retain(|h| win::existe(HWND(*h as *mut _))); if i.t == T::App && !i.hs.is_empty() { let h = i.hs.clone(); jan::alternar(&h); } else if i.t == T::Buscar && c.dock.ia_fechar { crate::programas::fechar(c); } else { abrir(c, k); } }
                Bt::M => if i.t == T::App { abrir(c, k) },
                Bt::D => {
                    if i.t != T::App { return c.menu_principal(cur.0, y, cima, "dock"); }
                    let (id, hs, solto) = (i.id, i.hs.clone(), i.solto);
                    let mut l: Vec<(String, Option<Acao>)> = vec![(format!("\u{1}{}", i.nome), None), (String::new(), None), (if hs.is_empty() { "Abrir" } else { "Nova janela" }.into(), Some(Box::new(move |c| if let Some(k) = c.dock.l.iter().position(|i| i.id == id) { abrir(c, k); c.dock.f.suja = true; })))];
                    if !hs.is_empty() { l.push((if hs.len() == 1 { "Fechar".into() } else { format!("Fechar as {} janelas", hs.len()) }, Some(Box::new(move |_| for h in hs { win::fechar(HWND(h as *mut _)); })))); }
                    l.push((if solto { "Manter no dock" } else { "Remover do dock" }.into(), Some(Box::new(move |c| fixar(c, id)))));
                    let ch = c.dock.l[k].ch();
                    let tem = c.cfg.v.get("icones").and_then(|v| v.get(&ch)).is_some();
                    let ch2 = ch.clone();
                    l.push((String::new(), None));
                    l.push(("Trocar o ícone...".into(), Some(Box::new(move |_| { std::thread::spawn(move || { if let Some(a) = crate::paginas::escolher(false) { icone_novo(&ch, json!({ "img": a })); } }); })))); // numa linha a parte: a barra nao para enquanto a pessoa escolhe
                    if tem { l.push(("Voltar ao ícone normal".into(), Some(Box::new(move |_| icone_novo(&ch2, Value::Null))))); }
                    c.abrir_menu(cur.0, y, cima, l);
                }
            }
        }
        _ => {}
    }
}
/// Grava no config; a barra percebe e refaz o desenho.
fn icone_novo(ch: &str, v: Value) { let mut c = Cfg::ler(); let mut m = c.v.get("icones").and_then(|v| v.as_object().cloned()).unwrap_or_default(); if v.is_null() { m.shift_remove(ch); } else { m.insert(ch.into(), v); } c.por(&[("icones", Value::Object(m))]); }
fn soltar(d: &mut Dock) { if let Some(a) = d.ap.take() { if let Some(i) = d.l.iter_mut().find(|i| i.id == a) { i.tq.soltar(); } } }
