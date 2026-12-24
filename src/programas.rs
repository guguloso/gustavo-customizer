//! Tela com todos os programas do menu Iniciar.
use crate::casca::*;
use crate::{acoes, ic, midia::sem_acento, ui::*, win::{self, Foto}};
use std::path::PathBuf;
use std::time::Instant;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow;

const LIXO: &[&str] = &["uninstall", "desinstalar", "manual", "readme", "documentation", "reference", "tutorial", "release notes", "faq", "website", "help", "sample ", "license", "online", "tools for", "module docs", "support center"];
const TECNICO: &[&str] = &["administrative tools", "ferramentas administrativas", "windows kits", "visual studio 20", "debuggable", "developer command", "developer powershell", "application verifier", "odbc", "iscsi", "install additional", "command prompt for"];
struct Prog { nome: String, busca: String, lnk: PathBuf, png: Option<PathBuf>, m: Fis, tq: Toque }
pub struct Programas { pub f: Folha, l: Vec<Prog>, lido: Option<Instant>, busca: String, vis: Vec<usize>, fundo: Option<Foto>, bf: Option<ID2D1Bitmap>, op: Fis, rol: Fis, max: f32, ap: Option<usize>, sel: usize, foco: Option<Instant> }
impl Programas {
    pub fn novo() -> Programas { Programas { f: Folha::nova("Programas", true), l: vec![], lido: None, busca: String::new(), vis: vec![], fundo: None, bf: None, op: Fis::nova(0.0, 480.0, 42.0), rol: Fis::nova(0.0, 260.0, 32.0), max: 0.0, ap: None, sel: 0, foco: None } }
    /// A pasta do menu Iniciar e lida numa linha separada: num disco ocupado isso segurava a barra inteira.
    fn listar(&mut self) {
        static ACHOU: std::sync::Mutex<Option<Vec<(String, PathBuf)>>> = std::sync::Mutex::new(None);
        if self.lido.is_none_or(|t| t.elapsed().as_secs() >= if self.l.is_empty() { 60 } else { 300 }) { self.lido = Some(Instant::now()); std::thread::spawn(|| { let o = procurar(); *ACHOU.lock().unwrap() = Some(o); }); }
        let Some(o) = ACHOU.lock().unwrap().take() else { return };
        if o.len() == self.l.len() && o.iter().zip(&self.l).all(|(a, b)| a.1 == b.lnk) { return; }
        self.l = o.into_iter().map(|(n, p)| Prog { busca: sem_acento(&n), nome: n, lnk: p, png: None, m: Fis::nova(0.0, 420.0, 34.0), tq: Toque::novo(0.86) }).collect();
        if self.f.vis { self.filtrar(); }
    }
    fn filtrar(&mut self) {
        let t = sem_acento(self.busca.trim());
        self.vis = (0..self.l.len()).filter(|k| self.l[*k].busca.contains(&t)).collect();
        self.vis.sort_by_key(|k| !self.l[*k].busca.starts_with(&t));
        self.sel = 0; self.rol.alvo = 0.0; self.f.suja = true;
    }
}
fn procurar() -> Vec<(String, PathBuf)> {
        fn andar(d: &std::path::Path, raiz: &std::path::Path, o: &mut Vec<(String, PathBuf)>, f: u32) {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() { if f < 6 { andar(&p, raiz, o, f + 1); } continue; }
                if !p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) { continue; }
                let n = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
                let (b, pa) = (n.to_lowercase(), d.strip_prefix(raiz).unwrap_or(d).to_string_lossy().to_lowercase());
                if LIXO.iter().any(|x| b.contains(x)) || TECNICO.iter().any(|x| b.contains(x) || pa.contains(x)) || o.iter().any(|x| x.0.to_lowercase() == b) { continue; }
                o.push((n, p));
            }
        }
        let mut o = vec![];
        for v in ["APPDATA", "PROGRAMDATA"] { let r = PathBuf::from(std::env::var(v).unwrap_or_default()).join(r"Microsoft\Windows\Start Menu\Programs"); andar(&r, &r, &mut o, 0); }
        o.sort_by_key(|x| x.0.to_lowercase());
        o
}
fn carregar(c: &mut Casca, k: usize) { let (n, l) = (c.progs.l[k].nome.clone(), c.progs.l[k].lnk.clone()); let e = win::alvo(&l).unwrap_or_default(); c.progs.l[k].png = Some(c.tiles.icone(&mut c.ui, &c.cfg, &e, &n, &l.to_string_lossy(), Some("iOS"))); }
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
    if !c.progs.f.suja { return false; }
    let p = &mut c.progs;
    let dt = p.f.dt();
    let mut vivo = p.op.passo(dt, 0.004) | p.rol.passo(dt, 0.3) | falta.is_some();
    if p.op.alvo < 0.5 && p.op.v < 0.03 { p.f.mostrar(false); p.fundo = None; p.bf = None; p.f.suja = false; return true; }
    let e = p.f.esc();
    let (w, h) = (p.f.w as f32 / e, p.f.a as f32 / e);
    p.max = (156.0 + p.vis.len().div_ceil(grade(w).0) as f32 * CH + 40.0 - h).max(0.0);
    p.rol.alvo = p.rol.alvo.clamp(0.0, p.max);
    let busca = !p.busca.trim().is_empty();
    let mo = p.f.mouse;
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
        u.fixo = false;
    });
    p.bf = bf;
    p.f.suja = vivo;
    vivo
}
fn lancar(c: &mut Casca, k: usize) { let Some(i) = c.progs.vis.get(k).copied() else { return }; let l = c.progs.l[i].lnk.to_string_lossy().to_string(); c.em(100, move |c| { c.progs.op.alvo = 0.0; c.progs.f.suja = true; acoes::abrir(&l, ""); }); }
pub fn entrada(c: &mut Casca, e: Ent, p: (f32, f32)) {
    let w = c.progs.f.w as f32 / c.progs.f.esc();
    let g = &mut c.progs;
    if g.op.alvo < 0.5 { return; }
    let k = (p.1 > 146.0).then(|| (0..g.vis.len()).find(|k| cel(w, *k, g.rol.v).tem(p))).flatten();
    match e {
        Ent::Baixa(Bt::E) => { g.ap = k; if let Some(k) = k { let i = g.vis[k]; g.l[i].tq.apertar(); } }
        Ent::Sobe(Bt::E) => { let a = g.ap.take(); if let Some(a) = a { let i = g.vis[a.min(g.vis.len() - 1)]; g.l[i].tq.soltar(); } if a.is_some() && a == k { lancar(c, k.unwrap()); } else if k.is_none() && !r(w / 2.0 - 160.0, 90.0, 320.0, 38.0).tem(p) { g.op.alvo = 0.0; } }
        Ent::Roda(d) => { g.rol.alvo = (g.rol.alvo - d * 110.0).clamp(0.0, g.max); }
        Ent::Letra(x) => { if x == '\u{8}' { g.busca.pop(); } else if x == '\u{16}' { if let Some(t) = crate::paginas::colado() { g.busca.push_str(t.lines().next().unwrap_or("")); } } else if !x.is_control() { g.busca.push(x); } else { return; } g.filtrar(); }
        Ent::Tecla(t) => { let n = grade(w).0; let q = g.vis.len(); match t { 0x1b => g.op.alvo = 0.0, 0x0d => { let s = g.sel; lancar(c, s) } 0x25 => g.sel = g.sel.saturating_sub(1), 0x27 => g.sel = (g.sel + 1).min(q.saturating_sub(1)), 0x26 => g.sel = g.sel.saturating_sub(n), 0x28 => g.sel = (g.sel + n).min(q.saturating_sub(1)), _ => {} } }
        Ent::Perdeu if g.foco.is_some_and(|t| t.elapsed().as_millis() > 400) => g.op.alvo = 0.0,
        _ => {}
    }
}
