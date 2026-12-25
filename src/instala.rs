//! Primeira abertura, troca de versao, passagem do Visual Clean antigo para ca e remocao. Nao precisa de mais nenhum programa.
use crate::ajustes::{self, dados};
use crate::{barra, mesa, paginas, papel, reg};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const TEMA: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
fn velha() -> PathBuf { PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into())).join("VisualClean") }
fn eu() -> PathBuf { std::env::current_exe().unwrap_or_default() }

/// Fecha os processos com este nome, menos este aqui.
fn fechar(nome: &str) {
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(s, &mut e).is_ok();
        while ok {
            let n = String::from_utf16_lossy(&e.szExeFile[..e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0)]);
            if n.eq_ignore_ascii_case(nome) && e.th32ProcessID != std::process::id() { if let Ok(h) = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, e.th32ProcessID) { let _ = TerminateProcess(h, 0); WaitForSingleObject(h, 1500); let _ = CloseHandle(h); } }
            ok = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
    }
}
fn esperar_barra(s: u64) { let t = Instant::now(); while barra::rodando() && t.elapsed().as_secs() < s { std::thread::sleep(Duration::from_millis(100)); } }

/// Versao nova que chegou como `Nome.novo.exe`: o Windows deixa renomear um programa aberto, so nao deixa sobrescrever.
pub fn trocar() -> bool {
    let e = eu();
    let n = e.with_extension("novo.exe");
    let v = e.with_extension("velho.exe");
    if !n.exists() { if v.exists() { let _ = std::fs::remove_file(&v); } return false; }
    let v = if v.exists() && std::fs::remove_file(&v).is_err() { e.with_extension(format!("velho{}.exe", std::process::id())) } else { v };
    if std::fs::rename(&e, &v).is_err() { return false; }
    if std::fs::rename(&n, &e).is_err() { let _ = std::fs::rename(&v, &e); return false; }
    true
}
fn mover(de: &Path, para: &Path) -> bool {
    if std::fs::rename(de, para).is_ok() { return true; }
    if de.is_dir() { let _ = std::fs::create_dir_all(para); let mut ok = true; for e in std::fs::read_dir(de).into_iter().flatten().flatten() { ok &= mover(&e.path(), &para.join(e.file_name())); } return ok; }
    std::fs::copy(de, para).is_ok()
}
fn trecho(p: &Path) -> String { let s = json!(p.to_string_lossy()).to_string(); s[1..s.len() - 1].to_string() }

/// Traz ajustes, papeis de parede e videoclipes do Visual Clean. So roda uma vez. Diz se passou.
fn migrar() -> bool {
    let (v, n) = (velha(), dados());
    if !(v.join("config.json").exists() || v.join("papel.json").exists()) || v.join("mudou_de_casa").exists() || n.join("config.json").exists() { return false; }
    let _ = std::fs::write(v.join("sair"), ""); // a barra antiga devolve tudo e fecha sozinha
    esperar_barra(10);
    for n in ["VisualClean.exe", "VisualClean.novo.exe", "VisualClean.velho.exe"] { fechar(n); }
    let mut trocas = vec![(trecho(&v), trecho(&n))];
    for e in std::fs::read_dir(&v).into_iter().flatten().flatten() {
        let k = e.file_name().to_string_lossy().to_string();
        if ["venv", "sair", "aberta", "quedas_seguidas", "erros.log", "queda.log"].contains(&k.as_str()) { continue; }
        mover(&e.path(), &n.join(&k));
    }
    // papeis baixados e videoclipes moram ao lado do programa
    if let Some(d) = eu().parent() { if let Some(a) = d.parent().map(|p| p.join("VisualClean")).filter(|a| a != d && a.is_dir()) {
        for s in ["papeis", "clipes"] {
            let (de, para) = (a.join(s), d.join(s));
            if !de.is_dir() { continue; }
            let _ = std::fs::create_dir_all(&para);
            for e in std::fs::read_dir(&de).into_iter().flatten().flatten() { let p = para.join(e.file_name()); if !p.exists() { mover(&e.path(), &p); } }
            trocas.push((trecho(&de), trecho(&para)));
        }
    } }
    for e in std::fs::read_dir(&n).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")) {
        let Ok(t) = std::fs::read_to_string(&e) else { continue };
        let u = trocas.iter().fold(t.clone(), |t, (a, b)| t.replace(a.as_str(), b));
        if u != t { let _ = std::fs::write(&e, u); }
    }
    for k in ["VisualClean", "VisualCleanPapel"] { let _ = reg::por(reg::Raiz::U, RUN, k, None); }
    let _ = std::fs::write(v.join("mudou_de_casa"), "");
    let _ = std::fs::remove_file(v.join("sair"));
    true
}
/// Tema escuro com transparencia, guardando o que estava antes.
pub fn escurecer() {
    let g = dados().join("tema_original.json");
    if g.exists() || dados().join("tema_original.reg").exists() { return; }
    let l = [("AppsUseLightTheme", 0u32), ("SystemUsesLightTheme", 0), ("EnableTransparency", 1)];
    let o: serde_json::Map<String, Value> = l.iter().map(|(k, _)| (k.to_string(), json!(reg::dw(reg::Raiz::U, TEMA, k)))).collect();
    if std::fs::write(&g, Value::Object(o).to_string()).is_err() { return; }
    for (k, v) in l { let _ = reg::por(reg::Raiz::U, TEMA, k, Some(&reg::Val::Dw(v))); }
}
/// Menu Iniciar e central do Windows sem transparencia; ao voltar, fica como estava.
pub fn windows_solido(on: bool) {
    let g = dados().join("transp_windows.txt");
    if on {
        if g.exists() { return; }
        let v = reg::dw(reg::Raiz::U, TEMA, "EnableTransparency");
        if std::fs::write(&g, v.map_or(1, |v| v).to_string()).is_err() { return; }
        let _ = reg::por(reg::Raiz::U, TEMA, "EnableTransparency", Some(&reg::Val::Dw(0)));
    } else if let Ok(t) = std::fs::read_to_string(&g) {
        let _ = reg::por(reg::Raiz::U, TEMA, "EnableTransparency", Some(&reg::Val::Dw(t.trim().parse().unwrap_or(1))));
        let _ = std::fs::remove_file(&g);
    }
}
/// No comeco de qualquer abertura. Quase sempre so confere e sai.
pub fn preparar(sem_pagina: bool) {
    unsafe {
        let Ok(m) = CreateMutexW(None, false, w!("GustavoCustomizer_casa")) else { return };
        WaitForSingleObject(m, 20_000);
        trocar();
        let nova = !dados().join("config.json").exists();
        let ligar = migrar();
        let primeira = nova && !ligar && !dados().join("config.json").exists();
        if primeira { barra::Cfg::ler().por(&[]); escurecer(); }
        if sem_pagina && (ligar || primeira) { let _ = barra::ligar(true); }
        let _ = ReleaseMutex(m);
        let _ = CloseHandle(m);
    }
}
/// Bem depois de a barra nova abrir: a pasta antiga (com o Python que ela usava) nao serve mais.
pub fn faxina() { if let Some(d) = eu().parent() { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let n = e.file_name().to_string_lossy().to_lowercase(); if n.starts_with("gustavocustomizer.velho") && n.ends_with(".exe") { let _ = std::fs::remove_file(e.path()); } } } let v = velha(); if v.join("mudou_de_casa").exists() && std::fs::remove_dir_all(v.join("venv")).is_ok() | !v.join("venv").exists() { let _ = std::fs::remove_dir_all(&v); } }

// instalar ----------------------------------------------------------------------
const DESINST: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\GustavoCustomizer";
/// Este arquivo e o instalador? Vale para "GustavoCustomizer-Setup (1).exe" tambem.
pub fn sou_setup() -> bool { eu().file_stem().is_some_and(|n| n.to_string_lossy().to_lowercase().contains("setup")) }
fn destino() -> PathBuf { PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into())).join(r"Programs\GustavoCustomizer") }
fn programa() -> PathBuf { destino().join("GustavoCustomizer.exe") }
pub fn tem() -> bool { programa().is_file() }
pub fn abrir_instalado(a: &[&str]) { if let Ok(p) = std::process::Command::new(programa()).args(a).spawn() { unsafe { let _ = AllowSetForegroundWindow(p.id()); } } }
fn atalhos() -> [Option<PathBuf>; 2] {
    let menu = std::env::var("APPDATA").ok().map(|a| PathBuf::from(a).join(r"Microsoft\Windows\Start Menu\Programs\Gustavo Customizer.lnk"));
    let mesa = unsafe { use windows::Win32::{System::Com::CoTaskMemFree, UI::Shell::*}; SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None).ok().and_then(|p| { let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as *const _)); s }).map(|s| PathBuf::from(s).join("Gustavo Customizer.lnk")) };
    [menu, mesa]
}
fn atalho(onde: &Path) -> bool { atalho_para(&programa(), &destino(), onde, "Barra, dock, papel de parede e otimização") }
pub fn atalho_para(alvo: &Path, pasta: &Path, onde: &Path, sobre: &str) -> bool {
    use windows::core::{Interface, HSTRING};
    use windows::Win32::{System::Com::*, UI::Shell::*};
    (|| unsafe {
        if let Some(d) = onde.parent() { let _ = std::fs::create_dir_all(d); }
        let s: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        s.SetPath(&HSTRING::from(alvo.as_os_str()))?;
        s.SetWorkingDirectory(&HSTRING::from(pasta.as_os_str()))?;
        s.SetDescription(&HSTRING::from(sobre))?;
        s.cast::<IPersistFile>()?.Save(&HSTRING::from(onde.as_os_str()), true)
    })().is_ok()
}
/// Ficha em Aplicativos instalados do Windows. So existe para quem usou o instalador.
pub fn carteira(v: &str) { if reg::sz(reg::Raiz::U, DESINST, "UninstallString").is_some() { let _ = reg::por(reg::Raiz::U, DESINST, "DisplayVersion", Some(&reg::Val::Sz(crate::atualiza::curta(v)))); } }
/// `op`: barra e dock, tema escuro, abrir com o Windows, atalho na area de trabalho. Tudo na conta da pessoa, sem administrador.
pub fn instalar(op: [bool; 4], tinha: bool, diz: &dyn Fn(&str, f32)) -> Result<(), String> {
    let er = |e: std::io::Error| e.to_string();
    let (d, p) = (destino(), programa());
    std::fs::create_dir_all(&d).map_err(er)?;
    if barra::rodando() { diz("Fechando a versão antiga", 0.15); let _ = std::fs::write(dados().join("sair"), ""); esperar_barra(10); std::thread::sleep(Duration::from_millis(400)); }
    fechar("GustavoCustomizer.exe");
    let _ = std::fs::remove_file(dados().join("sair"));
    diz("Copiando", 0.4);
    let b = std::fs::read(eu()).map_err(er)?;
    let n = p.with_extension("novo.exe");
    std::fs::write(&n, &b).map_err(er)?;
    if p.exists() && std::fs::remove_file(&p).is_err() { let _ = std::fs::rename(&p, p.with_extension(format!("velho{}.exe", std::process::id()))); }
    std::fs::rename(&n, &p).map_err(er)?;
    let _ = std::fs::write(d.join("LICENCAS.txt"), concat!("Icones Phosphor\r\n\r\n", include_str!("../res/LICENCA-PHOSPHOR.txt"), "\r\n\r\nTemas de icones e barras adaptados do SQL OS\r\n\r\n", include_str!("../res/LICENCA-SQL-OS.txt"), "\r\n\r\nLogotipos: Font Awesome Free (CC BY 4.0). Fonte: Inter (SIL OFL 1.1).\r\n"));
    diz("Criando os atalhos", 0.7);
    let [menu, mesa] = atalhos();
    if let Some(m) = menu { atalho(&m); }
    if op[3] && !tinha { if let Some(m) = mesa { atalho(&m); } }
    let s = |v: String| reg::Val::Sz(v);
    let e = p.display();
    for (k, v) in [("DisplayName", s("Gustavo Customizer".into())), ("DisplayVersion", s(crate::atualiza::curta(crate::atualiza::ATUAL))), ("Publisher", s("Gustavo".into())), ("DisplayIcon", s(format!("{e},0"))), ("InstallLocation", s(d.display().to_string())), ("UninstallString", s(format!("\"{e}\" --desinstalar"))), ("NoModify", reg::Val::Dw(1)), ("NoRepair", reg::Val::Dw(1)), ("EstimatedSize", reg::Val::Dw(b.len() as u32 / 1024))] { reg::por(reg::Raiz::U, DESINST, k, Some(&v))?; }
    if !tinha && !dados().join("config.json").exists() {
        let l = json!(op[0]);
        barra::Cfg::ler().por(&[("mostra_dock", l.clone()), ("mostra_barra", l.clone()), ("mostra_ilha", l), ("autostart", json!(op[2]))]);
        crate::regras::por("inicio", json!(op[2]));
        if op[1] { escurecer(); }
    }
    diz("Abrindo", 0.95);
    abrir_instalado(&["--barra", "--esperar"]);
    std::thread::sleep(Duration::from_millis(900));
    Ok(())
}

fn pergunta(t: &str) -> bool { unsafe { MessageBoxW(None, &windows::core::HSTRING::from(t), w!("Gustavo Customizer"), MB_YESNO | MB_ICONQUESTION | MB_TOPMOST | MB_SETFOREGROUND) == IDYES } }
fn dizer(t: &str) { unsafe { MessageBoxW(None, &windows::core::HSTRING::from(t), w!("Gustavo Customizer"), MB_OK | MB_ICONINFORMATION | MB_TOPMOST | MB_SETFOREGROUND); } }
/// Tira tudo do Windows. Os papeis baixados ficam na pasta do programa.
pub fn remover() {
    if !pergunta("Tirar o Gustavo Customizer do Windows? A barra de tarefas, o papel de parede e o tema voltam ao que eram.") { return; }
    let tem = !ajustes::guardados().is_empty();
    let desfaz = tem && pergunta("Desfazer também as otimizações?");
    let aberta = barra::rodando();
    let _ = std::fs::write(dados().join("sair"), "");
    esperar_barra(8);
    if aberta { std::thread::sleep(Duration::from_millis(600)); }
    fechar(&eu().file_name().unwrap_or_default().to_string_lossy());
    for k in ["GustavoCustomizer", "GustavoCustomizerPapel"] { let _ = reg::por(reg::Raiz::U, RUN, k, None); }
    mesa::devolver();
    if papel::estado()["original"].is_string() { let _ = papel::original(); }
    if let Some(m) = std::fs::read_to_string(dados().join("tema_original.json")).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).and_then(|v| v.as_object().cloned()) { for (k, v) in m { let _ = reg::por(reg::Raiz::U, TEMA, &k, v.as_u64().map(|v| reg::Val::Dw(v as u32)).as_ref()); } }
    let r = dados().join("tema_original.reg");
    if r.exists() { use std::os::windows::process::CommandExt; let _ = std::process::Command::new("reg").arg("import").arg(&r).creation_flags(0x08000000).status(); }
    let mut fim = "Pronto. Agora é só apagar a pasta do programa.".to_string();
    if tem {
        let g = eu().with_file_name("otimizacao_originais.json");
        let falta = if desfaz { paginas::desfazer_tudo() } else { 1 };
        if falta > 0 { let _ = std::fs::copy(dados().join("otimizacao_originais.json"), &g); fim = format!("{} Os valores originais das otimizações estão em otimizacao_originais.json, na pasta do programa.", if desfaz { "Quase tudo voltou, mas uma parte precisa de administrador." } else { "Pronto. As otimizações continuam ligadas." }); }
    }
    let _ = std::fs::remove_dir_all(dados());
    let casa = eu().parent().map(|p| p.to_path_buf()).unwrap_or_default();
    if casa == destino() {
        for a in atalhos().into_iter().flatten() { let _ = std::fs::remove_file(a); }
        unsafe { let _ = windows::Win32::System::Registry::RegDeleteTreeW(windows::Win32::System::Registry::HKEY_CURRENT_USER, &windows::core::HSTRING::from(DESINST)); }
        fim = fim.replace(" Agora é só apagar a pasta do programa.", "");
        if casa.join("papeis").is_dir() || casa.join("clipes").is_dir() { fim += &format!(" Os papéis que você baixou ficaram em {}.", casa.display()); }
    }
    dizer(&fim);
    if casa == destino() { // so depois do OK: antes dele o programa ainda esta aberto
        // um programa aberto nao se apaga: quem termina e uma copia na pasta temporaria, como fazem os outros desinstaladores
        let c = std::env::temp_dir().join("GustavoCustomizer-Remover.exe");
        if std::fs::copy(eu(), &c).is_ok() { let _ = std::process::Command::new(c).args(["--apagar", &std::process::id().to_string()]).current_dir(std::env::temp_dir()).spawn(); }
    }
}
/// Ultimo passo da remocao: espera o programa fechar e apaga so o que o instalador colocou. A pasta fica se ainda tiver papeis baixados.
pub fn apagar(pid: u32) {
    unsafe { if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) { WaitForSingleObject(h, 15_000); let _ = CloseHandle(h); } }
    let d = destino();
    if eu().starts_with(&d) { return; }
    for _ in 0..20 {
        let mut falta = false;
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().to_lowercase();
            if n == "licencas.txt" || n.starts_with("gustavocustomizer") && n.ends_with(".exe") { falta |= std::fs::remove_file(e.path()).is_err(); }
        }
        if !falta { break; }
        std::thread::sleep(Duration::from_millis(500));
    }
    let _ = std::fs::remove_dir(&d);
}
