//! O que esta atras de uma janela nossa, ao vivo e sem ela na imagem. Usa a lupa do proprio Windows, que sabe pular janelas.
//! Ela roda em outro processo nosso, sempre do tamanho da tela: se cair, a barra nem percebe.
//! Assim o vidro acompanha video, papel animado e janelas passando por baixo, e a barra continua aparecendo em print e gravacao.
use crate::win::Foto;
#[cfg(feature = "teste")] use crate::win;
use std::collections::HashMap;
use std::sync::{atomic::{AtomicBool, AtomicU8, Ordering::Relaxed}, Mutex};
use std::time::{Duration, Instant};
use windows::core::{s, w, GUID};
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// `raio`: desfoque em pontos da tela; -1 e o fosco. `deita`: gira para a barra em pe (`true`, a da esquerda). `ms`: o menor tempo entre duas leituras.
#[derive(Clone, PartialEq)] pub struct Pedido { pub q: RECT, pub raio: i32, pub deita: Option<bool>, pub fora: Vec<isize>, pub ms: u32 }
pub struct Nova { pub f: Foto, pub o: (i32, i32) }
struct Estado { cru: Vec<u8>, ped: Option<Pedido>, vez: Instant, visto: u32 }
static PEDIDOS: Mutex<Option<HashMap<u32, Pedido>>> = Mutex::new(None);
static NOVAS: Mutex<Option<HashMap<u32, Nova>>> = Mutex::new(None);
static RODA: AtomicBool = AtomicBool::new(false);
/// 0 ainda nao sei, 1 funciona, 2 este Windows nao deixa.
static DA: AtomicU8 = AtomicU8::new(0);
pub fn falhou() -> bool { DA.load(Relaxed) == 2 }
pub fn querer(id: u32, p: Option<Pedido>) {
    if falhou() { return; }
    let mut g = PEDIDOS.lock().unwrap();
    let g = g.get_or_insert_with(HashMap::new);
    match p { Some(p) => { if g.get(&id) != Some(&p) { g.insert(id, p); } if !RODA.swap(true, Relaxed) { std::thread::spawn(rodar); } } None => { if g.remove(&id).is_some() { if let Some(n) = NOVAS.lock().unwrap().as_mut() { n.remove(&id); } } } }
}
/// Uma leitura nova, se chegou desde a ultima vez.
pub fn nova(id: u32) -> Option<Nova> { NOVAS.lock().unwrap().as_mut()?.remove(&id) }

/// Memoria dividida com o ajudante. Numeros no comeco, depois duas imagens que se revezam.
struct Mapa { p: *mut u8, tam: usize }
unsafe impl Send for Mapa {}
unsafe impl Sync for Mapa {}
const NF: usize = 2; const ESTADO: usize = 3;
/// Faixas da tela que valem a pena ler: cada uma com onde comeca, altura, ritmo, a vez da imagem, quanto custa e de quem e a imagem.
const NB: usize = 5; const FAIXAS: usize = 200; const MAXB: usize = 3; const TOPO: usize = 0; const ALT: usize = 1; const MS: usize = 2; const VEZ: usize = 3; const GASTO: usize = 4; const DONA: usize = 5;
fn fx(b: usize, k: usize) -> usize { FAIXAS + b * 8 + k } const FORA: usize = 16; const MAXF: usize = 60; const INI: usize = 4096;
impl Mapa {
    fn abrir(nome: &str, tam: usize) -> Option<Mapa> {
        use windows::Win32::System::Memory::*;
        unsafe {
            let h = CreateFileMappingW(INVALID_HANDLE_VALUE, None, PAGE_READWRITE, 0, tam as u32, &windows::core::HSTRING::from(nome)).ok()?;
            let v = MapViewOfFile(h, FILE_MAP_ALL_ACCESS, 0, 0, tam);
            (!v.Value.is_null()).then_some(Mapa { p: v.Value as *mut u8, tam })
        }
    }
    fn n(&self, k: usize) -> &std::sync::atomic::AtomicU32 { unsafe { &*(self.p.add(k * 4) as *const std::sync::atomic::AtomicU32) } }
    fn j(&self, k: usize) -> &std::sync::atomic::AtomicI64 { unsafe { &*(self.p.add(FORA * 4 + k * 8) as *const std::sync::atomic::AtomicI64) } }
    fn img(&self, qual: u32) -> *mut u8 { unsafe { self.p.add(INI + (qual & 1) as usize * ((self.tam - INI) / 2)) } }
}
fn tela() -> RECT { crate::win::principal() }
fn tamanho(t: RECT) -> usize { INI + 2 * ((t.right - t.left) * (t.bottom - t.top) * 4) as usize }

// o ajudante ------------------------------------------------------------------
#[repr(C)] #[derive(Clone, Copy)] struct Cab { w: u32, h: u32, fmt: GUID, passo: u32, ini: u32, tam: usize }
type Chama = unsafe extern "system" fn(HWND, *mut u8, Cab, *mut u8, Cab, RECT, RECT, isize) -> i32;
static DESTINO: Mutex<Option<(usize, usize, usize)>> = Mutex::new(None); // onde escrever, largura e altura
static VEIO: AtomicBool = AtomicBool::new(false);
unsafe extern "system" fn recebe(_: HWND, px: *mut u8, c: Cab, _: *mut u8, _: Cab, _: RECT, _: RECT, _: isize) -> i32 {
    let (h, p) = (c.h as usize, c.passo as usize);
    let Some((d, w, a)) = *DESTINO.lock().unwrap() else { return 1 };
    if px.is_null() || c.w as usize != w || h != a || p < w * 4 || c.tam < p * h { return 1; }
    unsafe { for y in 0..h { std::ptr::copy_nonoverlapping(px.add(c.ini as usize + y * p), (d as *mut u8).add(y * w * 4), w * 4); } }
    VEIO.store(true, Relaxed);
    1
}
/// `--vidro nome pai`: le a tela sem as nossas janelas ate a barra fechar.
pub fn ajudante(nome: &str, pai: u32) {
    use windows::Win32::System::{Diagnostics::Debug::{SetErrorMode, SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX}, LibraryLoader::*, Threading::*};
    unsafe {
        SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX);
        let Ok(dono) = OpenProcess(PROCESS_SYNCHRONIZE, false, pai) else { return };
        let t = tela();
        let Some(m) = Mapa::abrir(nome, tamanho(t)) else { return };
        let (w, h) = (t.right - t.left, t.bottom - t.top);
        let Some((cb, fonte, filtro)) = (|| {
            let d = LoadLibraryW(w!("magnification.dll")).ok()?;
            let ini: unsafe extern "system" fn() -> i32 = std::mem::transmute(GetProcAddress(d, s!("MagInitialize"))?);
            let cb: unsafe extern "system" fn(HWND, Chama) -> i32 = std::mem::transmute(GetProcAddress(d, s!("MagSetImageScalingCallback"))?);
            let fonte = std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "system" fn(HWND, RECT) -> i32>(GetProcAddress(d, s!("MagSetWindowSource"))?);
            let filtro = std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "system" fn(HWND, u32, i32, *mut HWND) -> i32>(GetProcAddress(d, s!("MagSetWindowFilterList"))?);
            (ini() != 0).then_some((cb, fonte, filtro))
        })() else { m.n(ESTADO).store(2, Relaxed); return };
        // uma janela de lupa por faixa, que nunca muda de tamanho: mudou a faixa, nasce outra
        struct Fx { casa: HWND, mag: HWND, top: u32, alt: u32, fora: Vec<i64>, ult: Instant, mexeu: Instant, media: f64 }
        let nova = |top: u32, alt: u32| -> Option<Fx> {
            let i = GetModuleHandleW(None).ok()?;
            let casa = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE, w!("Static"), w!("Vidro"), WS_POPUP, 0, 0, 0, 0, None, None, Some(i.into()), None).ok()?;
            let mag = CreateWindowExW(WINDOW_EX_STYLE(0), w!("Magnifier"), w!("Vidro"), WS_CHILD | WS_VISIBLE, 0, 0, w, alt as i32, Some(casa), None, Some(i.into()), None).ok()?;
            let _ = ShowWindow(casa, SW_HIDE);
            let ag = Instant::now();
            if cb(mag, recebe) == 0 { let _ = DestroyWindow(casa); return None; }
            Some(Fx { casa, mag, top, alt, fora: vec![-1], ult: ag - Duration::from_secs(9), mexeu: ag, media: 0.0 })
        };
        let mut l: [Option<Fx>; MAXB] = [const { None }; MAXB];
        let mut ruins = 0;
        loop {
            if WaitForSingleObject(dono, 0) == WAIT_OBJECT_0 { return; }
            let mut g = MSG::default();
            while PeekMessageW(&mut g, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&g); }
            let nb = (m.n(NB).load(std::sync::atomic::Ordering::Acquire) as usize).min(MAXB);
            if nb == 0 { std::thread::sleep(Duration::from_millis(40)); continue; }
            let fora: Vec<i64> = (0..(m.n(NF).load(Relaxed) as usize).min(MAXF)).map(|k| m.j(k).load(Relaxed)).collect();
            let mut falta = 40u64;
            for b in 0..nb {
                let (top, alt, ms) = (m.n(fx(b, TOPO)).load(Relaxed), m.n(fx(b, ALT)).load(Relaxed), m.n(fx(b, MS)).load(Relaxed).max(10) as u64);
                if alt < 16 || top + alt > h as u32 { continue; }
                if l[b].as_ref().is_none_or(|f| (f.top, f.alt) != (top, alt)) {
                    if let Some(f) = l[b].take() { let _ = DestroyWindow(f.casa); }
                    l[b] = nova(top, alt);
                }
                let Some(f) = &mut l[b] else { ruins += 1; if ruins > 60 { m.n(ESTADO).store(2, Relaxed); return; } continue };
                // nada se mexe atras: olha com menos pressa
                let cada = if f.mexeu.elapsed().as_millis() > 1500 { ms.max(80) } else { ms };
                let foi = f.ult.elapsed().as_millis() as u64;
                if foi < cada { falta = falta.min(cada - foi); continue; }
                f.ult = Instant::now();
                if f.fora != fora { let mut v: Vec<HWND> = fora.iter().map(|h| HWND(*h as *mut _)).filter(|h| IsWindow(Some(*h)).as_bool()).collect(); if filtro(f.mag, 0, v.len() as i32, v.as_mut_ptr()) == 0 { m.n(ESTADO).store(3, Relaxed); } f.fora = fora.clone(); }
                let vez = m.n(fx(b, VEZ)).load(Relaxed);
                let (ini, bytes) = ((top as usize) * w as usize * 4, (w as u32 * alt * 4) as usize);
                let alvo = m.img(vez + 1).add(ini);
                *DESTINO.lock().unwrap() = Some((alvo as usize, w as usize, alt as usize));
                VEIO.store(false, Relaxed);
                if fonte(f.mag, RECT { left: t.left, right: t.right, top: t.top + top as i32, bottom: t.top + (top + alt) as i32 }) == 0 || !VEIO.load(Relaxed) { ruins += 1; if ruins > 60 { m.n(ESTADO).store(2, Relaxed); return; } falta = falta.min(20); continue; }
                ruins = 0;
                let dona = top << 16 | alt;
                let igual = m.n(fx(b, DONA)).load(Relaxed) == dona && std::slice::from_raw_parts(alvo, bytes) == std::slice::from_raw_parts(m.img(vez).add(ini), bytes);
                if !igual { m.n(fx(b, VEZ)).store(vez.wrapping_add(1), std::sync::atomic::Ordering::Release); m.n(fx(b, DONA)).store(dona, std::sync::atomic::Ordering::Release); f.mexeu = Instant::now(); }
                f.media = if f.media == 0.0 { f.ult.elapsed().as_secs_f64() * 1e6 } else { f.media * 0.95 + f.ult.elapsed().as_secs_f64() * 1e6 * 0.05 };
                m.n(fx(b, GASTO)).store(f.media as u32, Relaxed);
                falta = falta.min(cada);
            }
            for x in l.iter_mut().skip(nb) { if let Some(f) = x.take() { let _ = DestroyWindow(f.casa); } }
            std::thread::sleep(Duration::from_millis(falta.clamp(2, 40)));
        }
    }
}
/// Junta os pedidos em ate tres faixas da largura da tela. Devolve cada faixa (topo, altura, ritmo).
fn faixas(l: &[(u32, Pedido)], t: RECT) -> Vec<(u32, u32, u32)> {
    let h = (t.bottom - t.top) as u32;
    let mut v: Vec<(u32, u32, u32)> = l.iter().filter(|x| x.1.q.top >= t.top && x.1.q.bottom <= t.bottom).map(|(_, p)| ((p.q.top - t.top) as u32 / 64 * 64, (((p.q.bottom - t.top) as u32).div_ceil(64) * 64).min(h), p.ms)).collect();
    v.sort();
    let mut o: Vec<(u32, u32, u32)> = vec![];
    for (a, b, ms) in v { match o.last_mut() { Some(u) if a <= u.1 => { u.1 = u.1.max(b); u.2 = u.2.min(ms); } _ => o.push((a, b, ms)) } }
    while o.len() > MAXB { let u = o.pop().unwrap(); let k = o.len() - 1; o[k].1 = u.1; o[k].2 = o[k].2.min(u.2); }
    o.into_iter().map(|(a, b, ms)| (a, b - a, ms)).collect()
}

/// No simulador nao ha lupa: le a faixa vizinha, onde a janela nao esta.
#[cfg(feature = "teste")]
fn vizinha(p: &Pedido) -> Option<Foto> { let (l, a) = (p.q.right - p.q.left, p.q.bottom - p.q.top); if a > l { let d = if p.q.left > 900 { -l } else { l }; return win::foto(RECT { left: p.q.left + d, right: p.q.right + d, ..p.q }); } let d = if p.q.top > 500 { -a } else { a }; win::foto(RECT { top: p.q.top + d, bottom: p.q.bottom + d, ..p.q }) }
/// Compara o que a lupa leu com um print comum: se for igual, ela nao esta pulando a barra e o vidro mostraria a si mesmo.
fn pula(f: &Foto, q: RECT) -> Option<f32> { let g = crate::win::foto(q)?; if g.px.len() != f.px.len() { return None; } let (mut s, mut n) = (0u64, 0u64); for (a, b) in f.px.chunks_exact(4).step_by(5).zip(g.px.chunks_exact(4).step_by(5)) { for k in 0..3 { s += a[k].abs_diff(b[k]) as u64; } n += 3; } Some(s as f32 / n.max(1) as f32) }
fn rodar() {
    let _ = std::fs::remove_file(crate::ajustes::dados().join("lupa.ligando")); // da primeira tentativa
    let teste = cfg!(feature = "teste");
    let falha = |s: &str| { DA.store(2, Relaxed); *PEDIDOS.lock().unwrap() = None; crate::casca::log(&format!("vidro ao vivo: {s}, fica a foto")); };
    let t = tela();
    let nome = format!("Local\\GCVidro{}", std::process::id());
    let Some(m) = Mapa::abrir(&nome, tamanho(t)) else { return falha("sem memoria dividida") };
    let (tw, th) = ((t.right - t.left) as usize, (t.bottom - t.top) as usize);
    let mut filho: Option<std::process::Child> = None;
    let (mut quedas, mut provas, mut iguais) = (0, 0, 0);
    let mut nasceu = Instant::now();
    let mut est: HashMap<u32, Estado> = HashMap::new();
    let mut conta = Instant::now();
    loop {
        let l: Vec<(u32, Pedido)> = PEDIDOS.lock().unwrap().as_ref().map(|g| g.iter().map(|(k, v)| (*k, v.clone())).collect()).unwrap_or_default();
        est.retain(|k, _| l.iter().any(|x| x.0 == *k));
        // o que o ajudante deve fazer agora
        let mut fora: Vec<isize> = l.iter().flat_map(|x| x.1.fora.iter().copied()).collect(); fora.sort(); fora.dedup(); fora.truncate(MAXF);
        for (k, h) in fora.iter().enumerate() { m.j(k).store(*h as i64, Relaxed); }
        m.n(NF).store(fora.len() as u32, Relaxed);
        let bs = faixas(&l, t);
        for (b, f) in bs.iter().enumerate() { m.n(fx(b, TOPO)).store(f.0, Relaxed); m.n(fx(b, ALT)).store(f.1, Relaxed); m.n(fx(b, MS)).store(f.2, Relaxed); }
        m.n(NB).store(bs.len() as u32, std::sync::atomic::Ordering::Release);
        if l.is_empty() { std::thread::sleep(Duration::from_millis(60)); continue; }
        if !teste {
            let caiu = filho.as_mut().is_none_or(|f| !matches!(f.try_wait(), Ok(None)));
            if caiu {
                if m.n(ESTADO).load(Relaxed) == 2 { return falha("este Windows nao deixa"); }
                if filho.is_some() { quedas += 1; crate::casca::log(&format!("vidro ao vivo: o ajudante caiu depois de {} s", nasceu.elapsed().as_secs())); if nasceu.elapsed().as_secs() > 600 { quedas = 0; } }
                if quedas >= 4 { return falha("o ajudante nao para em pe"); }
                nasceu = Instant::now();
                let e = std::env::current_exe().unwrap_or_default();
                filho = std::process::Command::new(e).args(["--vidro", &nome, &std::process::id().to_string()]).spawn().ok();
                if filho.is_none() { return falha("nao consegui abrir o ajudante"); }
                for b in 0..MAXB { m.n(fx(b, DONA)).store(0, Relaxed); }
            }
        }
        let mut veio = false;
        for (id, p) in l {
            let ag = Instant::now();
            let y0 = (p.q.top - t.top).max(0) as u32;
            let Some(b) = bs.iter().position(|f| y0 >= f.0 && y0 < f.0 + f.1) else { continue };
            if !teste && m.n(fx(b, DONA)).load(std::sync::atomic::Ordering::Acquire) != (bs[b].0 << 16 | bs[b].1) { continue; } // ainda e a imagem de outra faixa
            let vez = m.n(fx(b, VEZ)).load(std::sync::atomic::Ordering::Acquire);
            let e = est.entry(id).or_insert(Estado { cru: vec![], ped: None, vez: ag - Duration::from_secs(9), visto: u32::MAX });
            let outro = e.ped.as_ref().is_none_or(|v| (v.q, v.raio, v.deita) != (p.q, p.raio, p.deita));
            if !outro && (e.visto == vez && !teste || e.vez.elapsed().as_millis() < p.ms as u128) { continue; }
            if vez == 0 && !teste { continue; }
            let q = p.q;
            let dentro = q.left >= t.left && q.top >= t.top && q.right <= t.right && q.bottom <= t.bottom && q.right > q.left && q.bottom > q.top;
            if !dentro { continue; }
            let (w, h) = ((q.right - q.left) as usize, (q.bottom - q.top) as usize);
            #[cfg(feature = "teste")]
            let f = vizinha(&p);
            #[cfg(not(feature = "teste"))]
            let f = { // so o pedaco dela
                let i = m.img(vez);
                let mut o = Vec::with_capacity(w * h * 4);
                for y in 0..h { o.extend_from_slice(unsafe { std::slice::from_raw_parts(i.add(((y + (q.top - t.top) as usize) * tw + (q.left - t.left) as usize) * 4), w * 4) }); }
                for a in o.iter_mut().skip(3).step_by(4) { *a = 255; }
                Some(Foto { px: o.into(), w: w as i32, h: h as i32 })
            };
            let Some(f) = f else { continue };
            let _ = (tw, th, w, h);
            (e.vez, e.visto) = (ag, vez);
            if !outro && e.cru[..] == f.px[..] { continue; }
            if DA.swap(1, Relaxed) == 0 { crate::casca::log(&format!("vidro ao vivo: funcionando, {:.1} ms por leitura", m.n(fx(b, GASTO)).load(Relaxed) as f64 / 1000.0)); }
            if id == 1 && provas < 6 && !teste && nasceu.elapsed().as_secs() >= 3 { provas += 1; if let Some(d) = pula(&f, q) { if provas == 1 { crate::casca::log(&format!("vidro ao vivo: diferenca para o print {d:.1}")); } if d < 0.4 { iguais += 1; } } if iguais >= 5 { return falha("a lupa nao pula a barra"); } }
            e.cru.clear(); e.cru.extend_from_slice(&f.px);
            let o = (q.left, q.top);
            let g = if p.raio < 0 { f.embacar(9) } else { crate::lente::suave(&f, p.raio as usize) };
            let g = match p.deita { Some(esq) if p.raio >= 0 => crate::lente::deitar(&g, esq), _ => g };
            e.ped = Some(p);
            NOVAS.lock().unwrap().get_or_insert_with(HashMap::new).insert(id, Nova { f: g, o });
            veio = true;
        }
        if veio { crate::casca::avisar(crate::casca::Ev::Fundo); }
        if conta.elapsed().as_secs() >= 300 { crate::casca::log(&format!("vidro ao vivo: {}", bs.iter().enumerate().map(|(b, f)| format!("{} linhas em {:.1} ms", f.1, m.n(fx(b, GASTO)).load(Relaxed) as f64 / 1000.0)).collect::<Vec<_>>().join(", "))); conta = Instant::now(); }
        std::thread::sleep(Duration::from_millis(if veio { 4 } else { 8 }));
    }
}
#[cfg(test)] mod t { use super::*; #[test] fn junta() {
    let t = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
    let p = |a: i32, b: i32, ms: u32| (0u32, Pedido { q: RECT { left: 10, top: a, right: 300, bottom: b }, raio: 0, deita: None, fora: vec![], ms });
    assert_eq!(faixas(&[p(930, 1080, 30), p(90, 260, 66), p(262, 380, 66)], t), vec![(64, 320, 66), (896, 184, 30)]);
    assert_eq!(faixas(&[p(0, 60, 30), p(200, 230, 30), p(500, 520, 30), p(900, 910, 20)], t).len(), 3);
} }
