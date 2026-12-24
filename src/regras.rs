//! Quando o papel de parede deve continuar, ficar mudo, pausar ou parar. As mesmas regras do Wallpaper Engine.
use crate::ajustes::dados;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Instant;
use windows::core::{w, Interface, BOOL, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Dwm::*, Gdi::*};
use windows::Win32::Media::Audio::{Endpoints::IAudioMeterInformation, *};
use windows::Win32::System::{Com::*, Power::*, StationsAndDesktops::*, Threading::*};
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Ac { Nada, Mudo, Pausar, Parar }
pub const ACOES: &[(&str, &str)] = &[("nada", "Continuar"), ("mudo", "Mudo"), ("pausar", "Pausar"), ("parar", "Parar")];
/// chave, padrao
pub const PADRAO: &[(&str, &str)] = &[("foco", "nada"), ("max", "pausar"), ("cheia", "pausar"), ("audio", "nada"), ("tela", "pausar"), ("bateria", "nada"), ("encaixe", "cobrir"), ("lista", "0"), ("video_qualidade", "boa"), ("lista_de", "todos"), ("ordem", "seguida"), ("cena_res", "auto")];
fn ac(s: &str) -> Ac { match s { "mudo" => Ac::Mudo, "pausar" => Ac::Pausar, "parar" => Ac::Parar, _ => Ac::Nada } }

fn arq() -> std::path::PathBuf { dados().join("papel_ajustes.json") }
pub fn hora() -> Option<std::time::SystemTime> { std::fs::metadata(arq()).and_then(|m| m.modified()).ok() }
pub fn ler() -> Value { std::fs::read_to_string(arq()).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).filter(|v| v.is_object()).unwrap_or(json!({})) }
pub fn por(k: &str, v: Value) { let mut c = ler(); c[k] = v; let t = dados().join("papel_ajustes.novo"); if std::fs::write(&t, serde_json::to_string_pretty(&c).unwrap()).is_ok() { let _ = std::fs::rename(t, arq()); } }
pub fn s(c: &Value, k: &str) -> String { c[k].as_str().map(|x| x.to_string()).unwrap_or_else(|| PADRAO.iter().find(|p| p.0 == k).map_or("", |p| p.1).to_string()) }
pub fn n(c: &Value, k: &str, d: i64) -> i64 { c[k].as_i64().unwrap_or(d) }

/// O Windows avisa quando desliga o monitor (WM_POWERBROADCAST na janela registrada).
pub static APAGADA: AtomicBool = AtomicBool::new(false);
pub fn ouvir_tela(h: HWND) { unsafe { let _ = RegisterPowerSettingNotification(HANDLE(h.0), &windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE); } }
pub fn energia_msg(wp: WPARAM, lp: LPARAM) { if wp.0 as u32 == PBT_POWERSETTINGCHANGE && lp.0 != 0 { unsafe { let p = &*(lp.0 as *const POWERBROADCAST_SETTING); if p.PowerSetting == windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE { APAGADA.store(p.Data[0] == 0, Relaxed); } } } }

fn exe_do(pid: u32) -> String {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let (mut b, mut n) = ([0u16; 600], 600u32);
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(h);
        if ok { String::from_utf16_lossy(&b[..n as usize]).rsplit('\\').next().unwrap_or("").trim_end_matches(".exe").to_lowercase() } else { String::new() }
    }
}
pub fn classe(h: HWND) -> String { let mut b = [0u16; 80]; let n = unsafe { GetClassNameW(h, &mut b) } as usize; String::from_utf16_lossy(&b[..n]) }
fn da_mesa(h: HWND) -> bool { let c = classe(h); (unsafe { GetDesktopWindow() } == h) || c.starts_with("VisualClean") && c != "VisualCleanApp" || ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd", "#32769"].contains(&c.as_str()) }

/// Janelas de verdade que ocupam um monitor: (janela, maximizada?, tela cheia?).
struct Achados { telas: Vec<RECT>, max: Vec<bool>, cheia: Vec<bool>, meu: u32 }
extern "system" fn olhar(h: HWND, l: LPARAM) -> BOOL {
    unsafe {
        let a = &mut *(l.0 as *mut Achados);
        if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() { return TRUE; }
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
        if ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0 | WS_EX_TRANSPARENT.0) != 0 || da_mesa(h) { return TRUE; } // dock, ilha e sobreposicoes nao contam
        let mut q = RECT::default();
        if GetWindowRect(h, &mut q).is_err() { return TRUE; }
        let z = IsZoomed(h).as_bool();
        for (i, t) in a.telas.iter().enumerate() {
            let cobre = q.left <= t.left && q.top <= t.top && q.right >= t.right && q.bottom >= t.bottom;
            let nele = { let (cx, cy) = ((q.left + q.right) / 2, (q.top + q.bottom) / 2); cx >= t.left && cx < t.right && cy >= t.top && cy < t.bottom };
            if !(cobre || z && nele) || a.max[i] && a.cheia[i] { continue; }
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            let mut oculta = 0u32; // apps da Store abertos em segundo plano
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut oculta as *mut _ as *mut _, 4);
            if pid == a.meu || oculta != 0 { continue; }
            let borda = GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0;
            if cobre && !(z && borda) { a.cheia[i] = true; } else { a.max[i] = true; }
        }
    }
    TRUE
}
/// Quantas vezes por segundo a tela principal se atualiza.
pub fn hertz() -> f64 {
    use windows::Win32::Graphics::Gdi::*;
    let mut d = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
    let v = unsafe { EnumDisplaySettingsW(None, ENUM_CURRENT_SETTINGS, &mut d) }.as_bool().then_some(d.dmDisplayFrequency).unwrap_or(0);
    if (24..=600).contains(&v) { v as f64 } else { 60.0 }
}
pub fn telas() -> Vec<RECT> {
    extern "system" fn cb(_: HMONITOR, _: HDC, r: *mut RECT, l: LPARAM) -> BOOL { unsafe { (*(l.0 as *mut Vec<RECT>)).push(*r); } TRUE }
    let mut v: Vec<RECT> = vec![];
    unsafe { let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut v as *mut _ as isize)); }
    v
}
/// Algum outro programa esta fazendo som agora?
fn tocando() -> bool {
    let f = || -> windows::core::Result<bool> { unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let m: IAudioSessionManager2 = en.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
        let l = m.GetSessionEnumerator()?;
        for i in 0..l.GetCount()? {
            let c: IAudioSessionControl2 = l.GetSession(i)?.cast()?;
            if c.GetState()? != AudioSessionStateActive || c.IsSystemSoundsSession() == S_OK { continue; }
            if c.cast::<IAudioMeterInformation>()?.GetPeakValue()? < 0.002 { continue; }
            let e = exe_do(c.GetProcessId()?);
            if !["visualclean", "wallpaper64", "wallpaper32", "webwallpaper32", "nvcontainer", ""].contains(&e.as_str()) { return Ok(true); }
        }
        Ok(false)
    } };
    f().unwrap_or(false)
}
fn trancado() -> bool {
    unsafe {
        let Ok(d) = OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) else { return true };
        let _ = CloseDesktop(d);
        false
    }
}

pub struct Vigia { som: (Instant, bool), progs: (Instant, Vec<String>), quieto: Instant }
impl Vigia {
    pub fn novo() -> Vigia { let v = Instant::now().checked_sub(std::time::Duration::from_secs(60)).unwrap_or(Instant::now()); Vigia { som: (v, false), progs: (v, vec![]), quieto: v } }
    /// Uma acao por monitor.
    pub fn ver(&mut self, telas: &[RECT], c: &Value) -> Vec<Ac> {
        let r = |k| ac(&s(c, k));
        let mut geral = Ac::Nada;
        let f = unsafe { GetForegroundWindow() };
        let frente = !f.is_invalid() && !da_mesa(f) && !unsafe { IsIconic(f) }.as_bool();
        if frente { geral = geral.max(r("foco")); }
        if r("audio") != Ac::Nada {
            if self.som.0.elapsed().as_millis() > 700 {
                self.som = (Instant::now(), tocando());
                if self.som.1 { self.quieto = Instant::now(); }
            }
            if self.quieto.elapsed().as_secs() < 3 { geral = geral.max(r("audio")); } // espera 3 s de silencio para nao ficar indo e voltando
        }
        if r("bateria") != Ac::Nada { let mut b = SYSTEM_POWER_STATUS::default(); if unsafe { GetSystemPowerStatus(&mut b) }.is_ok() && b.ACLineStatus == 0 { geral = geral.max(r("bateria")); } }
        if r("tela") != Ac::Nada && (APAGADA.load(Relaxed) || trancado()) { geral = geral.max(r("tela")); }
        let mut a = Achados { telas: telas.to_vec(), max: vec![false; telas.len()], cheia: vec![false; telas.len()], meu: std::process::id() };
        if r("max") != Ac::Nada || r("cheia") != Ac::Nada { unsafe { let _ = EnumWindows(Some(olhar), LPARAM(&mut a as *mut _ as isize)); } }
        let mut out: Vec<Ac> = (0..telas.len()).map(|i| geral.max(if a.cheia[i] { r("cheia") } else if a.max[i] { r("max") } else { Ac::Nada })).collect();
        // regras por programa: a mais forte vale; "continuar" libera, mesmo que outra regra pausasse
        if let Some(l) = c["programas"].as_array().filter(|l| !l.is_empty()) {
            if self.progs.0.elapsed().as_secs() >= 3 { self.progs = (Instant::now(), crate::memoria::processos().into_iter().map(|p| p.1.to_lowercase()).collect()); }
            let mut pid = 0;
            let nf = if frente { unsafe { GetWindowThreadProcessId(f, Some(&mut pid)); } exe_do(pid) } else { String::new() };
            let v: Vec<Ac> = l.iter().filter(|x| { let e = x["exe"].as_str().unwrap_or("").to_lowercase(); if x["quando"] == "frente" { e == nf } else { self.progs.1.contains(&e) } }).map(|x| ac(x["acao"].as_str().unwrap_or("nada"))).collect();
            if v.contains(&Ac::Nada) { out.fill(Ac::Nada); } else if let Some(m) = v.iter().max() { for o in &mut out { *o = (*o).max(*m); } }
        }
        out
    }
}
/// O videoclipe da musica esta no lugar do papel de parede?
pub fn clipe_na_mesa(pai: HWND) -> bool { unsafe { FindWindowExW(Some(pai), None, w!("VisualCleanClipe"), None).is_ok_and(|h| !h.is_invalid() && GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_VISIBLE.0 != 0) } }
