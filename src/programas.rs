//! Tela com todos os programas do menu Iniciar.
use crate::casca::*;
use crate::{acoes, appinfo, ic, midia::sem_acento, ui::*, win::{self, Foto}};
use std::path::PathBuf;
use std::time::Instant;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;

struct Prog { nome: String, busca: String, lnk: PathBuf, png: Option<PathBuf>, pedido: bool, m: Fis, tq: Toque }
/// `fd` e o fundo da tela cheia: pintado uma vez so. `f` e so o pedaco com os itens, para cada quadro custar pouco. `lug` e onde `f` fica dentro da tela.
pub struct Programas { pub fd: Folha, pub f: Folha, lug: R, tela: (f32, f32), quente: u8, rol_visto: f32, andou: bool, l: Vec<Prog>, lido: Option<Instant>, busca: String, vis: Vec<usize>, fundo: Option<Foto>, bf: Option<ID2D1Bitmap>, op: Fis, rol: Fis, max: f32, ap: Option<usize>, sel: usize, perdeu: Option<Instant>, insiste: u8, foco: Option<Instant>, abriu: Instant, mexeu: bool, cartao: Option<Cartao>, engole: bool }
impl Programas {
    pub fn novo() -> Programas { Programas { fd: Folha::nova("FundoProgramas", false), f: Folha::nova("Programas", true), lug: r(0.0, 0.0, 1.0, 1.0), tela: (1.0, 1.0), quente: 0, rol_visto: 0.0, andou: false, l: vec![], lido: None, busca: String::new(), vis: vec![], perdeu: None, insiste: 0, fundo: None, bf: None, op: Fis::nova(0.0, 820.0, 56.0), rol: Fis::nova(0.0, 260.0, 32.0), max: 0.0, ap: None, sel: 0, foco: None, abriu: Instant::now(), mexeu: true, cartao: None, engole: false } }
    /// A pasta do menu Iniciar e lida numa linha separada: num disco ocupado isso segurava a barra inteira.
    fn listar(&mut self) {
        static ACHOU: std::sync::Mutex<Option<Vec<appinfo::Achado>>> = std::sync::Mutex::new(None);
        if self.lido.is_none_or(|t| t.elapsed().as_secs() >= if self.l.is_empty() { 60 } else { 300 }) { self.lido = Some(Instant::now()); std::thread::spawn(|| { let o = appinfo::procurar(); *ACHOU.lock().unwrap() = Some(o); }); }
        let Some(o) = ACHOU.lock().unwrap().take() else { return };
        if o.len() == self.l.len() && o.iter().zip(&self.l).all(|(a, b)| b.lnk.as_os_str() == a.lnk.as_str()) { return; }
        self.l = o.into_iter().map(|a| Prog { busca: sem_acento(&a.nome), nome: a.nome, lnk: a.lnk.into(), png: None, pedido: false, m: Fis::nova(0.0, 420.0, 34.0), tq: Toque::novo(0.86) }).collect();
        if self.f.vis { self.filtrar(); }
    }
    pub fn refazer(&mut self) { LEVA.fetch_add(1, std::sync::atomic::Ordering::Relaxed); for p in &mut self.l { p.png = None; p.pedido = false; } self.f.suja = true; }
    /// Nome, nome sem acento e atalho de cada um, para a busca.
    pub fn nomes(&self) -> Vec<(String, String, String)> { self.l.iter().map(|p| (p.nome.clone(), p.busca.clone(), p.lnk.to_string_lossy().into_owned())).collect() }
    pub fn pngs(&self) -> Vec<Option<PathBuf>> { self.l.iter().map(|p| p.png.clone()).collect() }
    pub fn procurar(&mut self) { if self.lido.is_some_and(|t| t.elapsed().as_secs() > 20) { self.lido = None; } self.listar(); }
    pub fn sumir(&mut self) { self.op.para(0.0); self.fd.mostrar(false); self.f.mostrar(false); self.fundo = None; self.bf = None; self.cartao = None; }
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
            let t = match f { None => "Procurando o desinstalador...".to_string(), Some(f) if f.loja => "É um app da Microsoft Store. Vou abrir a lista de apps do Windows, e lá você clica em Desinstalar.".into(), Some(f) if f.steam.is_some() => "É um jogo da Steam. Quem pergunta e remove é a própria Steam.".into(), Some(f) => match &f.des { Some(d) => format!("Vou abrir o desinstalador do próprio programa: {}. O Windows pode pedir permissão de administrador.", d.nome), None => "Este programa não tem desinstalador registrado. Vou abrir a lista do Windows. Se ele não estiver lá, basta apagar a pasta dele.".into() } };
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
/// Acoes de um programa dentro da busca.
pub fn menu_busca(c: &mut Casca, i: usize, x: i32, y: i32) {
    let (n, l) = (c.progs.l[i].nome.clone(), c.progs.l[i].lnk.to_string_lossy().to_string());
    let sai = |c: &mut Casca| c.bus.fechar();
    fn longe(f: impl FnOnce() + Send + 'static) { std::thread::spawn(move || { let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED) }; f(); }); }
    let (l1, l2, l3, l4, n2) = (l.clone(), l.clone(), l.clone(), l, n.clone());
    c.abrir_menu(x, y, false, vec![
        ("Abrir".into(), Some(Box::new(move |c: &mut Casca| { sai(c); crate::busca::usar(&l1); fora(l1); }))),
        ("Abrir a pasta dele".into(), Some(Box::new(move |c: &mut Casca| { sai(c); longe(move || { acoes::mostrar(std::path::Path::new(&appinfo::exe(&l2))); }); }))),
        ("Pesquisar na internet".into(), Some(Box::new(move |c: &mut Casca| { sai(c); longe(move || { appinfo::pesquisar(&n, &appinfo::exe(&l3)); }); }))),
        (String::new(), None),
        ("Desinstalar...".into(), Some(Box::new(move |c: &mut Casca| { sai(c); longe(move || { appinfo::desinstalar(&appinfo::ficha(&n2, &l4)); }); }))),
    ]);
}
fn menu(c: &mut Casca, i: usize) { let q = cursor(); menu_em(c, i, q.0, q.1) }
fn menu_em(c: &mut Casca, i: usize, mx: i32, my: i32) {
    #[cfg(feature = "teste")] if let Ok(t) = std::env::var("GC_CARTAO") { return abrir_cartao(c, i, t == "tirar"); }
    let (n, l) = (c.progs.l[i].nome.clone(), c.progs.l[i].lnk.to_string_lossy().to_string());
    let de = move |c: &Casca, l: &str| c.progs.l.iter().position(|x| x.lnk.to_string_lossy() == l);
    let (l1, l2, l3, l4) = (l.clone(), l.clone(), l.clone(), l);
    c.abrir_menu(mx, my, false, vec![
        ("Abrir".into(), Some(Box::new(move |c: &mut Casca| { sair(c); fora(l1); }))),
        (String::new(), None),
        ("Informações do app".into(), Some(Box::new(move |c: &mut Casca| if let Some(i) = de(c, &l2) { abrir_cartao(c, i, false); }))),
        ("Pesquisar na internet".into(), Some(Box::new(move |c: &mut Casca| { sair(c); std::thread::spawn(move || { let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED) }; appinfo::pesquisar(&n, &appinfo::exe(&l3)); }); }))),
        (String::new(), None),
        ("Desinstalar...".into(), Some(Box::new(move |c: &mut Casca| if let Some(i) = de(c, &l4) { abrir_cartao(c, i, true); }))),
    ]);
}
/// Fazer o icone de um programa pode levar dezenas de milissegundos: vai para uma linha so disso, com o proprio pincel.
type Pedido = (u32, PathBuf, String, bool, crate::barra::Cfg);
static PRONTOS: std::sync::Mutex<Vec<(u32, PathBuf, PathBuf)>> = std::sync::Mutex::new(vec![]);
static LEVA: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static FILA: std::sync::Mutex<Option<std::sync::mpsc::Sender<Pedido>>> = std::sync::Mutex::new(None);
fn carregar(c: &mut Casca, k: usize) {
    let p = &mut c.progs.l[k];
    if p.pedido { return; }
    p.pedido = true;
    let mut f = FILA.lock().unwrap();
    let t = f.get_or_insert_with(|| {
        let (t, r) = std::sync::mpsc::channel::<Pedido>();
        std::thread::spawn(move || {
            unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
            let Ok(mut u) = Ui::novo() else { return };
            let mut ti = crate::tiles::Tiles::default();
            while let Ok((v, l, n, segue, cfg)) = r.recv() {
                if v != LEVA.load(std::sync::atomic::Ordering::Relaxed) { continue; }
                let s = l.to_string_lossy().to_string();
                let e = appinfo::exe(&s);
                let p = ti.icone(&mut u, &cfg, &e, &n, &s, if segue { None } else { Some("iOS") });
                PRONTOS.lock().unwrap().push((v, l, p));
            }
        });
        t
    });
    let cfg = crate::barra::Cfg { v: c.cfg.v.clone(), em: c.cfg.em.clone() };
    let _ = t.send((LEVA.load(std::sync::atomic::Ordering::Relaxed), p.lnk.clone(), p.nome.clone(), c.cfg.b("prog_segue", false) || crate::tiles::em_uso(&c.cfg).starts_with('#'), cfg));
}
/// Recolhe os que ficaram prontos.
fn colher(c: &mut Casca) -> bool {
    let v = std::mem::take(&mut *PRONTOS.lock().unwrap());
    let g = LEVA.load(std::sync::atomic::Ordering::Relaxed);
    let mut m = false;
    for (q, l, p) in v { if q == g { if let Some(x) = c.progs.l.iter_mut().find(|x| x.lnk == l) { x.png = Some(p); m = true; } } }
    m
}
/// Para a busca: pede os icones que faltam e diz se chegou algum.
pub fn chegou(c: &mut Casca, ks: &[usize]) -> bool { let n = c.progs.l.len(); c.progs.listar(); for k in ks { if c.progs.l.get(*k).is_some_and(|p| p.png.is_none()) { carregar(c, *k); } } colher(c) | (n != c.progs.l.len()) }
/// Carrega um icone por vez antes da primeira abertura.
pub fn preparar(c: &mut Casca) { if c.progs.f.vis || c.bus.f.vis { return; } c.progs.listar(); colher(c); if let Some(k) = c.progs.l.iter().position(|p| p.png.is_none() && !p.pedido) { carregar(c, k); } else { for k in 0..c.progs.l.len() { if let Some(p) = &c.progs.l[k].png { if c.ui.adiantar(&p.to_string_lossy()) { break; } } } } }
/// Aberto agora, ou fechado neste instante pelo proprio clique no botao (ele tira o foco daqui antes de avisar).
pub fn aberto(c: &Casca) -> bool { let ja = |t: Option<Instant>| t.is_some_and(|t| t.elapsed().as_millis() < 350); c.progs.f.vis && c.progs.op.alvo > 0.5 || ja(c.progs.perdeu) || c.cfg.s("prog_forma", "tela") == "lista" && (crate::busca::aberta(c) || ja(crate::busca::perdeu(c))) }
pub fn fechar(c: &mut Casca) { c.progs.op.alvo = 0.0; c.progs.f.suja = true; c.bus.fechar(); }
pub fn alternar(c: &mut Casca) {
    if c.progs.perdeu.take().is_some_and(|t| t.elapsed().as_millis() < 350) { return; }
    if c.cfg.s("prog_forma", "tela") == "lista" { return crate::busca::alternar(c); }
    if c.progs.f.vis && c.progs.op.alvo > 0.5 { c.progs.op.alvo = 0.0; c.progs.f.suja = true; return; }
    if c.bus.f.vis { c.bus.sumir(); }
    let t = win::principal();
    let vidro = c.cfg.b("vidro", true) && !solido();
    let p = &mut c.progs;
    let e = p.f.esc();
    p.procurar();
    p.tela = ((t.right - t.left) as f32 / e, (t.bottom - t.top) as f32 / e);
    let g = forma(&c.cfg, p.tela.0, p.tela.1);
    p.lug = g.janela();
    let q = p.lug;
    // so a foto do pedaco que vai aparecer embacado
    let fq = if g.cheia() { t } else { let v = |a: f32| (a * e) as i32; windows::Win32::Foundation::RECT { left: t.left + v(q.x), top: t.top + v(q.y), right: t.left + v(q.x + q.w), bottom: t.top + v(q.y + q.h) } };
    p.fundo = if vidro { win::foto(fq).map(|f| f.embacar(10)) } else { None };
    p.bf = None;
    p.cartao = None;
    p.busca.clear(); p.rol.para(0.0); p.filtrar();
    p.por_lugar();
    p.op.para(0.0); p.op.alvo = 1.0; p.f.op = 0.0; p.abriu = Instant::now(); p.insiste = 6; p.mexeu = true;
    if g.cheia() {
        p.fd.por(t.left, t.top, t.right - t.left, t.bottom - t.top);
        p.fd.op = 0.0;
        let cor = crate::visual::hex(&c.cfg.s("prog_cor", "")).or(estilo().painel).unwrap_or(0x0e0e12);
        let vd = if solido() { Some(1.0) } else { c.cfg.g("prog_opac").and_then(|v| v.as_f64()).map(|v| v as f32) };
        let foto = p.fundo.take();
        p.fd.mostrar(true);
        p.fd.pintar(&mut c.ui, 0.016, |u, w, h| {
            u.fixo = true;
            let b = foto.as_ref().and_then(|f| u.de_pontos(&f.px, f.w, f.h));
            if let Some(b) = &b { u.bmp2(b, r(0.0, 0.0, w, h), None, 1.0); }
            u.ret(r(0.0, 0.0, w, h), 0.0, Cor(cor, vd.unwrap_or(if b.is_some() { 0.51 } else { 1.0 }).max(0.01)));
            u.fixo = false;
        });
        win::no_topo(p.fd.h);
    } else { p.fd.mostrar(false); }
    p.f.mostrar(true);
    win::no_topo(p.f.h);
    p.f.mouse = p.f.cursor();
    p.foco = Some(Instant::now());
    quadro(c);
    win::focar(c.progs.f.h);
}
/// Clique, roda ou tecla fora dos itens, na tela cheia.
pub fn no_fundo(c: &mut Casca, e: Ent) {
    if c.menu.is_some() { return; }
    match e { Ent::Sobe(Bt::E) => { if c.progs.cartao.is_none() { c.progs.op.alvo = 0.0; } c.progs.f.suja = true; } Ent::Sobe(Bt::D) => menu_formas(c), Ent::Roda(_) => entrada(c, e, (-1.0, -1.0)), _ => {} }
}
impl Programas {
    /// Com o cartao aberto a janela cobre a tela toda; sem ele, so o pedaco dos itens.
    fn por_lugar(&mut self) {
        let q = if self.cartao.is_some() { r(0.0, 0.0, self.tela.0, self.tela.1) } else { self.lug };
        let (t, e) = (win::principal(), self.f.esc());
        self.f.por(t.left + (q.x * e) as i32, t.top + (q.y * e) as i32, (q.w * e) as i32, (q.h * e) as i32);
    }
    fn org(&self) -> (f32, f32) { if self.cartao.is_some() { (0.0, 0.0) } else { let e = self.f.esc(); ((self.lug.x * e).trunc() / e, (self.lug.y * e).trunc() / e) } }
}
pub const FORMAS: &[(&str, &str)] = &[("tela", "Tela cheia"), ("esquerda", "Lateral esquerda"), ("direita", "Lateral direita"), ("menu", "Menu no dock"), ("janela", "Janela no meio"), ("lista", "Busca rápida")];
/// Medidas do formato escolhido: painel, campo de busca, area dos itens, tamanho de cada um e quantos por linha.
struct Forma { t: &'static str, q: R, busca: R, area: R, cw: f32, ch: f32, n: usize, ico: f32, linha: bool, pag: usize, passo: f32, pe: f32 }
pub const GRADES: &[(&str, &str)] = &[("auto", "Auto"), ("3x3", "3x3"), ("4x3", "4x3"), ("4x4", "4x4"), ("5x4", "5x4"), ("6x4", "6x4"), ("7x5", "7x5"), ("8x5", "8x5")];
fn forma(c: &crate::barra::Cfg, w: f32, h: f32) -> Forma {
    let s = c.s("prog_forma", "tela");
    let t = FORMAS.iter().find(|f| f.0 == s).map_or("tela", |f| f.0);
    let ico = c.n("prog_tam", 60).clamp(32, 96) as f32;
    let (vao, nomes) = (c.n("prog_vao", 100).clamp(70, 160) as f32 / 100.0, if c.b("prog_nomes", true) { 26.0 } else { 0.0 });
    let (cw, ch) = (ico + 74.0 * vao, ico + 36.0 * vao + nomes);
    let topo = if c.b("mostra_barra", true) { crate::topo::alt() + crate::topo::folga() } else { 0.0 } + if c.b("mostra_dock", true) && c.s("dock_lado", "baixo") == "cima" && c.s("dock_esconder", "inteligente") != "sempre" { c.n("dock_tam", 44) as f32 + 26.0 + c.n("dock_baixo", 7) as f32 } else { 0.0 };
    let chao = if c.b("mostra_dock", true) && c.s("dock_lado", "baixo") == "baixo" && c.s("dock_esconder", "inteligente") != "sempre" { c.n("dock_tam", 44) as f32 + 26.0 + c.n("dock_baixo", 7) as f32 } else { 8.0 };
    let col = c.n("prog_colunas", 0) as usize;
    let lado = c.s("prog_passa", "lado") == "lado";
    let gr = c.s("prog_grade", "auto").split_once('x').and_then(|(a, b)| Some((a.parse::<usize>().ok()?.clamp(2, 12), b.parse::<usize>().ok()?.clamp(2, 8)))).filter(|_| lado);
    let caixa = |t: &'static str, q: R, linha: bool, pe: f32| {
        let area = r(q.x + 12.0, q.y + 68.0, q.w - 24.0, q.h - 76.0 - pe);
        let i = if linha { 34.0 } else { ico.min(56.0) };
        let n = if linha { 1 } else { ((area.w / (i + 40.0 * vao)) as usize).max(2) };
        let ch = if linha { 50.0 } else { i + 24.0 * vao + nomes };
        let busca = r(q.x + 16.0, q.y + 16.0, q.w - 32.0 - 44.0, 40.0);
        if lado { // paginas: cabe um numero certo de linhas, com os pontinhos embaixo
            let area = r(area.x, area.y, area.w, area.h - 20.0);
            let (n, l) = if linha { (1, ((area.h / ch) as usize).max(1)) } else { gr.unwrap_or((n, ((area.h / ch) as usize).max(1))) };
            let (cw, ch) = (area.w / n as f32, area.h / l as f32);
            return Forma { t, q, busca, area, cw, ch, n, ico: if linha { i } else { (cw - 14.0).min(ch - nomes - 14.0).clamp(20.0, (ico * 1.3).max(i)).min(cw * 0.62) }, linha, pag: n * l, passo: area.w, pe };
        }
        Forma { t, q, busca, area, cw: area.w / n as f32, ch, n, ico: i, linha, pag: 0, passo: 1.0, pe }
    };
    let larg = c.n("prog_larg", 400).clamp(300, 700) as f32;
    match t {
        "esquerda" | "direita" => { let y = topo + 8.0; let d = if c.b("mostra_dock", true) && c.s("dock_lado", "baixo") == t { c.n("dock_tam", 44) as f32 + 34.0 } else { 8.0 }; caixa(t, r(if t == "esquerda" { d } else { w - larg - d }, y, larg, h - y - 8.0), c.b("prog_linhas", true), 50.0) }
        "menu" => { let (l, a) = ((larg + 240.0).min(w - 40.0), (h * 0.62).min(h - topo - chao - 20.0)); caixa(t, r((w - l) / 2.0, h - chao - a - 6.0, l, a), false, 50.0) }
        "janela" => { let (l, a) = ((w * 0.52).clamp(600.0, 980.0), (h * 0.66).max(440.0)); caixa(t, r((w - l) / 2.0, (h - a) / 2.0, l, a), false, 0.0) }
        "lista" => { let (l, a) = (680.0f32.min(w - 40.0), 480.0f32.min(h - 120.0)); caixa(t, r((w - l) / 2.0, (h - a) * 0.38, l, a), true, 0.0) }
        _ => {
            let mut n = if col > 0 { col.clamp(3, 14) } else { (((w - 160.0) / cw) as usize).clamp(4, 9) };
            n = n.min((w / cw) as usize).max(3);
            let x = (w - n as f32 * cw) / 2.0;
            let y = topo + 114.0;
            let busca = r(w / 2.0 - 160.0, topo + 58.0, 320.0, 38.0);
            if lado {
                let alt = h - y - chao - 46.0;
                let (n, l) = gr.unwrap_or((n, ((alt / ch) as usize).max(1)));
                let (cw, ch) = if gr.is_some() { let k = ((w * 0.86) / n as f32 / cw).min(alt / l as f32 / ch).min(1.9); (cw * k, ch * k) } else { (cw, ch) };
                let i = if gr.is_some() { (ch - nomes - 20.0).min(cw * 0.6).clamp(24.0, ico * 1.9) } else { ico };
                let (aw, ah) = (n as f32 * cw, l as f32 * ch);
                return Forma { t, q: r(0.0, 0.0, w, h), busca, area: r((w - aw) / 2.0, y + ((alt - ah) / 2.0).max(0.0), aw, ah), cw, ch, n, ico: i, linha: false, pag: n * l, passo: w, pe: 0.0 };
            }
            Forma { t, q: r(0.0, 0.0, w, h), busca, area: r(x, y, n as f32 * cw, h - y), cw, ch, n, ico, linha: false, pag: 0, passo: 1.0, pe: 0.0 }
        }
    }
}
/// A forma com as medidas contadas a partir do canto da janela, e nao da tela.
fn forma_em(c: &Casca) -> Forma { let p = &c.progs; let mut g = forma(&c.cfg, p.tela.0, p.tela.1); let o = p.org(); for q in [&mut g.q, &mut g.busca, &mut g.area] { q.x -= o.0; q.y -= o.1; } g }
impl Forma {
    /// Pedaco da tela que precisa ser redesenhado enquanto ela esta aberta.
    fn janela(&self) -> R {
        let (w, h) = (self.q.x + self.q.w, self.q.y + self.q.h);
        if self.cheia() { let (x, d) = ((self.area.x - 84.0).max(0.0), (self.area.x + self.area.w + 84.0).min(w)); let y = self.busca.y - 8.0; return r(x, y, d - x, if self.pag > 0 { self.area.h + self.area.y - y + 40.0 } else { h - y }); }
        let q = self.q.dentro(-20.0); let (x, y) = (q.x.max(0.0), q.y.max(0.0)); r(x, y, q.x + q.w - x, q.y + q.h - y)
    }
    fn cheia(&self) -> bool { self.t == "tela" }
    fn cel(&self, k: usize, rol: f32) -> R {
        if self.pag > 0 { let (p, k) = (k / self.pag, k % self.pag); return r(self.area.x + (k % self.n) as f32 * self.cw + p as f32 * self.passo - rol, self.area.y + (k / self.n) as f32 * self.ch, self.cw, self.ch).dentro(if self.linha { 1.5 } else { 4.0 }); }
        r(self.area.x + (k % self.n) as f32 * self.cw, self.area.y + 6.0 + (k / self.n) as f32 * self.ch - rol, self.cw, self.ch).dentro(if self.linha { 1.5 } else { 4.0 })
    }
    fn max(&self, n: usize) -> f32 { if self.pag > 0 { (n.div_ceil(self.pag).max(1) - 1) as f32 * self.passo } else { (n.div_ceil(self.n) as f32 * self.ch + if self.cheia() { 46.0 } else { 14.0 } - self.area.h).max(0.0) } }
    /// Setas dos lados, quando ha outra pagina.
    fn setas(&self) -> [R; 2] { let y = self.area.y + self.area.h / 2.0 - 22.0; if self.cheia() { [r((self.area.x - 74.0).max(self.q.x + 14.0), y, 44.0, 44.0), r((self.area.x + self.area.w + 30.0).min(self.q.x + self.q.w - 58.0), y, 44.0, 44.0)] } else { let y = self.area.y + self.area.h - 2.0; [r(self.area.x, y, 26.0, 20.0), r(self.area.x + self.area.w - 26.0, y, 26.0, 20.0)] } }
    /// Bolinhas das paginas: lugar do meio delas e qual esta debaixo do mouse.
    fn meio(&self) -> (f32, f32) { (self.area.x + self.area.w / 2.0, self.area.y + self.area.h + if self.cheia() { 22.0 } else { 9.0 }) }
    fn bolinha(&self, p: (f32, f32), n: usize) -> Option<usize> { let n = n.div_ceil(self.pag.max(1)); if n < 2 || (p.1 - self.meio().1).abs() > 11.0 { return None; } let k = ((p.0 - self.meio().0) / 16.0 + (n as f32 - 1.0) / 2.0).round(); (k >= 0.0 && k < n as f32).then_some(k as usize) }
    fn trocar(&self) -> R { r(self.busca.x + self.busca.w + 8.0, self.busca.y, self.busca.h, self.busca.h) }
    fn pes(&self) -> Vec<(R, char, &'static str, &'static str)> { if self.pe <= 0.0 { return vec![]; } let y = self.q.y + self.q.h - 46.0; let d = self.q.x + self.q.w; vec![(r(self.q.x + 14.0, y, 104.0, 34.0), ic::L_AJUSTES, "Ajustes", "aj_programas"), (r(d - 88.0, y, 34.0, 34.0), ic::L_CADEADO, "", "bloquear"), (r(d - 48.0, y, 34.0, 34.0), ic::L_ENERGIA, "", "energia")] }
}
/// Escolher o formato ali mesmo.
fn menu_formas(c: &mut Casca) {
    let at = c.cfg.s("prog_forma", "tela");
    let mut q = windows::Win32::Foundation::POINT::default();
    unsafe { let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut q); }
    let l = FORMAS.iter().map(|(id, n)| { let id = *id; ((if at == id { format!("{n}  •") } else { n.to_string() }), Some(Box::new(move |c: &mut Casca| { c.gravar(&[("prog_forma", serde_json::json!(id))]); c.progs.op.para(0.0); alternar(c); }) as Acao)) }).collect();
    c.abrir_menu(q.x, q.y, false, l);
}
/// Abre no proximo formato (atalho de teclado).
pub fn outra_forma(c: &mut Casca) { let at = c.cfg.s("prog_forma", "tela"); let k = FORMAS.iter().position(|f| f.0 == at).unwrap_or(0); c.gravar(&[("prog_forma", serde_json::json!(FORMAS[(k + 1) % FORMAS.len()].0))]); c.progs.op.para(0.0); c.progs.f.mostrar(false); alternar(c); }
pub fn quadro(c: &mut Casca) -> bool {
    if !c.progs.f.vis { return false; }
    // outro programa veio para a frente e ninguem avisou: sai do caminho
    if c.progs.op.alvo > 0.5 && c.progs.abriu.elapsed().as_millis() > 250 && c.menu.is_none() { let f = win::frente(); if win::tampa(f) {
        // o Windows as vezes nega o teclado na primeira: insiste, em vez de sumir sozinha
        if c.progs.insiste > 0 { c.progs.insiste -= 1; win::focar(c.progs.f.h); } else { c.progs.op.alvo = 0.0; c.progs.f.suja = true; c.progs.perdeu = Some(Instant::now()); }
    } else { c.progs.insiste = 0; } }
    if c.progs.op.alvo < 0.5 { c.progs.f.suja = true; } // fechando: anda ate sumir, aconteca o que acontecer
    c.progs.listar();
    let falta = if c.progs.op.v < 0.9 || c.progs.op.alvo < 0.5 { None } else { let g = forma_em(c); let p = &c.progs; p.vis.iter().enumerate().find(|(k, i)| { let q = g.cel(*k, p.rol.alvo); p.l[**i].png.is_none() && !p.l[**i].pedido && q.y < g.q.y + g.q.h && q.y + q.h > g.q.y && q.x < g.q.x + g.q.w && q.x + q.w > g.q.x }).map(|x| *x.1) };
    if let Some(k) = falta { carregar(c, k); }
    if colher(c) { c.progs.f.suja = true; c.progs.mexeu = true; }
    if let Some(k) = &mut c.progs.cartao { let mut a = FICHA.lock().unwrap(); if a.as_ref().is_some_and(|a| a.0 == k.vez) { k.f = a.take().map(|a| a.1); c.progs.f.suja = true; } }
    if !c.progs.f.suja { return falta.is_some(); }
    c.progs.por_lugar();
    let g = forma_em(c);
    let o = c.progs.org();
    let p = &mut c.progs;
    let dt = p.f.dt();
    if let Some(k) = &p.cartao { if k.ab.alvo < 0.5 && k.ab.v < 0.04 { p.cartao = None; p.mexeu = true; p.f.suja = true; return true; } }
    let antes = p.rol.v;
    let mut vivo = p.cartao.as_mut().is_some_and(|k| k.ab.passo(dt, 0.004) | (k.ab.alvo < 0.5)) | p.rol.passo(dt, 0.3) | falta.is_some();
    let tudo = p.mexeu || vivo || p.rol.v != antes || p.rol.v != p.rol_visto || p.cartao.is_some();
    vivo |= p.op.passo(dt, 0.004);
    if p.op.alvo < 0.5 && p.op.v < 0.03 { p.sumir(); p.f.suja = false; return true; }
    p.max = g.max(p.vis.len());
    p.rol.alvo = p.rol.alvo.clamp(0.0, p.max);
    let v = p.op.v.clamp(0.0, 1.0);
    let jeito = c.cfg.s("prog_anim", "auto");
    let zoom = jeito == "zoom" || jeito == "auto" && g.t == "janela";
    let (dx, dy) = match if jeito == "auto" { g.t } else if jeito == "subir" { "menu" } else { "" } { "esquerda" => (-(1.0 - v) * (g.q.w + 20.0), 0.0), "direita" => ((1.0 - v) * (g.q.w + 20.0), 0.0), "menu" => (0.0, (1.0 - v) * 60.0), "lista" => (0.0, (v - 1.0) * 22.0), _ => (0.0, 0.0) };
    let es_ = p.f.esc();
    let anda = ((dx * es_) as i32, (dy * es_) as i32); // a janela anda inteira; o desenho e o mesmo
    let busca = !p.busca.trim().is_empty();
    let mo = if p.cartao.is_some() { (-1.0, -1.0) } else { p.f.mouse };
    let mc = p.f.mouse;
    let dentro = if g.cheia() { mo.1 > g.area.y - 10.0 } else { g.area.tem(mo) };
    let mut parte: Option<R> = None;
    for (k, i) in p.vis.iter().enumerate() { let s = dentro && g.cel(k, p.rol.v).tem(mo); let x = &mut p.l[*i]; x.m.alvo = s as u8 as f32; let v0 = (x.m.v, x.tq.f.v); vivo |= x.m.passo(dt, 0.004) | x.tq.f.passo(dt, 0.002); if v0 != (x.m.v, x.tq.f.v) { let q = g.cel(k, p.rol.v); parte = Some(parte.map_or(q, |a| { let (x, y) = (a.x.min(q.x), a.y.min(q.y)); r(x, y, (a.x + a.w).max(q.x + q.w) - x, (a.y + a.h).max(q.y + q.h) - y) })); } }
    let quente = if g.trocar().tem(mo) { 1 } else if let Some(k) = g.setas().iter().position(|q| g.pag > 0 && q.tem(mo)) { 2 + k as u8 } else if let Some(k) = g.pes().iter().position(|b| b.0.tem(mo)) { 4 + k as u8 } else { 0 };
    let tudo = tudo || quente != p.quente || zoom && v < 0.999;
    p.quente = quente;
    p.rol_visto = p.rol.v;
    p.f.op = if matches!(g.t, "esquerda" | "direita") { (v * 2.0).min(1.0) } else { v };
    let sumindo = v < 1.0 || p.andou;
    if sumindo { p.andou = v < 1.0; if p.fd.vis { p.fd.op = v; p.fd.andar(0, 0); } p.f.andar(anda.0, anda.1); }
    // nada mudou dentro da janela: a mesma imagem serve
    if !tudo && parte.is_none() { p.f.suja = vivo; return vivo || sumindo; }
    let parte = if tudo { None } else { parte };
    let (foto_w, foto_h, tw, th) = (p.lug.w, p.lug.h, p.tela.0, p.tela.1);
    let foto_o = (p.lug.x - o.0, p.lug.y - o.1);
    let _ = (tw, th);
    let mut bf = p.bf.take();
    let fl: *mut Folha = &mut p.f;
    let p2 = &*p;
    let es = estilo();
    let cor = crate::visual::hex(&c.cfg.s("prog_cor", "")).or(es.painel);
    let vd = if solido() { Some(1.0) } else { c.cfg.g("prog_opac").and_then(|v| v.as_f64()).map(|v| v as f32) };
    let ac = acento();
    let tx = crate::visual::hex(&c.cfg.s("prog_texto", "")).unwrap_or(0xffffff);
    let (nomes, canto) = (c.cfg.b("prog_nomes", true), c.cfg.n("prog_canto", 100) as f32 / 100.0 * es.canto);
    let chegando = unsafe { &mut *fl }.pintar_parte(&mut c.ui, dt, parte, |u, w, h| {
        u.fixo = true;
        u.carga = 2; // poucos icones por quadro: a tela abre lisa e eles vao chegando
        if bf.is_none() { bf = p2.fundo.as_ref().and_then(|f| u.de_pontos(&f.px, f.w, f.h)); }
        let base = cor.unwrap_or(0x0e0e12);
        if g.cheia() {
            u.ret(r(0.0, 0.0, w, h), 0.0, Cor(1, 0.006)); // quase nada: so para o clique nao vazar para o fundo
        } else {
            if zoom { u.escala(w / 2.0, h / 2.0, 0.93 + 0.07 * v); }
            let z = (22.0 * canto).min(g.q.h / 2.0);
            for k in 0..9 { let k = k as f32 * 1.6; u.ret(r(g.q.x - k, g.q.y - k * 0.4, g.q.w + 2.0 * k, g.q.h + 1.6 * k), z + k, Cor(1, 0.022)); }
            if let Some(b) = &bf { let t = u.tinta_foto(b, r(foto_o.0, foto_o.1, foto_w, foto_h), 1.0); u.ret_com(g.q, z, t.as_ref()); }
            u.ret(g.q, z, Cor(base, vd.unwrap_or(if bf.is_some() { 0.62 } else { 0.98 })));
            u.borda(g.q, z, Cor(es.borda.unwrap_or(0xffffff), if es.borda.is_some() { 0.9 } else { 0.15 }), 1.0);
        }
        let q = g.busca;
        u.ret(q, 10.0, Cor(0xffffff, 0.1)); u.borda(q, 10.0, Cor(0xffffff, 0.16), 1.0);
        u.ico(q.x + 19.0, q.y + q.h / 2.0, 15.0, ic::LUPA_B, Cor(0xffffff, 0.6));
        let lt = q.w - 48.0;
        if p2.busca.is_empty() { u.txt(r(q.x + 36.0, q.y, lt, q.h), "Buscar programas", 14.0, 500, Cor(tx, 0.5), Al::E); } else { u.txt(r(q.x + 36.0, q.y, lt, q.h), &p2.busca, 14.0, 500, Cor(tx, 1.0), Al::E); }
        let l = u.larg(&p2.busca, 14.0, 500).min(lt);
        u.ret(r(q.x + 37.0 + l, q.y + q.h / 2.0 - 8.0, 1.5, 16.0), 0.0, Cor(0xffffff, 0.8));
        let tr = g.trocar();
        u.ret(tr, 10.0, Cor(0xffffff, if tr.tem(mo) { 0.18 } else { 0.1 })); u.ico(tr.x + tr.w / 2.0, tr.y + tr.h / 2.0, 16.0, ic::GRADE, Cor(0xffffff, 0.8));
        let corte = if g.pag > 0 && g.cheia() { r(0.0, g.area.y - 6.0, w, g.area.h + 12.0) } else if g.cheia() { r(0.0, g.area.y - 4.0, w, h - g.area.y + 4.0) } else { g.area };
        u.recortar(corte);
        for (k, i) in p2.vis.iter().enumerate() {
            let (a, x) = (g.cel(k, p2.rol.v), &p2.l[*i]);
            if a.y > corte.y + corte.h || a.y + a.h < corte.y || a.x > corte.x + corte.w || a.x + a.w < corte.x { continue; }
            if !zoom || x.tq.f.v < 0.999 { u.escala(a.x + a.w / 2.0, a.y + a.h / 2.0, x.tq.f.v); }
            let sel = busca || g.linha;
            let v0 = v;
            let v = x.m.v.max(if sel && k == p2.sel { 0.8 } else { 0.0 });
            if g.linha {
                if v > 0.01 { u.ret(a, 11.0 * canto.min(1.6), if k == p2.sel && x.m.v < 0.3 { Cor(ac, 0.28 * v) } else { Cor(0xffffff, 0.12 * v) }); }
                if let Some(p) = &x.png { u.foto(&p.to_string_lossy(), r(a.x + 9.0, a.y + (a.h - g.ico) / 2.0, g.ico, g.ico), 0.0); }
                u.txt(r(a.x + 54.0, a.y, a.w - 66.0, a.h), &x.nome, 13.5, 500, Cor(tx, 0.94), Al::E);
            } else {
                if v > 0.01 { u.ret(a, 16.0, Cor(0xffffff, 0.1 * v)); }
                let t = g.ico + 5.0 * x.m.v;
                let cy = a.y + 9.0 + g.ico / 2.0;
                let d = r(a.x + (a.w - t) / 2.0, cy - t / 2.0, t, t);
                if !x.png.as_ref().is_some_and(|p| u.foto(&p.to_string_lossy(), d, 0.0)) { u.ret(d.dentro(t * 0.06), t * 0.2, Cor(0xffffff, 0.07)); }
                if nomes { u.txt(r(a.x + 5.0, cy + g.ico / 2.0 + 6.0, a.w - 10.0, 20.0), &x.nome, 12.0, 500, Cor(tx, 0.92), Al::C); }
            }
            if zoom { u.escala(w / 2.0, h / 2.0, 0.93 + 0.07 * v0); } else { u.escala(0.0, 0.0, 1.0); }
        }
        u.soltar();
        if p2.vis.is_empty() { u.txt(r(g.area.x, g.area.y + 40.0, g.area.w, 40.0), "Nenhum programa com esse nome", 14.0, 500, Cor(0xffffff, 0.6), Al::C); }
        if g.pag > 0 {
            let n = p2.vis.len().div_ceil(g.pag);
            let at = p2.rol.v / g.passo;
            let (cx, cy) = g.meio();
            if n > 1 { for k in 0..n { let f = (1.0 - (at - k as f32).abs()).clamp(0.0, 1.0); u.ret(r(cx + (k as f32 - (n as f32 - 1.0) / 2.0) * 16.0 - 3.0 - 5.0 * f, cy - 3.0, 6.0 + 10.0 * f, 6.0), 3.0, Cor(tx, 0.3 + 0.65 * f)); } }
            for (k, q) in g.setas().into_iter().enumerate() { if k == 0 && at > 0.5 || k == 1 && at + 1.5 < n as f32 { let s = q.tem(mo); if g.cheia() || s { u.ret(q, q.h / 2.0, Cor(0xffffff, if s { 0.2 } else { 0.08 })); } u.divisa(q.x + q.w / 2.0, q.y + q.h / 2.0, if g.cheia() { 7.0 } else { 4.5 }, if k == 0 { 2 } else { 0 }, Cor(tx, if s { 1.0 } else { 0.7 })); } }
        }
        for (b, i, t, _) in g.pes() { let s = b.tem(mo); u.ret(b, 10.0, Cor(0xffffff, if s { 0.18 } else { 0.08 })); u.ico_c(b.x + 17.0, b.y + 17.0, 17.0, i, Cor(0xffffff, 0.9)); if !t.is_empty() { u.txt(r(b.x + 33.0, b.y, b.w - 38.0, b.h), t, 12.5, 600, Cor(0xffffff, 0.92), Al::E); } }
        u.escala(0.0, 0.0, 1.0);
        if let Some(k) = &p2.cartao { pintar_cartao(u, k, w, h, mc); }
        u.fixo = false;
    });
    p.bf = bf;
    vivo |= chegando;
    p.f.suja = vivo;
    p.mexeu = chegando;
    vivo
}
fn lancar(c: &mut Casca, k: usize) { let Some(i) = c.progs.vis.get(k).copied() else { return }; let l = c.progs.l[i].lnk.to_string_lossy().to_string(); c.progs.op.alvo = 0.0; c.progs.f.suja = true; crate::busca::usar(&l); fora(l); }
/// Abre numa linha separada: esperar o programa responder deixava a tela parada por cima dele.
pub fn fora(l: String) { std::thread::spawn(move || { unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); } acoes::abrir(&l, ""); }); }
pub fn entrada(c: &mut Casca, e: Ent, p: (f32, f32)) {
    if !matches!(e, Ent::Move | Ent::Sai) { c.progs.mexeu = true; }
    if let (Some(m), Ent::Sobe(_)) = (&c.menu, &e) { // o clique era do menu, mas a lista ficou com ele
        let mut q = windows::Win32::Foundation::POINT::default();
        unsafe { let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut q); }
        if q.x >= m.f.x && q.x < m.f.x + m.f.w && q.y >= m.f.y && q.y < m.f.y + m.f.a { return crate::paineis::entrada_menu(c, e, p); }
    }
    if c.menu.is_some() && !matches!(e, Ent::Move | Ent::Sai) { c.progs.ap = None; c.progs.engole = matches!(e, Ent::Baixa(_)); return; } // o clique so fecha o menu
    if std::mem::take(&mut c.progs.engole) && matches!(e, Ent::Sobe(_)) { return; }
    if c.progs.cartao.is_some() && !matches!(e, Ent::Perdeu) { return no_cartao(c, e, p); }
    let f = forma_em(c);
    let g = &mut c.progs;
    if g.op.alvo < 0.5 { return; }
    let k = (if f.cheia() { p.1 > f.area.y - 10.0 } else { f.area.tem(p) }).then(|| (0..g.vis.len()).find(|k| f.cel(*k, g.rol.v).tem(p))).flatten();
    if let Ent::Sobe(b) = e { if k.is_none() && g.ap.is_none() {
        if f.trocar().tem(p) || b == Bt::D && f.q.tem(p) { return menu_formas(c); }
        if let Some(b) = f.pes().into_iter().find(|b| b.0.tem(p)) { g.op.alvo = 0.0; g.f.suja = true; return c.fazer(b.3); }
    } }
    match e {
        Ent::Baixa(Bt::E) if f.pag > 0 && f.setas().iter().enumerate().any(|(k, q)| q.tem(p) && if k == 0 { g.rol.alvo > 1.0 } else { g.rol.alvo + 1.0 < g.max }) => { let d = if f.setas()[0].tem(p) { -1.0 } else { 1.0 }; g.rol.alvo = (((g.rol.alvo / f.passo).round() + d) * f.passo).clamp(0.0, g.max); g.engole = true; }
        // clicar numa bolinha vai direto para a pagina dela
        Ent::Baixa(Bt::E) if f.pag > 0 && f.bolinha(p, g.vis.len()).is_some() => { g.rol.alvo = (f.bolinha(p, g.vis.len()).unwrap() as f32 * f.passo).clamp(0.0, g.max); g.engole = true; }
        Ent::Baixa(Bt::E) => { g.ap = k; if let Some(k) = k { let i = g.vis[k]; g.l[i].tq.apertar(); } }
        Ent::Sobe(Bt::E) => { let a = g.ap.take(); if let Some(a) = a { let i = g.vis[a.min(g.vis.len() - 1)]; g.l[i].tq.soltar(); } if a.is_some() && a == k { lancar(c, k.unwrap()); } else if k.is_none() && !f.busca.tem(p) && (f.cheia() || !f.q.tem(p)) { g.op.alvo = 0.0; } }
        Ent::Sobe(Bt::D) => if let Some(k) = k { let i = g.vis[k]; menu(c, i); },
        Ent::Roda(d) => { g.rol.alvo = if f.pag > 0 { ((g.rol.alvo / f.passo).round() - d.signum()) * f.passo } else { g.rol.alvo - d * 110.0 }.clamp(0.0, g.max); }
        Ent::Letra(x) => { if x == '\u{8}' { g.busca.pop(); } else if x == '\u{16}' { if let Some(t) = crate::paginas::colado() { g.busca.push_str(t.lines().next().unwrap_or("")); } } else if !x.is_control() { g.busca.push(x); } else { return; } g.filtrar(); }
        Ent::Tecla(t) => { let n = f.n; let q = g.vis.len(); match t { 0x1b => g.op.alvo = 0.0, 0x0d => { let s = g.sel; lancar(c, s) } 0x25 => g.sel = g.sel.saturating_sub(1), 0x27 => g.sel = (g.sel + 1).min(q.saturating_sub(1)), 0x26 => g.sel = g.sel.saturating_sub(n), 0x28 => g.sel = (g.sel + n).min(q.saturating_sub(1)), _ => {} }
            if matches!(t, 0x25..=0x28) { let g = &mut c.progs; let k = g.sel; if f.pag > 0 { g.rol.alvo = (k / f.pag) as f32 * f.passo; } else { let y = (k / f.n) as f32 * f.ch; g.rol.alvo = g.rol.alvo.clamp((y + f.ch + 12.0 - f.area.h).max(0.0), y.max(0.0)); } g.f.suja = true; } }
        Ent::Perdeu if g.foco.is_some_and(|t| t.elapsed().as_millis() > 400) => { if g.op.alvo > 0.5 { g.perdeu = Some(Instant::now()); } g.op.alvo = 0.0; }
        _ => {}
    }
}
