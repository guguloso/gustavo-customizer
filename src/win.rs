//! Conversa com o Windows: barra de tarefas original, janelas dos outros programas, vidro, transparencia e efeitos.
use crate::ajustes::dados;
use crate::reg::{self, Raiz, Val};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};
use windows::core::{s, w, BOOL, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Dwm::*, Gdi::*};
use windows::Win32::System::{LibraryLoader::*, SystemInformation::GetTickCount, Threading::*};
use windows::Win32::UI::{Controls::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*};

pub use crate::regras::classe;
fn json_de(n: &str) -> Option<Value> { serde_json::from_str(&std::fs::read_to_string(dados().join(n)).ok()?).ok() }
fn grava(n: &str, v: &Value) { let _ = std::fs::write(dados().join(n), v.to_string()); }
fn some(n: &str) { let _ = std::fs::remove_file(dados().join(n)); }
fn achar(pai: Option<HWND>, dep: Option<HWND>, c: PCWSTR) -> Option<HWND> { unsafe { FindWindowExW(pai, dep, c, None) }.ok().filter(|h| !h.is_invalid()) }

// barra de tarefas original ------------------------------------------------
fn barras() -> Vec<HWND> { let mut v: Vec<HWND> = crate::bandeja::real().into_iter().collect(); let mut h = None; while let Some(n) = achar(None, h, w!("Shell_SecondaryTrayWnd")) { v.push(n); h = Some(n); } v }
fn abd(h: Option<HWND>) -> APPBARDATA { APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: h.unwrap_or_default(), ..Default::default() } }
fn abm(m: u32, d: &mut APPBARDATA) -> usize { unsafe { SHAppBarMessage(m, d) } }
/// O botao Iniciar as vezes continua desenhado sozinho no canto, mesmo com a barra dele escondida. Conforme a versao do Windows ele e uma janela solta ou um filho da barra.
static BOTOES: Mutex<Vec<isize>> = Mutex::new(vec![]);
fn botao(h: HWND, dono: u32) -> bool {
    if dono == 0 || pid(h) != dono || !["Start", "Button"].contains(&classe(h).as_str()) { return false; }
    let r = retangulo(h);
    (r.right - r.left) <= 160 && (r.bottom - r.top) <= 160
}
fn sumir_botao(h: HWND) {
    let mut l = BOTOES.lock().unwrap();
    if !l.contains(&(h.0 as isize)) { let r = retangulo(h); crate::casca::log(&format!("botao Iniciar solto: {} em {},{} {}x{}", classe(h), r.left, r.top, r.right - r.left, r.bottom - r.top)); l.push(h.0 as isize); }
    unsafe { let _ = ShowWindowAsync(h, SW_HIDE); }
}
/// Some com o botao Iniciar da barra escondida, onde quer que ele esteja.
pub fn esconder_botao() {
    let Some(b) = crate::bandeja::real() else { return };
    let dono = pid(b);
    for t in barras() { for c in [w!("Start"), w!("Button")] { let mut k = None; while let Some(h) = achar(Some(t), k, c) { if unsafe { GetWindowLongW(h, GWL_STYLE) } as u32 & WS_VISIBLE.0 != 0 && botao(h, dono) { sumir_botao(h); } k = Some(h); } } }
    for c in [w!("Start"), w!("Button")] { let mut k = None; while let Some(h) = achar(None, k, c) { if visivel(h) && botao(h, dono) { sumir_botao(h); } k = Some(h); } }
    // o que esta mesmo no cantinho de baixo da tela: se nao for nada disso, fica anotado o que e
    let t = principal();
    let h = unsafe { WindowFromPoint(POINT { x: t.left + 22, y: t.bottom - 20 }) };
    if h.is_invalid() || pid(h) != dono { return; }
    let raiz = unsafe { GetAncestor(h, GA_ROOT) };
    if da_mesa(raiz) && !classe(raiz).contains("TrayWnd") { return; }
    if botao(h, dono) { return sumir_botao(h); }
    static VISTO: Mutex<String> = Mutex::new(String::new());
    let r = retangulo(raiz);
    let n = format!("no canto de baixo: {} dentro de {} ({}x{}, visivel {})", classe(h), classe(raiz), r.right - r.left, r.bottom - r.top, visivel(raiz));
    let mut v = VISTO.lock().unwrap();
    if *v != n { crate::casca::log(&n); *v = n; }
}
fn devolver_botao() { for h in std::mem::take(&mut *BOTOES.lock().unwrap()) { let h = HWND(h as *mut _); if existe(h) { unsafe { let _ = ShowWindowAsync(h, SW_SHOWNA); } } } if let Some(b) = crate::bandeja::real() { if let Some(h) = achar(Some(b), None, w!("Start")) { unsafe { let _ = ShowWindowAsync(h, SW_SHOWNA); } } } }
pub fn barra_apareceu() -> bool { barras().iter().any(|h| unsafe { IsWindowVisible(*h) }.as_bool()) }
pub fn esconder_barra() {
    let e = abm(ABM_GETSTATE, &mut abd(None));
    if !dados().join("barra_original.json").exists() { grava("barra_original.json", &json!({"estado": e})); } // se ja existe, veio de uma queda: vale o primeiro
    if e != 1 { let mut d = abd(crate::bandeja::real()); d.lParam = LPARAM(1); abm(ABM_SETSTATE, &mut d); }
    for h in barras() { unsafe { if IsWindowVisible(h).as_bool() { let _ = ShowWindow(h, SW_HIDE); } } }
    esconder_botao();
}
pub fn mostrar_barra() {
    let e = json_de("barra_original.json").and_then(|v| v["estado"].as_i64()).unwrap_or(2);
    let mut d = abd(crate::bandeja::real());
    d.lParam = LPARAM(e as isize);
    abm(ABM_SETSTATE, &mut d);
    some("barra_original.json");
    devolver_botao();
    for h in barras() { unsafe { let _ = ShowWindow(h, SW_SHOW); } }
}
// icones da area de trabalho
fn defview() -> Option<HWND> {
    if let Some(h) = achar(None, None, w!("Progman")).and_then(|p| achar(Some(p), None, w!("SHELLDLL_DefView"))) { return Some(h); }
    let mut k = None;
    loop { k = Some(achar(None, k, w!("WorkerW"))?); if let Some(h) = achar(k, None, w!("SHELLDLL_DefView")) { return Some(h); } }
}
pub fn icones_visiveis() -> bool { defview().and_then(|v| achar(Some(v), None, w!("SysListView32"))).is_some_and(|l| unsafe { IsWindowVisible(l) }.as_bool()) }
pub fn icones(mostrar: bool) { if let Some(v) = defview() { if icones_visiveis() != mostrar { unsafe { SendMessageTimeoutW(v, WM_COMMAND, WPARAM(0x7402), LPARAM(0), SMTO_ABORTIFHUNG, 1000, None); } } } }
// espaco reservado para a barra do topo
pub fn reservar_topo(h: HWND, q: RECT, alt: i32) {
    let mut d = abd(Some(h));
    d.uCallbackMessage = 0x8001;
    abm(ABM_NEW, &mut d);
    d.uEdge = ABE_TOP;
    d.rc = RECT { bottom: q.top + alt, ..q };
    abm(ABM_QUERYPOS, &mut d);
    d.rc.bottom = d.rc.top + alt;
    abm(ABM_SETPOS, &mut d);
}
/// O Windows as vezes perde ou ignora a reserva: confere a area util e as janelas maximizadas, e acerta o que ficou por baixo da barra. Devolve se mexeu em algo.
/// Uma janela que insiste em voltar e deixada em paz depois de tres tentativas. `avisa` conta a mudanca aos outros programas: o Explorador responde mostrando a barra de tarefas de novo, entao em silencio.
pub fn segurar_topo(q: RECT, alt: i32, avisa: bool) -> Option<String> {
    static TENTEI: Mutex<Vec<(isize, u8)>> = Mutex::new(vec![]);
    struct D { q: RECT, f: i32, n: Vec<String> }
    unsafe extern "system" fn cada(h: HWND, l: LPARAM) -> BOOL {
        let d = &mut *(l.0 as *mut D);
        if !IsZoomed(h).as_bool() || minimizada(h) || !tampa(h) || estilo(h) & WS_THICKFRAME.0 == 0 || IsHungAppWindow(h).as_bool() { return true.into(); }
        let r = retangulo(h);
        let (cx, cy, q, f) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2, d.q, d.f);
        if cx < q.left || cx >= q.right || cy < q.top || cy >= q.bottom { return true.into(); } // outro monitor
        let mut t = TENTEI.lock().unwrap();
        let id = h.0 as isize;
        if r.top >= q.top - f - 4 || r.right - r.left < q.right - q.left - 8 { t.retain(|x| x.0 != id); return true.into(); }
        if t.len() > 200 { t.clear(); }
        let k = match t.iter().position(|x| x.0 == id) { Some(k) => k, None => { t.push((id, 0)); t.len() - 1 } };
        if t[k].1 >= 3 { return true.into(); }
        t[k].1 += 1;
        d.n.push(format!("{} estava em {}", base(&exe(h)), r.top));
        let _ = SetWindowPos(h, None, q.left - f, q.top - f, q.right - q.left + 2 * f, q.bottom - q.top + 2 * f, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        true.into()
    }
    unsafe {
        let mut a = area_util();
        let mut o = vec![];
        if a.top < q.top + alt - 1 { o.push(format!("a área começava em {}", a.top)); a.top = q.top + alt; let _ = SystemParametersInfoW(SPI_SETWORKAREA, 0, Some(&mut a as *mut _ as *mut _), if avisa { SPIF_SENDCHANGE } else { SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0) }); }
        let mut d = D { q: a, f: GetSystemMetrics(SM_CXSIZEFRAME) + GetSystemMetrics(SM_CXPADDEDBORDER), n: vec![] };
        let _ = EnumWindows(Some(cada), LPARAM(&mut d as *mut _ as isize));
        o.extend(d.n);
        (!o.is_empty()).then(|| o.join(", "))
    }
}
pub fn liberar_topo(h: HWND) { abm(ABM_REMOVE, &mut abd(Some(h))); }
pub fn area_util() -> RECT { let mut r = RECT::default(); unsafe { let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut r as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); } r }

/// Desfoque do Windows atras da janela.
pub fn vidro(h: HWND, on: bool) {
    #[repr(C)] struct A(i32, i32, u32, i32);
    #[repr(C)] struct C(i32, *mut A, usize);
    unsafe {
        let Some(f) = GetModuleHandleW(w!("user32")).ok().and_then(|m| GetProcAddress(m, s!("SetWindowCompositionAttribute"))) else { return };
        let f: extern "system" fn(HWND, *mut C) -> BOOL = std::mem::transmute(f);
        let mut a = A(if on { 3 } else { 0 }, 0, 0, 0);
        let _ = f(h, &mut C(19, &mut a, size_of::<A>()));
    }
}

// janelas dos outros ---------------------------------------------------------
pub const SHELL: &[&str] = &["#32769", "Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd", "Windows.UI.Core.CoreWindow", "NotifyIconOverflowWindow"];
pub fn da_mesa(h: HWND) -> bool { SHELL.contains(&classe(h).as_str()) }
pub fn titulo(h: HWND) -> String { let mut b = [0u16; 300]; let n = unsafe { GetWindowTextW(h, &mut b) } as usize; String::from_utf16_lossy(&b[..n]) }
pub fn pid(h: HWND) -> u32 { let mut p = 0; unsafe { GetWindowThreadProcessId(h, Some(&mut p)); } p }
pub fn exe_pid(p: u32) -> String {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, p) else { return String::new() };
        let (mut b, mut n) = ([0u16; 1024], 1024u32);
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(h);
        if ok { String::from_utf16_lossy(&b[..n as usize]) } else { String::new() }
    }
}
pub fn exe(h: HWND) -> String {
    static C: LazyLock<Mutex<HashMap<(isize, u32), String>>> = LazyLock::new(Default::default);
    let k = (h.0 as isize, pid(h));
    let mut c = C.lock().unwrap();
    if c.len() > 500 { c.clear(); }
    c.entry(k).or_insert_with(|| exe_pid(k.1)).clone()
}
pub fn base(e: &str) -> String { let b = e.replace('/', "\\"); let b = b.rsplit('\\').next().unwrap_or("").to_lowercase(); b.strip_suffix(".exe").unwrap_or(&b).to_string() }
/// Nome de exibicao do programa (Brave Browser, Discord...).
pub fn nome_app(e: &str) -> String {
    static C: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Default::default);
    if let Some(n) = C.lock().unwrap().get(e) { return n.clone(); }
    use windows::Win32::Storage::FileSystem::*;
    let mut o = e.rsplit('\\').next().unwrap_or("").to_string();
    if o.to_lowercase().ends_with(".exe") { o.truncate(o.len() - 4); }
    unsafe {
        let c = HSTRING::from(e);
        let n = GetFileVersionInfoSizeW(&c, None);
        let mut b = vec![0u8; n as usize];
        if n > 0 && GetFileVersionInfoW(&c, None, n, b.as_mut_ptr() as *mut _).is_ok() {
            let (mut p, mut t) = (std::ptr::null_mut(), 0u32);
            if VerQueryValueW(b.as_ptr() as *const _, w!("\\VarFileInfo\\Translation"), &mut p, &mut t).as_bool() && t >= 4 {
                let (x, y) = (*(p as *const u16), *(p as *const u16).add(1));
                if VerQueryValueW(b.as_ptr() as *const _, &HSTRING::from(format!("\\StringFileInfo\\{x:04x}{y:04x}\\FileDescription")), &mut p, &mut t).as_bool() && t > 1 {
                    let v = String::from_utf16_lossy(std::slice::from_raw_parts(p as *const u16, t as usize)).trim_end_matches('\0').trim().to_string();
                    if v.chars().count() > 1 && v.chars().count() < 40 { o = v; }
                }
            }
        }
    }
    let mut k = o.chars();
    let o = k.next().map_or(String::new(), |c| c.to_uppercase().collect::<String>() + k.as_str());
    C.lock().unwrap().insert(e.into(), o.clone());
    o
}
fn estilo(h: HWND) -> u32 { unsafe { GetWindowLongPtrW(h, GWL_STYLE) as u32 } }
fn ex(h: HWND) -> u32 { unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 } }
fn por_ex(h: HWND, v: u32) { unsafe { SetWindowLongPtrW(h, GWL_EXSTYLE, v as isize); } }
fn dono(h: HWND) -> bool { unsafe { GetWindow(h, GW_OWNER) }.is_ok_and(|x| !x.is_invalid()) }
fn oculta(h: HWND) -> bool { let mut c = 0u32; unsafe { let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut c as *mut _ as *mut _, 4); } c != 0 }
pub fn todas() -> Vec<HWND> { extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL { unsafe { (*(l.0 as *mut Vec<HWND>)).push(h); } TRUE } let mut v: Vec<HWND> = vec![]; unsafe { let _ = EnumWindows(Some(cb), LPARAM(&mut v as *mut _ as isize)); } v }
#[derive(Clone, Debug)] pub struct Jan { pub h: isize, pub exe: String, pub t: String }
/// Janela normal de programa: visivel, com titulo, sem dono.
pub fn comum(h: HWND) -> bool { unsafe { IsWindowVisible(h).as_bool() && !dono(h) && ex(h) & WS_EX_TOOLWINDOW.0 == 0 && !titulo(h).is_empty() && !da_mesa(h) && pid(h) != std::process::id() } }
pub fn janelas() -> Vec<Jan> { todas().into_iter().filter(|h| comum(*h) && !oculta(*h)).map(|h| Jan { h: h.0 as isize, exe: exe(h), t: titulo(h) }).collect() }
/// Janela principal de programa, com moldura e sem dono? Serve antes mesmo de ela aparecer ou ter titulo.
pub fn programa(h: HWND) -> bool { let s = estilo(h); s & WS_CHILD.0 == 0 && s & WS_CAPTION.0 == WS_CAPTION.0 && s & 0x70000 != 0 && ex(h) & 0x2000a0 == 0 && !dono(h) && !da_mesa(h) }
pub fn frente() -> HWND { unsafe { GetForegroundWindow() } }
pub fn existe(h: HWND) -> bool { unsafe { IsWindow(Some(h)) }.as_bool() }
pub fn visivel(h: HWND) -> bool { unsafe { IsWindowVisible(h) }.as_bool() }
pub fn minimizada(h: HWND) -> bool { unsafe { IsIconic(h) }.as_bool() }
pub fn retangulo(h: HWND) -> RECT { let mut r = RECT::default(); unsafe { let _ = GetWindowRect(h, &mut r); } r }
/// Contorno visivel, sem a borda invisivel do Windows 10.
pub fn moldura(h: HWND) -> RECT { let mut r = RECT::default(); if unsafe { DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as *mut _, 16) }.is_err() || r.right <= r.left { return retangulo(h); } r }
pub fn sumida(h: HWND) -> bool { !visivel(h) || oculta(h) }
pub fn principal() -> RECT { unsafe { let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() }; let _ = GetMonitorInfoW(MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY), &mut m); m.rcMonitor } }
/// Janela que de fato aparece na frente: fora as escondidas pelo Windows, as invisiveis e as que so deixam o mouse passar.
pub fn tampa(h: HWND) -> bool { !h.is_invalid() && visivel(h) && !minimizada(h) && !oculta(h) && !da_mesa(h) && pid(h) != std::process::id() && !classe(h).starts_with("VisualClean") && ex(h) & (WS_EX_TRANSPARENT.0 | WS_EX_NOACTIVATE.0) == 0 && camada(h) != Some(0) }
pub fn tela_cheia() -> bool {
    let h = frente();
    if !tampa(h) { return false; }
    if unsafe { IsZoomed(h) }.as_bool() && estilo(h) & WS_THICKFRAME.0 != 0 { return false; } // maximizada nao e tela cheia, mesmo que a barra ainda nao tenha reservado o lugar dela
    unsafe {
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTOPRIMARY), &mut m).as_bool() || m.dwFlags & 1 == 0 { return false; }
        let (a, r) = (retangulo(h), m.rcMonitor);
        a.left <= r.left + 1 && a.top <= r.top + 1 && a.right >= r.right - 1 && a.bottom >= r.bottom - 1
    }
}
/// Painel de outro programa colado no alto da tela (o da AMD, o da NVIDIA, o do Discord): a barra taparia o topo dele.
/// O nosso painel de captura esta aberto?
/// A tela de print, se esta na frente. As barras nao podem passar por cima dela.
pub fn print_aberto() -> Option<HWND> { unsafe { FindWindowW(w!("VisualCleanPrint"), None).ok().filter(|h| !h.is_invalid() && visivel(*h)) } }
pub fn captura_aberta() -> bool { unsafe { FindWindowW(w!("VisualCleanCasca"), w!("PainelCaptura")).is_ok_and(|h| !h.is_invalid() && visivel(h)) } }
pub fn painel_no_alto() -> bool {
    if captura_aberta() { return true; }
    let h = frente();
    if !tampa(h) || estilo(h) & WS_THICKFRAME.0 != 0 && estilo(h) & WS_CAPTION.0 == WS_CAPTION.0 { return false; }
    let (q, t) = (moldura(h), principal());
    q.top <= t.top + 2 && q.bottom - q.top > (t.bottom - t.top) / 3 && q.right > t.left && q.left < t.right && q.right - q.left > 120
}
pub fn no_topo(h: HWND) { unsafe { let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } }
pub fn abaixo_de(h: HWND, cima: HWND) {
    unsafe {
        let mut k = h;
        for _ in 0..12 { match GetWindow(k, GW_HWNDPREV) { Ok(n) if n == cima => return, Ok(n) if !n.is_invalid() => k = n, _ => break } } // so mexe se a ordem estiver errada
        let _ = SetWindowPos(h, Some(cima), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}
pub fn trazer(h: HWND) { unsafe { if IsIconic(h).as_bool() { let _ = ShowWindow(h, SW_RESTORE); } let _ = SetForegroundWindow(h); } }
/// Como `trazer`, mas confere se veio e insiste por outros caminhos. Espera pelo programa: so em linha separada.
pub fn trazer_firme(h: HWND) {
    trazer(h);
    let volta = |ms: u64| { let t = std::time::Instant::now(); while minimizada(h) && t.elapsed().as_millis() < ms as u128 { std::thread::sleep(std::time::Duration::from_millis(15)); } !minimizada(h) };
    if !volta(180) { unsafe { let _ = PostMessageW(Some(h), WM_SYSCOMMAND, WPARAM(SC_RESTORE as usize), LPARAM(0)); } }
    if !volta(300) { unsafe { SwitchToThisWindow(h, true); } }
    if !volta(500) { crate::casca::log(&format!("dock: {} nao voltou do minimizado", base(&exe(h)))); return; }
    if frente() != h { focar(h); }
    if frente() != h { unsafe { SwitchToThisWindow(h, true); } }
}
/// Traz uma janela nossa e da o teclado a ela, mesmo quando o pedido nao veio de um clique nela.
pub fn focar(h: HWND) { unsafe { if SetForegroundWindow(h).as_bool() && frente() == h { return; } keybd_event(0xe8, 0, KEYBD_EVENT_FLAGS(0), 0); keybd_event(0xe8, 0, KEYEVENTF_KEYUP, 0); let _ = SetForegroundWindow(h); } }
/// O programa que a pessoa esta usando: se o dock ou outra janela nossa ficou com a vez, e o de cima da pilha.
fn da_vez() -> HWND {
    let f = frente();
    if minimizada(f) { return HWND::default(); }
    if !f.is_invalid() && pid(f) == std::process::id() { return todas().into_iter().find(|h| comum(*h) && tampa(*h)).unwrap_or_default(); }
    f
}
/// Clique no dock: qual janela vem agora, ou `None` para minimizar a unica.
pub fn proxima(hs: &[isize]) -> Option<HWND> { let f = da_vez().0 as isize; /* a janela que acabou de minimizar as vezes continua como "da frente": minimizar de novo a prendia la */ match hs.iter().position(|h| *h == f) { Some(_) if hs.len() == 1 => None, Some(i) => Some(HWND(hs[(i + 1) % hs.len()] as *mut _)), None => Some(HWND(hs[0] as *mut _)) } }
pub fn minimizar(h: HWND) { unsafe { let _ = ShowWindow(h, SW_MINIMIZE); } }
pub fn fechar(h: HWND) { unsafe { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); } }
pub fn teclas(v: &[VIRTUAL_KEY]) { unsafe { for k in v { keybd_event(k.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0); } for k in v.iter().rev() { keybd_event(k.0 as u8, 0, KEYEVENTF_KEYUP, 0); } } }
pub fn atraso(quando: u32) -> u32 { unsafe { GetTickCount() }.wrapping_sub(quando) }

// fotos ------------------------------------------------------------------
#[derive(Clone)] pub struct Foto { pub px: std::sync::Arc<Vec<u8>>, pub w: i32, pub h: i32 }
fn bits(w: i32, h: i32, f: impl FnOnce(HDC, HDC) -> bool) -> Option<Foto> {
    if w < 8 || h < 8 { return None; }
    unsafe {
        let tela = GetDC(None);
        let dc = CreateCompatibleDC(Some(tela));
        let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut p = std::ptr::null_mut();
        let mut o = None;
        if let Ok(b) = CreateDIBSection(None, &bi, DIB_RGB_COLORS, &mut p, None, 0) {
            let v = SelectObject(dc, b.into());
            let ok = f(dc, tela);
            let _ = GdiFlush();
            if ok { let mut px = std::slice::from_raw_parts(p as *const u8, (w * h * 4) as usize).to_vec(); for a in px.chunks_exact_mut(4) { a[3] = 255; } o = Some(Foto { px: px.into(), w, h }); }
            SelectObject(dc, v);
            let _ = DeleteObject(b.into());
        }
        let _ = DeleteDC(dc);
        ReleaseDC(None, tela);
        o
    }
}
/// Copia um pedaco da tela.
pub fn foto(r: RECT) -> Option<Foto> { let (w, h) = (r.right - r.left, r.bottom - r.top); bits(w, h, |dc, t| unsafe { BitBlt(dc, 0, 0, w, h, Some(t), r.left, r.top, SRCCOPY).is_ok() }) }
/// Foto da janela inteira mesmo invisivel. Pode esperar por ela: so em linha separada.
pub fn imprimir(h: HWND) -> Option<(Foto, RECT)> { if unsafe { IsHungAppWindow(h) }.as_bool() { return None; } let r = retangulo(h); bits(r.right - r.left, r.bottom - r.top, |dc, _| unsafe { windows::Win32::Storage::Xps::PrintWindow(h, dc, windows::Win32::Storage::Xps::PRINT_WINDOW_FLAGS(2)).as_bool() }).map(|f| (f, r)) }
impl Foto {
    pub fn cortar(&self, x: i32, y: i32, w: i32, h: i32) -> Option<Foto> {
        let (x, y) = (x.max(0), y.max(0)); let (w, h) = (w.min(self.w - x), h.min(self.h - y));
        if w < 8 || h < 8 { return None; }
        let mut o = Vec::with_capacity((w * h * 4) as usize);
        for l in y..y + h { let a = ((l * self.w + x) * 4) as usize; o.extend_from_slice(&self.px[a..a + (w * 4) as usize]); }
        Some(Foto { px: o.into(), w, h })
    }
    /// Reduz pela media de blocos.
    pub fn reduzir(&self, w: i32, h: i32) -> Foto {
        let (w, h) = (w.clamp(1, self.w), h.clamp(1, self.h));
        let mut o = vec![0u8; (w * h * 4) as usize];
        for y in 0..h { for x in 0..w {
            let (x0, x1, y0, y1) = (x * self.w / w, ((x + 1) * self.w / w).max(x * self.w / w + 1), y * self.h / h, ((y + 1) * self.h / h).max(y * self.h / h + 1));
            let (px, py) = (((x1 - x0) / 6).max(1), ((y1 - y0) / 6).max(1));
            let (mut s, mut n) = ([0u32; 3], 0u32);
            let mut b = y0; while b < y1 { let mut a = x0; while a < x1 { let i = ((b * self.w + a) * 4) as usize; for c in 0..3 { s[c] += self.px[i + c] as u32; } n += 1; a += px; } b += py; }
            let i = ((y * w + x) * 4) as usize;
            for c in 0..3 { o[i + c] = (s[c] / n) as u8; }
            o[i + 3] = 255;
        } }
        Foto { px: o.into(), w, h }
    }
    /// Desfoque forte e um pouco mais de cor, como o vidro do macOS.
    pub fn embacar(&self, raio: i32) -> Foto {
        let q = self.reduzir(self.w / 4, self.h / 4);
        let (w, h) = (q.w as usize, q.h as usize);
        let mut a: Vec<[f32; 3]> = q.px.chunks_exact(4).map(|p| [p[0] as f32, p[1] as f32, p[2] as f32]).collect();
        let r = raio.max(1) as usize;
        for _ in 0..3 { // tres medias seguidas ficam iguais a um desfoque gaussiano
            for (n, m, pn, pm) in [(h, w, w, 1), (w, h, 1, w)] { for l in 0..n {
                let g = |i: isize| (l * pn) + (i.clamp(0, m as isize - 1) as usize) * pm;
                let velho: Vec<[f32; 3]> = (0..m).map(|i| a[g(i as isize)]).collect();
                let v = |i: isize| velho[i.clamp(0, m as isize - 1) as usize];
                let rr = (r / 2 + 1) as isize;
                let mut s = [0f32; 3];
                for i in -rr..=rr { for c in 0..3 { s[c] += v(i)[c]; } }
                let t = (2 * rr + 1) as f32;
                for i in 0..m as isize { a[g(i)] = std::array::from_fn(|c| s[c] / t); for c in 0..3 { s[c] += v(i + rr + 1)[c] - v(i - rr)[c]; } }
            } }
        }
        let mut o = Vec::with_capacity(w * h * 4);
        for p in a { let l = p[2] * 0.299 + p[1] * 0.587 + p[0] * 0.114; for c in 0..3 { o.push((l + (p[c] - l) * 1.35).clamp(0.0, 255.0) as u8); } o.push(255); }
        Foto { px: o.into(), w: w as i32, h: h as i32 }
    }
}
/// Icone grande de um programa: pontos BGRA comuns.
pub fn icone(e: &str, tam: u32) -> Option<Foto> {
    unsafe {
        let mut hi = HICON::default();
        if SHDefExtractIconW(&HSTRING::from(e), 0, 0, Some(&mut hi), None, tam).0 != 0 || hi.is_invalid() { return None; }
        let r = de_icone(hi);
        let _ = DestroyIcon(hi);
        r
    }
}
/// Um icone escolhido dentro de um arquivo, com o caminho como o Windows guarda (`%SystemRoot%\\...`).
pub fn icone_de(e: &str, n: i32, tam: u32) -> Option<Foto> {
    unsafe {
        let mut b = [0u16; 1024];
        let k = windows::Win32::System::Environment::ExpandEnvironmentStringsW(&HSTRING::from(e), Some(&mut b)) as usize;
        let e = if k > 1 && k <= b.len() { String::from_utf16_lossy(&b[..k - 1]) } else { e.to_string() };
        let mut hi = HICON::default();
        if SHDefExtractIconW(&HSTRING::from(e), n, 0, Some(&mut hi), None, tam).0 != 0 || hi.is_invalid() { return None; }
        let r = de_icone(hi);
        let _ = DestroyIcon(hi);
        r
    }
}
/// Desenho grande de qualquer arquivo ou pasta, como o Explorador faria, sem a setinha de atalho.
pub fn desenho_de(e: &str) -> Option<Foto> {
    use windows::Win32::Graphics::Gdi::*;
    unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(e), None).ok()?;
        let bm = f.GetImage(SIZE { cx: 256, cy: 256 }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK).ok()?;
        let mut b = BITMAP::default();
        let mut o = None;
        if GetObjectW(bm.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as *mut _)) > 0 && b.bmWidth > 0 && b.bmWidth <= 1024 {
            let (w, h) = (b.bmWidth, b.bmHeight.abs());
            let mut bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut p = vec![0u8; (w * h * 4) as usize];
            let dc = GetDC(None);
            let n = GetDIBits(dc, bm, 0, h as u32, Some(p.as_mut_ptr() as *mut _), &mut bi, DIB_RGB_COLORS);
            ReleaseDC(None, dc);
            if n > 0 { for c in p.chunks_exact_mut(4) { let a = c[3] as u32; if a > 0 && a < 255 { for k in 0..3 { c[k] = (c[k] as u32 * 255 / a).min(255) as u8; } } } o = Some(Foto { px: p.into(), w, h }); } // vem multiplicado
        }
        let _ = DeleteObject(bm.into());
        o
    }
}
/// O icone que o Explorador mostra para um arquivo ou atalho.
pub fn icone_arquivo(e: &str) -> Option<Foto> {
    unsafe {
        let mut i = SHFILEINFOW::default();
        if SHGetFileInfoW(&HSTRING::from(e), Default::default(), Some(&mut i), size_of::<SHFILEINFOW>() as u32, SHGFI_ICON | SHGFI_LARGEICON) == 0 || i.hIcon.is_invalid() { return None; }
        let r = de_icone(i.hIcon);
        let _ = DestroyIcon(i.hIcon);
        r
    }
}
pub unsafe fn de_icone(hi: HICON) -> Option<Foto> {
    let mut i = ICONINFO::default();
    GetIconInfo(hi, &mut i).ok()?;
    let mut b = BITMAP::default();
    let mut o = None;
    if !i.hbmColor.is_invalid() && GetObjectW(i.hbmColor.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as *mut _)) > 0 && b.bmWidth > 0 && b.bmWidth <= 512 {
        let (w, h) = (b.bmWidth, b.bmHeight.abs());
        let ler = |bm: HBITMAP| { let mut bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() }; let mut p = vec![0u8; (w * h * 4) as usize]; let dc = GetDC(None); let n = GetDIBits(dc, bm, 0, h as u32, Some(p.as_mut_ptr() as *mut _), &mut bi, DIB_RGB_COLORS); ReleaseDC(None, dc); (n > 0).then_some(p) };
        if let Some(mut p) = ler(i.hbmColor) {
            if p.iter().skip(3).step_by(4).all(|a| *a == 0) { // icone antigo: a transparencia vem na mascara
                let m = ler(i.hbmMask);
                for (k, c) in p.chunks_exact_mut(4).enumerate() { c[3] = if m.as_ref().is_some_and(|m| m[k * 4] > 127) { 0 } else { 255 }; }
            }
            o = Some(Foto { px: p.into(), w, h });
        }
    }
    let _ = DeleteObject(i.hbmColor.into()); let _ = DeleteObject(i.hbmMask.into());
    o
}

// transparencia e animacao das janelas dos outros --------------------------
/// Programas que podem ficar transparentes, cada grupo com o seu interruptor.
pub const GRUPOS: &[(&str, &[&str])] = &[("transp_explorador", &["explorer"]), ("transp_notas", &["notepad"]), ("transp_terminal", &["windowsterminal", "powershell", "cmd"]), ("transp_config", &["applicationframehost"]), ("transp_outros", &["mspaint", "regedit", "mmc", "control"])];
pub static FORA: LazyLock<Mutex<Vec<&'static str>>> = LazyLock::new(Default::default);
pub static NOSSAS: LazyLock<Mutex<HashSet<isize>>> = LazyLock::new(Default::default);
pub fn nossa(h: HWND) -> bool { NOSSAS.lock().unwrap().contains(&(h.0 as isize)) }
/// 100 devolve a janela ao normal. So mexe nas que nao eram transparentes por conta propria.
pub fn transparente(h: HWND, pct: i64) {
    let e = ex(h);
    unsafe {
        if pct >= 100 { if NOSSAS.lock().unwrap().remove(&(h.0 as isize)) { let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA); por_ex(h, e & !WS_EX_LAYERED.0); } return; }
        if e & WS_EX_LAYERED.0 != 0 && !nossa(h) { return; }
        if e & WS_EX_LAYERED.0 == 0 { por_ex(h, e | WS_EX_LAYERED.0); }
        NOSSAS.lock().unwrap().insert(h.0 as isize);
        let _ = SetLayeredWindowAttributes(h, COLORREF(0), (2.55 * pct as f32) as u8, LWA_ALPHA);
    }
}
/// Opacidade atual, ou `None` se o programa desenha a propria transparencia.
pub fn camada(h: HWND) -> Option<u8> {
    if ex(h) & WS_EX_LAYERED.0 == 0 { return Some(255); }
    let (mut v, mut f) = (255u8, LAYERED_WINDOW_ATTRIBUTES_FLAGS(0));
    (unsafe { GetLayeredWindowAttributes(h, None, Some(&mut v), Some(&mut f)) }.is_ok() && f == LWA_ALPHA).then_some(v)
}
pub fn propria(h: HWND) -> bool { ex(h) & WS_EX_LAYERED.0 != 0 }
pub fn alfa(h: HWND, v: f32, manter: bool) {
    let e = ex(h);
    if e & WS_EX_LAYERED.0 == 0 { por_ex(h, e | WS_EX_LAYERED.0); }
    unsafe { let _ = SetLayeredWindowAttributes(h, COLORREF(0), v.round().clamp(0.0, 255.0) as u8, LWA_ALPHA); }
    if v >= 255.0 && !manter { por_ex(h, ex(h) & !WS_EX_LAYERED.0); }
}
fn da_lista(h: HWND, e: &str) -> bool { let b = base(e); GRUPOS.iter().any(|g| g.1.contains(&b.as_str())) && (b != "explorer" || classe(h) == "CabinetWClass") }
pub fn pode_transparente(h: HWND, e: &str) -> bool { da_lista(h, e) && !FORA.lock().unwrap().contains(&base(e).as_str()) }
pub fn opacas(tudo: bool) {
    if tudo { for j in janelas() { let h = HWND(j.h as *mut _); if da_lista(h, &j.exe) && propria(h) { NOSSAS.lock().unwrap().insert(j.h); } } } // depois de uma queda ninguem lembra quais eram
    let l: Vec<isize> = NOSSAS.lock().unwrap().iter().copied().collect();
    for h in l { let h = HWND(h as *mut _); if existe(h) { transparente(h, 100); } }
    NOSSAS.lock().unwrap().clear();
}
/// Depois de uma queda: devolve toda janela que tenha ficado com a nossa marca de invisivel (opacidade 1).
pub fn desesconder() { for h in todas() { if propria(h) && camada(h) == Some(1) { unsafe { let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA); } } } }

// efeitos do Windows, Explorador e faixas de aviso ---------------------------
const LIGAR: [u32; 10] = [0x103E, 0x1042, 0x1002, 0x1012, 0x1004, 0x1006, 0x1014, 0x1016, 0x1018, 0x1024]; // menus, listas, dicas e sombras com movimento
fn spi(n: u32) -> i64 { let mut b = 0i32; unsafe { let _ = SystemParametersInfoW(SYSTEM_PARAMETERS_INFO_ACTION(n), 0, Some(&mut b as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); } b as i64 }
fn por_spi(n: u32, v: i64) { unsafe { let _ = SystemParametersInfoW(SYSTEM_PARAMETERS_INFO_ACTION(n + 1), 0, Some(v as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); } }
fn anim_min(v: Option<i32>) -> i32 { unsafe { let mut a = ANIMATIONINFO { cbSize: 8, iMinAnimate: v.unwrap_or(0) }; let _ = SystemParametersInfoW(if v.is_some() { SPI_SETANIMATION } else { SPI_GETANIMATION }, 8, Some(&mut a as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); a.iMinAnimate } }
pub fn efeitos(on: bool) {
    const F: &str = "efeitos_originais.json";
    if on {
        if !dados().join(F).exists() { let mut m = Map::new(); for n in LIGAR { m.insert(n.to_string(), json!(spi(n))); } grava(F, &json!({"min": anim_min(None), "ui": m})); }
        for n in LIGAR { por_spi(n, 1); }
        anim_min(Some(0)); // a nossa entra no lugar
    } else if let Some(o) = json_de(F) {
        anim_min(Some(o["min"].as_i64().unwrap_or(1) as i32));
        for n in LIGAR.iter().skip(1).chain([&LIGAR[0]]) { if let Some(v) = o["ui"][n.to_string()].as_i64() { por_spi(*n, v); } }
        some(F);
    }
}
pub fn explorador_limpo(on: bool) {
    const F: &str = "explorador_original.json";
    const C: [(&str, &str, u32); 2] = [(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Ribbon", "MinimizedStateTabletModeOff", 1), (r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "ShowStatusBar", 0)];
    if on {
        if !dados().join(F).exists() { grava(F, &json!(C.map(|c| reg::dw(Raiz::U, c.0, c.1)))); }
        for (c, n, v) in C { let _ = reg::por(Raiz::U, c, n, Some(&Val::Dw(v))); }
    } else if let Some(o) = json_de(F) {
        for (k, (c, n, _)) in C.iter().enumerate() { let _ = reg::por(Raiz::U, c, n, o[k].as_i64().map(|v| Val::Dw(v as u32)).as_ref()); }
        some(F);
    }
}
/// Desliga so a faixa que pula na tela, programa por programa. O aviso continua chegando na central, de onde a ilha le.
pub fn faixas(calar: bool, apps: &HashSet<String>) {
    const F: &str = "faixas_originais.json";
    const A: &str = r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings";
    let mut velho = json_de(F).and_then(|v| v.as_object().cloned()).unwrap_or_default();
    let volta = |a: &str, v: &Value| { let _ = reg::por(Raiz::U, &format!("{A}\\{a}"), "ShowBanner", v.as_i64().map(|v| Val::Dw(v as u32)).as_ref()); };
    if !calar { for (a, v) in &velho { volta(a, v); } some(F); return; }
    let dc = |a: &String| a.to_lowercase().contains("discord"); // o Discord avisa e toca do jeito dele
    let mut mexeu = false;
    for a in velho.keys().filter(|a| dc(a)).cloned().collect::<Vec<_>>() { if let Some(v) = velho.remove(&a) { volta(&a, &v); mexeu = true; } }
    let mut todos: HashSet<String> = reg::subs(Raiz::U, A).into_iter().collect();
    todos.extend(apps.iter().cloned());
    let mudar: Vec<String> = todos.into_iter().filter(|a| !dc(a) && reg::dw(Raiz::U, &format!("{A}\\{a}"), "ShowBanner") != Some(0)).collect();
    for a in &mudar { if !velho.contains_key(a) { velho.insert(a.clone(), json!(reg::dw(Raiz::U, &format!("{A}\\{a}"), "ShowBanner"))); } }
    if mudar.is_empty() && !mexeu { return; }
    grava(F, &Value::Object(velho)); // guarda antes de mexer
    for a in &mudar { let _ = reg::por(Raiz::U, &format!("{A}\\{a}"), "ShowBanner", Some(&Val::Dw(0))); }
}
/// Para onde aponta um atalho (.lnk).
pub fn alvo(l: &std::path::Path) -> Option<String> {
    use windows::core::Interface;
    use windows::Win32::System::Com::*;
    unsafe {
        let s: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        s.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(l.as_os_str()), STGM_READ).ok()?;
        let mut b = [0u16; 600];
        s.GetPath(&mut b, std::ptr::null_mut(), 0).ok()?;
        let n = b.iter().position(|c| *c == 0)?;
        Some(String::from_utf16_lossy(&b[..n])).filter(|s| !s.is_empty())
    }
}
#[allow(dead_code)] type _H = HIMAGELIST;
