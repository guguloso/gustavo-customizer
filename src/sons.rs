//! Discord sem som: olha o misturador e as notificacoes do Windows, devolve ao normal e anota o que achou em som.log.
use crate::reg::{self, Raiz::U, Val};
use windows::core::{Interface, GUID};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const AV: &str = r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings";
const PUSH: &str = r"Software\Microsoft\Windows\CurrentVersion\PushNotifications";
pub fn e_discord(n: &str) -> bool { n.to_lowercase().starts_with("discord") }
pub fn discord_aberto() -> bool { crate::memoria::processos().iter().any(|p| e_discord(&p.1)) }

/// Devolve o que foi corrigido.
pub fn arrumar() -> Vec<String> {
    let (mut fez, mut nota): (Vec<String>, Vec<String>) = (vec![], vec![]);
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
    let ps = crate::memoria::processos();
    let mut vistos = 0;
    let mut f = || -> windows::core::Result<()> { unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let id = |r| en.GetDefaultAudioEndpoint(eRender, r).and_then(|d| d.GetId()).map(|p| p.to_string().unwrap_or_default()).unwrap_or_default();
        nota.push(format!("saida de som igual a de conversa: {}", id(eConsole) == id(eCommunications)));
        let ds = en.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for k in 0..ds.GetCount()? {
            let Ok(m) = ds.Item(k)?.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { continue };
            let l = m.GetSessionEnumerator()?;
            for i in 0..l.GetCount()? {
                let Ok(c) = l.GetSession(i).and_then(|c| c.cast::<IAudioSessionControl2>()) else { continue };
                let sis = c.IsSystemSoundsSession() == windows::Win32::Foundation::S_OK;
                let pid = c.GetProcessId().unwrap_or(0);
                let n = if sis { "sons do sistema".to_string() } else { ps.iter().find(|p| p.0 == pid).map(|p| p.1.clone()).unwrap_or_default() };
                let v: ISimpleAudioVolume = c.cast()?;
                let (vol, mudo) = (v.GetMasterVolume()?, v.GetMute()?.as_bool());
                nota.push(format!("saida {k}: {n} volume {:.0} mudo {mudo} estado {}", vol * 100.0, c.GetState().map_or(-1, |s| s.0)));
                if !(sis || e_discord(&n)) { continue; }
                if !sis { vistos += 1; }
                if mudo { v.SetMute(false, &GUID::zeroed())?; fez.push(format!("{n}: estava mudo")); }
                if vol < 0.2 { v.SetMasterVolume(1.0, &GUID::zeroed())?; fez.push(format!("{n}: volume estava em {:.0}%", vol * 100.0)); }
            }
        }
        Ok(())
    } };
    if let Err(e) = f() { nota.push(format!("misturador: {}", e.message())); }
    nota.push(format!("canais de som do Discord: {vistos}"));
    for s in reg::subs(U, AV).into_iter().filter(|s| s.to_lowercase().contains("discord")) {
        let p = format!(r"{AV}\{s}");
        for n in reg::nomes(U, &p) {
            let v = reg::ler(U, &p, &n);
            nota.push(format!("aviso {s} {n} = {v:?}"));
            let ruim = match (n.as_str(), &v) { ("Enabled" | "ShowBanner" | "ShowInActionCenter", Some(Val::Dw(0))) => true, ("SoundFile", Some(Val::Sz(x))) => x.is_empty(), _ => false };
            if ruim && reg::por(U, &p, &n, None).is_ok() { fez.push(format!("notificações do Discord: {n} estava desligado")); }
        }
    }
    for (p, n) in [(PUSH, "ToastEnabled"), (AV, "NOC_GLOBAL_SETTING_ALLOW_NOTIFICATION_SOUND"), (AV, "NOC_GLOBAL_SETTING_TOASTS_ENABLED")] {
        let v = reg::dw(U, p, n);
        nota.push(format!("{n} = {v:?}"));
        if v == Some(0) && reg::por(U, p, n, Some(&Val::Dw(1))).is_ok() { fez.push(format!("{} do Windows estava desligado", if n.contains("SOUND") { "som das notificações" } else { "aviso" })); }
    }
    let st = unsafe { windows::Win32::UI::Shell::SHQueryUserNotificationState() };
    nota.push(format!("estado do Windows: {st:?} (5 = aceita avisos)"));
    let f = unsafe { GetForegroundWindow() };
    nota.push(format!("janela da frente: {}", crate::regras::classe(f)));
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let _ = std::fs::write(crate::ajustes::dados().join("som.log"), format!("{:02}/{:02} {:02}:{:02}\nARRUMADO\n{}\nLIDO\n{}\n", t.wDay, t.wMonth, t.wHour, t.wMinute, if fez.is_empty() { "nada estava errado no Windows".into() } else { fez.join("\n") }, nota.join("\n")));
    fez
}
