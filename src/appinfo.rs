//! O que se sabe de cada programa instalado: lista completa, ficha, desinstalador e busca.
use crate::reg::{self, Raiz, Raiz::*, Val};
use crate::{midia::{chave, sem_acento}, win};
use std::path::{Path, PathBuf};
use windows::core::{w, HSTRING, PWSTR};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;

pub const LOJA: &str = r"shell:AppsFolder\";
/// Pastas de ferramentas do proprio Windows que so atrapalham a lista.
const TECNICO: &[&str] = &["administrative tools", "ferramentas administrativas", "windows kits", "visual studio 20", "debuggable", "developer command", "developer powershell", "application verifier", "odbc", "iscsi", "install additional", "command prompt for"];
/// So escondem o atalho quando ele abre um texto ou um site, nunca quando abre um programa.
const PAPELADA: &[&str] = &["manual", "readme", "documentation", "documentacao", "reference", "tutorial", "release notes", "faq", "website", "help", "ajuda", "license", "licenca", "online", "module docs", "support center", "changelog"];

fn base(e: &str) -> String { e.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase() }
fn tira_app(b: &str) -> bool { b.starts_with("unins") || b.starts_with("uninst") || b.starts_with("desinst") || b == "msiexec.exe" }
/// Atalho que desinstala ou so abre leitura. "BCUninstaller" e "Revo Uninstaller" sao programas: ficam.
pub fn lixo(nome: &str, alvo: &str) -> bool {
    let n = sem_acento(nome);
    let v: Vec<&str> = n.split(|c: char| !c.is_alphanumeric()).filter(|x| !x.is_empty()).collect();
    let ponta = [v.first(), v.last()].into_iter().flatten().any(|x| ["uninstall", "desinstalar", "desinstalacao"].contains(x));
    let b = base(alvo);
    ponta || tira_app(&b) || !b.ends_with(".exe") && !alvo.starts_with(LOJA) && PAPELADA.iter().any(|x| format!(" {} ", v.join(" ")).contains(&format!(" {x} ")))
}
fn texto(r: Raiz, p: &str, n: &str) -> String {
    match reg::ler(r, p, n) {
        Some(Val::Sz(s)) => s,
        Some(Val::Ex(s)) => unsafe { let mut b = [0u16; 2048]; let k = windows::Win32::System::Environment::ExpandEnvironmentStringsW(&HSTRING::from(&s), Some(&mut b)) as usize; if k > 1 && k <= b.len() { String::from_utf16_lossy(&b[..k - 1]) } else { s } },
        _ => String::new(),
    }.trim().to_string()
}

#[derive(Clone, Default, Debug)]
pub struct Des { pub nome: String, pub cmd: String, pub versao: String, pub empresa: String, pub pasta: String, pub icone: String, pub data: String, pub tam: u64, pub meu: bool }
/// A mesma lista de Programas e Recursos.
pub fn instalados() -> Vec<Des> {
    let mut o = vec![];
    for (r, p) in [(U, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"), (M, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"), (M, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall")] {
        for k in reg::subs(r, p) {
            let q = format!(r"{p}\{k}");
            let t = |n: &str| texto(r, &q, n);
            let (nome, cmd) = (t("DisplayName"), t("UninstallString"));
            if nome.is_empty() || cmd.is_empty() || reg::dw(r, &q, "SystemComponent") == Some(1) || !t("ParentKeyName").is_empty() { continue; }
            let ic = t("DisplayIcon");
            let ic = ic.trim_matches('"').to_string();
            let ic = match ic.rfind(',') { Some(i) if ic[i + 1..].trim().parse::<i32>().is_ok() => ic[..i].trim_matches('"').to_string(), _ => ic };
            let d = t("InstallDate");
            let data = if d.len() == 8 && d.bytes().all(|b| b.is_ascii_digit()) { format!("{}/{}/{}", &d[6..], &d[4..6], &d[..4]) } else { String::new() };
            o.push(Des { nome, cmd, versao: t("DisplayVersion"), empresa: t("Publisher"), pasta: t("InstallLocation").trim_matches('"').trim_end_matches('\\').to_string(), icone: ic, data, tam: reg::dw(r, &q, "EstimatedSize").unwrap_or(0) as u64 * 1024, meu: r == U });
        }
    }
    o
}
/// Pasta que e mesmo de um programa so, e nao "Arquivos de Programas" inteiro.
fn propria(p: &str) -> bool { let p = p.to_lowercase(); p.split('\\').filter(|x| !x.is_empty()).count() >= 3 && ![r"\program files", r"\program files (x86)", r"\common files", r"\windows", r"\system32", r"\programs", r"\local", r"\roaming", r"\common"].iter().any(|x| p.ends_with(x)) }
fn dentro(e: &str, p: &str) -> bool { let (e, p) = (e.to_lowercase(), p.trim_end_matches('\\').to_lowercase()); !p.is_empty() && e.starts_with(&format!(r"{p}\")) }
/// Separa o programa dos argumentos de uma linha de comando do registro.
pub fn partir(c: &str) -> (String, String) {
    let c = c.trim();
    if let Some(r) = c.strip_prefix('"') { if let Some((a, b)) = r.split_once('"') { return (a.into(), b.trim().into()); } }
    if let Some(i) = c.to_ascii_lowercase().find(".exe") { let f = i + 4; if c.is_char_boundary(f) { return (c[..f].into(), c[f..].trim().into()); } }
    c.split_once(' ').map_or((c.into(), String::new()), |(a, b)| (a.into(), b.trim().into()))
}
/// O desinstalador deste programa, do sinal mais certo para o menos.
pub fn desinstalador(l: &[Des], exe: &str, nome: &str) -> Option<Des> {
    let e = exe.to_lowercase();
    let longo = |f: &dyn Fn(&Des) -> usize| l.iter().filter(|d| f(d) > 0).max_by_key(|d| f(d)).cloned();
    let n = chave(nome);
    if !e.is_empty() {
        let igual: Vec<&Des> = l.iter().filter(|d| d.icone.to_lowercase() == e).collect();
        if igual.len() == 1 { return Some(igual[0].clone()); }
        if let Some(d) = igual.iter().find(|d| chave(&d.nome).contains(&n)) { return Some((*d).clone()); }
        if let Some(d) = longo(&|d| if propria(&d.pasta) && dentro(&e, &d.pasta) { d.pasta.len() } else { 0 }) { return Some(d); }
        if let Some(d) = longo(&|d| { let c = partir(&d.cmd).0; let p = Path::new(&c).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default(); if !base(&c).starts_with("msiexec") && base(&c) != "steam.exe" && propria(&p) && dentro(&e, &p) { p.len() } else { 0 } }) { return Some(d); }
    }
    if n.len() < 3 { return None; }
    l.iter().find(|d| chave(&d.nome) == n).or_else(|| { let v: Vec<&Des> = l.iter().filter(|d| n.len() >= 4 && chave(&d.nome).starts_with(&n)).collect(); (v.len() == 1).then(|| v[0]) }).cloned()
}

#[derive(Clone)] pub struct Achado { pub nome: String, pub lnk: String }
fn url_de(p: &Path) -> String { std::fs::read(p).map(|b| String::from_utf8_lossy(&b).lines().find_map(|l| l.trim().strip_prefix("URL=").map(|u| u.trim().to_string())).unwrap_or_default()).unwrap_or_default() }
/// Tudo que da para abrir: menu Iniciar, jogos, apps da Microsoft Store e programas instalados sem atalho.
pub fn procurar() -> Vec<Achado> {
    struct Junta { o: Vec<Achado>, nomes: std::collections::HashSet<String>, alvos: std::collections::HashSet<String>, fora: std::collections::HashSet<String> }
    impl Junta { fn por(&mut self, nome: String, lnk: String, alvo: &str) { if !self.nomes.insert(nome.to_lowercase()) { return; } if !alvo.is_empty() { self.alvos.insert(alvo.to_lowercase()); } self.o.push(Achado { nome, lnk }); } }
    fn andar(d: &Path, raiz: &Path, j: &mut Junta, f: u32) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() { if f < 6 { andar(&p, raiz, j, f + 1); } continue; }
            let x = p.extension().unwrap_or_default().to_string_lossy().to_lowercase();
            if !["lnk", "url", "appref-ms"].contains(&x.as_str()) { continue; }
            let n = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
            let (b, pa) = (n.to_lowercase(), d.strip_prefix(raiz).unwrap_or(d).to_string_lossy().to_lowercase());
            let alvo = match x.as_str() { "lnk" => win::alvo(&p).unwrap_or_default(), "url" => { let u = url_de(&p); let s = u.split(':').next().unwrap_or("").to_lowercase(); if u.is_empty() || ["http", "https", "file", "mailto"].contains(&s.as_str()) { j.fora.insert(b); continue; } u } _ => "app.exe".into() };
            // sem alvo que de para ler (atalho especial do instalador), o nome decide
            let q = if x == "url" { "jogo.exe" } else { alvo.as_str() };
            if lixo(&n, q) || TECNICO.iter().any(|x| b.contains(x) || pa.contains(x)) { j.fora.insert(b); continue; }
            j.por(n, p.to_string_lossy().into(), if x == "lnk" { &alvo } else { "" });
        }
    }
    unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
    let mut j = Junta { o: vec![], nomes: Default::default(), alvos: Default::default(), fora: Default::default() };
    for v in ["APPDATA", "PROGRAMDATA"] { let r = PathBuf::from(std::env::var(v).unwrap_or_default()).join(r"Microsoft\Windows\Start Menu\Programs"); andar(&r, &r, &mut j, 0); }
    // apps da Store e o que mais o Windows lista
    let _ = (|| -> windows::core::Result<()> { unsafe {
        let it: IShellItem = SHCreateItemFromParsingName(w!("shell:AppsFolder"), None)?;
        let l: IEnumShellItems = it.BindToHandler(None, &BHID_EnumItems)?;
        let s = |p: windows::core::Result<PWSTR>| p.map(|p| { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as *const _)); s }).unwrap_or_default();
        loop {
            let mut v = [None];
            if l.Next(&mut v, None).is_err() { break; }
            let Some(i) = v[0].take() else { break };
            let (n, id) = (s(i.GetDisplayName(SIGDN_NORMALDISPLAY)), s(i.GetDisplayName(SIGDN_PARENTRELATIVEPARSING)));
            let b = n.to_lowercase();
            if n.is_empty() || id.is_empty() || id.contains("://") || j.fora.contains(&b) || TECNICO.iter().any(|x| b.contains(x)) || !id.contains('!') && lixo(&n, &id) || id.starts_with("ms-resource") { continue; }
            j.por(n, format!("{LOJA}{id}"), "");
        }
        Ok(())
    } })();
    // instalados que nao criaram atalho
    const PECA: &[&str] = &["redistributable", "runtime", "driver", "sdk", "webview", "update", "helper", "setup", "language pack", "desinst", "vulkan"];
    let feitos: Vec<String> = j.nomes.iter().map(|n| chave(n)).filter(|n| n.len() >= 4).collect();
    for d in instalados() {
        let (e, b, n) = (d.icone.to_lowercase(), base(&d.icone), d.nome.to_lowercase());
        if !b.ends_with(".exe") || tira_app(&b) || ["setup", "install", "vc_redist", "vcredist", "update"].iter().any(|x| b.starts_with(x)) || [r"\package cache\", r"\windows\", r"\common files\", r"\installer\"].iter().any(|x| e.contains(x)) || PECA.iter().any(|x| n.contains(x)) || j.alvos.contains(&e) || !Path::new(&d.icone).is_file() { continue; }
        let c = chave(&d.nome);
        if feitos.iter().any(|f| c.starts_with(f.as_str()) || f.starts_with(&c)) { continue; }
        j.por(d.nome, d.icone, &e);
    }
    let mut o = j.o;
    o.sort_by_key(|x| sem_acento(&x.nome));
    o
}

/// O arquivo que o item abre de verdade (vazio nos apps da Store).
pub fn exe(lnk: &str) -> String { if lnk.starts_with(LOJA) { String::new() } else if lnk.to_lowercase().ends_with(".exe") { lnk.into() } else { win::alvo(Path::new(lnk)).unwrap_or_default() } }
fn steam(lnk: &str) -> Option<String> { let u = if lnk.to_lowercase().ends_with(".url") { url_de(Path::new(lnk)) } else { return None }; let n: String = u.strip_prefix("steam://rungameid/")?.chars().take_while(|c| c.is_ascii_digit()).collect(); (!n.is_empty()).then_some(n) }

#[derive(Clone, Default)]
pub struct Ficha { pub exe: String, pub linhas: Vec<(&'static str, String)>, pub des: Option<Des>, pub loja: bool, pub steam: Option<String> }
fn versao(e: &str) -> (String, String) {
    unsafe {
        let c = HSTRING::from(e);
        let n = GetFileVersionInfoSizeW(&c, None);
        let mut b = vec![0u8; n as usize];
        if n == 0 || GetFileVersionInfoW(&c, None, n, b.as_mut_ptr() as *mut _).is_err() { return Default::default(); }
        let (mut p, mut t) = (std::ptr::null_mut(), 0u32);
        if !VerQueryValueW(b.as_ptr() as *const _, w!("\\VarFileInfo\\Translation"), &mut p, &mut t).as_bool() || t < 4 { return Default::default(); }
        let (x, y) = (*(p as *const u16), *(p as *const u16).add(1));
        let g = |k: &str| { let (mut p, mut t) = (std::ptr::null_mut(), 0u32); if VerQueryValueW(b.as_ptr() as *const _, &HSTRING::from(format!("\\StringFileInfo\\{x:04x}{y:04x}\\{k}")), &mut p, &mut t).as_bool() && t > 1 { String::from_utf16_lossy(std::slice::from_raw_parts(p as *const u16, t as usize)).trim_end_matches('\0').trim().to_string() } else { String::new() } };
        (g("FileVersion"), g("CompanyName"))
    }
}
/// A assinatura digital do arquivo confere? `None`: nao tem.
fn assinatura(e: &str) -> Option<bool> {
    use windows::Win32::Security::WinTrust::*;
    unsafe {
        let c = HSTRING::from(e);
        let mut f = WINTRUST_FILE_INFO { cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32, pcwszFilePath: windows::core::PCWSTR(c.as_ptr()), ..Default::default() };
        let mut d = WINTRUST_DATA { cbStruct: size_of::<WINTRUST_DATA>() as u32, dwUIChoice: WTD_UI_NONE, fdwRevocationChecks: WTD_REVOKE_NONE, dwUnionChoice: WTD_CHOICE_FILE, dwStateAction: WTD_STATEACTION_VERIFY, dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL, ..Default::default() };
        d.Anonymous.pFile = &mut f;
        let mut a = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        let r = WinVerifyTrust(Default::default(), &mut a, &mut d as *mut _ as *mut _);
        d.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(Default::default(), &mut a, &mut d as *mut _ as *mut _);
        match r as u32 { 0 => Some(true), 0x80096010 | 0x800B010C | 0x800B0111 => Some(false), _ => None } // so acusa arquivo mexido, assinatura revogada ou barrada
    }
}
fn mb(b: u64) -> String { if b >= 1 << 30 { format!("{:.1} GB", b as f64 / 1073741824.0).replace('.', ",") } else { format!("{:.1} MB", b as f64 / 1048576.0).replace('.', ",") } }
/// Le tudo sobre um item. Demora um pouco: so em linha separada.
pub fn ficha(nome: &str, lnk: &str) -> Ficha {
    unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
    let (e, l) = (exe(lnk), instalados());
    let loja = lnk.starts_with(LOJA) && lnk.contains('!');
    let steam = steam(lnk);
    let des = if loja { None } else if let Some(s) = &steam { l.iter().find(|d| d.cmd.ends_with(&format!("steam://uninstall/{s}"))).cloned() } else { desinstalador(&l, &e, nome) };
    let (v, emp) = if e.is_empty() { Default::default() } else { versao(&e) };
    let d = des.clone().unwrap_or_default();
    let mut o: Vec<(&'static str, String)> = vec![];
    let mut por = |k, v: String| if !v.trim().is_empty() { o.push((k, v)); };
    por("Empresa", if emp.is_empty() { d.empresa.clone() } else { emp });
    por("Versão", if d.versao.is_empty() { v } else { d.versao.clone() });
    if loja { por("Origem", "Microsoft Store".into()); por("Pacote", lnk[LOJA.len()..].split('!').next().unwrap_or("").into()); }
    if steam.is_some() { por("Origem", "Steam".into()); }
    por("Tamanho", if d.tam > 0 { mb(d.tam) } else { std::fs::metadata(&e).map(|m| format!("{} (só o arquivo)", mb(m.len()))).unwrap_or_default() });
    por("Instalado em", d.data.clone());
    if Path::new(&e).is_file() {
        let win = dentro(&e, &std::env::var("SystemRoot").unwrap_or(r"C:\Windows".into()));
        por("Assinatura digital", match assinatura(&e) { Some(true) => "Válida".into(), Some(false) => "Não confere. Desconfie deste arquivo".into(), None if win => "Arquivo do Windows".into(), None => "Não tem (comum em programas pequenos)".into() });
        por("Arquivo", e.clone());
    }
    Ficha { exe: e, linhas: o, des, loja, steam }
}
/// Abre o desinstalador verdadeiro do programa; sem um, a lista do Windows.
pub fn desinstalar(f: &Ficha) -> bool {
    use crate::acoes::abrir;
    if f.loja { return abrir("ms-settings:appsfeatures", ""); }
    if let Some(s) = &f.steam { return abrir(&format!("steam://uninstall/{s}"), ""); }
    let Some(d) = &f.des else { return abrir("appwiz.cpl", "") };
    let (p, a) = partir(&d.cmd);
    let a = if base(&p).starts_with("msiexec") { a.replacen("/I{", "/X{", 1).replacen("/i{", "/X{", 1).replacen("/I {", "/X {", 1) } else { a };
    // instalado so para este usuario (Discord, por exemplo): como administrador ele nao se acha
    if d.meu && dentro(&p, &std::env::var("LOCALAPPDATA").unwrap_or_default()) || d.meu && dentro(&p, &std::env::var("APPDATA").unwrap_or_default()) { return abrir(&p, &a) || abrir("appwiz.cpl", ""); }
    if crate::acoes::abrir_adm(&p, &a) { return true; }
    // "Nao" na pergunta do Windows e desistencia, nao defeito
    let desistiu = unsafe { windows::Win32::Foundation::GetLastError() } == windows::Win32::Foundation::ERROR_CANCELLED;
    desistiu || abrir("appwiz.cpl", "")
}
pub fn pesquisar(nome: &str, exe: &str) { let b = base(exe); crate::acoes::abrir(&format!("https://www.google.com/search?q={}", crate::hub::url(&format!("{nome} {b} o que é, é seguro?").replace("  ", " "))), ""); }
#[cfg(feature = "teste")]
pub fn prova(s: &str) {
    let mut o = String::new();
    for (n, a, q) in [("BCUninstaller", r"C:\x\BCUninstaller.exe", false), ("Uninstall Foo", r"C:\x\unins000.exe", true), ("Foo Uninstall", r"C:\x\a.exe", true), ("Revo Uninstaller", r"C:\x\RevoUnin.exe", false), ("Foo Uninstaller", r"C:\x\uninstall.exe", true), ("Desinstalar Foo", "", true), ("GTA Online", r"C:\x\gta.exe", false), ("Foo Help", r"C:\x\h.chm", true), ("HelpDesk", r"C:\x\hd.exe", false), ("Manual do Foo", r"C:\x\m.pdf", true)] { let r = lixo(n, a); o += &format!("{} {n}: esconde {r}\n", if r == q { "ok" } else { "ERRO" }); }
    for c in [r#""C:\Program Files\A B\unins000.exe" /S"#, r"C:\Program Files\A B\un.exe /x y", r"MsiExec.exe /I{ABC}", r#""C:\Steam\steam.exe" steam://uninstall/10"#] { o += &format!("{:?}\n", partir(c)); }
    let l = instalados();
    for d in &l { o += &format!("{d:?}\n"); }
    for a in procurar() { let f = ficha(&a.nome, &a.lnk); o += &format!("{} | {} | {:?} | des {:?}\n", a.nome, a.lnk, f.linhas, f.des.map(|d| d.nome)); }
    let _ = std::fs::write(s, o);
}
