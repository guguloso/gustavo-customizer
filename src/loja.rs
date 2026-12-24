//! Loja: so programas feitos em Rust. A lista e escolhida a mao e fica no GitHub; o arquivo vem sempre da pagina oficial do proprio programa,
//! e so abre se a impressao digital bater com a que o GitHub publica.
use crate::{ajustes::dados, papel::{abrir_zip, pedir}};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const LISTA: &str = "https://raw.githubusercontent.com/guguloso/gustavo-customizer/main/loja/apps.json";
const RESERVA: &str = include_str!("../res/loja/apps.json");
#[derive(Clone, Debug, PartialEq)] pub struct App { pub repo: String, pub nome: String, pub cat: String, pub sobre: String, pub nota: String, pub arq: String, pub tipo: String, pub exe: String, pub terminal: bool }
fn ler(j: &Value) -> Vec<App> {
    let ok = |s: &str| s.split('/').count() == 2 && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_./".contains(c)) && !s.contains("..");
    j["apps"].as_array().into_iter().flatten().filter_map(|a| {
        let t = |k: &str, n: usize| a[k].as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(n).collect::<String>();
        let x = App { repo: t("repo", 80), nome: t("nome", 40), cat: t("cat", 30), sobre: t("sobre", 120), nota: t("nota", 80), arq: t("arq", 90), tipo: t("tipo", 20), exe: t("exe", 60), terminal: a["terminal"] == true };
        (ok(&x.repo) && !x.nome.is_empty() && !x.arq.is_empty() && !x.nome.contains(['\\', '/', ':', '.']) && !x.exe.contains(['\\', ':']) && !x.exe.contains("..") && ["instalador", "solto", "zip"].contains(&x.tipo.as_str())).then_some(x)
    }).take(200).collect()
}
/// A lista que ja temos aqui, na hora. `nova` busca a do GitHub.
pub fn lista() -> Vec<App> { std::fs::read(dados().join("loja.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).map(|j| ler(&j)).filter(|l| !l.is_empty()).unwrap_or_else(|| ler(&serde_json::from_str(RESERVA).unwrap())) }
pub fn nova() -> Option<Vec<App>> { let b = pedir("GET", LISTA, "", &[], 256 << 10, &|_, _| ()).ok()?.corpo; let l = ler(&serde_json::from_slice(&b).ok()?); if l.is_empty() { return None; } let _ = std::fs::write(dados().join("loja.json"), b); Some(l) }
pub fn logo(a: &App) -> PathBuf { dados().join("loja_logos").join(a.repo.split('/').next().unwrap_or("")) }
pub fn logos(l: &[App], pronta: impl Fn()) { let _ = std::fs::create_dir_all(dados().join("loja_logos")); for a in l { let p = logo(a); if p.exists() { continue; } if let Ok(r) = pedir("GET", &format!("https://github.com/{}.png?size=128", a.repo.split('/').next().unwrap_or("")), "", &[], 2 << 20, &|_, _| ()) { let _ = std::fs::write(&p, r.corpo); pronta(); } } }

fn anotados() -> Value { std::fs::read_to_string(dados().join("loja_instalados.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({})) }
fn anotar(repo: &str, v: Value) { let mut a = anotados(); a[repo] = v; let _ = std::fs::write(dados().join("loja_instalados.json"), a.to_string()); }
pub fn pasta() -> PathBuf { dados().join("loja") }
/// Atalhos do menu Iniciar com o nome do programa: vale para o que veio daqui e para o que ja estava instalado.
fn atalho(nome: &str) -> Option<PathBuf> {
    fn olhar(d: &Path, n: &str, f: u8) -> Option<PathBuf> { let mut p = vec![]; for e in std::fs::read_dir(d).ok()?.flatten() { let a = e.path(); if a.is_dir() { p.push(a); } else if a.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) && a.file_stem().is_some_and(|s| s.to_string_lossy().to_lowercase() == n) { return Some(a); } } if f == 0 { return None; } p.iter().find_map(|d| olhar(d, n, f - 1)) }
    [std::env::var("APPDATA"), std::env::var("PROGRAMDATA")].into_iter().flatten().find_map(|b| olhar(&Path::new(&b).join(r"Microsoft\Windows\Start Menu\Programs"), &nome.to_lowercase(), 2))
}
#[derive(Clone, Default, Debug)] pub struct Estado { pub abre: Option<PathBuf>, pub versao: String }
pub fn estado(a: &App) -> Estado {
    let v = &anotados()[&a.repo];
    let e = v["exe"].as_str().map(PathBuf::from).filter(|p| p.is_file());
    Estado { abre: e.or_else(|| atalho(&a.nome)), versao: v["versao"].as_str().unwrap_or("").into() }
}
pub fn abrir(a: &App, e: &Estado) { if let Some(p) = &e.abre { let s = p.to_string_lossy().into_owned(); if a.terminal && !s.to_lowercase().ends_with(".lnk") { crate::terminal::rodar(&format!("\"{s}\""), false); } else { crate::acoes::abrir(&s, ""); } } }

fn casa(m: &str, n: &str) -> bool { match m.split_once('*') { Some((a, b)) => n.len() >= a.len() + b.len() && n.starts_with(a) && n.ends_with(b), None => n == m } }
pub struct Lancada { pub versao: String, url: String, nome: String, sha: String }
/// A versao mais nova na pagina oficial, conferindo que o programa continua sendo em Rust.
pub fn ultima(a: &App) -> Result<Lancada, String> {
    let js = |u: String| -> Result<Value, String> { let r = pedir("GET", &u, "Accept: application/vnd.github+json\r\n", &[], 8 << 20, &|_, _| ()).map_err(|e| if e.contains("não deixou") { "o GitHub pediu para esperar um pouco. Tente daqui a alguns minutos".to_string() } else { e })?; serde_json::from_slice(&r.corpo).map_err(|_| "o GitHub respondeu algo estranho".to_string()) };
    let i = js(format!("https://api.github.com/repos/{}", a.repo))?;
    if i["language"] != "Rust" { return Err("este projeto não é mais feito em Rust, então saiu da loja".into()); }
    let j = js(format!("https://api.github.com/repos/{}/releases/latest", a.repo))?;
    let v = j["tag_name"].as_str().unwrap_or("").to_string();
    let l = j["assets"].as_array().cloned().unwrap_or_default();
    let x = l.iter().filter(|x| x["name"].as_str().is_some_and(|n| casa(&a.arq, n))).min_by_key(|x| x["name"].as_str().map_or(0, |n| n.len())).ok_or("a versão nova ainda não tem arquivo para Windows")?;
    let url = x["browser_download_url"].as_str().unwrap_or("").to_string();
    let sha = x["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).unwrap_or("").to_lowercase();
    if !url.to_lowercase().starts_with(&format!("https://github.com/{}/releases/download/", a.repo).to_lowercase()) { return Err("o endereço do arquivo não é o oficial".into()); }
    if sha.len() != 64 { return Err("esta versão veio sem a impressão digital para conferir".into()); }
    Ok(Lancada { versao: v, url, nome: x["name"].as_str().unwrap_or("app").into(), sha })
}
/// Baixa, confere e instala. Instaladores abrem a janela deles, para a pessoa decidir.
pub fn instalar(a: &App, andou: &dyn Fn(usize, usize)) -> Result<String, String> {
    let n = ultima(a)?;
    let r = pedir("GET", &n.url, "", &[], 400 << 20, andou)?;
    if crate::atualiza::digital(&r.corpo) != n.sha { return Err("o arquivo veio diferente do publicado e foi descartado".into()); }
    let er = |e: std::io::Error| e.to_string();
    let limpo: String = n.nome.chars().filter(|c| c.is_ascii_alphanumeric() || "-_.".contains(*c)).collect();
    // marca de "veio da internet": o Windows continua fazendo a conferencia dele
    let marca = |p: &Path| { let _ = std::fs::write(format!("{}:Zone.Identifier", p.display()), "[ZoneTransfer]\r\nZoneId=3\r\n"); };
    match a.tipo.as_str() {
        "instalador" => {
            let d = std::env::temp_dir().join("GustavoLoja");
            std::fs::create_dir_all(&d).map_err(er)?;
            let p = d.join(&limpo);
            std::fs::write(&p, &r.corpo).map_err(er)?;
            marca(&p);
            if !crate::acoes::abrir(&p.to_string_lossy(), "") { return Err("o instalador não abriu".into()); }
            anotar(&a.repo, json!({"versao": n.versao}));
            Ok(format!("{} {}: siga a janela do instalador", a.nome, n.versao))
        }
        t => {
            let d = pasta().join(&a.nome);
            let novo = pasta().join(format!("{} novo", a.nome));
            let _ = std::fs::remove_dir_all(&novo);
            std::fs::create_dir_all(&novo).map_err(er)?;
            let exe = if t == "solto" { let p = novo.join(format!("{}.exe", a.nome)); std::fs::write(&p, &r.corpo).map_err(er)?; marca(&p); format!("{}.exe", a.nome) } else {
                let z = novo.join("baixado.zip");
                std::fs::write(&z, &r.corpo).map_err(er)?;
                abrir_zip(&z, &novo)?;
                let _ = std::fs::remove_file(&z);
                fn achar(d: &Path, n: &str, f: u8) -> Option<PathBuf> { let mut p = vec![]; for e in std::fs::read_dir(d).ok()?.flatten() { let a = e.path(); if a.is_dir() { p.push(a); } else if a.file_name().is_some_and(|x| x.eq_ignore_ascii_case(n)) { return Some(a); } } if f == 0 { return None; } p.iter().find_map(|d| achar(d, n, f - 1)) }
                let p = achar(&novo, &a.exe, 3).ok_or("não achei o programa dentro do arquivo")?;
                marca(&p);
                p.strip_prefix(&novo).unwrap().to_string_lossy().into_owned()
            };
            if d.exists() { std::fs::remove_dir_all(&d).map_err(|_| format!("feche o {} e tente de novo", a.nome))?; }
            std::fs::rename(&novo, &d).map_err(er)?;
            let e = d.join(exe);
            anotar(&a.repo, json!({"versao": n.versao, "exe": e.to_string_lossy()}));
            if let Ok(m) = std::env::var("APPDATA") { let _ = crate::instala::atalho_para(&e, &d, &Path::new(&m).join(r"Microsoft\Windows\Start Menu\Programs").join(format!("{}.lnk", a.nome)), &a.sobre); }
            Ok(format!("{} {} instalado", a.nome, n.versao))
        }
    }
}
/// So o que nos mesmos pusemos na nossa pasta; o resto sai pelo proprio Windows.
pub fn tirar(a: &App) -> Result<(), String> {
    let d = pasta().join(&a.nome);
    if !d.is_dir() { crate::acoes::abrir("ms-settings:appsfeatures", ""); return Ok(()); }
    std::fs::remove_dir_all(&d).map_err(|_| format!("feche o {} e tente de novo", a.nome))?;
    if let Ok(m) = std::env::var("APPDATA") { let _ = std::fs::remove_file(Path::new(&m).join(r"Microsoft\Windows\Start Menu\Programs").join(format!("{}.lnk", a.nome))); }
    anotar(&a.repo, Value::Null);
    Ok(())
}
