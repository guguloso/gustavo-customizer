//! Clima, avisos do Windows, uso do PC, som de cada programa e lista de janelas. Cada um na sua linha, para nada travar a animacao.
use crate::casca::{avisar, Ev};
use crate::{hub::url, ic, papel::pedir, win};
use serde_json::Value;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering::Relaxed};
use std::sync::{mpsc::{channel, RecvTimeoutError, Sender}, Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::{Interface, HSTRING};
use windows::Win32::Foundation::*;
use windows::Win32::Media::Audio::{Endpoints::IAudioEndpointVolume, *};
use windows::Win32::System::Com::*;

pub static PAUSA: AtomicBool = AtomicBool::new(false); // jogo em tela cheia
fn com() { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } }
fn js(u: &str) -> Option<Value> { serde_json::from_slice(&pedir("GET", u, "", &[], 2 << 20, &|_, _| ()).ok()?.corpo).ok() }

// clima --------------------------------------------------------------------
#[derive(Clone, Default, Debug)] pub struct Tempo { pub cidade: String, pub temp: String, pub desc: &'static str, pub icone: char, pub horas: Vec<(String, String, char)> }
fn tempo(c: i64) -> (&'static str, char) {
    match c { 0 => ("Céu limpo", ic::T_SOL), 1 => ("Quase limpo", ic::T_MEIO), 2 => ("Parcialmente nublado", ic::T_MEIO), 3 => ("Nublado", ic::T_NUVEM), 45 => ("Neblina", ic::T_NEBLINA), 48 => ("Neblina com geada", ic::T_NEBLINA), 51 => ("Garoa fraca", ic::T_GAROA), 53 => ("Garoa", ic::T_GAROA), 55 => ("Garoa forte", ic::T_GAROA), 61 => ("Chuva fraca", ic::T_CHUVA), 63 => ("Chuva", ic::T_CHUVA), 65 => ("Chuva forte", ic::T_CHUVA), 71 => ("Neve fraca", ic::T_NEVE), 73 => ("Neve", ic::T_NEVE), 75 => ("Neve forte", ic::T_NEVE), 80 => ("Pancadas fracas", ic::T_CHUVA), 81 => ("Pancadas de chuva", ic::T_CHUVA), 82 => ("Pancadas fortes", ic::T_CHUVA), 95 => ("Tempestade", ic::T_RAIO), 96 => ("Tempestade com granizo", ic::T_RAIO), 99 => ("Tempestade com granizo forte", ic::T_RAIO), _ => ("Sem dados", ic::T_NUVEM) }
}
fn clima_de(cidade: &str, lat: f64, lon: f64) -> Option<Tempo> {
    let j = js(&format!("https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&current_weather=true&hourly=temperature_2m,weathercode&timezone=auto"))?;
    let (a, h) = (&j["current_weather"], &j["hourly"]);
    let g = |v: &Value| format!("{}°", v.as_f64().unwrap_or(0.0) as i64);
    let (desc, icone) = tempo(a["weathercode"].as_i64()?);
    let ini = a["time"].as_str().map(|t| format!("{}:00", &t[..t.len().min(13)])).and_then(|t| h["time"].as_array()?.iter().position(|x| x == t.as_str())).unwrap_or(0);
    let horas = (ini + 1..ini + 6).filter_map(|k| Some((format!("{}h", &h["time"][k].as_str()?[11..13]), g(&h["temperature_2m"][k]), tempo(h["weathercode"][k].as_i64()?).1))).collect();
    Some(Tempo { cidade: cidade.into(), temp: g(&a["temperature"]), desc, icone, horas })
}
static LUGAR: Mutex<(String, f64, f64, bool)> = Mutex::new((String::new(), 0.0, 0.0, false));
pub fn lugar(c: &str, lat: f64, lon: f64) { *LUGAR.lock().unwrap() = (c.into(), lat, lon, true); }
pub fn clima() {
    std::thread::spawn(|| { com(); let mut falta = 0; loop {
        let l = { let mut l = LUGAR.lock().unwrap(); let n = std::mem::replace(&mut l.3, false); (n || falta <= 0).then(|| l.clone()) };
        if let Some(l) = l { falta = match clima_de(&l.0, l.1, l.2) { Some(t) => { avisar(Ev::Clima(Box::new(t))); 1800 } None => 60 }; }
        std::thread::sleep(Duration::from_secs(1));
        falta -= 1;
    } });
}
/// Acha a cidade pelo nome: (nome, latitude, longitude).
pub fn cidade(n: &str) -> Result<(String, f64, f64), String> {
    let j = js(&format!("https://geocoding-api.open-meteo.com/v1/search?name={}&count=1&language=pt&format=json", url(n.trim()))).ok_or("sem internet para procurar a cidade")?;
    let r = &j["results"][0];
    match (r["name"].as_str(), r["latitude"].as_f64(), r["longitude"].as_f64()) { (Some(n), Some(a), Some(o)) => Ok((format!("{n}, {}", r["country"].as_str().unwrap_or("")), a, o)), _ => Err("não encontrei essa cidade".into()) }
}

// avisos do Windows -------------------------------------------------------------
#[derive(Clone, Debug)] pub struct Aviso { pub app: String, pub titulo: String, pub texto: String }
pub static LENDO: AtomicBool = AtomicBool::new(false); // so silencia o Windows se conseguimos ler os avisos
pub static APPS: Mutex<Option<HashSet<String>>> = Mutex::new(None);
/// O leitor fica num processo so dele: a DLL de avisos do Windows (wpnapps) as vezes cai, e assim nao leva a barra junto.
pub fn avisos() {
    use std::{io::BufRead, os::windows::process::CommandExt, process::{Command, Stdio}};
    std::thread::spawn(|| {
        let mut curtas = 0u32; // quedas logo depois de abrir
        let mut passo = String::new();
        loop {
            let t0 = Instant::now();
            let p = std::env::current_exe().and_then(|e| Command::new(e).arg("--avisos").arg(&passo).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(0x08000000).spawn());
            if let Ok(mut p) = p {
                for l in std::io::BufReader::new(p.stdout.take().unwrap()).lines().map_while(Result::ok) {
                    let Ok(v) = serde_json::from_str::<serde_json::Value>(&l) else { continue };
                    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
                    if !v["passo"].is_null() { passo = s("passo"); continue; } // onde ele esta: se cair, da para saber em que
                    if v["lendo"] == true { LENDO.store(true, Relaxed); }
                    if !v["erro"].is_null() { crate::casca::log(&format!("avisos: {}", s("erro"))); }
                    if !v["app"].is_null() {
                        if !s("id").is_empty() { APPS.lock().unwrap().get_or_insert_default().insert(s("id")); }
                        avisar(Ev::Aviso(Aviso { app: s("app"), titulo: s("titulo"), texto: s("texto") }));
                    }
                }
                let c = p.wait().ok().and_then(|s| s.code()).unwrap_or(0);
                if c != 0 { crate::casca::log(&format!("o leitor de avisos caiu ({c:#x}) em {passo:?} depois de {} s", t0.elapsed().as_secs())); } else { passo.clear(); }
            }
            curtas = if t0.elapsed().as_secs() > 20 { 0 } else { curtas + 1 };
            // volta na hora; so desiste por um tempo se nem abrir ele consegue
            let espera = match curtas { 0..=3 => 1, 4..=8 => 8, _ => 120 };
            // sem leitor, o Windows volta a mostrar os avisos dele
            if LENDO.swap(false, Relaxed) && espera > 8 { crate::win::faixas(false, &HashSet::new()); }
            std::thread::sleep(Duration::from_secs(espera));
        }
    });
}
/// Processo `--avisos`: escreve um JSON por linha. Uma linha vazia por volta mostra que a barra ainda escuta; sem ela, sai.
pub fn leitor() {
    crate::quedas::ligar(); // cai de vez em quando dentro do proprio Windows: anota o lugar
    com();
    #[cfg(feature = "teste")] if let Ok(x) = std::env::var("GC_LEITOR") { dizer(&serde_json::json!({"lendo": true})); std::thread::sleep(Duration::from_secs(3)); dizer(&serde_json::json!({"id": "x", "app": "WhatsApp", "titulo": "Maria", "texto": "Bora jogar hoje de noite?"})); std::thread::sleep(Duration::from_secs(3)); if x == "cair" { unsafe { std::ptr::null_mut::<u8>().write_volatile(1); } } loop { dizer(&serde_json::Value::Null); std::thread::sleep(Duration::from_millis(900)); } }
    match crate::avisos_db::Banco::abrir() {
        Ok(mut b) => {
            crate::casca::log("avisos: lendo do banco do Windows");
            dizer(&serde_json::json!({"passo": "banco"}));
            dizer(&serde_json::json!({"lendo": true}));
            let mut ruim = 0;
            while ruim < 20 {
                std::thread::sleep(Duration::from_millis(700));
                dizer(&serde_json::Value::Null);
                match b.novos() { Ok(l) => { ruim = 0; for a in l { dizer(&serde_json::json!({"id": a.id, "app": a.app, "titulo": a.titulo, "texto": a.texto})); } } Err(e) => { ruim += 1; if ruim == 20 { crate::casca::log(&format!("avisos: o banco parou de responder: {e}")); } } }
            }
        }
        Err(e) => crate::casca::log(&format!("avisos: {e}; usando o leitor antigo")),
    }
    if let Err(e) = ler_avisos() { dizer(&serde_json::json!({"erro": e.message()})); }
}
fn dizer(v: &serde_json::Value) {
    use std::io::Write;
    let mut o = std::io::stdout();
    if writeln!(o, "{}", if v.is_null() { String::new() } else { v.to_string() }).and_then(|_| o.flush()).is_err() { std::process::exit(0); }
}
/// O que ja foi lido, para um aviso nao se perder se o leitor cair no meio dele.
fn lidos() -> std::path::PathBuf { crate::ajustes::dados().join("avisos_lidos.json") }
fn ler_avisos() -> windows::core::Result<()> {
    use windows::UI::Notifications::{Management::*, NotificationKinds};
    let l = UserNotificationListener::Current()?;
    if l.RequestAccessAsync()?.get()? != UserNotificationListenerAccessStatus::Allowed { return Err(E_ACCESSDENIED.into()); }
    let passo = |s: &str| dizer(&serde_json::json!({"passo": s}));
    // o que derrubou o leitor da ultima vez: "app 123" quer dizer que foi ao perguntar de quem era o aviso 123
    let ruim = std::env::args().nth(2).unwrap_or_default();
    let (rq, ri) = ruim.split_once(' ').map_or((ruim.as_str(), 0), |(a, b)| (a, b.parse::<u32>().unwrap_or(0)));
    let todos = || -> windows::core::Result<Vec<windows::UI::Notifications::UserNotification>> { passo("lista"); let v = l.GetNotificationsAsync(NotificationKinds::Toast)?.get()?; Ok((0..v.Size()?).filter_map(|i| v.GetAt(i).ok()).collect()) };
    let novo = std::fs::metadata(lidos()).and_then(|m| m.modified()).ok().and_then(|m| m.elapsed().ok()).is_some_and(|d| d.as_secs() < 90);
    let guardados: Option<HashSet<u32>> = std::fs::read_to_string(lidos()).ok().filter(|_| novo && !ruim.is_empty()).and_then(|s| serde_json::from_str(&s).ok());
    let mut vistos: HashSet<u32> = match guardados { Some(g) => g, None => todos()?.iter().filter_map(|n| n.Id().ok()).collect() };
    dizer(&serde_json::json!({"lendo": true}));
    let mut gravou = Instant::now();
    loop {
        std::thread::sleep(Duration::from_millis(900));
        dizer(&serde_json::Value::Null);
        let t = todos()?;
        let ids: HashSet<u32> = t.iter().filter_map(|n| n.Id().ok()).collect();
        for n in &t {
            let Ok(i) = n.Id() else { continue };
            if vistos.contains(&i) { continue; }
            let pula = |q: &str| ri == i && rq == q;
            let mut x: Vec<String> = vec![];
            if !pula("texto") {
                passo(&format!("texto {i}"));
                if let Ok(b) = n.Notification().and_then(|n| n.Visual()).and_then(|v| v.Bindings()) { for i in 0..b.Size().unwrap_or(0) { if let Ok(t) = b.GetAt(i).and_then(|b| b.GetTextElements()) { for k in 0..t.Size().unwrap_or(0) { if let Ok(s) = t.GetAt(k).and_then(|t| t.Text()) { x.push(s.to_string()); } } } } }
            }
            let (mut app, mut id) = (String::new(), String::new());
            if !pula("app") && !pula("nome") {
                passo(&format!("app {i}"));
                if let Ok(a) = n.AppInfo() {
                    id = a.AppUserModelId().map(|s| s.to_string()).unwrap_or_default();
                    passo(&format!("nome {i}"));
                    app = a.DisplayInfo().and_then(|d| d.DisplayName()).map(|s| s.to_string()).unwrap_or_default();
                }
            }
            passo("solta");
            vistos.insert(i);
            let _ = std::fs::write(lidos(), serde_json::json!(vistos).to_string());
            let titulo = x.first().cloned().unwrap_or_default();
            if !app.is_empty() || !titulo.is_empty() { dizer(&serde_json::json!({"id": id, "app": if app.is_empty() { "Windows".into() } else { app }, "titulo": titulo, "texto": x.get(1).cloned().unwrap_or_default()})); }
        }
        if vistos != ids || gravou.elapsed().as_secs() > 45 { vistos = ids; gravou = Instant::now(); let _ = std::fs::write(lidos(), serde_json::json!(vistos).to_string()); }
        drop(t);
        passo("parado");
    }
}

// uso do PC ---------------------------------------------------------------------
#[derive(Clone, Copy, Default, Debug)] pub struct Uso { pub cpu: f32, pub ram: f32, pub disco: f32, pub desce: f64, pub sobe: f64, pub io: f64 }
fn rede() -> (u64, u64) {
    use windows::Win32::NetworkManagement::IpHelper::*;
    unsafe {
        let mut t = std::ptr::null_mut();
        if GetIfTable2(&mut t).is_err() || t.is_null() { return (0, 0); }
        let l = std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize);
        // so as placas de verdade: as virtuais repetem o mesmo trafego
        let v = l.iter().filter(|r| r.InterfaceAndOperStatusFlags._bitfield & 1 != 0 && r.Type != 24).fold((0, 0), |a, r| (a.0 + r.InOctets, a.1 + r.OutOctets));
        FreeMibTable(t as *const _);
        v
    }
}
pub fn uso() {
    std::thread::spawn(|| {
        use windows::Win32::System::Threading::GetSystemTimes;
        use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
        let cpu = || unsafe { let (mut a, mut b, mut c) = (FILETIME::default(), FILETIME::default(), FILETIME::default()); let _ = GetSystemTimes(Some(&mut a), Some(&mut b), Some(&mut c)); let v = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64; (v(a), v(b) + v(c)) };
        let (mut c, mut r, mut t) = (cpu(), rede(), Instant::now());
        loop {
            std::thread::sleep(Duration::from_secs(1));
            if PAUSA.load(Relaxed) { continue; }
            let (c2, r2, dt) = (cpu(), rede(), t.elapsed().as_secs_f64().max(0.1));
            let tot = c2.1.saturating_sub(c.1).max(1);
            let m = crate::memoria::ler();
            let (mut l, mut g) = (0u64, 0u64);
            unsafe { let _ = GetDiskFreeSpaceExW(&HSTRING::from("C:\\"), None, Some(&mut g), Some(&mut l)); }
            avisar(Ev::Uso(Uso { cpu: 100.0 * (1.0 - c2.0.saturating_sub(c.0) as f32 / tot as f32).clamp(0.0, 1.0), ram: 100.0 * (1.0 - m.livre as f32 / m.total.max(1) as f32), disco: 100.0 * (1.0 - l as f32 / g.max(1) as f32), desce: r2.0.saturating_sub(r.0) as f64 / dt, sobe: r2.1.saturating_sub(r.1) as f64 / dt, io: 0.0 }));
            (c, r, t) = (c2, r2, Instant::now());
        }
    });
}

// som ----------------------------------------------------------------------------
pub enum Som { Por(i32), App(String, i32), Mudo }
static SOM: OnceLock<Sender<Som>> = OnceLock::new();
pub static VOL: AtomicI32 = AtomicI32::new(50);
pub static MIXER: AtomicBool = AtomicBool::new(false);
pub fn som(c: Som) { if let Som::Por(v) = &c { VOL.store(*v, Relaxed); } if let Some(t) = SOM.get() { let _ = t.send(c); } }
pub fn saida() -> windows::core::Result<IMMDevice> { unsafe { let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?; e.GetDefaultAudioEndpoint(eRender, eMultimedia) } }
fn sessoes() -> windows::core::Result<Vec<(String, ISimpleAudioVolume)>> {
    unsafe {
        let m: IAudioSessionManager2 = saida()?.Activate(CLSCTX_ALL, None)?;
        let l = m.GetSessionEnumerator()?;
        let mut o = vec![];
        for i in 0..l.GetCount()? { let Ok(c) = l.GetSession(i).and_then(|c| c.cast::<IAudioSessionControl2>()) else { continue }; if c.GetState().is_ok_and(|s| s == AudioSessionStateExpired) { continue; } let p = c.GetProcessId().unwrap_or(0); if p == 0 { continue; } let e = win::exe_pid(p); if !e.is_empty() { if let Ok(v) = c.cast() { o.push((e, v)); } } }
        Ok(o)
    }
}
pub fn olheiro() {
    let (tx, rx) = channel();
    if SOM.set(tx).is_err() { return; }
    std::thread::spawn(move || {
        com();
        let (mut e, mut n): (Option<IAudioEndpointVolume>, u32) = (None, 0);
        loop {
            let mut c = match rx.recv_timeout(Duration::from_millis(650)) { Ok(c) => Some(c), Err(RecvTimeoutError::Timeout) => None, Err(_) => return };
            while let Some(Som::Por(_)) = c { match rx.try_recv() { Ok(x @ Som::Por(_)) => c = Some(x), Ok(x) => { por_vol(&mut e, c.take()); c = Some(x); break; } Err(_) => break } } // arrastando: vale so o ultimo valor
            if PAUSA.load(Relaxed) && c.is_none() { continue; }
            n += 1;
            if let Some(Som::App(x, v)) = &c { if crate::reforco::por_de(x, *v) { continue; } for (a, s) in sessoes().unwrap_or_default() { if a.eq_ignore_ascii_case(x) { unsafe { let _ = s.SetMasterVolume(*v as f32 / 100.0, std::ptr::null()); let _ = s.SetMute(false, std::ptr::null()); } } } continue; }
            let parado = c.is_none();
            if n % 12 == 0 { e = None; } // o aparelho de som pode ter mudado
            por_vol(&mut e, c);
            if let Some(v) = &e { unsafe { let v = if v.GetMute().is_ok_and(|m| m.as_bool()) { 0 } else { v.GetMasterVolumeLevelScalar().map_or(VOL.load(Relaxed), |v| (v * 100.0).round() as i32) }; if v != VOL.swap(v, Relaxed) { avisar(Ev::Volume(v)); } } }
            if parado {
                if MIXER.load(Relaxed) {
                    let mut l: Vec<(String, i32)> = vec![];
                    for (x, s) in sessoes().unwrap_or_default() { let v = unsafe { if s.GetMute().is_ok_and(|m| m.as_bool()) { 0 } else { (s.GetMasterVolume().unwrap_or(0.0) * 100.0).round() as i32 } }; let v = crate::reforco::volume_de(&x).unwrap_or(v); match l.iter_mut().find(|y| y.0.eq_ignore_ascii_case(&x)) { Some(y) => y.1 = y.1.max(v), None => l.push((x, v)) } }
                    l.sort_by_key(|x| win::base(&x.0));
                    avisar(Ev::Apps(l));
                }
                avisar(Ev::Janelas(win::janelas()));
            }
        }
    });
}
fn por_vol(e: &mut Option<IAudioEndpointVolume>, c: Option<Som>) {
    unsafe {
        if e.is_none() { *e = saida().and_then(|d| d.Activate(CLSCTX_ALL, None)).ok(); }
        let Some(v) = e else { return };
        let r = match c { Some(Som::Por(n)) => v.SetMasterVolumeLevelScalar(n.clamp(0, 100) as f32 / 100.0, std::ptr::null()).and_then(|_| v.SetMute(false, std::ptr::null())), Some(Som::Mudo) => v.GetMute().and_then(|m| v.SetMute(!m.as_bool(), std::ptr::null())), _ => Ok(()) };
        if r.is_err() { *e = None; }
    }
}
