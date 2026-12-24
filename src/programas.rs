//! Tela com todos os programas do menu Iniciar.
use crate::casca::*;
use crate::{acoes, appinfo, ic, midia::sem_acento, ui::*, win::{self, Foto}};
use std::path::PathBuf;
use std::time::Instant;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow;

struct Prog { nome: String, busca: String, lnk: PathBuf, png: Option<PathBuf>, m: Fis, tq: Toque }
pub struct Programas { pub f: Folha, l: Vec<Prog>, lido: Option<Instant>, busca: String, vis: Vec<usize>, fundo: Option<Foto>, bf: Option<ID2D1Bitmap>, op: Fis, rol: Fis, max: f32, ap: Option<usize>, sel: usize, foco: Option<Instant>, cartao: Option<Cartao>, engole: bool }
impl Programas {
    pub fn novo() -> Programas { Programas { f: Folha::nova("Programas", true), l: vec![], lido: None, busca: String::new(), vis: vec![], fundo: None, bf: None, op: Fis::nova(0.0, 480.0, 42.0), rol: Fis::nova(0.0, 260.0, 32.0), max: 0.0, ap: None, sel: 0, foco: None, cartao: None, engole: false } }
    /// A pasta do menu Iniciar e lida numa linha separada: num disco ocupado isso segurava a barra inteira.
    fn listar(&mut self) {
        static ACHOU: std::sync::Mutex<Option<Vec<appinfo::Achado>>> = std::sync::Mutex::new(None);
        if self.lido.is_none_or(|t| t.elapsed().as_secs() >= if self.l.is_empty() { 60 } else { 300 }) { self.lido = Some(Instant::now()); std::thread::spawn(|| { let o = appinfo::procurar(); *ACHOU.lock().unwrap() = Some(o); }); }
        let Some(o) = ACHOU.lock().unwrap().take() else { return };
        if o.len() == self.l.len() && o.iter().zip(&self.l).all(|(a, b)| b.lnk.as_os_str() == a.lnk.as_str()) { return; }
        self.l = o.into_iter().map(|a| Prog { busca: sem_acento(&a.nome), nome: a.nome, lnk: a.lnk.into(), png: None, m: Fis::nova(0.0, 420.0, 34.0), tq: Toque::novo(0.86) }).collect();
        if self.f.vis { self.filtrar(); }
    }
    fn filtrar(&mut self) {
        let t = sem_acento(self.busca.trim());
        self.vis = (0..self.l.len()).filter(|k| self.l[*k].busca.contains(&t)).collect();
        self.vis.sort_by_key(|k| !self.l[*k].busca.starts_with(&t));
        self.sel = 0; self.rol.alvo = 0.0; self.f.suja = true;
    }
}
/// Janelinha por cima da lista: informacoes ou a confirmacao antes de desinstalar.
struct Cartao { nome: String, lnk: String, png: Option<PathBuf>, tirar: bool, f: Option<appinfo::Ficha>, ab: Fis, vez: u32 }
static FICHA: std::sync::Mutex<Option<(u32, appinfo::Ficha)>> = std::sync::Mutex::new(None);
static VEZ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
fn abrir_cartao(c: &mut Casca, i: usize, tirar: bool) {
    let g = &c.progs.l[i];
    let vez = VEZ.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    let (n, l) = (g.nome.clone(), g.lnk.to_string_lossy().to_string());
    let mut ab = Fis::nova(0.0, 520.0, 40.0); ab.alvo = 1.0;
    c.progs.cartao = Some(Cartao { nome: n.clone(), lnk: l.clone(), png: g.png.clone(), tirar, f: None, ab, vez });
    c.progs.f.suja = true;
    std::thread::spawn(move || { let f = appinfo::ficha(&n, &l); *FICHA.lock().unwrap() = Some((vez, f)); });
}
fn linhas(c: &Cartao) -> usize { if c.tirar { 0 } else { c.f.as_ref().map_or(3, |f| f.linhas.len().max(1)) } }
/// Onde fica o cartao e os botoes dele.
fn medidas(c: &Cartao, w: f32, h: f32) -> (R, Vec<(R, &'static str, u8)>) {
    let a = if c.tirar { 196.0 } else { 150.0 + linhas(c) as f32 * 30.0 };
    let q = r((w - 500.0) / 2.0, (h - a) / 2.0, 500.0, a);
    let y = q.y + q.h - 52.0;
    let v = if c.tirar { vec![(r(q.x + q.w - 330.0, y, 110.0, 34.0), "Cancelar", 0), (r(q.x + q.w - 210.0, y, 190.0, 34.0), "Abrir desinstalador", 2)] } else { vec![(r(q.x + 20.0, y, 148.0, 34.0), "Abrir a pasta", 1), (r(q.x + 176.0, y, 148.0, 34.0), "Pesquisar", 3), (r(q.x + 332.0, y, 148.0, 34.0), "Desinstalar", 4)] };
    (q, v)
}
fn pintar_cartao(u: &mut Ui, c: &Cartao, w: f32, h: f32, mo: (f32, f32)) {
    let v = c.ab.v.clamp(0.0, 1.0);
    u.ret(r(0.0, 0.0, w, h), 0.0, Cor(0, 0.45 * v));
    u.escala(w / 2.0, h / 2.0, 0.94 + 0.06 * v);
    u.camada(None, v, |u| {
        let (q, bs) = medidas(c, w, h);
        u.ret(q, 18.0, Cor(0x1c1c20, 0.98)); u.borda(q, 18.0, Cor(0xffffff, 0.13), 1.0);
        if let Some(p) = &c.png { u.foto(&p.to_string_lossy(), r(q.x + 20.0, q.y + 18.0, 48.0, 48.0), 0.0); }
        let f = c.f.as_ref();
        if c.tirar {
            u.txt(r(q.x + 82.0, q.y + 18.0, q.w - 102.0, 48.0), &format!("Desinstalar {}?", c.nome), 17.0, 700, Cor(0xffffff, 1.0), Al::E);
            let t = match f { None => "Procurando o desinstalador...".to_string(), Some(f) if f.loja => "É um app da Microsoft Store. Vou abrir a lista de apps do Windows, e lá você clica em Desinstalar.".into(), Some(f) if f.steam.is_some() => "É um jogo da Steam. Quem pergunta e remove é a própria Steam.".into(), Some(f) => match &f.des { Some(d) => format!("Vou abrir o desinstalador do próprio programa: {}.", d.nome), None => "Este programa não tem desinstalador registrado. Vou abrir a lista do Windows. Se ele não estiver lá, basta apagar a pasta dele.".into() } };
            u.par(q.x + 20.0, q.y + 82.0, q.w - 40.0, &t, 13.0, 500, Cor(0xffffff, 0.7));
        } else {
            u.txt(r(q.x + 82.0, q.y + 18.0, q.w - 102.0, 48.0), &c.nome, 17.0, 700, Cor(0xffffff, 1.0), Al::E);
            match f {
                None => u.txt(r(q.x + 20.0, q.y + 84.0, q.w - 40.0, 30.0), "Lendo as informações...", 13.0, 500, Cor(0xffffff, 0.6), Al::E),
                Some(f) if f.linhas.is_empty() => u.txt(r(q.x + 20.0, q.y + 84.0, q.w - 40.0, 30.0), "O Windows não guarda nada sobre este item", 13.0, 500, Cor(0xffffff, 0.6), Al::E),
                Some(f) => for (k, (a, b)) in f.linhas.iter().enumerate() {
                    let y = q.y + 82.0 + k as f32 * 30.0;
                    if k > 0 { u.ret(r(q.x + 20.0, y, q.w - 40.0, 1.0), 0.0, Cor(0xffffff, 0.07)); }
                    u.txt(r(q.x + 20.0, y, 130.0, 30.0), a, 12.5, 500, Cor(0xffffff, 0.55), Al::E);
                    let ruim = b.starts_with("Não confere");
                    u.txt(r(q.x + 150.0, y, q.w - 170.0, 30.0), b, 12.5, 600, if ruim { Cor(0xff6961, 1.0) } else { Cor(0xffffff, 0.92) }, Al::D);
                },
            }
        }
        for (b, t, k) in bs {
            let vale = vale(c, k);
            let s = vale && b.tem(mo);
            let forte = k == 2;
            u.ret(b, 9.0, if forte && vale { Cor(0xe5484d, if s { 1.0 } else { 0.9 }) } else { Cor(0xffffff, if s { 0.18 } else { 0.1 }) });
            u.txt(b, t, 13.0, 600, if k == 4 { Cor(0xff7b75, if vale { 1.0 } else { 0.35 }) } else { Cor(0xffffff, if vale { 0.95 } else { 0.35 }) }, Al::C);
        }
    });
    u.escala(0.0, 0.0, 1.0);
}
fn vale(c: &Cartao, k: u8) -> bool { match k { 0 | 3 | 4 => true, 1 => c.f.as_ref().is_some_and(|f| !f.exe.is_empty()), _ => c.f.is_some() } }
fn sair(c: &mut Casca) { c.progs.cartao = None; c.progs.op.alvo = 0.0; c.progs.f.suja = true; }
fn no_cartao(c: &mut Casca, e: Ent, p: (f32, f32)) {
    let g = &mut c.progs;
    let esc = g.f.esc();
    let (w, h) = (g.f.w as f32 / esc, g.f.a as f32 / esc);
    let Some(k) = &mut g.cartao else { return };
    let (q, bs) = medidas(k, w, h);
    match e {
        Ent::Tecla(0x1b) => k.ab.alvo = 0.0,
        Ent::Baixa(Bt::E) => g.ap = Some(0),
        Ent::Sobe(Bt::E) if g.ap.take().is_some() => match bs.iter().find(|b| b.0.tem(p)).map(|b| b.2) {
            Some(b) if !vale(k, b) => {}
            Some(0) => k.ab.alvo = 0.0,
            Some(1) => { let f = k.f.clone().unwrap(); sair(c); acoes::mostrar(std::path::Path::new(&f.exe)); }
            Some(2) => { let f = k.f.clone().unwrap(); sair(c); std::thread::spawn(move || { appinfo::desinstalar(&f); }); }
            Some(3) => { let (n, l) = (k.nome.clone(), k.f.as_ref().map_or(String::new(), |f| f.exe.clone())); sair(c); appinfo::pesquisar(&n, &l); }
            Some(_) => { let l = k.lnk.clone(); if let Some(i) = g.l.iter().position(|x| x.lnk.to_string_lossy() == l) { abrir_cartao(c, i, true); c.progs.cartao.as_mut().unwrap().ab.v = 0.8; } }
            None => if !q.tem(p) { k.ab.alvo = 0.0; }
        },
        _ => {}
    }
}
fn menu(c: &mut Casca, i: usize) {
    #[cfg(feature = "teste")] if let Ok(t) = std::env::var("GC_CARTAO") { return abrir_cartao(c, i, t == "tirar"); }
    let mut q = windows::Win32::Foundation::POINT::default();
    unsafe { let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut q); }
    let (n, l) = (c.progs.l[i].nome.clone(), c.progs.l[i].lnk.to_string_lossy().to_string());
    let de = move |c: &Casca, l: &str| c.progs.l.iter().position(|x| x.lnk.to_string_lossy() == l);
    let (l1, l2, l3, l4) = (l.clone(), l.clone(), l.clone(), l);
    c.abrir_menu(q.x, q.y, false, vec![
        ("Abrir".into(), Some(Box::new(move |c: &mut Casca| { sair(c); acoes::abrir(&l1, ""); }))),
        (String::new(), None),
        ("Informações do app".into(), Some(Box::new(move |c: &mut Casca| if let Some(i) = de(c, &l2) { abrir_cartao(c, i, false); }))),
        ("Pesquisar na internet".into(), Some(Box::new(move |c: &mut Casca| { sair(c); std::thread::spawn(move || { let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED) }; appinfo::pesquisar(&n, &appinfo::exe(&l3)); }); }))),
        (String::new(), None),
        ("Desinstalar...".into(), Some(Box::new(move |c: &mut Casca| if let Some(i) = de(c, &l4) { abrir_cartao(c, i, true); }))),
    ]);
}
fn carregar(c: &mut Casca, k: usize) { let (n, l) = (c.progs.l[k].nome.clone(), c.progs.l[k].lnk.clone()); let e = appinfo::exe(&l.to_string_lossy()); c.progs.l[k].png = Some(c.tiles.icone(&mut c.ui, &c.cfg, &e, &n, &l.to_string_lossy(), Some("iOS"))); }
/// Carrega um icone por vez antes da primeira abertura.
pub fn preparar(c: &mut Casca) { if c.progs.f.vis { return; } c.progs.listar(); if let Some(k) = c.progs.l.iter().position(|p| p.png.is_none()) { carregar(c, k); } }
pub fn alternar(c: &mut Casca) {
    if c.progs.f.vis && c.progs.op.alvo > 0.5 { c.progs.op.alvo = 0.0; c.progs.f.suja = true; return; }
    let t = win::principal();
    let p = &mut c.progs;
    if p.lido.is_some_and(|t| t.elapsed().as_secs() > 20) { p.lido = None; }
    p.listar();
    p.fundo = if c.cfg.b("vidro", true) { win::foto(t).map(|f| f.embacar(10)) } else { None };
    p.bf = None;
    p.cartao = None;
    p.busca.clear(); p.rol.para(0.0); p.filtrar();
    p.f.por(t.left, t.top, t.right - t.left, t.bottom - t.top);
    p.op.para(0.0); p.op.alvo = 1.0; p.f.op = 0.0;
    p.f.mostrar(true);
    p.f.mouse = p.f.cursor();
    p.foco = Some(Instant::now());
    quadro(c);
    unsafe { let _ = SetForegroundWindow(c.progs.f.h); }
}
const CW: f32 = 134.0;
const CH: f32 = 122.0;
fn grade(w: f32) -> (usize, f32) { let n = (((w - 160.0) / CW) as usize).clamp(4, 9); (n, (w - n as f32 * CW + 10.0) / 2.0) }
fn cel(w: f32, k: usize, rol: f32) -> R { let (n, x) = grade(w); r(x + (k % n) as f32 * CW, 156.0 + (k / n) as f32 * CH - rol, 124.0, 112.0) }
pub fn quadro(c: &mut Casca) -> bool {
    if !c.progs.f.vis { return false; }
    c.progs.listar();
    let falta = c.progs.vis.iter().copied().find(|k| c.progs.l[*k].png.is_none());
    if let Some(k) = falta { carregar(c, k); c.progs.f.suja = true; }
    if let Some(k) = &mut c.progs.cartao { let mut a = FICHA.lock().unwrap(); if a.as_ref().is_some_and(|a| a.0 == k.vez) { k.f = a.take().map(|a| a.1); c.progs.f.suja = true; } }
    if !c.progs.f.suja { return false; }
    let p = &mut c.progs;
    let dt = p.f.dt();
    if let Some(k) = &p.cartao { if k.ab.alvo < 0.5 && k.ab.v < 0.04 { p.cartao = None; } }
    let mut vivo = p.cartao.as_mut().is_some_and(|k| k.ab.passo(dt, 0.004) | (k.ab.alvo < 0.5)) | p.op.passo(dt, 0.004) | p.rol.passo(dt, 0.3) | falta.is_some();
    if p.op.alvo < 0.5 && p.op.v < 0.03 { p.f.mostrar(false); p.fundo = None; p.bf = None; p.f.suja = false; return true; }
    let e = p.f.esc();
    let (w, h) = (p.f.w as f32 / e, p.f.a as f32 / e);
    p.max = (156.0 + p.vis.len().div_ceil(grade(w).0) as f32 * CH + 40.0 - h).max(0.0);
    p.rol.alvo = p.rol.alvo.clamp(0.0, p.max);
    let busca = !p.busca.trim().is_empty();
    let mo = if p.cartao.is_some() { (-1.0, -1.0) } else { p.f.mouse };
    let mc = p.f.mouse;
    for (k, i) in p.vis.iter().enumerate() { let s = cel(w, k, p.rol.v).tem(mo) && mo.1 > 146.0; let g = &mut p.l[*i]; g.m.alvo = s as u8 as f32; vivo |= g.m.passo(dt, 0.004) | g.tq.f.passo(dt, 0.002); }
    p.f.op = p.op.v.clamp(0.0, 1.0);
    let mut bf = p.bf.take();
    let fl: *mut Folha = &mut p.f;
    let p2 = &*p;
    unsafe { &mut *fl }.pintar(&mut c.ui, dt, |u, w, h| {
        u.fixo = true;
        if bf.is_none() { bf = p2.fundo.as_ref().and_then(|f| u.de_pontos(&f.px, f.w, f.h)); }
        if let Some(b) = &bf { u.bmp2(b, r(0.0, 0.0, w, h), None, 1.0); }
        u.ret(r(0.0, 0.0, w, h), 0.0, Cor(0x0e0e12, if bf.is_some() { 0.51 } else { 1.0 }));
        let q = r(w / 2.0 - 160.0, 90.0, 320.0, 38.0);
        u.ret(q, 10.0, Cor(0xffffff, 0.1)); u.borda(q, 10.0, Cor(0xffffff, 0.16), 1.0);
        u.ico(q.x + 19.0, q.y + 19.0, 15.0, ic::LUPA_B, Cor(0xffffff, 0.6));
        if p2.busca.is_empty() { u.txt(r(q.x + 36.0, q.y, 270.0, 38.0), "Buscar programas", 14.0, 500, Cor(0xffffff, 0.5), Al::E); } else { u.txt(r(q.x + 36.0, q.y, 270.0, 38.0), &p2.busca, 14.0, 500, Cor(0xffffff, 1.0), Al::E); }
        let l = u.larg(&p2.busca, 14.0, 500).min(270.0);
        u.ret(r(q.x + 37.0 + l, q.y + 11.0, 1.5, 16.0), 0.0, Cor(0xffffff, 0.8));
        u.recortar(r(0.0, 146.0, w, h - 146.0));
        for (k, i) in p2.vis.iter().enumerate() {
            let (a, g) = (cel(w, k, p2.rol.v), &p2.l[*i]);
            if a.y > h || a.y + a.h < 140.0 { continue; }
            u.escala(a.x + 62.0, a.y + 56.0, g.tq.f.v);
            let v = g.m.v.max(if busca && k == p2.sel { 0.8 } else { 0.0 });
            if v > 0.01 { u.ret(a.dentro(2.0), 16.0, Cor(0xffffff, 0.1 * v)); }
            let t = 60.0 + 5.0 * g.m.v;
            if let Some(p) = &g.png { u.foto(&p.to_string_lossy(), r(a.x + (a.w - t) / 2.0, a.y + 40.0 - t / 2.0, t, t), 0.0); }
            u.txt(r(a.x + 8.0, a.y + 76.0, a.w - 16.0, 22.0), &g.nome, 12.0, 500, Cor(0xffffff, 0.92), Al::C);
            u.escala(0.0, 0.0, 1.0);
        }
        u.soltar();
        if p2.vis.is_empty() { u.txt(r(0.0, 190.0, w, 40.0), "Nenhum programa com esse nome", 14.0, 500, Cor(0xffffff, 0.6), Al::C); }
        if let Some(k) = &p2.cartao { pintar_cartao(u, k, w, h, mc); }
        u.fixo = false;
    });
    p.bf = bf;
    p.f.suja = vivo;
    vivo
}
fn lancar(c: &mut Casca, k: usize) { let Some(i) = c.progs.vis.get(k).copied() else { return }; let l = c.progs.l[i].lnk.to_string_lossy().to_string(); c.em(100, move |c| { c.progs.op.alvo = 0.0; c.progs.f.suja = true; acoes::abrir(&l, ""); }); }
pub fn entrada(c: &mut Casca, e: Ent, p: (f32, f32)) {
    if let (Some(m), Ent::Sobe(_)) = (&c.menu, &e) { // o clique era do menu, mas a lista ficou com ele
        let mut q = windows::Win32::Foundation::POINT::default();
        unsafe { let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut q); }
        if q.x >= m.f.x && q.x < m.f.x + m.f.w && q.y >= m.f.y && q.y < m.f.y + m.f.a { return crate::paineis::entrada_menu(c, e, p); }
    }
    if c.menu.is_some() && !matches!(e, Ent::Move | Ent::Sai) { c.progs.ap = None; c.progs.engole = matches!(e, Ent::Baixa(_)); return; } // o clique so fecha o menu
    if std::mem::take(&mut c.progs.engole) && matches!(e, Ent::Sobe(_)) { return; }
    if c.progs.cartao.is_some() && !matches!(e, Ent::Perdeu) { return no_cartao(c, e, p); }
    let w = c.progs.f.w as f32 / c.progs.f.esc();
    let g = &mut c.progs;
    if g.op.alvo < 0.5 { return; }
    let k = (p.1 > 146.0).then(|| (0..g.vis.len()).find(|k| cel(w, *k, g.rol.v).tem(p))).flatten();
    match e {
        Ent::Baixa(Bt::E) => { g.ap = k; if let Some(k) = k { let i = g.vis[k]; g.l[i].tq.apertar(); } }
        Ent::Sobe(Bt::E) => { let a = g.ap.take(); if let Some(a) = a { let i = g.vis[a.min(g.vis.len() - 1)]; g.l[i].tq.soltar(); } if a.is_some() && a == k { lancar(c, k.unwrap()); } else if k.is_none() && !r(w / 2.0 - 160.0, 90.0, 320.0, 38.0).tem(p) { g.op.alvo = 0.0; } }
        Ent::Sobe(Bt::D) => if let Some(k) = k { let i = g.vis[k]; menu(c, i); },
        Ent::Roda(d) => { g.rol.alvo = (g.rol.alvo - d * 110.0).clamp(0.0, g.max); }
        Ent::Letra(x) => { if x == '\u{8}' { g.busca.pop(); } else if x == '\u{16}' { if let Some(t) = crate::paginas::colado() { g.busca.push_str(t.lines().next().unwrap_or("")); } } else if !x.is_control() { g.busca.push(x); } else { return; } g.filtrar(); }
        Ent::Tecla(t) => { let n = grade(w).0; let q = g.vis.len(); match t { 0x1b => g.op.alvo = 0.0, 0x0d => { let s = g.sel; lancar(c, s) } 0x25 => g.sel = g.sel.saturating_sub(1), 0x27 => g.sel = (g.sel + 1).min(q.saturating_sub(1)), 0x26 => g.sel = g.sel.saturating_sub(n), 0x28 => g.sel = (g.sel + n).min(q.saturating_sub(1)), _ => {} } }
        Ent::Perdeu if g.foco.is_some_and(|t| t.elapsed().as_millis() > 400) => g.op.alvo = 0.0,
        _ => {}
    }
}
