//! Icones de fora: pacotes que a pessoa trouxe em .zip, pasta ou imagens soltas. Cada programa pega o icone que tem o nome dele.
use crate::{ajustes::dados, barra::Cfg, papel, win};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

const TIPOS: &[&str] = &["png", "ico", "jpg", "jpeg", "bmp", "webp"];
pub fn pasta() -> PathBuf { dados().join("icones_de_fora") }
fn ext(p: &Path) -> String { p.extension().unwrap_or_default().to_string_lossy().to_lowercase() }
pub fn serve(p: &Path) -> bool { TIPOS.contains(&ext(p).as_str()) }
fn norm(s: &str) -> String { crate::midia::sem_acento(s).chars().filter(|c| c.is_alphanumeric()).collect() }
/// Os pacotes guardados, em ordem.
pub fn lista() -> Vec<String> { let mut l: Vec<String> = std::fs::read_dir(pasta()).into_iter().flatten().flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !n.starts_with('.')).collect(); l.sort_by_key(|n| n.to_lowercase()); l }
pub fn imagens(p: &str) -> Vec<PathBuf> { if p.is_empty() || p.contains(['/', '\\']) || p.contains("..") { return vec![]; } let mut l: Vec<PathBuf> = std::fs::read_dir(pasta().join(p)).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| serve(p)).collect(); l.sort(); l }
pub fn apagar(p: &str) -> bool { !p.is_empty() && !p.contains(['/', '\\']) && p != ".." && p != "." && crate::acoes::para_lixeira(&pasta().join(p)) }
fn juntar(d: &Path, n: u32, l: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let p = e.path();
        if e.file_name().to_string_lossy().starts_with('.') || e.file_name() == "__MACOSX" { continue; }
        if p.is_dir() { if n > 0 { juntar(&p, n - 1, l); } } else if serve(&p) && l.len() < 6000 { l.push(p); }
    }
}
/// Traz .zip, pasta ou imagens. Devolve o nome do pacote e quantos icones vieram.
pub fn importar(o: &[PathBuf]) -> Result<(String, usize), String> {
    let p0 = o.first().ok_or("nada escolhido")?;
    let solto = o.iter().all(|p| p.is_file() && serve(p));
    let nome = if solto { "Meus ícones".to_string() } else { papel::limpo(&(if p0.is_dir() { p0.file_name() } else { p0.file_stem() }).unwrap_or_default().to_string_lossy()) };
    let tmp = pasta().join(format!(".{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let r = (|| {
        let mut l = vec![];
        for p in o {
            if p.is_dir() { juntar(p, 6, &mut l); }
            else if ext(p) == "zip" { std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?; papel::abrir_zip(p, &tmp)?; juntar(&tmp, 6, &mut l); }
            else if serve(p) { l.push(p.clone()); }
            else if ["rar", "7z"].contains(&ext(p).as_str()) { return Err("esse eu não abro. Extraia e traga a pasta, ou use .zip".into()); }
            else if ext(p) == "svg" { return Err("SVG ainda não dá. Use PNG ou ICO".into()); }
        }
        if l.is_empty() { return Err("não achei ícones aí. Servem PNG, ICO, JPG, BMP e WebP".to_string()); }
        let d = pasta().join(&nome);
        std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        // o mesmo icone em varios tamanhos: fica o maior arquivo
        let mut m: HashMap<String, (u64, PathBuf)> = HashMap::new();
        for p in l { let k = norm(&p.file_stem().unwrap_or_default().to_string_lossy()); let t = p.metadata().map_or(0, |m| m.len()); if k.is_empty() || t == 0 || t > 40 << 20 { continue; } if m.get(&k).is_none_or(|x| x.0 < t) { m.insert(k, (t, p)); } }
        let mut n = 0;
        for (_, p) in m.values() { if let Some(f) = p.file_name() { if std::fs::copy(p, d.join(f)).is_ok() { n += 1; } } }
        if n == 0 { return Err("não consegui copiar os ícones".into()); }
        Ok((nome.clone(), n))
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    *MAPA.lock().unwrap() = None;
    r
}
type Mapa = (String, Option<SystemTime>, HashMap<String, PathBuf>);
static MAPA: Mutex<Option<Mapa>> = Mutex::new(None);
/// Nomes que os pacotes costumam usar para cada programa.
const OUTROS: &[(&str, &[&str])] = &[("explorer", &["fileexplorer", "explorador", "finder", "files", "folder", "thispc"]), ("chrome", &["googlechrome"]), ("msedge", &["edge", "microsoftedge"]), ("code", &["vscode", "visualstudiocode"]), ("robloxplayerbeta", &["roblox", "robloxplayer"]), ("robloxstudiobeta", &["robloxstudio"]), ("steamwebhelper", &["steam"]), ("lixeira", &["trash", "recyclebin", "bin", "trashempty", "recyclebinempty"]), ("buscar", &["launchpad", "apps", "start", "startmenu", "windows"]), ("obs64", &["obs", "obsstudio"]), ("wt", &["terminal", "windowsterminal"]), ("windowsterminal", &["terminal"]), ("winword", &["word", "microsoftword"]), ("excel", &["microsoftexcel"]), ("powerpnt", &["powerpoint"]), ("epicgameslauncher", &["epicgames", "epic"]), ("riotclientservices", &["riot", "riotgames", "valorant"]), ("systemsettings", &["settings", "configuracoes"]), ("calculatorapp", &["calculator", "calculadora"]), ("fivem", &["fivem"]), ("photoshop", &["adobephotoshop"]), ("capcut", &["capcut"])];
/// O icone do pacote em uso que combina com este programa.
pub fn achar(c: &Cfg, exe: &str, nome: &str) -> Option<PathBuf> {
    let p = c.s("pacote_icones", "");
    if p.is_empty() { return None; }
    let d = pasta().join(&p);
    let h = d.metadata().and_then(|m| m.modified()).ok();
    let mut g = MAPA.lock().unwrap();
    if g.as_ref().is_none_or(|m| m.0 != p || m.1 != h) { *g = Some((p.clone(), h, imagens(&p).into_iter().map(|a| (norm(&a.file_stem().unwrap_or_default().to_string_lossy()), a)).collect())); }
    let m = &g.as_ref()?.2;
    let (b, n) = (norm(exe.strip_prefix(':').unwrap_or(&win::base(exe))), norm(nome));
    let mut q = vec![n.clone(), b.clone()];
    for (k, l) in OUTROS { if *k == b || *k == n { q.extend(l.iter().map(|s| s.to_string())); } }
    q.retain(|s| s.len() > 1);
    if let Some(a) = q.iter().find_map(|s| m.get(s)) { return Some(a.clone()); }
    // "discord_blue", "icon-spotify": o nome inteiro do programa dentro do nome do arquivo, o mais curto ganha
    let mut l: Vec<(&String, &PathBuf)> = m.iter().filter(|(k, _)| q.iter().any(|s| s.len() >= 5 && (k.starts_with(s.as_str()) || k.ends_with(s.as_str())))).collect();
    l.sort_by_key(|(k, _)| (k.len(), k.to_string()));
    l.first().map(|x| x.1.clone())
}
/// Muda quando muda o que o pacote faria com os icones.
pub fn marca(c: &Cfg) -> String { let p = c.s("pacote_icones", ""); if p.is_empty() { String::new() } else { format!("{p}|{}|{:?}", c.b("icones_cru", true), pasta().join(&p).metadata().and_then(|m| m.modified()).ok()) } }
/// Um .zip pode ser papel de parede ou pacote de icones: olha o que tem dentro.
pub fn parece(o: &Path) -> bool {
    if ext(o) == "ico" { return true; }
    let l: Vec<(String, u64)> = if o.is_dir() { let mut l = vec![]; juntar(o, 6, &mut l); if tem_cena(o, 3) { return false; } l.iter().map(|p| (p.to_string_lossy().to_lowercase(), p.metadata().map_or(0, |m| m.len()))).collect() } else if ext(o) == "zip" { papel::lista_zip(o).unwrap_or_default().into_iter().map(|(n, t)| (n.to_lowercase(), t as u64)).collect() } else { return false };
    if l.iter().any(|(n, _)| n.ends_with("project.json") || n.ends_with(".pkg") || [".mp4", ".webm", ".mkv", ".mov"].iter().any(|e| n.ends_with(e))) { return false; }
    if l.iter().any(|(n, _)| n.ends_with(".ico")) { return true; }
    let i: Vec<u64> = l.iter().filter(|(n, _)| serve(Path::new(n))).map(|x| x.1).collect();
    i.len() >= 3 && i.iter().sum::<u64>() / (i.len() as u64) < 250_000
}
fn tem_cena(d: &Path, n: u32) -> bool { d.join("project.json").is_file() || d.join("scene.pkg").is_file() || n > 0 && std::fs::read_dir(d).into_iter().flatten().flatten().any(|e| e.path().is_dir() && tem_cena(&e.path(), n - 1)) }
