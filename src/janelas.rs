//! Animacoes das janelas com o conteudo de verdade (abrir, fechar, minimizar e restaurar) e transparencia.
//! Tudo em linhas proprias: a barra pode estar ocupada que a animacao nao engasga. As fotos ficam so na memoria.
use crate::win::{self, Foto};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{mpsc::{channel, Sender}, Arc, Condvar, LazyLock, Mutex};
use std::time::{Duration, Instant};
use windows::core::{w, BOOL};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Dwm::DwmFlush, Gdi::*};
use windows::Win32::System::{LibraryLoader::GetModuleHandleW, Threading::*};
use windows::Win32::UI::{Accessibility::*, WindowsAndMessaging::*};

fn hw(h: isize) -> HWND { HWND(h as *mut _) }
pub fn suave(t: f32) -> f32 { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
fn larg(r: &RECT) -> i32 { r.right - r.left }
fn alt(r: &RECT) -> i32 { r.bottom - r.top }

/// Ajustes que valem agora, gravados pela barra.
#[derive(Clone)] pub struct Aj { pub anim: bool, pub genio: bool, pub transp: bool, pub forca: i64 }
pub static AJ: Mutex<Aj> = Mutex::new(Aj { anim: false, genio: true, transp: false, forca: 88 });
pub static PAUSA: AtomicBool = AtomicBool::new(false);
static VIVO: AtomicBool = AtomicBool::new(true);
fn aj() -> Aj { AJ.lock().unwrap().clone() }
fn ligada() -> bool { aj().anim && !PAUSA.load(Relaxed) }

/// Onde fica o icone de cada programa no dock: (janelas, programa, nome, lugar na tela).
#[derive(Default)] pub struct Lugares { pub l: Vec<(Vec<isize>, String, String, RECT)>, pub meio: RECT }
pub static LUGARES: LazyLock<Mutex<Lugares>> = LazyLock::new(Default::default);
fn lugar(h: isize) -> RECT {
    let e = win::exe(hw(h));
    let l = LUGARES.lock().unwrap();
    l.l.iter().find(|x| x.0.contains(&h)).or_else(|| l.l.iter().find(|x| crate::dock::casa(&x.1, &x.2, &e))).map_or(l.meio, |x| x.3)
}

// palco: a janela transparente por onde a foto viaja ----------------------------
#[derive(Clone, Copy, PartialEq)] enum Modo { Genio, GenioVolta, Escala, EscalaVolta, Fechar }
struct Peca { m: Modo, f: Foto, jan: RECT, ico: RECT, ms: f32, fim: Option<Box<dyn FnOnce() + Send>> }
struct Palco { tx: Sender<Peca>, ocupado: Arc<AtomicBool> }
static PALCOS: LazyLock<Vec<Palco>> = LazyLock::new(|| (0..3).map(|_| {
    let (tx, rx) = channel::<Peca>();
    let ocupado = Arc::new(AtomicBool::new(false));
    let o = ocupado.clone();
    std::thread::spawn(move || unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        extern "system" fn p(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe { DefWindowProcW(h, m, w, l) } }
        let i = GetModuleHandleW(None).unwrap();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(p), hInstance: i.into(), lpszClassName: w!("VisualCleanPalco"), ..Default::default() });
        let Ok(h) = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("VisualCleanPalco"), w!(""), WS_POPUP, 0, 0, 8, 8, None, None, Some(i.into()), None) else { return };
        let mut im = crate::clipe::Imagem::nova();
        while let Ok(p) = rx.recv() { tocar(h, &mut im, p); o.store(false, Relaxed); }
    });
    Palco { tx, ocupado }
}).collect());
fn encenar(p: Peca) -> bool { for x in PALCOS.iter() { if !x.ocupado.swap(true, Relaxed) { return x.tx.send(p).is_ok(); } } false }
fn serve(r: &RECT) -> bool { let t = win::principal(); larg(r) > 200 && alt(r) > 120 && r.left < t.right && r.right > t.left && r.top < t.bottom && r.bottom > t.top }

unsafe fn tocar(h: HWND, im: &mut crate::clipe::Imagem, mut p: Peca) {
    let area = if p.m == Modo::Fechar { p.jan } else { RECT { left: p.jan.left.min(p.ico.left) - 4, top: p.jan.top.min(p.ico.top), right: p.jan.right.max(p.ico.right) + 4, bottom: p.jan.bottom.max(p.ico.bottom) + 4 } };
    let (w, a) = (larg(&area), alt(&area));
    if w <= 0 || a <= 0 || w > 16000 || a > 16000 { if let Some(f) = p.fim { f(); } return; }
    im.medir(w, a);
    if im.px.is_null() || (im.w, im.h) != (w, a) || p.f.px.len() < (p.f.w * p.f.h * 4) as usize { if let Some(f) = p.fim { f(); } return; } // sem memoria para a imagem
    let d = std::slice::from_raw_parts_mut(im.px as *mut u32, (w * a) as usize);
    let s: &[u32] = std::slice::from_raw_parts(p.f.px.as_ptr() as *const u32, (p.f.w * p.f.h) as usize);
    let volta = matches!(p.m, Modo::GenioVolta | Modo::EscalaVolta);
    let mut suja = (0, a); // linhas usadas no quadro anterior
    let t0 = Instant::now();
    let mut vis = false;
    loop {
        let t = (t0.elapsed().as_secs_f32() * 1000.0 / p.ms).min(1.0);
        let (de, ate) = (suja.0.clamp(0, a), suja.1.clamp(0, a)); // a janela pode acabar fora da area
        if ate > de { d[(de * w) as usize..(ate * w) as usize].fill(0); }
        let op;
        let q = if volta { 1.0 - t } else { t };
        let rel = |r: &RECT| ((r.left - area.left) as f32, (r.top - area.top) as f32, larg(r) as f32, alt(r) as f32);
        let (j, i) = (rel(&p.jan), rel(&p.ico));
        match p.m {
            Modo::Fechar | Modo::Escala | Modo::EscalaVolta => {
                let (x, y, l, z);
                if p.m == Modo::Fechar { let e = 1.0 - (1.0 - t).powi(3); let k = 1.0 - 0.08 * e; (l, z) = (j.2 * k, j.3 * k); (x, y) = (j.0 + (j.2 - l) / 2.0, j.1 + (j.3 - z) / 2.0); op = 1.0 - e; }
                else { let e = suave(q).powf(0.9); let m = |a: f32, b: f32| a + (b - a) * e; (x, y, l, z) = (m(j.0, i.0), m(j.1, i.1), m(j.2, i.2), m(j.3, i.3)); op = 1.0 - ((q - 0.7) / 0.3).max(0.0).powi(2); }
                suja = (((y as i32).max(0)).min(a), ((y + z).ceil() as i32 + 1).clamp(0, a));
                for k in suja.0..suja.1 { let v = (k as f32 + 0.5 - y) / z; if (0.0..1.0).contains(&v) { linha(d, w, k, s, &p.f, v, x, l); } }
            }
            _ => {
                // primeiro a base se estica e afina ate o icone; depois tudo escorre por esse funil
                let (af, es) = (suave(q / 0.45), suave((q - 0.22) / 0.78).powf(1.15));
                let (y0, fundo) = (j.1, i.1 + i.3 * 0.75);
                let topo = y0 + (fundo - y0) * es;
                let base = j.1 + j.3 + (fundo - j.1 - j.3) * af;
                let curso = (i.1 - y0).max(1.0);
                op = 1.0 - ((q - 0.86) / 0.14).max(0.0);
                suja = ((topo as i32).clamp(0, a), (base.ceil() as i32).clamp(0, a));
                let z = (base - topo).max(1.0);
                for k in suja.0..suja.1 {
                    let y = k as f32 + 0.5;
                    let c = suave((y - y0) / curso) * af;
                    let x = j.0 + (i.0 + i.2 * 0.1 - j.0) * c;
                    linha(d, w, k, s, &p.f, ((y - topo) / z).clamp(0.0, 0.9999), x, j.2 + (i.2 * 0.8 - j.2) * c);
                }
            }
        }
        let _ = UpdateLayeredWindow(h, None, Some(&POINT { x: area.left, y: area.top }), Some(&SIZE { cx: w, cy: a }), Some(im.dc), Some(&POINT::default()), COLORREF(0), Some(&BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: (op.clamp(0.0, 1.0) * 255.0) as u8, AlphaFormat: 1 }), ULW_ALPHA);
        if !vis { vis = true; let _ = ShowWindow(h, SW_SHOWNOACTIVATE); win::no_topo(h); }
        let mut m = MSG::default();
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); }
        if t >= 1.0 { break; }
        let q = Instant::now();
        let _ = DwmFlush();
        if q.elapsed().as_millis() < 2 { std::thread::sleep(Duration::from_millis(7)); }
    }
    if let Some(f) = p.fim.take() { f(); }
    if volta { std::thread::sleep(Duration::from_millis(70)); } // a janela real ja esta por baixo
    let _ = ShowWindow(h, SW_HIDE);
}
/// Uma linha da foto, esticada para comecar em `x` com `l` de largura, com as bordas suaves.
#[inline]
fn linha(d: &mut [u32], w: i32, y: i32, s: &[u32], f: &Foto, v: f32, x: f32, l: f32) {
    if l < 1.0 { return; }
    let o = ((v * f.h as f32) as i32).clamp(0, f.h - 1) * f.w;
    let (a, b) = ((x.floor() as i32).max(0), ((x + l).ceil() as i32).min(w));
    if a >= b { return; }
    let passo = ((f.w as f32 / l) * 65536.0) as i64;
    let mut u = (((a as f32 + 0.5 - x) * f.w as f32 / l) * 65536.0) as i64;
    let fim = ((f.w as i64) << 16) - 1;
    let lin = &s[o as usize..(o + f.w) as usize];
    let des = &mut d[(y * w + a) as usize..(y * w + b) as usize];
    let menor = passo > 98304; // encolhendo: media de dois pontos para nao serrilhar
    for p in des.iter_mut() {
        let k = (u.clamp(0, fim) >> 16) as usize;
        let c = lin[k];
        *p = if menor { let e = lin[((u + passo / 2).clamp(0, fim) >> 16) as usize]; ((c & 0xfefefe) >> 1) + ((e & 0xfefefe) >> 1) } else { c } | 0xff000000;
        u += passo;
    }
    let esb = |p: &mut u32, k: f32| { let k = (k.clamp(0.0, 1.0) * 256.0) as u32; let c = *p; *p = ((c & 0xff00ff) * k >> 8 & 0xff00ff) | ((c >> 8 & 0xff00ff) * k & 0xff00ff00); };
    if x > 0.0 { esb(&mut des[0], a as f32 + 1.0 - x); }
    if x + l < w as f32 { let n = des.len() - 1; esb(&mut des[n], x + l - (b - 1) as f32); }
}

// memoria das janelas ---------------------------------------------------------
#[derive(Default)] struct Est { fotos: Vec<(isize, RECT, Foto)>, nascendo: HashMap<isize, (Arc<Nascer>, bool)>, voltando: HashSet<isize>, fora: HashSet<isize>, ultima: isize }
static E: LazyLock<Mutex<Est>> = LazyLock::new(Default::default);
static AGORA: AtomicBool = AtomicBool::new(false);
fn guardar(h: isize, r: RECT, f: Foto) {
    let mut e = E.lock().unwrap();
    e.fotos.retain(|x| x.0 != h);
    for x in &mut e.fotos { if x.2.w > 1000 { x.2 = x.2.reduzir(x.2.w / 2, x.2.h / 2); } } // so a atual fica em tamanho cheio
    e.fotos.push((h, r, f));
    if e.fotos.len() > 10 { e.fotos.remove(0); }
}
fn foto_de(h: isize) -> Option<(RECT, Foto)> { E.lock().unwrap().fotos.iter().find(|x| x.0 == h).map(|x| (x.1, x.2.clone())) }
/// Miniatura da janela para o Alt+Tab, do tamanho pedido. A minimizada usa a ultima foto que ficou guardada. Pode esperar pelo programa: so em linha separada.
pub fn retrato(h: isize, l: i32, a: i32) -> Option<Foto> {
    let w = hw(h);
    let viva = if win::minimizada(w) { None } else { win::imprimir(w).and_then(|(p, r)| { let m = win::moldura(w); p.cortar(m.left - r.left, m.top - r.top, larg(&m), alt(&m)) }).filter(|f| cores(f) > 0) };
    let f = viva.or_else(|| foto_de(h).map(|x| x.1))?;
    let k = (l as f32 / f.w as f32).max(a as f32 / f.h as f32).min(1.0);
    Some(f.reduzir((f.w as f32 * k).ceil() as i32, (f.h as f32 * k).ceil() as i32))
}
/// Largura dividida pela altura, mesmo minimizada.
pub fn proporcao(h: isize) -> f32 {
    let w = hw(h);
    let r = if win::minimizada(w) { foto_de(h).map(|x| x.0) } else { Some(win::moldura(w)) };
    r.filter(|r| larg(r) > 20 && alt(r) > 20).map_or(1.6, |r| larg(&r) as f32 / alt(&r) as f32)
}
/// Pede a imagem a propria janela, que vem limpa. Com `ja` (minimizar pelo dock) nao da para esperar por ela. Da tela so se nada nosso estiver por cima, senao a animacao, o dock ou o Alt+Tab saem na foto.
fn fotografar(h: HWND, ja: bool) {
    let r = win::moldura(h);
    if !ja { if let Some(f) = win::imprimir(h).and_then(|(p, j)| p.cortar(r.left - j.left, r.top - j.top, larg(&r), alt(&r))).filter(|f| cores(f) > 0) { if win::moldura(h) == r { guardar(h.0 as isize, r, f); } return; } }
    let limpa = || !PALCOS.iter().any(|p| p.ocupado.load(Relaxed)) && !COBERTA.load(Relaxed);
    if !limpa() { return; }
    if let Some(f) = win::foto(r) { if win::frente() == h && win::moldura(h) == r && limpa() { guardar(h.0 as isize, r, f); } }
}
/// O Alt+Tab ou outra tela nossa esta por cima de tudo.
pub static COBERTA: AtomicBool = AtomicBool::new(false);
/// Ha quantos ms ninguem mexe no mouse nem no teclado.
fn parado_ha() -> u32 { use windows::Win32::UI::Input::KeyboardAndMouse::*; let mut l = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 }; unsafe { let _ = GetLastInputInfo(&mut l); } win::atraso(l.dwTime) }
/// Mantem uma foto recente da janela da frente, para ela poder encolher depois de ja ter sumido.
fn fotografo() {
    let mut t = Instant::now();
    while VIVO.load(Relaxed) {
        std::thread::sleep(Duration::from_millis(60));
        if !ligada() { continue; }
        let ja = AGORA.load(Relaxed);
        if !ja && (t.elapsed().as_millis() < 9000 || parado_ha() > 9000) { continue; } // copiar a tela a toda hora da um engasgo em tudo; so quando algo pode ter mudado
        if ja { std::thread::sleep(Duration::from_millis(260)); } // janela recem chegada: espera ela terminar de se desenhar
        AGORA.store(false, Relaxed);
        t = Instant::now();
        let h = win::frente();
        if E.lock().unwrap().fora.contains(&(h.0 as isize)) { AGORA.store(true, Relaxed); continue; }
        if !h.is_invalid() && win::comum(h) && !win::minimizada(h) && !win::tela_cheia() { fotografar(h, false); }
    }
}
/// Chega do olheiro: transparencia nas novas e esquece as que fecharam.
pub fn lista(l: &[win::Jan]) {
    for j in l { ver_transp(hw(j.h), &j.exe); }
    let mut e = E.lock().unwrap();
    let u = e.ultima;
    e.fotos.retain(|x| x.0 == u || l.iter().any(|j| j.h == x.0));
}
fn ver_transp(h: HWND, exe: &str) { let a = aj(); if a.transp && !win::nossa(h) && !E.lock().unwrap().nascendo.contains_key(&(h.0 as isize)) && win::pode_transparente(h, exe) { win::transparente(h, a.forca); } }
fn frente(h: HWND) {
    let k = h.0 as isize;
    let normal = win::comum(h);
    let (antes, foto) = { let mut e = E.lock().unwrap(); let a = e.ultima; let p = e.fotos.iter().position(|x| x.0 == a).filter(|_| a != 0 && a != k && !(win::existe(hw(a)) && win::visivel(hw(a)))); (a, p.map(|p| e.fotos.remove(p))) };
    if let (Some((_, r, f)), true) = (foto, ligada()) { if serve(&r) { encenar(Peca { m: Modo::Fechar, f, jan: r, ico: r, ms: 190.0, fim: None }); } } // a que estava na frente fechou
    if normal || win::da_mesa(h) { E.lock().unwrap().ultima = if normal { k } else { 0 }; }
    let _ = antes;
    if normal { AGORA.store(true, Relaxed); ver_transp(h, &win::exe(h)); }
}
/// Minimizou: a foto escorre para o icone.
fn sugar(h: isize) { if let Some((r, f)) = foto_de(h).filter(|x| serve(&x.0)) { let g = aj().genio; encenar(Peca { m: if g { Modo::Genio } else { Modo::Escala }, f, jan: r, ico: lugar(h), ms: if g { 430.0 } else { 300.0 }, fim: None }); } }

/// Minimizada pelo dock: ja foi animada na hora, o aviso do Windows nao repete.
static SUGOU: Mutex<Option<(isize, Instant)>> = Mutex::new(None);
/// Clique no dock.
pub fn alternar(hs: &[isize]) {
    let hs = hs.to_vec();
    std::thread::spawn(move || {
        let Some(h) = win::proxima(&hs) else { let h = hw(hs[0]); let k = h.0 as isize; let a = ligada() && !win::tela_cheia(); if a { fotografar(h, true); *SUGOU.lock().unwrap() = Some((k, Instant::now())); } if a { sugar(k); std::thread::sleep(Duration::from_millis(35)); } return win::minimizar(h) }; // a foto ja esta por cima quando a janela some
        let k = h.0 as isize;
        let f = foto_de(k).filter(|x| ligada() && win::minimizada(h) && serve(&x.0));
        let Some((r, f)) = f else { return win::trazer(h) };
        if !E.lock().unwrap().voltando.insert(k) { return; }
        let g = aj().genio;
        let fim = Box::new(move || { win::trazer(hw(k)); std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(400)); E.lock().unwrap().voltando.remove(&k); }); });
        if !encenar(Peca { m: if g { Modo::GenioVolta } else { Modo::EscalaVolta }, f, jan: r, ico: lugar(k), ms: if g { 380.0 } else { 270.0 }, fim: Some(fim) }) { E.lock().unwrap().voltando.remove(&k); win::trazer(h); }
    });
}

// janela nova --------------------------------------------------------------------
#[derive(Default)] struct Sinal(Mutex<bool>, Condvar);
impl Sinal {
    fn ja(&self) -> bool { *self.0.lock().unwrap() }
    fn dar(&self) { *self.0.lock().unwrap() = true; self.1.notify_all(); }
    fn esperar(&self, ms: u64) -> bool { let g = self.0.lock().unwrap(); *self.1.wait_timeout_while(g, Duration::from_millis(ms), |v| !*v).unwrap().0 }
}
#[cfg(not(feature = "teste"))] const CEDO: u32 = 20; // ms: pouco mais de um quadro da tela
#[cfg(feature = "teste")] const CEDO: u32 = 400; // o Wine demora mais
/// Esconde a janela assim que ela e criada, antes de aparecer; quando o programa a mostra, espera ela se desenhar, fotografa e so a
/// revela quando a animacao chega no lugar. Se nao deu para esconder a tempo, deixa abrir normal. Aconteca o que acontecer, ela volta.
#[derive(Default)] struct Nascer { h: isize, mostra: Sinal, apareceu: Sinal, escondida: Sinal, pronto: Sinal, quando: AtomicU32, coberta: AtomicBool, cobrindo: AtomicBool }
impl Nascer {
    fn surgiu(&self, q: u32) { if !self.apareceu.ja() { self.quando.store(q, Relaxed); self.apareceu.dar(); } }
    fn atraso(&self) -> u32 { win::atraso(self.quando.load(Relaxed)) }
    /// Tapa o lugar da janela ate ela estar escondida. So os programas que ainda nao responderam precisam.
    fn cobrir(&self) {
        if !self.escondida.esperar(3) {
            let r = win::retangulo(hw(self.h));
            if larg(&r) >= 200 && alt(&r) >= 120 && !(self.apareceu.ja() && self.atraso() > 4) {
                self.cobrindo.store(true, Relaxed);
                let t = tampa(r, || !self.escondida.ja() && !(self.apareceu.ja() && self.atraso() > CEDO));
                self.cobrindo.store(false, Relaxed);
                self.coberta.store(t.is_some(), Relaxed);
                self.pronto.dar();
                if let Some(t) = t {
                    if !self.escondida.esperar(700) { self.coberta.store(false, Relaxed); } // demorou demais: abre normal
                    std::thread::sleep(Duration::from_millis(30)); // deixa a tela se atualizar por baixo
                    unsafe { let _ = DestroyWindow(t); }
                }
            }
        }
        self.pronto.dar();
    }
    fn viver(&self, volta: bool) {
        let h = hw(self.h);
        let mut fim = Some((255.0, false));
        (|| {
            if win::nossa(h) { fim = Some((2.55 * aj().forca as f32, true)); } else if win::propria(h) { fim = None; return; } // tem transparencia propria: nao mexe
            unsafe { let e = GetWindowLongPtrW(h, GWL_EXSTYLE); SetWindowLongPtrW(h, GWL_EXSTYLE, e | WS_EX_LAYERED.0 as isize); } // esta parte espera o programa responder
            if self.cobrindo.load(Relaxed) { self.pronto.esperar(50); }
            if self.apareceu.ja() && self.atraso() > CEDO && !self.coberta.load(Relaxed) { return; }
            win::alfa(h, 1.0, true);
            self.escondida.dar();
            if !self.apareceu.esperar(4000) || self.mostra.ja() { return; }
            let a = aj();
            let r = win::retangulo(h);
            if a.transp && win::pode_transparente(h, &win::exe(h)) { win::NOSSAS.lock().unwrap().insert(self.h); fim = Some((2.55 * a.forca as f32, true)); }
            if win::minimizada(h) || larg(&r) < 200 || alt(&r) < 120 || win::frente() == h && win::tela_cheia() { return; }
            if win::camada(h) != Some(1) { if self.atraso() > CEDO { return; } win::alfa(h, 1.0, true); } // o programa trocou o estilo depois de criar
            self.animar(h, volta, fim.unwrap().0);
        })();
        self.escondida.dar();
        if let (Some((v, m)), true) = (fim, win::existe(h)) { win::alfa(h, v, m); }
        E.lock().unwrap().nascendo.remove(&self.h);
        std::thread::sleep(Duration::from_millis(200));
        let mut e = E.lock().unwrap();
        if !e.nascendo.contains_key(&self.h) { e.fora.remove(&self.h); }
    }
    fn animar(&self, h: HWND, volta: bool, v: f32) {
        let (t, mut f) = (Instant::now(), None);
        while !volta && t.elapsed().as_millis() < 420 && !self.mostra.ja() {
            std::thread::sleep(Duration::from_millis(30));
            let Some((p, rj)) = win::imprimir(h) else { continue };
            let m = win::moldura(h);
            let Some(p) = p.cortar(m.left - rj.left, m.top - rj.top, larg(&m), alt(&m)) else { continue };
            let n = cores(&p);
            if n > 0 { f = Some((m, p)); }
            if n > 6 { break; } // ja tem conteudo; senao espera mais um pouco
        }
        if let Some((r, p)) = &f { guardar(self.h, *r, p.clone()); }
        let k = self.h;
        if let Some((r, p)) = if volta { foto_de(k) } else { f }.filter(|x| serve(&x.0)) {
            let g = volta && aj().genio;
            let fim = Box::new(move || { if let Some(n) = E.lock().unwrap().nascendo.get(&k) { n.0.mostra.dar(); } });
            if encenar(Peca { m: if g { Modo::GenioVolta } else { Modo::EscalaVolta }, f: p, jan: r, ico: lugar(k), ms: if g { 380.0 } else { 300.0 }, fim: Some(fim) }) { self.mostra.esperar(1200); return; }
        }
        for k in 1..12 { win::alfa(h, v * (1.0 - (1.0 - k as f32 / 12.0).powi(3)), true); std::thread::sleep(Duration::from_millis(14)); } // nao deu para fotografar: so aparece aos poucos
    }
}
/// Quantas cores aparecem numa miniatura; 0 se veio tudo preto (o programa nao deixou fotografar).
fn cores(f: &Foto) -> usize { let p = f.reduzir(24, 24); let c: HashSet<[u8; 3]> = p.px.chunks_exact(4).map(|p| [p[0] & 0xf8, p[1] & 0xf8, p[2] & 0xf8]).collect(); if c.len() == 1 && c.contains(&[0, 0, 0]) { 0 } else { c.len() } }
/// Copia do que ja esta na tela, posta por cima do mesmo lugar: ninguem ve diferenca, nem o que aparecer embaixo.
fn tampa(r: RECT, serve: impl Fn() -> bool) -> Option<HWND> {
    unsafe {
        let (w, a) = (larg(&r), alt(&r));
        let tela = GetDC(None);
        let dc = CreateCompatibleDC(Some(tela));
        let bm = CreateCompatibleBitmap(tela, w, a);
        let v = SelectObject(dc, bm.into());
        let mut o = None;
        if BitBlt(dc, 0, 0, w, a, Some(tela), r.left, r.top, SRCCOPY).is_ok() && serve() {
            if let Ok(h) = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT, w!("Static"), w!(""), WS_POPUP, r.left, r.top, w, a, None, None, None, None) {
                let _ = UpdateLayeredWindow(h, None, Some(&POINT { x: r.left, y: r.top }), Some(&SIZE { cx: w, cy: a }), Some(dc), Some(&POINT::default()), COLORREF(0), Some(&BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 0 }), ULW_OPAQUE);
                if serve() { let _ = ShowWindow(h, SW_SHOWNA); o = Some(h); } else { let _ = DestroyWindow(h); }
            }
        }
        SelectObject(dc, v); let _ = DeleteObject(bm.into()); let _ = DeleteDC(dc); ReleaseDC(None, tela);
        o
    }
}
const JOGO: &[&str] = &["steamapps", "\\epic games\\", "fivem", "robloxplayer", "riot games", "rockstar", "\\ea games\\", "minecraft", "\\xboxgames\\", "\\gta", "grand theft"];
extern "system" fn aviso(_: HWINEVENTHOOK, ev: u32, h: HWND, obj: i32, filho: i32, _: u32, quando: u32) {
    if h.is_invalid() || obj != 0 || filho != 0 { return; }
    let k = h.0 as isize;
    match ev {
        0x3 => { let _ = std::thread::Builder::new().spawn(move || frente(hw(k))); }
        0x16 => if ligada() && win::comum(h) && !SUGOU.lock().unwrap().is_some_and(|x| x.0 == k && x.1.elapsed().as_millis() < 700) { sugar(k); },
        _ => {
            if let Some((n, _)) = E.lock().unwrap().nascendo.get(&k) { if ev != 0x8000 { n.surgiu(quando); } return; }
            if !ligada() || !win::programa(h) { return; }
            let volta = ev == 0x17;
            { let e = E.lock().unwrap(); if volta && e.voltando.contains(&k) || e.nascendo.len() > 12 { return; } }
            let x = win::exe(h).to_lowercase();
            if JOGO.iter().any(|j| x.contains(j)) || ev != 0x8000 && (win::sumida(h) || win::atraso(quando) > CEDO) { return; }
            let n = Arc::new(Nascer { h: k, ..Default::default() });
            let tem = volta && foto_de(k).is_some();
            { let mut e = E.lock().unwrap(); e.nascendo.insert(k, (n.clone(), volta)); e.fora.insert(k); }
            if ev == 0x8000 { let c = n.clone(); std::thread::spawn(move || c.cobrir()); } else { n.surgiu(quando); }
            std::thread::spawn(move || n.viver(tem));
        }
    }
}
static TID: AtomicU32 = AtomicU32::new(0);
pub fn ligar() {
    std::thread::spawn(fotografo);
    std::thread::spawn(|| unsafe {
        TID.store(GetCurrentThreadId(), Relaxed);
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        let g: Vec<_> = [(0x3, 0x3), (0x16, 0x17), (0x8000, 0x8000), (0x8002, 0x8002), (0x8018, 0x8018)].iter().map(|(a, b)| SetWinEventHook(*a, *b, None, Some(aviso), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS)).collect();
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { DispatchMessageW(&m); }
        for h in g { let _ = UnhookWinEvent(h); }
    });
}
pub fn parar() {
    VIVO.store(false, Relaxed);
    unsafe { let _ = PostThreadMessageW(TID.load(Relaxed), WM_QUIT, WPARAM(0), LPARAM(0)); }
    let l: Vec<Arc<Nascer>> = E.lock().unwrap().nascendo.values().map(|n| n.0.clone()).collect();
    for n in &l { n.mostra.dar(); n.surgiu(0); }
    let t = Instant::now();
    while !E.lock().unwrap().nascendo.is_empty() && t.elapsed().as_millis() < 800 { std::thread::sleep(Duration::from_millis(20)); }
    win::desesconder();
    win::opacas(false);
    win::efeitos(false);
    win::explorador_limpo(false);
}
pub fn esquecer() { E.lock().unwrap().fotos.clear(); }
#[allow(dead_code)] type _B = BOOL;
