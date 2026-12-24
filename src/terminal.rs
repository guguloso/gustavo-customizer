//! Kit de terminal: temas, terminal suspenso, prompt bonito e comandos prontos.
use crate::{acoes, ajustes, reg, regras};
use reg::{Raiz::*, Val};
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed};
use windows::core::BOOL;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::{Shell::*, WindowsAndMessaging::*};

pub struct Tema { pub nome: &'static str, pub fundo: u32, pub texto: u32, pub cursor: u32, pub c: [u32; 16] }
// preto, vermelho, verde, amarelo, azul, roxo, ciano, branco (e os claros)
pub const TEMAS: &[Tema] = &[
    Tema { nome: "Noite", fundo: 0x101116, texto: 0xe6e8ef, cursor: 0x6ea8ff, c: [0x1c1e26, 0xff6b72, 0x6fdc8c, 0xffd479, 0x6ea8ff, 0xc79bff, 0x5fd7e6, 0xd5d8e2, 0x565b6e, 0xff8a90, 0x92e8a9, 0xffe19c, 0x96c1ff, 0xd9b9ff, 0x8ce6f0, 0xffffff] },
    Tema { nome: "Gelo", fundo: 0x0e151d, texto: 0xdce8f5, cursor: 0x9fd0ff, c: [0x1a2430, 0xe88a93, 0x9bd6b4, 0xe9d3a0, 0x8db8f5, 0xb6b0ee, 0x94d8e8, 0xc9d6e4, 0x53657a, 0xf2a5ac, 0xb5e5c8, 0xf3e2b9, 0xaccdfa, 0xcdc8f7, 0xb3e6f1, 0xf5faff] },
    Tema { nome: "Menta", fundo: 0x0c1613, texto: 0xd9f2e6, cursor: 0x4fe3a5, c: [0x17241f, 0xf5808a, 0x4fe3a5, 0xe6dc7d, 0x67b7e8, 0xb99bf0, 0x57dcd0, 0xc6e0d4, 0x4c6a5e, 0xfa9da5, 0x86f0c2, 0xf0e8a2, 0x93ccf0, 0xd0bbf6, 0x8bebe2, 0xf4fffa] },
    Tema { nome: "Lilás", fundo: 0x15111f, texto: 0xeae4f7, cursor: 0xc79bff, c: [0x221c31, 0xff7a9c, 0x8fdba6, 0xf6cf82, 0x8d9dff, 0xc79bff, 0x82cfe8, 0xd9d1ea, 0x63577d, 0xff9db5, 0xaee7bf, 0xfae0a9, 0xafbaff, 0xdcc0ff, 0xaadff0, 0xfcfaff] },
    Tema { nome: "Fogo", fundo: 0x17100d, texto: 0xf6e7dd, cursor: 0xff8a3d, c: [0x271c17, 0xff5d4d, 0xb5cc6a, 0xffb23e, 0x7fa8d9, 0xe58ac0, 0x7ecbbd, 0xe3d0c4, 0x6f574c, 0xff8374, 0xcddd92, 0xffca79, 0xa5c2e6, 0xefaed5, 0xa5ddd2, 0xfffaf6] },
    Tema { nome: "Mono", fundo: 0x0b0b0c, texto: 0xe4e4e7, cursor: 0xffffff, c: [0x1b1b1d, 0xc9c9ce, 0xa9a9af, 0xdedee2, 0x8e8e94, 0xb9b9bf, 0x9d9da3, 0xd0d0d5, 0x55555a, 0xe2e2e6, 0xc3c3c8, 0xf0f0f3, 0xa8a8ae, 0xd2d2d7, 0xb7b7bd, 0xffffff] },
    Tema { nome: "Papel", fundo: 0xfaf8f3, texto: 0x2b2a27, cursor: 0xd2603a, c: [0x2b2a27, 0xc0392b, 0x3b7d3a, 0xa66d00, 0x2867b2, 0x8a4bab, 0x1e7f86, 0xd9d5cb, 0x7b776d, 0xd9574a, 0x559a53, 0xc08a1e, 0x4a86cd, 0xa56cc4, 0x3f9ba1, 0xfffdf8] },
];
pub const RAYCAST: &str = "winget install Raycast.Raycast";
/// nome, explicacao, comando, precisa de administrador
pub const KIT: &[(&str, &str, &str, bool)] = &[
    ("Testar a internet", "10 pings no 1.1.1.1", "ping -n 10 1.1.1.1", false),
    ("Ver meu IP", "Todos os adaptadores", "ipconfig", false),
    ("Limpar o DNS", "Resolve site que não abre", "ipconfig /flushdns", false),
    ("Portas abertas", "O que está esperando conexão", "netstat -ano | findstr LISTENING", false),
    ("Dados do PC", "Windows, memória e placa-mãe", "systeminfo", false),
    ("Saúde dos discos", "Modelo, tipo e estado", "powershell -NoProfile -Command \"Get-PhysicalDisk | Format-Table FriendlyName, MediaType, HealthStatus\"", false),
    ("Programas para atualizar", "Só mostra a lista", "winget upgrade", false),
    ("Instalar o Raycast", "A busca que abre com Alt+Espaço", RAYCAST, false),
    ("Reiniciar o Explorador", "Quando a área de trabalho trava", "taskkill /f /im explorer.exe & start explorer.exe", false),
    ("Verificar o Windows", "sfc /scannow, demora uns minutos", "sfc /scannow", true),
    ("Reparar o Windows", "DISM, use se o de cima achar erro", "DISM /Online /Cleanup-Image /RestoreHealth", true),
];

pub fn tem_winget() -> bool { local().join(r"Microsoft\WindowsApps\winget.exe").symlink_metadata().is_ok() }
fn local() -> PathBuf { PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()) }
/// O settings.json do Windows Terminal, se ele existir.
fn arquivo() -> Option<PathBuf> {
    [r"Packages\Microsoft.WindowsTerminal_8wekyb3d8bbwe\LocalState", r"Packages\Microsoft.WindowsTerminalPreview_8wekyb3d8bbwe\LocalState", r"Microsoft\Windows Terminal"].iter().map(|p| local().join(p)).find(|p| p.is_dir()).map(|p| p.join("settings.json"))
}
pub fn tem_wt() -> bool { local().join(r"Microsoft\WindowsApps\wt.exe").symlink_metadata().is_ok() || arquivo().is_some() }
/// JSON com comentarios e virgulas sobrando, como o Terminal aceita.
fn limpo(s: &str) -> String {
    let c: Vec<char> = s.trim_start_matches('\u{feff}').chars().collect();
    let (mut o, mut i, mut asp) = (String::new(), 0, false);
    while i < c.len() {
        if asp { o.push(c[i]); if c[i] == '\\' && i + 1 < c.len() { i += 1; o.push(c[i]); } else if c[i] == '"' { asp = false; } i += 1; continue; }
        match (c[i], c.get(i + 1)) {
            ('"', _) => { asp = true; o.push('"'); i += 1; }
            ('/', Some('/')) => while i < c.len() && c[i] != '\n' { i += 1; },
            ('/', Some('*')) => { i += 2; while i + 1 < c.len() && !(c[i] == '*' && c[i + 1] == '/') { i += 1; } i += 2; }
            (',', _) => { let mut k = i + 1; loop { while k < c.len() && c[k].is_whitespace() { k += 1; } if c.get(k) == Some(&'/') && c.get(k + 1) == Some(&'/') { while k < c.len() && c[k] != '\n' { k += 1; } } else { break; } } if !matches!(c.get(k), Some('}' | ']')) { o.push(','); } i += 1; }
            (x, _) => { o.push(x); i += 1; }
        }
    }
    o
}
fn hex(c: u32) -> String { format!("#{c:06X}") }
pub fn fontes() -> Vec<&'static str> {
    let l: Vec<String> = reg::nomes(M, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts").into_iter().chain(reg::nomes(U, r"Software\Microsoft\Windows NT\CurrentVersion\Fonts")).map(|s| s.to_lowercase()).collect();
    let v: Vec<&str> = ["Cascadia Code", "Cascadia Mono", "JetBrains Mono", "Fira Code", "Consolas", "Courier New"].into_iter().filter(|f| l.iter().any(|n| n.starts_with(&f.to_lowercase()))).collect();
    if v.is_empty() { vec!["Consolas"] } else { v.into_iter().take(4).collect() }
}
/// Poe o tema no Windows Terminal e no console antigo. Guarda como era antes.
pub fn aplicar(c: &Value) -> Result<String, String> {
    let t = TEMAS.iter().find(|t| c["term_tema"] == t.nome).unwrap_or(&TEMAS[0]);
    let (op, tam) = (regras::n(c, "term_opac", 88).clamp(20, 100), regras::n(c, "term_tam", 12).clamp(8, 24));
    let fs = fontes();
    let fonte = c["term_fonte"].as_str().filter(|f| fs.contains(f)).unwrap_or(fs[0]).to_string();
    let cur = c["term_cursor"].as_str().unwrap_or("bar");
    let mut onde = "console clássico";
    if let Some(a) = arquivo() {
        let s = std::fs::read_to_string(&a).unwrap_or("{}".into());
        let mut j: Value = serde_json::from_str(&limpo(&s)).map_err(|_| "não entendi o settings.json do Terminal, então não mexi".to_string())?;
        let b = a.with_file_name("settings.antes-do-visualclean.json");
        if !b.exists() && a.exists() { std::fs::copy(&a, &b).map_err(|_| "não consegui guardar uma cópia do original, então não mexi".to_string())?; }
        if !j.is_object() { return Err("o settings.json do Terminal está estranho, então não mexi".into()); }
        if j["profiles"].is_array() { j["profiles"] = json!({ "defaults": {}, "list": j["profiles"] }); } // formato antigo
        if !j["profiles"].is_object() { j["profiles"] = json!({}); }
        if !j["profiles"]["defaults"].is_object() { j["profiles"]["defaults"] = json!({}); }
        let d = &mut j["profiles"]["defaults"];
        d["colorScheme"] = json!("Gustavo Customizer");
        d["opacity"] = json!(op);
        d["useAcrylic"] = json!(c["term_vidro"] != false && op < 100);
        d["font"] = json!({ "face": fonte, "size": tam });
        d["cursorShape"] = json!(cur);
        d["padding"] = json!(format!("{}", regras::n(c, "term_margem", 14).clamp(0, 40)));
        let n = ["black", "red", "green", "yellow", "blue", "purple", "cyan", "white"];
        let mut e = Map::new();
        e.insert("name".into(), json!("Gustavo Customizer"));
        for (k, v) in [("background", t.fundo), ("foreground", t.texto), ("cursorColor", t.cursor), ("selectionBackground", crate::ui::mistura(t.fundo, t.cursor, 0.35))] { e.insert(k.into(), json!(hex(v))); }
        for (k, x) in n.iter().enumerate() { e.insert(x.to_string(), json!(hex(t.c[k]))); let mut m = x.to_string(); m[..1].make_ascii_uppercase(); e.insert(format!("bright{m}"), json!(hex(t.c[k + 8]))); }
        let mut l: Vec<Value> = j["schemes"].as_array().cloned().unwrap_or_default();
        l.retain(|s| s["name"] != "Visual Clean" && s["name"] != "Gustavo Customizer");
        l.push(Value::Object(e));
        j["schemes"] = json!(l);
        let nv = a.with_file_name("settings.vc-novo");
        std::fs::write(&nv, serde_json::to_string_pretty(&j).unwrap()).and_then(|_| std::fs::rename(&nv, &a)).map_err(|e| e.to_string())?;
        onde = "Windows Terminal e console clássico";
    }
    // console antigo (cmd e PowerShell sem o Terminal)
    let bgr = |c: u32| (c & 255) << 16 | c & 0xff00 | c >> 16;
    let or = [0usize, 4, 2, 6, 1, 5, 3, 7]; // o console usa outra ordem de cores
    let mut v = vec![("ScreenColors".to_string(), 0x07u32), ("WindowAlpha".into(), (op * 255 / 100) as u32), ("FontSize".into(), (tam as u32 * 4 / 3) << 16), ("FontFamily".into(), 54), ("FontWeight".into(), 400), ("VirtualTerminalLevel".into(), 1), ("CursorColor".into(), bgr(t.cursor)), ("CursorType".into(), match cur { "bar" => 1, "underscore" => 2, _ => 4 }), ("DefaultBackground".into(), bgr(t.fundo)), ("DefaultForeground".into(), bgr(t.texto))];
    for k in 0..16 { let o = or[k % 8] + (k / 8) * 8; let cor = if k == 0 { t.fundo } else if k == 7 { t.texto } else { t.c[k] }; v.push((format!("ColorTable{o:02}"), bgr(cor))); }
    for (n, x) in v { ajustes::mudar(U, "Console", &n, Some(Val::Dw(x)))?; }
    ajustes::mudar(U, "Console", "FaceName", Some(Val::Sz(fonte)))?;
    Ok(format!("Tema {} no {onde}. Vale nas próximas janelas", t.nome))
}
pub fn mexido() -> bool { ajustes::guardados().keys().any(|k| k.starts_with(r"HKCU\Console|")) }
pub fn voltar() -> Result<(), String> {
    if let Some(a) = arquivo() { let b = a.with_file_name("settings.antes-do-visualclean.json"); if b.exists() { std::fs::copy(&b, &a).map_err(|e| e.to_string())?; let _ = std::fs::remove_file(b); } }
    for (k, v) in ajustes::guardados() { if let Some(n) = k.strip_prefix(r"HKCU\Console|") { reg::por(U, "Console", n, ajustes::de_json(&v).as_ref())?; ajustes::tirar(&k); } }
    Ok(())
}

// prompt e comandos curtos -----------------------------------------------
const INI: &str = "# >>> Gustavo Customizer (nao edite este trecho)";
const FIM: &str = "# <<< Gustavo Customizer";
const ANTES: (&str, &str) = ("# >>> Visual Clean (nao edite este trecho)", "# <<< Visual Clean"); // nome antigo do programa
const PROMPT: &str = r#"function prompt {
  $ok = $?
  $e = [char]27
  $p = (Get-Location).Path.Replace($HOME, '~')
  $g = ''
  if (Get-Command git -ErrorAction SilentlyContinue) {
    $b = git branch --show-current 2>$null
    if ($b) { $s = if (git status --porcelain 2>$null | Select-Object -First 1) { '*' } else { '' }; $g = " $e[35m$b$s$e[0m" }
  }
  $adm = if (([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(544)) { "$e[31madmin $e[0m" } else { '' }
  $c = if ($ok) { 36 } else { 31 }
  "`n$adm$e[34m$p$e[0m$g`n$e[${c}m$([char]0x276F)$e[0m "
}
if (Get-Module -ListAvailable PSReadLine) { try { Set-PSReadLineOption -PredictionSource History -ErrorAction Stop } catch {}; Set-PSReadLineKeyHandler -Key UpArrow -Function HistorySearchBackward; Set-PSReadLineKeyHandler -Key DownArrow -Function HistorySearchForward }
"#;
/// comando, o que faz
pub const CURTOS: &[(&str, &str)] = &[("..   ...", "Sobe uma ou duas pastas"), ("ll", "Lista tudo, até os ocultos"), ("abrir", "Abre a pasta atual no Explorador"), ("achar texto", "Procura nos nomes dos arquivos"), ("dentro texto", "Procura dentro dos arquivos"), ("peso", "Tamanho de cada pasta daqui"), ("meuip", "IP da rede"), ("portas", "Quem está usando cada porta"), ("gst  gad  gco  gpu", "git status, add, commit e push")];
const COMANDOS: &str = r#"function .. { Set-Location .. }
function ... { Set-Location ..\.. }
function ll { Get-ChildItem -Force @args }
function abrir { Invoke-Item . }
function achar($t) { Get-ChildItem -Recurse -ErrorAction SilentlyContinue -Filter "*$t*" | ForEach-Object FullName }
function dentro($t) { Get-ChildItem -Recurse -File -ErrorAction SilentlyContinue | Select-String -SimpleMatch $t }
function peso { Get-ChildItem -Force -Directory | ForEach-Object { [pscustomobject]@{ Pasta = $_.Name; MB = [math]::Round((Get-ChildItem $_.FullName -Recurse -Force -File -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum / 1MB, 1) } } | Sort-Object MB -Descending }
function meuip { Get-NetIPAddress -AddressFamily IPv4 | Where-Object { $_.IPAddress -notlike '127.*' } | Format-Table InterfaceAlias, IPAddress }
function portas { Get-NetTCPConnection -State Listen | Select-Object LocalPort, @{ n = 'Programa'; e = { (Get-Process -Id $_.OwningProcess -ErrorAction SilentlyContinue).Name } } | Sort-Object LocalPort -Unique }
function gst { git status -sb @args }
function gad { git add @args }
function gco { git commit -m "$args" }
function gpu { git push @args }
"#;
fn perfis() -> Vec<PathBuf> {
    let d = unsafe { SHGetKnownFolderPath(&FOLDERID_Documents, KF_FLAG_DEFAULT, None) }.ok().and_then(|p| unsafe { let s = p.to_string().ok(); windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _)); s }).unwrap_or_default();
    if d.is_empty() { return vec![]; }
    let d = PathBuf::from(d);
    let mut v = vec![d.join("WindowsPowerShell")];
    if PathBuf::from(std::env::var("ProgramFiles").unwrap_or_default()).join(r"PowerShell\7\pwsh.exe").exists() { v.push(d.join("PowerShell")); }
    v.into_iter().map(|p| p.join("Microsoft.PowerShell_profile.ps1")).collect()
}
/// O Windows deixa o PowerShell carregar o perfil?
pub fn scripts_livres() -> bool {
    const P: &str = r"SOFTWARE\Microsoft\PowerShell\1\ShellIds\Microsoft.PowerShell";
    let v = reg::sz(M, r"SOFTWARE\Policies\Microsoft\Windows\PowerShell", "ExecutionPolicy").or(reg::sz(U, P, "ExecutionPolicy")).or(reg::sz(M, P, "ExecutionPolicy")).unwrap_or("Restricted".into());
    !["Restricted", "AllSigned", "Default", "Undefined"].iter().any(|x| v.eq_ignore_ascii_case(x))
}
pub fn liberar_scripts() -> Result<(), String> { ajustes::mudar(U, r"SOFTWARE\Microsoft\PowerShell\1\ShellIds\Microsoft.PowerShell", "ExecutionPolicy", Some(Val::Sz("RemoteSigned".into()))) }
pub fn perfil(prompt: bool, comandos: bool) -> Result<(), String> {
    for p in perfis() {
        let b = std::fs::read(&p).unwrap_or_default();
        // mexe so no nosso trecho, byte por byte, para nao estragar acentos de quem ja tem um perfil
        let acha = |b: &[u8], s: &str| b.windows(s.len()).position(|w| w == s.as_bytes());
        let tira = |b: Vec<u8>, ini: &str, fim: &str| match (acha(&b, ini), acha(&b, fim)) { (Some(i), Some(f)) if f > i => { let mut v = b[..i].to_vec(); let r = &b[f + fim.len()..]; v.extend_from_slice(r.strip_prefix(b"\r\n").unwrap_or(r)); v } _ => b };
        let mut o = tira(tira(b.clone(), ANTES.0, ANTES.1), INI, FIM);
        if prompt || comandos {
            if !o.is_empty() && !o.ends_with(b"\n") { o.extend(b"\r\n"); }
            let t = format!("{INI}\n{}{}{FIM}\n", if prompt { PROMPT } else { "" }, if comandos { COMANDOS } else { "" });
            o.extend(t.replace('\n', "\r\n").bytes());
        }
        if o == b { continue; }
        if o.is_empty() { let _ = std::fs::remove_file(&p); continue; }
        if let Some(d) = p.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
        std::fs::write(&p, o).map_err(|e| e.to_string())?;
    }
    Ok(())
}

// abrir ------------------------------------------------------------------
pub fn abrir(adm: bool) { if adm { if !(tem_wt() && acoes::abrir_adm("wt.exe", "")) { acoes::abrir_adm("powershell.exe", ""); } } else if !(tem_wt() && acoes::abrir("wt.exe", "")) { acoes::abrir("powershell.exe", ""); } }
pub fn rodar(cmd: &str, adm: bool) -> bool {
    let a = format!("/k \"title Gustavo Customizer & {cmd}\"");
    if adm { acoes::abrir_adm("cmd.exe", &a) } else if tem_wt() && acoes::abrir("wt.exe", &format!("new-tab cmd.exe {}", a.replace(';', "\\;"))) { true } else { acoes::abrir("cmd.exe", &a) }
}
static MEU: AtomicIsize = AtomicIsize::new(0);
static ABRINDO: AtomicBool = AtomicBool::new(false);
fn terminais() -> Vec<isize> {
    extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL { let c = regras::classe(h); if (c == "CASCADIA_HOSTING_WINDOW_CLASS" || c == "ConsoleWindowClass") && unsafe { IsWindowVisible(h) }.as_bool() { unsafe { (*(l.0 as *mut Vec<isize>)).push(h.0 as isize); } } TRUE }
    let mut v = vec![];
    unsafe { let _ = EnumWindows(Some(cb), LPARAM(&mut v as *mut _ as isize)); }
    v
}
/// Terminal que desce do topo da tela, como o do Quake.
pub fn suspenso() {
    if ABRINDO.swap(true, Relaxed) { return; }
    std::thread::spawn(|| unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        let mut h = HWND(MEU.load(Relaxed) as *mut _);
        if h.is_invalid() || !IsWindow(Some(h)).as_bool() {
            let antes = terminais();
            abrir(false);
            for _ in 0..80 { std::thread::sleep(std::time::Duration::from_millis(60)); if let Some(n) = terminais().into_iter().find(|t| !antes.contains(t)) { h = HWND(n as *mut _); break; } }
            if h.is_invalid() || !IsWindow(Some(h)).as_bool() { ABRINDO.store(false, Relaxed); return; }
            MEU.store(h.0 as isize, Relaxed);
            descer(h, true);
        } else if IsWindowVisible(h).as_bool() && GetForegroundWindow() == h { descer(h, false); } else { descer(h, true); }
        ABRINDO.store(false, Relaxed);
    });
}
unsafe fn descer(h: HWND, abre: bool) {
    let c = regras::ler();
    let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let mut p = POINT::default();
    let _ = GetCursorPos(&mut p);
    let _ = GetMonitorInfoW(if abre { MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST) } else { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) }, &mut m);
    let q = m.rcWork;
    let (l, a) = ((q.right - q.left) * regras::n(&c, "term_larg", 70).clamp(30, 100) as i32 / 100, (q.bottom - q.top) * regras::n(&c, "term_alt", 48).clamp(20, 100) as i32 / 100);
    let x = q.left + (q.right - q.left - l) / 2;
    if abre {
        if IsZoomed(h).as_bool() || IsIconic(h).as_bool() { let _ = ShowWindow(h, SW_RESTORE); }
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), x, q.top - a / 6, l, a, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        let _ = SetForegroundWindow(h);
    }
    let t0 = crate::som::agora();
    let d = if abre { 0.16 } else { 0.11 };
    loop {
        let t = ((crate::som::agora() - t0) / d).min(1.0);
        let e = if abre { (1.0 - t).powi(3) } else { t * t };
        let _ = SetWindowPos(h, None, x, q.top - (e * a as f64 / 6.0) as i32, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        if t >= 1.0 { break; }
        std::thread::sleep(std::time::Duration::from_millis(8));
    }
    if !abre { let _ = ShowWindow(h, SW_HIDE); }
}
