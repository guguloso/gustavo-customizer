//! A camada da musica: janelas transparentes por cima do papel de parede, que entram e saem devagar.
//! O Windows junta as camadas por conta propria, entao ela cobre video, cena e ate o Wallpaper Engine.
use std::io::BufRead;
use std::sync::{atomic::{AtomicBool, AtomicU8, Ordering::Relaxed}, Mutex};
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Este processo desenha a camada da musica, nao o papel de parede.
pub static MODO: AtomicBool = AtomicBool::new(false);
pub fn modo() -> bool { MODO.load(Relaxed) }
static JS: Mutex<Vec<isize>> = Mutex::new(vec![]);
static SAIR: AtomicU8 = AtomicU8::new(0); // 1 volta ao papel de antes, 2 outra camada vem por cima
static ANDA: AtomicBool = AtomicBool::new(false);
const DUR: f32 = 0.9;
const MARCA: PCWSTR = w!("VisualCleanCamada"); // 1 entrando, 2 cobre tudo, 3 saindo
fn hw(h: isize) -> HWND { HWND(h as *mut _) }
fn marca(h: HWND) -> usize { unsafe { GetPropW(h, MARCA) }.0 as usize }
fn marcar(h: HWND, v: usize) { unsafe { let _ = SetPropW(h, MARCA, Some(HANDLE(v as *mut _))); } }
/// Curva que sai e chega devagar.
fn suave(t: f32) -> f32 { t * t * t * (t * (t * 6.0 - 15.0) + 10.0) }

/// Estilo a mais das janelas desenhadas aqui.
pub fn estilo() -> WINDOW_EX_STYLE { if modo() { WS_EX_LAYERED } else { WINDOW_EX_STYLE(0) } }
unsafe fn alfa(h: HWND, v: f32) { let _ = SetLayeredWindowAttributes(h, COLORREF(0), (v * 255.0).round() as u8, LWA_ALPHA); }
/// Janela recem-criada: invisivel ate `entrar`.
pub fn preparar(h: HWND) { if modo() { unsafe { alfa(h, 0.0); } } }

/// Mostra uma janela do papel. Na camada da musica ela entra devagar; senao, fica por baixo da camada que estiver la.
pub fn mostrar(h: HWND, pai: HWND) {
    unsafe {
        if modo() {
            { let mut j = JS.lock().unwrap(); if j.contains(&(h.0 as isize)) { return; } j.push(h.0 as isize); }
            marcar(h, 1);
            let _ = SetWindowPos(h, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
            if !ANDA.swap(true, Relaxed) { std::thread::spawn(|| andar()); }
            return;
        }
        match irmas(pai).into_iter().filter(|h| marca(*h) != 0).next_back() {
            Some(c) => { let _ = SetWindowPos(h, Some(c), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW); }
            None => { let _ = ShowWindow(h, SW_SHOWNOACTIVATE); }
        }
    }
}
/// De cima para baixo.
fn irmas(pai: HWND) -> Vec<HWND> {
    let (mut v, mut a) = (vec![], None);
    while let Ok(h) = unsafe { FindWindowExW(Some(pai), a, None, None) } { if h.is_invalid() || v.len() > 400 { break; } v.push(h); a = Some(h); }
    v
}
/// Uma camada cobre tudo: o papel de baixo pode descansar.
pub fn cobre(pai: HWND) -> bool { !modo() && irmas(pai).into_iter().any(|h| marca(h) == 2 && unsafe { IsWindowVisible(h) }.as_bool()) }

/// Algum papel novo subiu para cima da camada?
fn tapada(h: HWND) -> bool {
    unsafe {
        let mut a = h;
        for _ in 0..400 {
            let Ok(p) = GetWindow(a, GW_HWNDPREV) else { return false };
            if p.is_invalid() { return false; }
            if marca(p) == 0 && GetWindowLongPtrW(p, GWL_STYLE) as u32 & WS_VISIBLE.0 != 0 && GetWindowLongPtrW(p, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 == 0 && !["SHELLDLL_DefView", "SysListView32"].contains(&crate::regras::classe(p).as_str()) { return true; }
            a = p;
        }
        false
    }
}
fn andar() {
    unsafe { let _ = windows::Win32::Media::timeBeginPeriod(1); }
    let (mut op, mut ult, mut olhou, mut pediu, mut feito) = (0f32, Instant::now(), Instant::now(), None::<Instant>, usize::MAX);
    loop {
        let dt = ult.elapsed().as_secs_f32().min(0.05);
        ult = Instant::now();
        let js: Vec<HWND> = { let mut j = JS.lock().unwrap(); j.retain(|h| unsafe { IsWindow(Some(hw(*h))) }.as_bool()); j.iter().map(|h| hw(*h)).collect() };
        let sair = SAIR.load(Relaxed);
        let mut some = false;
        if sair != 0 {
            let t = pediu.get_or_insert_with(Instant::now).elapsed().as_millis();
            if js.is_empty() { fim(); }
            let cob = sair == 2 && coberta(&js);
            if cob { fim(); } // a outra ja cobriu esta
            let nova = sair == 2 && t < 4500 && !desistiu(&js);
            if !nova { if feito != 3 { feito = 3; for h in &js { marcar(*h, 3); } pediu = Some(Instant::now()); SAIR.store(1, Relaxed); } some = pediu.unwrap().elapsed().as_millis() > 320; } // o papel de baixo volta a andar antes
        }
        if js.is_empty() { op = 0.0; feito = usize::MAX; std::thread::sleep(Duration::from_millis(20)); continue; }
        let alvo = if some { 0.0 } else if feito == 3 { op } else { 1.0 };
        let antes = op;
        op = if alvo > op { (op + dt / DUR).min(alvo) } else { (op - dt / DUR).max(alvo) };
        if op != antes { for h in &js { unsafe { alfa(*h, suave(op)); } } }
        if op >= 1.0 && feito != 3 && feito != js.len() + 10 { feito = js.len() + 10; for h in &js { unsafe { alfa(*h, 1.0); } marcar(*h, 2); } }
        if some && op <= 0.0 { fim(); }
        if olhou.elapsed().as_millis() > 60 && sair == 0 {
            olhou = Instant::now();
            for h in &js { if tapada(*h) { unsafe { let _ = SetWindowPos(*h, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS); } } }
        }
        let quieta = op == alvo && sair == 0 && !js.is_empty();
        if quieta { std::thread::sleep(Duration::from_millis(60)); } else if unsafe { windows::Win32::Graphics::Dwm::DwmFlush() }.is_err() || ult.elapsed().as_millis() < 2 { std::thread::sleep(Duration::from_millis(8)); }
    }
}
/// Outra camada, de outra musica, ja cobre estas?
fn coberta(js: &[HWND]) -> bool {
    js.iter().all(|h| unsafe { let mut a = *h; for _ in 0..400 { let Ok(p) = GetWindow(a, GW_HWNDPREV) else { return false }; if p.is_invalid() { return false; } if marca(p) == 2 && !js.contains(&p) { return true; } a = p; } false })
}
/// A camada que vinha por cima ja esta indo embora (pularam a musica): esta sai junto.
fn desistiu(js: &[HWND]) -> bool {
    js.first().is_some_and(|h| unsafe { let (mut a, mut foi) = (*h, false); for _ in 0..400 { let Ok(p) = GetWindow(a, GW_HWNDPREV) else { break }; if p.is_invalid() { break; } if !js.contains(&p) { match marca(p) { 1 | 2 => return false, 3 => foi = true, _ => {} } } a = p; } foi })
}
fn fim() -> ! { std::process::exit(0) }
/// Pede para sair devagar. Sem nada na tela ainda, fecha na hora.
pub fn sair(troca: bool) {
    SAIR.store(if troca { 2 } else { 1 }, Relaxed);
    if !ANDA.load(Relaxed) { fim(); }
}
/// Obedece a barra: `troca` quando outra musica vem por cima; se a barra fechar, volta ao papel.
pub fn ouvir() {
    std::thread::spawn(|| { for l in std::io::stdin().lock().lines().map_while(Result::ok) { if l.contains("\"troca\"") { return sair(true); } if l.contains("\"fim\"") { break; } } sair(false); });
}
