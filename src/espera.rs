//! Uma copia do programa ja carregada (fontes, desenho e placa de video), parada e quase sem memoria, esperando um atalho.
//! Quando ele vem, ela vira o painel, o print, o leque ou os ajustes na hora, e outra copia entra no lugar.
use crate::ui::Ui;
use std::cell::RefCell;
use std::os::windows::process::CommandExt;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::Duration;
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::System::{Com::*, DataExchange::COPYDATASTRUCT, LibraryLoader::GetModuleHandleW, SystemInformation::GetTickCount64, Threading::*};
use windows::Win32::UI::{HiDpi::*, WindowsAndMessaging::*};

thread_local! { static UI: RefCell<Option<Ui>> = const { RefCell::new(None) }; }
static PEDIDO: std::sync::Mutex<Option<Vec<String>>> = std::sync::Mutex::new(None);
static T0: AtomicU64 = AtomicU64::new(0);
static VELHA: AtomicBool = AtomicBool::new(false); // chegou versao nova: esta copia nao serve mais
pub fn tirar_ui() -> Option<Ui> { UI.with(|u| u.borrow_mut().take()) }
fn janela() -> Option<HWND> { unsafe { FindWindowW(w!("VisualCleanEspera"), None).ok().filter(|h| !h.is_invalid()) } }
fn relogio() -> u64 { unsafe { GetTickCount64() } }
/// So as telas que se abrem num toque; os servicos continuam abrindo do jeito comum.
fn serve(a: &[&str]) -> bool { !a.contains(&"--troca") && a.first().is_none_or(|a| ["--painel", "--print", "--seletor", "--pagina", "--gravar"].contains(a)) }
/// Entrega o pedido para a copia pronta. `false`: nao ha nenhuma.
pub fn entregar(a: &[&str]) -> bool {
    if !serve(a) { return false; }
    let Some(h) = janela() else { return false };
    unsafe {
        let mut p = 0;
        GetWindowThreadProcessId(h, Some(&mut p));
        let _ = AllowSetForegroundWindow(p);
        let t = std::iter::once(relogio().to_string()).chain(a.iter().map(|s| s.to_string())).collect::<Vec<_>>().join("\n");
        let c = COPYDATASTRUCT { dwData: 0x6743, cbData: t.len() as u32, lpData: t.as_ptr() as *mut _ };
        let mut r = 0usize;
        SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&c as *const _ as isize), SMTO_ABORTIFHUNG, 250, Some(&mut r)).0 != 0 && r == 1
    }
}
/// Abre a copia que espera, sem pressa, se ainda nao houver uma.
pub fn repor() {
    if janela().is_some() { return; }
    if let Ok(e) = std::env::current_exe() { let _ = std::process::Command::new(e).arg("--espera").creation_flags(0x4000).spawn(); }
}
pub fn dispensar() { if let Some(h) = janela() { unsafe { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); } } }
extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_COPYDATA => {
                let c = &*(lp.0 as *const COPYDATASTRUCT);
                if c.dwData != 0x6743 || c.lpData.is_null() || c.cbData > 4096 || VELHA.load(Relaxed) { return LRESULT(0); }
                let mut p = PEDIDO.lock().unwrap();
                if p.is_some() { return LRESULT(0); } // dois atalhos ao mesmo tempo: o segundo abre do jeito comum
                let t = String::from_utf8_lossy(std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize)).into_owned();
                let mut l = t.split('\n').map(|s| s.to_string());
                T0.store(l.next().and_then(|t| t.parse().ok()).unwrap_or(0), Relaxed);
                *p = Some(l.collect());
                drop(p);
                let _ = PostMessageW(Some(h), WM_APP, WPARAM(0), LPARAM(0));
                LRESULT(1)
            }
            WM_APP | WM_CLOSE => { let _ = DestroyWindow(h); LRESULT(0) }
            WM_DESTROY => { PostQuitMessage(0); LRESULT(0) }
            _ => DefWindowProcW(h, m, wp, lp),
        }
    }
}
/// `--espera`: carrega tudo, encolhe e para. Devolve o que foi pedido, ou `None` para sair.
pub fn esperar() -> Option<Vec<String>> {
    unsafe {
        let m = CreateMutexW(None, false, w!("GustavoCustomizer_espera")).ok()?;
        if GetLastError() == ERROR_ALREADY_EXISTS { return None; }
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let ui = Ui::novo().ok()?;
        UI.with(|u| *u.borrow_mut() = Some(ui.aquecer()));
        let exe = crate::fundo::hora_exe();
        let i = GetModuleHandleW(None).ok()?;
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: i.into(), lpszClassName: w!("VisualCleanEspera"), ..Default::default() });
        let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("VisualCleanEspera"), w!(""), WS_POPUP, 0, 0, 0, 0, None, None, Some(i.into()), None).ok()?;
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        SetTimer(Some(h), 1, 5000, None);
        crate::casca::log(&format!("copia pronta: {}", crate::quedas::peso()));
        let (mut g, mut so) = (MSG::default(), 0);
        while GetMessageW(&mut g, None, 0, 0).as_bool() {
            if g.message == WM_TIMER {
                so = if crate::fundo::aberto() { 0 } else { so + 1 };
                if so > 3 || crate::fundo::hora_exe() != exe { VELHA.store(true, Relaxed); let _ = DestroyWindow(h); }
            }
            DispatchMessageW(&g);
        }
        let _ = CloseHandle(m);
        let _ = SetPriorityClass(GetCurrentProcess(), NORMAL_PRIORITY_CLASS);
        // esperar a esvaziar a fila: o "sair" desta janela nao pode fechar a proxima
        while PeekMessageW(&mut g, None, 0, 0, PM_REMOVE).as_bool() {}
        let p = PEDIDO.lock().unwrap().take()?;
        std::thread::spawn(|| { std::thread::sleep(Duration::from_millis(600)); repor(); });
        Some(p)
    }
}
/// A tela apareceu: anota quanto demorou desde o atalho.
pub fn mostrou(n: &str) {
    let t = T0.swap(0, Relaxed);
    let (t, como) = if t > 0 { (t, "pronta") } else { (std::env::var("GC_T0").ok().and_then(|t| t.parse().ok()).unwrap_or(0), "do zero") };
    if t > 0 { unsafe { std::env::remove_var("GC_T0") }; crate::casca::log(&format!("abriu {n} em {} ms ({como})", relogio().saturating_sub(t))); }
}
pub fn agora() -> String { relogio().to_string() }
