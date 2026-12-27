//! O que cada atalho faz.
use crate::{barra, regras, terminal};
use serde_json::json;
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Dwm::*, Gdi::*};
use windows::Win32::Media::Audio::{Endpoints::IAudioEndpointVolume, *};
use windows::Win32::System::{Com::*, Shutdown::LockWorkStation};
use windows::Win32::UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*};

/// Abre programa, pasta, arquivo ou site.
pub fn abrir(a: &str, arg: &str) -> bool { unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(a), &HSTRING::from(arg), None, SW_SHOWNORMAL).0 as isize > 32 } }
/// Abre uma pasta e confere se a janela apareceu mesmo. O Explorador e a barra do Windows sao o mesmo programa: quando ele trava, nada abre e ninguem avisa.
pub fn explorador() {
    std::thread::spawn(|| unsafe {
        use windows::Win32::UI::WindowsAndMessaging::*;
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        let quantas = || crate::win::janelas().iter().filter(|j| crate::win::base(&j.exe) == "explorer").count();
        let antes = quantas();
        let espera = |s: u64| { let t = std::time::Instant::now(); while t.elapsed().as_secs() < s { std::thread::sleep(std::time::Duration::from_millis(150)); if quantas() > antes { return true; } } false };
        abrir("explorer.exe", "");
        if espera(4) { return; }
        let preso = FindWindowW(w!("Shell_TrayWnd"), None).map_or(true, |h| IsHungAppWindow(h).as_bool());
        crate::casca::log(&format!("explorador: nao abriu em 4 s{}", if preso { ", e o Windows Explorer esta travado" } else { "" }));
        if !preso { abrir("explorer.exe", "shell:MyComputerFolder"); if espera(4) { crate::casca::log("explorador: abriu na segunda tentativa"); return; } }
        crate::casca::avisar(crate::casca::Ev::Explorador);
    });
}
/// Fecha e abre o Explorador do Windows. As pastas abertas fecham.
pub fn reiniciar_explorador() {
    std::thread::spawn(|| {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("taskkill").args(["/f", "/im", "explorer.exe"]).creation_flags(0x0800_0000).status();
        std::thread::sleep(std::time::Duration::from_millis(700));
        let _ = std::process::Command::new(format!("{}\\explorer.exe", std::env::var("WINDIR").unwrap_or("C:\\Windows".into()))).spawn();
        crate::casca::log("explorador: reiniciado");
    });
}
/// Abre a pasta com o arquivo ja escolhido.
pub fn mostrar(p: &std::path::Path) { let _ = abrir("explorer.exe", &format!("/select,\"{}\"", p.display())); }
pub fn abrir_adm(a: &str, arg: &str) -> bool { unsafe { ShellExecuteW(None, w!("runas"), &HSTRING::from(a), &HSTRING::from(arg), None, SW_SHOWNORMAL).0 as isize > 32 } }
pub fn apertar(v: VIRTUAL_KEY) {
    let k = |f| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: v, wScan: 0, dwFlags: f, time: 0, dwExtraInfo: 0 } } };
    unsafe { SendInput(&[k(KEYBD_EVENT_FLAGS(0)), k(KEYEVENTF_KEYUP)], size_of::<INPUT>() as i32); }
}
fn frente() -> Option<HWND> { let f = unsafe { GetForegroundWindow() }; let c = regras::classe(f); (!f.is_invalid() && !["Progman", "WorkerW", "Shell_TrayWnd"].contains(&c.as_str())).then_some(f) }
/// Encaixa a janela numa parte da area livre, descontando a borda invisivel do Windows.
fn encaixar(h: HWND, f: impl FnOnce(RECT, i32, i32) -> (i32, i32, i32, i32)) {
    unsafe {
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m);
        if IsZoomed(h).as_bool() { let _ = ShowWindow(h, SW_RESTORE); }
        let (mut a, mut b) = (RECT::default(), RECT::default());
        let _ = GetWindowRect(h, &mut a);
        if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut b as *mut _ as *mut _, 16).is_err() || b.right <= b.left { b = a; }
        let (x, y, l, t) = f(m.rcWork, b.right - b.left, b.bottom - b.top);
        let _ = SetWindowPos(h, None, x - (b.left - a.left), y - (b.top - a.top), l + (b.left - a.left) + (a.right - b.right), t + (b.top - a.top) + (a.bottom - b.bottom), SWP_NOZORDER | SWP_NOACTIVATE);
    }
}
fn mic() {
    let f = || -> windows::core::Result<()> { unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let v: IAudioEndpointVolume = en.GetDefaultAudioEndpoint(eCapture, eCommunications)?.Activate(CLSCTX_ALL, None)?;
        let m = !v.GetMute()?.as_bool();
        v.SetMute(m, std::ptr::null())?;
        dizer(if m { "Microfone mudo" } else { "Microfone ligado" });
        Ok(())
    } };
    let _ = f();
}
/// Recado curto na ilha (ela le este arquivo) .
fn dizer(s: &str) { let _ = std::fs::write(crate::ajustes::dados().join("recado.txt"), s); }

pub fn fazer(k: &str) {
    match k {
        "topo" => if let Some(h) = frente() { unsafe {
            let on = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 == 0;
            let _ = SetWindowPos(h, Some(if on { HWND_TOPMOST } else { HWND_NOTOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            dizer(if on { "Janela fixada por cima" } else { "Janela solta" });
        } },
        "centro" => if let Some(h) = frente() { encaixar(h, |m, l, t| { let (l, t) = (l.min(m.right - m.left), t.min(m.bottom - m.top)); (m.left + (m.right - m.left - l) / 2, m.top + (m.bottom - m.top - t) / 2, l, t) }); },
        "esquerda" | "direita" => if let Some(h) = frente() { encaixar(h, |m, _, _| { let l = (m.right - m.left) / 2; (if k == "direita" { m.left + l } else { m.left }, m.top, l, m.bottom - m.top) }); },
        "vidro" => if let Some(h) = frente() { unsafe {
            let e = GetWindowLongPtrW(h, GWL_EXSTYLE);
            let (mut a, mut f) = (255u8, LAYERED_WINDOW_ATTRIBUTES_FLAGS(0));
            let meio = e as u32 & WS_EX_LAYERED.0 != 0 && GetLayeredWindowAttributes(h, None, Some(&mut a), Some(&mut f)).is_ok() && a < 250;
            SetWindowLongPtrW(h, GWL_EXSTYLE, e | WS_EX_LAYERED.0 as isize);
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), if meio { 255 } else { (regras::n(&regras::ler(), "vidro_forca", 82).clamp(20, 98) * 255 / 100) as u8 }, LWA_ALPHA);
        } },
        "dock" | "barra" | "ilha" => { let mut c = barra::Cfg::ler(); let n = format!("mostra_{k}"); let v = c.b(&n, true); c.por(&[(&n, json!(!v))]); }
        "icones" => { let mut c = barra::Cfg::ler(); let v = c.b("esconder_icones", false); c.por(&[("esconder_icones", json!(!v))]); }
        "modo" => { let mut c = barra::Cfg::ler(); let v = if c.s("modo", "escuro") == "claro" { "escuro" } else { "claro" }; c.por(&[("modo", json!(v))]); }
        "tarefas" => { let _ = std::fs::write(crate::ajustes::dados().join("pedido.txt"), "tarefas"); if !barra::rodando() { abrir("taskmgr.exe", ""); } }
        "tocar" => apertar(VK_MEDIA_PLAY_PAUSE), "musica_prox" => apertar(VK_MEDIA_NEXT_TRACK), "musica_ant" => apertar(VK_MEDIA_PREV_TRACK),
        "mic" => mic(),
        "memoria" => { std::thread::spawn(|| { let a = crate::memoria::ler().livre; let _ = crate::memoria::limpar(); let b = crate::memoria::ler().livre; dizer(&format!("{} MB liberados", b.saturating_sub(a) / 1048576)); }); }
        "bloquear" => unsafe { let _ = LockWorkStation(); },
        "apagar_tela" => { std::thread::spawn(|| { std::thread::sleep(std::time::Duration::from_millis(600)); unsafe { let _ = PostMessageW(Some(HWND_BROADCAST), WM_SYSCOMMAND, WPARAM(SC_MONITORPOWER as usize), LPARAM(2)); } }); }
        "terminal" => terminal::suspenso(), "terminal_novo" => terminal::abrir(false), "terminal_adm" => terminal::abrir(true),
        _ => {}
    }
}

/// O arquivo ainda pode estar sendo fechado pelo player: tenta por um segundo.
pub fn insistir<T>(mut f: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> { for _ in 0..9 { if let Ok(x) = f() { return Ok(x); } std::thread::sleep(std::time::Duration::from_millis(110)); } f() }
pub fn para_lixeira(p: &std::path::Path) -> bool {
    use windows::Win32::UI::Shell::*;
    let mut w: Vec<u16> = p.to_string_lossy().encode_utf16().collect(); w.extend([0, 0]);
    let mut o = SHFILEOPSTRUCTW { wFunc: FO_DELETE, pFrom: windows::core::PCWSTR(w.as_ptr()), fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI).0 as u16, ..Default::default() };
    unsafe { SHFileOperationW(&mut o) == 0 && !p.exists() }
}

