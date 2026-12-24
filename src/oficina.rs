//! Baixar da oficina com um clique, pela Steam da propria pessoa: o mesmo pedido que o botao Inscrever-se faz.
//! So funciona para a conta que tem o Wallpaper Engine; quem entrega o arquivo e a Steam. Roda num processo a parte (`--oficina`),
//! porque a biblioteca da Steam marca o programa como aberto enquanto estiver carregada.
use crate::papel::motor_deles;
use serde_json::{json, Value};
use std::ffi::c_void;
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use windows::core::{w, HSTRING, PCSTR};
use windows::Win32::System::LibraryLoader::*;

type P = *mut c_void;
const JOGO: &str = "431960";
fn diz(v: Value) { let mut o = std::io::stdout(); if writeln!(o, "{v}").and_then(|_| o.flush()).is_err() { std::process::exit(0); } } // o app fechou: a Steam termina sozinha

struct Api { m: windows::Win32::Foundation::HMODULE }
impl Api {
    /// Uma funcao da biblioteca, pelo nome.
    unsafe fn f<T: Copy>(&self, n: &str) -> Option<T> { let s = format!("{n}\0"); GetProcAddress(self.m, PCSTR(s.as_ptr())).map(|p| std::mem::transmute_copy(&p)) }
    /// O acesso muda de numero a cada versao da biblioteca.
    unsafe fn acesso(&self, n: &str) -> Option<P> { (8..60).rev().find_map(|v| self.f::<unsafe extern "C" fn() -> P>(&format!("{n}_v{v:03}"))).map(|f| f()).filter(|p| !p.is_null()) }
    unsafe fn ligar(&self) -> Result<(), i32> {
        if let Some(f) = self.f::<unsafe extern "C" fn(*mut u8) -> i32>("SteamAPI_InitFlat") { let mut e = [0u8; 1024]; let r = f(e.as_mut_ptr()); return if r == 0 { Ok(()) } else { Err(r) }; }
        if let Some(f) = self.f::<unsafe extern "C" fn() -> bool>("SteamAPI_Init") { return if f() { Ok(()) } else { Err(2) }; }
        Err(3)
    }
}
/// Processo `--oficina <numero>`: pede o item e conta o andamento, um JSON por linha.
pub fn processo(i: &str) { crate::quedas::calado(); if let Err(e) = unsafe { pedir(i) } { diz(json!({"erro": e})); } }
unsafe fn pedir(i: &str) -> Result<(), String> {
    let id: u64 = i.parse().map_err(|_| "número estranho")?;
    let d = motor_deles().and_then(|p| Some(p.parent()?.to_path_buf())).ok_or("sem o Wallpaper Engine")?;
    for k in ["SteamAppId", "SteamGameId"] { std::env::set_var(k, JOGO); }
    let dll = [d.join(r"bin\steam_api64.dll"), d.join("steam_api64.dll")].into_iter().find(|p| p.is_file()).ok_or("sem a biblioteca da Steam")?;
    let a = Api { m: LoadLibraryW(&HSTRING::from(dll.as_os_str())).map_err(|_| "a biblioteca da Steam não abriu")? };
    // Steam fechada: abre quieta e espera ela entrar na conta
    let t = Instant::now();
    let mut abriu = false;
    loop {
        match a.ligar() {
            Ok(()) => break,
            Err(3) => return Err("versão da Steam desconhecida".into()),
            Err(_) if t.elapsed().as_secs() > 60 => return Err("a Steam não respondeu".into()),
            Err(_) => { if !abriu { abriu = true; diz(json!({"passo": "Abrindo a Steam"})); if let Some(s) = crate::papel::steam().into_iter().map(|s| s.join("steam.exe")).find(|s| s.is_file()) { let _ = Command::new(s).arg("-silent").spawn(); } } }
        }
        std::thread::sleep(Duration::from_millis(1500));
    }
    let r = baixar(&a, id);
    if let Some(f) = a.f::<unsafe extern "C" fn()>("SteamAPI_Shutdown") { f(); }
    r
}
unsafe fn baixar(a: &Api, id: u64) -> Result<(), String> {
    const FALTA: &str = "a biblioteca da Steam mudou";
    if let (Some(p), Some(f)) = (a.acesso("SteamAPI_SteamApps"), a.f::<unsafe extern "C" fn(P) -> bool>("SteamAPI_ISteamApps_BIsSubscribed")) { if !f(p) { return Err("esta conta da Steam não tem o Wallpaper Engine".into()); } }
    let u = a.acesso("SteamAPI_SteamUGC").ok_or(FALTA)?;
    let inscrever: unsafe extern "C" fn(P, u64) -> u64 = a.f("SteamAPI_ISteamUGC_SubscribeItem").ok_or(FALTA)?;
    let ja: unsafe extern "C" fn(P, u64, bool) -> bool = a.f("SteamAPI_ISteamUGC_DownloadItem").ok_or(FALTA)?;
    let estado: unsafe extern "C" fn(P, u64) -> u32 = a.f("SteamAPI_ISteamUGC_GetItemState").ok_or(FALTA)?;
    let quanto: unsafe extern "C" fn(P, u64, *mut u64, *mut u64) -> bool = a.f("SteamAPI_ISteamUGC_GetItemDownloadInfo").ok_or(FALTA)?;
    let onde: unsafe extern "C" fn(P, u64, *mut u64, *mut u8, u32, *mut u32) -> bool = a.f("SteamAPI_ISteamUGC_GetItemInstallInfo").ok_or(FALTA)?;
    let girar: Option<unsafe extern "C" fn()> = a.f("SteamAPI_RunCallbacks");
    inscrever(u, id);
    ja(u, id, true); // na frente da fila
    diz(json!({"passo": "Pedindo para a Steam"}));
    let (mut andou, mut ult, mut denovo) = (Instant::now(), (0u64, 0u64, 0u32), Instant::now());
    loop {
        std::thread::sleep(Duration::from_millis(200));
        if let Some(f) = girar { f(); }
        let e = estado(u, id); // 1 inscrito, 4 instalado, 8 precisa atualizar, 16 baixando, 32 na fila
        if e & 4 != 0 && e & (8 | 16 | 32) == 0 {
            let (mut n, mut h, mut b) = (0, 0, [0u8; 1040]);
            if onde(u, id, &mut n, b.as_mut_ptr(), 1040, &mut h) { let s = String::from_utf8_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]).to_string(); diz(json!({"pronto": s})); return Ok(()); }
        }
        let (mut x, mut t) = (0, 0);
        quanto(u, id, &mut x, &mut t);
        if (x, t, e) != ult { ult = (x, t, e); andou = Instant::now(); if t > 0 { diz(json!({"a": x, "t": t})); } }
        if e & 16 == 0 && denovo.elapsed().as_secs() >= 8 { denovo = Instant::now(); ja(u, id, true); } // a inscricao leva um instante para valer
        if andou.elapsed().as_secs() > if ult.1 > 0 { 120 } else { 45 } { return Err("a Steam não começou o download".into()); }
        diz(Value::Null);
    }
}
/// Chamado pelo app: devolve a pasta do item. `conta` recebe o texto do andamento.
/// Com o Wallpaper Engine instalado, pede direto para a Steam aberta; sem ele, usa a SteamCMD com a conta que a pessoa disse.
pub fn pegar(i: &str, conta: &dyn Fn(String)) -> Result<PathBuf, String> {
    if motor_deles().is_none() { return pela_cmd(i, conta); }
    let r = direto(i, conta);
    if r.is_err() && !usuario().is_empty() { return pela_cmd(i, conta); }
    r
}
// SteamCMD ------------------------------------------------------------------
/// Nome da conta. A senha nunca passa por aqui: quem pede e guarda o acesso e a propria SteamCMD, na janela dela.
pub fn usuario() -> String { crate::regras::ler()["steam_usuario"].as_str().unwrap_or("").to_string() }
pub fn por_usuario(u: &str) -> bool { let u = u.trim(); let ok = u.is_empty() || u.len() >= 3 && u.len() <= 64 && !u.eq_ignore_ascii_case("anonymous") && u.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'); if ok { crate::regras::por("steam_usuario", json!(u)); } ok }
pub fn casa() -> PathBuf { crate::ajustes::dados().join("steamcmd") }
fn pela_cmd(i: &str, conta: &dyn Fn(String)) -> Result<PathBuf, String> {
    let r = cmd(i, conta);
    if let Err(e) = &r { crate::papel::anotar(&format!("steamcmd {i}: {e}")); }
    r
}
fn cmd(i: &str, conta: &dyn Fn(String)) -> Result<PathBuf, String> {
    use std::io::Read;
    use std::os::windows::process::CommandExt;
    if i.is_empty() || !i.bytes().all(|b| b.is_ascii_digit()) { return Err("número estranho".into()); }
    let u = usuario();
    if u.is_empty() { return Err("diga a sua conta em Descobrir > Oficina da Steam".into()); }
    let (c, exe) = (casa(), casa().join("steamcmd.exe"));
    if !exe.is_file() {
        conta("Preparando a SteamCMD".into());
        std::fs::create_dir_all(&c).map_err(|e| e.to_string())?;
        let r = crate::papel::pedir("GET", "https://steamcdn-a.akamaihd.net/client/installer/steamcmd.zip", "", &[], 40 << 20, &|_, _| ())?;
        let z = c.join("steamcmd.zip");
        std::fs::write(&z, r.corpo).map_err(|e| e.to_string())?;
        crate::papel::abrir_zip(&z, &c)?;
        let _ = std::fs::remove_file(z);
        if !exe.is_file() { return Err("a SteamCMD não veio inteira".into()); }
    }
    let d = c.join(r"steamapps\workshop\content").join(JOGO).join(i);
    let pronta = || d.join("project.json").is_file();
    let args = ["+@ShutdownOnFailedCommand", "1", "+login", &u, "+workshop_download_item", JOGO, i, "+quit"];
    // ja entrou uma vez: roda escondida. Se ela pedir a senha, para e abre a janela
    if c.join(format!("entrou-{u}")).is_file() {
        conta("Baixando pela sua conta".into());
        let mut p = Command::new(&exe).current_dir(&c).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(0x08000000).spawn().map_err(|e| e.to_string())?;
        let (tx, rx) = std::sync::mpsc::channel();
        let mut o = p.stdout.take().unwrap();
        std::thread::spawn(move || { let mut b = [0u8; 2048]; while let Ok(n) = o.read(&mut b) { if n == 0 || tx.send(b[..n].to_vec()).is_err() { break; } } });
        let (mut s, t) = (String::new(), Instant::now());
        let senha = loop {
            match rx.recv_timeout(Duration::from_secs(2)) { Ok(b) => s += &String::from_utf8_lossy(&b), Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break false, Err(_) => {} }
            let m = s.to_lowercase();
            if m.contains("password:") || m.contains("steam guard code") || m.contains("cached credentials not found") || m.contains("invalid password") { break true; }
            if t.elapsed().as_secs() > 1800 { break false; }
        };
        if senha { let _ = p.kill(); }
        let _ = p.wait();
        if pronta() { return Ok(d); }
        let m = s.to_lowercase();
        if !senha { return Err(if m.contains("access denied") || m.contains("no subscription") || m.contains("failed (failure)") { "a Steam negou. A conta precisa ter o Wallpaper Engine".into() } else { "a Steam não entregou. Tente de novo".into() }); }
    }
    conta("Entre na sua conta na janela da SteamCMD".into());
    Command::new(&exe).current_dir(&c).args(args).creation_flags(0x10).spawn().and_then(|mut p| p.wait()).map_err(|e| e.to_string())?;
    if !pronta() { return Err("a Steam não entregou. Confira a senha e se a conta tem o Wallpaper Engine".into()); }
    let _ = std::fs::write(c.join(format!("entrou-{u}")), "");
    Ok(d)
}
fn direto(i: &str, conta: &dyn Fn(String)) -> Result<PathBuf, String> {
    use std::os::windows::process::CommandExt;
    let e = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut p = Command::new(e).args(["--oficina", i]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(0x08000000).spawn().map_err(|e| e.to_string())?;
    let mut r = Err("a Steam não respondeu".to_string());
    for l in std::io::BufReader::new(p.stdout.take().unwrap()).lines().map_while(Result::ok) {
        let v: Value = serde_json::from_str(&l).unwrap_or(Value::Null);
        if let Some(s) = v["passo"].as_str() { conta(s.into()); }
        if let (Some(a), Some(t)) = (v["a"].as_u64(), v["t"].as_u64()) { conta(format!("Baixando {}%", a * 100 / t.max(1))); }
        if let Some(s) = v["pronto"].as_str() { r = Ok(PathBuf::from(s)); }
        if let Some(s) = v["erro"].as_str() { r = Err(s.into()); }
    }
    let _ = p.wait();
    if let Err(e) = &r { crate::papel::anotar(&format!("oficina {i}: {e}")); }
    r
}
/// Se o caminho direto falhar, resta a pagina do item na Steam.
pub fn pagina(i: &str) { unsafe { windows::Win32::UI::Shell::ShellExecuteW(None, w!("open"), &HSTRING::from(format!("steam://url/CommunityFilePage/{i}")), None, None, windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL); } }
