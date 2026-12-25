//! Microfones, saidas de som e monitores, para escolher de onde a captura grava.
use std::sync::Mutex;
use std::time::Instant;
use windows::core::{Result as Res, HSTRING};
use windows::Win32::{Devices::Properties::DEVPKEY_Device_FriendlyName, Foundation::*, Graphics::Gdi::*, Media::Audio::*, System::Com::*};

#[derive(Clone, Copy, PartialEq, Debug)] pub enum Que { Mic, Som, Tela }
impl Que { pub fn chave(self) -> &'static str { match self { Que::Mic => "dev_mic", Que::Som => "dev_som", Que::Tela => "dev_tela" } } }
/// Codigo e nome de cada um. O primeiro e sempre o automatico, com codigo vazio.
pub fn lista(q: Que) -> Vec<(String, String)> {
    static GUARDA: Mutex<Vec<(Que, Instant, Vec<(String, String)>)>> = Mutex::new(vec![]);
    let mut g = GUARDA.lock().unwrap();
    if let Some(x) = g.iter().find(|x| x.0 == q && x.1.elapsed().as_secs() < 4) { return x.2.clone(); }
    let mut l = vec![(String::new(), match q { Que::Tela => "Automático".to_string(), _ => "Padrão do Windows".into() })];
    if q == Que::Tela { l.extend(telas().into_iter().enumerate().map(|(k, t)| (t.0, format!("Monitor {} ({}x{})", k + 1, t.1.right - t.1.left, t.1.bottom - t.1.top)))); }
    else if let Ok(v) = unsafe { som(q == Que::Mic) } { l.extend(v); }
    g.retain(|x| x.0 != q);
    g.push((q, Instant::now(), l.clone()));
    l
}
unsafe fn som(mic: bool) -> Res<Vec<(String, String)>> {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let ds = en.EnumAudioEndpoints(if mic { eCapture } else { eRender }, DEVICE_STATE_ACTIVE)?;
    let mut l = vec![];
    for k in 0..ds.GetCount()? {
        let d = ds.Item(k)?;
        let p = d.GetId()?; let id = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as *const _));
        let ch = PROPERTYKEY { fmtid: DEVPKEY_Device_FriendlyName.fmtid, pid: DEVPKEY_Device_FriendlyName.pid };
        let n = d.OpenPropertyStore(STGM_READ).and_then(|s| s.GetValue(&ch)).map(|v| v.to_string()).unwrap_or_default();
        l.push((id, if n.is_empty() { format!("{} {}", if mic { "Microfone" } else { "Saída" }, k + 1) } else { n }));
    }
    Ok(l)
}
fn telas() -> Vec<(String, RECT)> {
    unsafe extern "system" fn cada(h: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> windows::core::BOOL {
        let v = &mut *(l.0 as *mut Vec<(String, RECT)>);
        let mut m = MONITORINFOEXW::default(); m.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(h, &mut m as *mut _ as *mut MONITORINFO).as_bool() { let n = &m.szDevice; v.push((String::from_utf16_lossy(&n[..n.iter().position(|c| *c == 0).unwrap_or(n.len())]), m.monitorInfo.rcMonitor)); }
        true.into()
    }
    let mut v: Vec<(String, RECT)> = vec![];
    unsafe { let _ = EnumDisplayMonitors(None, None, Some(cada), LPARAM(&mut v as *mut _ as isize)); }
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}
/// O monitor escolhido, se ainda estiver ligado.
pub fn tela(id: &str) -> Option<RECT> { if id.is_empty() { return None; } telas().into_iter().find(|t| t.0 == id).map(|t| t.1) }
/// O que a captura deve usar agora: [microfone, som do PC]. Pode mudar no meio de uma gravacao.
static USO: Mutex<[String; 2]> = Mutex::new([String::new(), String::new()]);
pub fn usar(c: &serde_json::Value) { let s = |k: &str| c[k].as_str().unwrap_or("").to_string(); *USO.lock().unwrap() = [s("dev_mic"), s("dev_som")]; }
/// O aparelho escolhido; se ele foi desligado, o padrao do Windows.
pub unsafe fn abrir(en: &IMMDeviceEnumerator, mic: bool) -> Res<IMMDevice> {
    let id = USO.lock().unwrap()[!mic as usize].clone();
    if !id.is_empty() { if let Ok(d) = en.GetDevice(&HSTRING::from(id)) { if d.GetState().is_ok_and(|s| s == DEVICE_STATE_ACTIVE) { return Ok(d); } } }
    en.GetDefaultAudioEndpoint(if mic { eCapture } else { eRender }, eConsole)
}
