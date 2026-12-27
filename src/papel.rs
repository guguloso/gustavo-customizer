//! Papel de parede: acervo (nosso e do Wallpaper Engine), links e o motor que toca video atras dos icones.
use crate::ajustes::dados;
use crate::{reg, regras::{self, telas, Ac}, video::Leitor};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use windows::core::{implement, w, Interface, BOOL, GUID, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Gdi::*, Imaging::*};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::{Com::*, LibraryLoader::GetModuleHandleW, Threading::*};
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tipo { Video, Imagem, Cena, Pagina }
#[derive(Clone, Debug)]
pub struct Papel { pub nome: String, pub arq: PathBuf, pub previa: PathBuf, pub tipo: Tipo, pub we: bool, pub id: String }

fn json_de(p: &Path) -> Option<Value> { let s = std::fs::read(p).ok()?; serde_json::from_str(String::from_utf8_lossy(&s).trim_start_matches('\u{feff}')).ok() }
static MEU: std::sync::Mutex<Value> = std::sync::Mutex::new(Value::Null); // na camada da musica o estado fica so aqui
pub fn estado() -> Value { if crate::camada::modo() { return MEU.lock().unwrap().clone(); } json_de(&dados().join("papel.json")).filter(|v| v.is_object()).unwrap_or(json!({})) }
pub fn gravar(k: &str, v: Value) { gravar_tudo(&[(k, v)]); }
/// Grava varias coisas de uma vez: quem le nunca pega o tipo novo com o arquivo antigo. A trava vale entre os processos.
pub fn gravar_tudo(l: &[(&str, Value)]) {
    if crate::camada::modo() { let mut m = MEU.lock().unwrap(); for (k, v) in l { m[*k] = v.clone(); } return; }
    unsafe {
        let t = CreateMutexW(None, false, w!("VisualClean_papel_json")).ok();
        if let Some(t) = t { let _ = WaitForSingleObject(t, 1500); }
        let mut e = estado();
        for (k, v) in l { e[*k] = v.clone(); }
        let (n, a) = (dados().join(format!("papel.{}", std::process::id())), dados().join("papel.json"));
        if std::fs::write(&n, e.to_string()).is_ok() { for _ in 0..10 { if std::fs::rename(&n, &a).is_ok() { break; } std::thread::sleep(std::time::Duration::from_millis(15)); } let _ = std::fs::remove_file(&n); }
        if let Some(t) = t { let _ = ReleaseMutex(t); let _ = CloseHandle(t); }
    }
}
pub fn atual() -> String { estado().get("arq").and_then(|v| v.as_str()).unwrap_or("").to_string() }

pub fn pasta() -> PathBuf {
    let p = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("papeis"))).unwrap_or_else(|| dados().join("papeis"));
    let _ = std::fs::create_dir_all(&p);
    p
}
fn ext(p: &Path) -> String { p.extension().unwrap_or_default().to_string_lossy().to_lowercase() }
fn tipo_de(p: &Path) -> Option<Tipo> { match ext(p).as_str() { "mp4" | "webm" | "mkv" | "mov" | "avi" | "wmv" | "m4v" => Some(Tipo::Video), "jpg" | "jpeg" | "png" | "bmp" | "webp" | "gif" => Some(Tipo::Imagem), _ => None } }

// acervo ----------------------------------------------------------
/// Todas as bibliotecas da Steam deste PC.
pub fn steam() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = [reg::sz(reg::Raiz::U, r"Software\Valve\Steam", "SteamPath"), reg::sz(reg::Raiz::M, r"SOFTWARE\WOW6432Node\Valve\Steam", "InstallPath"), Some(r"C:\Program Files (x86)\Steam".into()), Some(crate::oficina::casa().to_string_lossy().into())].into_iter().flatten().map(|s| PathBuf::from(s.replace('/', "\\"))).collect();
    for b in v.clone() {
        let Ok(s) = std::fs::read_to_string(b.join(r"steamapps\libraryfolders.vdf")) else { continue };
        for l in s.lines() { let c: Vec<&str> = l.split('"').collect(); if c.len() >= 4 && c[1] == "path" { v.push(PathBuf::from(c[3].replace("\\\\", "\\"))); } }
    }
    let mut out: Vec<PathBuf> = vec![];
    for p in v { if p.join("steamapps").is_dir() && !out.iter().any(|o| o.to_string_lossy().eq_ignore_ascii_case(&p.to_string_lossy())) { out.push(p); } }
    out
}
pub fn motor_deles() -> Option<PathBuf> { steam().into_iter().flat_map(|s| ["wallpaper64.exe", "wallpaper32.exe"].map(|e| s.join(r"steamapps\common\wallpaper_engine").join(e))).find(|p| p.is_file()) }

pub fn projeto(d: &Path) -> Option<Papel> {
    let j = json_de(&d.join("project.json"))?;
    let t = |k: &str| j.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let arq = d.join(t("file"));
    let tipo = match t("type").to_lowercase().as_str() { "video" => Tipo::Video, "web" => Tipo::Pagina, "scene" => Tipo::Cena, "" if tipo_de(&arq) == Some(Tipo::Video) => Tipo::Video, _ => return None };
    let previa = [t("preview"), "preview.jpg".into(), "preview.gif".into(), "preview.png".into()].iter().filter(|s| !s.is_empty()).map(|s| d.join(s)).find(|p| p.is_file()).unwrap_or_default();
    let id = d.file_name()?.to_string_lossy().to_string();
    Some(Papel { nome: if t("title").is_empty() { id.clone() } else { t("title") }, arq: if tipo == Tipo::Video { arq } else { d.join("project.json") }, previa, tipo, we: true, id })
}

pub const LIVRE: &str = ":livre";
/// "Livre": sem papel nosso, so o fundo do Windows.
pub fn papel_livre() -> Papel { Papel { nome: "Livre".into(), arq: PathBuf::new(), previa: estado()["original"].as_str().map(PathBuf::from).filter(|p| p.is_file()).unwrap_or_default(), tipo: Tipo::Imagem, we: false, id: LIVRE.into() } }
/// O que apagar do PC: o arquivo ou a pasta da cena. So o que esta na nossa pasta; os da Steam ficam com a Steam.
pub fn apagavel(p: &Papel) -> Option<PathBuf> {
    if p.id == LIVRE || !p.arq.starts_with(pasta()) { return None; }
    let c = pasta().join("cenas");
    Some(p.arq.strip_prefix(&c).ok().and_then(|x| x.components().next()).map_or_else(|| p.arq.clone(), |d| c.join(d)))
}
/// Apaga um papel (vai para a Lixeira). Se estiver em uso, volta o fundo do Windows antes.
pub fn tirar(p: &Papel) -> Result<(), String> {
    let Some(a) = apagavel(p) else { return Err("este é da Steam".into()) };
    if p.arq.to_string_lossy() == atual() { aplicar(&papel_livre())?; }
    crate::acoes::insistir(|| if crate::acoes::para_lixeira(&a) { Ok(()) } else { Err(std::io::Error::other("o arquivo está em uso")) }).map_err(|e| e.to_string())
}
pub fn acervo() -> Vec<Papel> {
    let mut out = vec![];
    for e in std::fs::read_dir(pasta()).into_iter().flatten().flatten() {
        let p = e.path();
        let Some(tipo) = tipo_de(&p) else { continue };
        let q = e.metadata().and_then(|m| m.modified()).ok();
        out.push((q, Papel { nome: p.file_stem().unwrap_or_default().to_string_lossy().into(), previa: if tipo == Tipo::Imagem { p.clone() } else { previa_de(&p) }, id: String::new(), arq: p, tipo, we: false }));
    }
    for e in std::fs::read_dir(pasta().join("cenas")).into_iter().flatten().flatten() { if let Some(p) = projeto(&e.path()) { out.push((e.metadata().and_then(|m| m.modified()).ok(), Papel { we: false, id: String::new(), ..p })); } }
    for s in steam() {
        for d in [s.join(r"steamapps\workshop\content\431960"), s.join(r"steamapps\common\wallpaper_engine\projects\myprojects"), s.join(r"steamapps\common\wallpaper_engine\projects\defaultprojects")] {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() { if let Some(p) = projeto(&e.path()) { out.push((e.metadata().and_then(|m| m.modified()).ok(), p)); } }
        }
    }
    out.sort_by(|a, b| a.1.we.cmp(&b.1.we).then(b.0.cmp(&a.0))); // os nossos primeiro, depois os mais novos
    out.into_iter().map(|x| x.1).collect()
}

fn previa_de(p: &Path) -> PathBuf { let d = dados().join("previas"); let _ = std::fs::create_dir_all(&d); d.join(format!("{:016x}.bmp", crate::ui::id(&p.to_string_lossy()))) }
/// Cria as previas dos nossos videos que ainda nao tem.
pub fn previas(l: &[Papel]) -> bool {
    let mut fez = false;
    for p in l.iter().filter(|p| !p.we && p.tipo == Tipo::Video && !p.previa.exists()) { fez |= parado(&p.arq, &p.previa, 480, 270).is_ok(); }
    fez
}
/// Um quadro do video, salvo como imagem.
fn parado(v: &Path, d: &Path, w: usize, h: usize) -> Result<(), String> {
    let l = Leitor::novo(v).map_err(|e| e.message())?;
    l.ir((l.dur * 0.15).min(6.0));
    let (_, s) = l.proximo().ok_or("vídeo vazio")?;
    let q = l.quadro(&s, w, h).ok_or("não consegui ler o vídeo")?;
    bmp(d, q.w, q.h, &q.px)
}
fn bmp(d: &Path, w: usize, h: usize, px: &[u8]) -> Result<(), String> {
    let t = 54 + w * h * 4;
    let mut o = Vec::with_capacity(t);
    o.extend(b"BM"); o.extend((t as u32).to_le_bytes()); o.extend([0; 4]); o.extend(54u32.to_le_bytes()); o.extend(40u32.to_le_bytes());
    o.extend((w as i32).to_le_bytes()); o.extend((h as i32).to_le_bytes()); o.extend(1u16.to_le_bytes()); o.extend(32u16.to_le_bytes()); o.extend([0; 24]);
    for y in (0..h).rev() { o.extend_from_slice(&px[y * w * 4..][..w * 4]); }
    std::fs::write(d, o).map_err(|e| e.to_string())
}
/// WebP e GIF viram BMP: o papel de parede do Windows nao abre todos.
fn converter(o: &Path, d: &Path) -> windows::core::Result<()> { let (w, h, b) = pontos(o)?; bmp(d, w, h, &b).map_err(|_| windows::core::Error::from(E_FAIL)) }
fn pontos(o: &Path) -> windows::core::Result<(usize, usize, Vec<u8>)> {
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let q = f.CreateDecoderFromFilename(&HSTRING::from(o.as_os_str()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        let c = f.CreateFormatConverter()?;
        c.Initialize(&q, &GUID_WICPixelFormat32bppBGR, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let (mut w, mut h) = (0, 0);
        c.GetSize(&mut w, &mut h)?;
        let mut b = vec![0u8; w as usize * h as usize * 4];
        c.CopyPixels(std::ptr::null(), w * 4, &mut b)?;
        Ok((w as usize, h as usize, b))
    }
}

// aplicar ---------------------------------------------------------
fn por_no_windows(p: &Path) -> Result<(), String> {
    if crate::camada::modo() { return Ok(()); }
    let _ = reg::por(reg::Raiz::U, r"Control Panel\Desktop", "WallpaperStyle", Some(&reg::Val::Sz("10".into())));
    let _ = reg::por(reg::Raiz::U, r"Control Panel\Desktop", "TileWallpaper", Some(&reg::Val::Sz("0".into())));
    let mut s: Vec<u16> = p.to_string_lossy().encode_utf16().chain([0]).collect();
    unsafe { SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(s.as_mut_ptr() as *mut _), SPIF_UPDATEINIFILE) }.map_err(|_| "o Windows recusou a imagem".to_string())
}
/// Comando simples para o Wallpaper Engine: play, pause, stop, mute, unmute.
pub fn mandar(c: &str) { if aberto("wallpaper64") || aberto("wallpaper32") { deles(&["-control", c]); } }
/// O papel escolhido e do Wallpaper Engine, mas ele nao abriu com o Windows.
pub fn usa_we() -> bool { regras::ler()["usa_we"] == true }
pub fn acordar_we() { if !aberto("wallpaper64") && !aberto("wallpaper32") { deles(&["-control", "openWallpaper", "-file", &atual()]); } }
pub fn deles(a: &[&str]) -> bool { motor_deles().is_some_and(|e| std::process::Command::new(e).args(a).spawn().is_ok()) }
pub fn aberto(nome: &str) -> bool { crate::memoria::processos().iter().any(|p| p.1.eq_ignore_ascii_case(nome)) }

pub fn aplicar(p: &Papel) -> Result<(), String> {
    if p.id == LIVRE { if aberto("wallpaper64") || aberto("wallpaper32") { deles(&["-control", "closeWallpaper"]); } gravar("fica_we", json!(false)); return original(); }
    let e = estado();
    if e.get("original").is_none() { gravar("original", json!(reg::sz(reg::Raiz::U, r"Control Panel\Desktop", "WallPaper").unwrap_or_default())); }
    let cena = p.tipo == Tipo::Cena && p.arq.parent().is_some_and(crate::cena::serve);
    let tipo = if cena { "cena" } else if p.tipo == Tipo::Pagina {
        if !crate::pagina::tem() { return Err("falta o WebView2 da Microsoft neste Windows. Ele é grátis e desenha as páginas".into()); }
        "pagina"
    } else if p.tipo == Tipo::Cena {
        if !usa_we() { return Err("essa cena é 3D e o nosso motor ainda não desenha".into()); }
        if !deles(&["-control", "openWallpaper", "-file", &p.arq.to_string_lossy()]) { return Err("o Wallpaper Engine não está instalado".into()); }
        "we"
    } else {
        if !p.arq.is_file() { return Err("o arquivo não está mais lá".into()); }
        if p.tipo == Tipo::Imagem {
            let a = if matches!(ext(&p.arq).as_str(), "jpg" | "jpeg" | "png" | "bmp") { p.arq.clone() } else { let d = dados().join("papel-imagem.bmp"); converter(&p.arq, &d).map_err(|_| "não consegui abrir essa imagem".to_string())?; d };
            por_no_windows(&a)?;
            "imagem"
        } else { "video" } // a imagem parada quem faz e o motor, depois que o video ja apareceu
    };
    gravar_tudo(&[("tipo", json!(tipo)), ("arq", json!(p.arq.to_string_lossy())), ("nome", json!(p.nome)), ("fica_we", json!(false)), ("pausado", json!(false)), ("simples", json!(false))]);
    ligar_motor();
    if tipo != "we" && (aberto("wallpaper64") || aberto("wallpaper32")) { deles(&["-control", "closeWallpaper"]); }
    if camada().is_some_and(crate::camada::cobre) { let _ = std::fs::write(dados().join("recado.txt"), "Papel trocado. Aparece quando a música acabar"); }
    Ok(())
}
pub fn ligar_motor() {
    if estado().get("tipo").and_then(|v| v.as_str()).is_none_or(|t| t != "video" && t != "cena" && t != "pagina") { return; }
    if unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, w!("VisualClean_papel")).map(|h| { let _ = CloseHandle(h); }).is_ok() } { return; }
    if let Ok(e) = std::env::current_exe() { let _ = std::process::Command::new(e).arg("--motor").spawn(); }
}
pub fn original() -> Result<(), String> {
    let o = estado().get("original").and_then(|v| v.as_str()).unwrap_or("").to_string();
    gravar_tudo(&[("tipo", json!("original")), ("arq", json!(""))]);
    por_no_windows(Path::new(&o))
}
fn copiar_pasta(de: &Path, para: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(para)?;
    for e in std::fs::read_dir(de)? { let e = e?; let p = para.join(e.file_name()); if e.file_type()?.is_dir() { copiar_pasta(&e.path(), &p)?; } else { std::fs::copy(e.path(), p)?; } }
    Ok(())
}
/// Abre um .zip comum numa pasta. Nomes que tentam sair dela sao ignorados.
struct NoZip { nome: String, fl: usize, met: usize, cp: usize, un: usize, on: usize }
fn ruim() -> String { "esse .zip está estragado ou tem senha".to_string() }
fn indice(b: &[u8]) -> Option<Vec<NoZip>> {
    let n2 = |p: usize| b.get(p..p + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as usize);
    let n4 = |p: usize| b.get(p..p + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as usize);
    let f = (b.len().saturating_sub(66_000)..b.len().saturating_sub(21)).rev().find(|p| b[*p..].starts_with(b"PK\x05\x06"))?;
    let (q, mut p) = (n2(f + 10)?, n4(f + 16)?);
    let mut l = vec![];
    for _ in 0..q {
        if !b.get(p..)?.starts_with(b"PK\x01\x02") { return None; }
        let (fl, met, cp, un, ln, ex, co, on) = (n2(p + 8)?, n2(p + 10)?, n4(p + 20)?, n4(p + 24)?, n2(p + 28)?, n2(p + 30)?, n2(p + 32)?, n4(p + 42)?);
        let nome = String::from_utf8_lossy(b.get(p + 46..p + 46 + ln)?).replace('\\', "/");
        p += 46 + ln + ex + co;
        if !nome.ends_with('/') { l.push(NoZip { nome, fl, met, cp, un, on }); }
    }
    Some(l)
}
/// Nomes e tamanhos do que tem dentro, sem abrir nada.
pub fn lista_zip(o: &Path) -> Option<Vec<(String, usize)>> { indice(&std::fs::read(o).ok()?).map(|l| l.into_iter().map(|n| (n.nome, n.un)).collect()) }
pub fn abrir_zip(o: &Path, d: &Path) -> Result<(), String> {
    let b = std::fs::read(o).map_err(|e| e.to_string())?;
    let n2 = |p: usize| b.get(p..p + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as usize);
    let mut tot = 0usize;
    for NoZip { nome, fl, met, cp, un, on } in indice(&b).ok_or_else(ruim)? {
        let partes: Vec<&str> = nome.split('/').filter(|s| !s.is_empty() && *s != ".").collect();
        if partes.iter().any(|s| *s == ".." || s.contains(':')) || partes.is_empty() { continue; }
        tot += un;
        if tot > 4 << 30 { return Err("esse .zip é grande demais".into()); }
        if fl & 1 != 0 { return Err("esse .zip tem senha. Extraia e traga a pasta".into()); }
        let i = on + 30 + n2(on + 26).ok_or_else(ruim)? + n2(on + 28).ok_or_else(ruim)?;
        let c = b.get(i..i.checked_add(cp).ok_or_else(ruim)?).ok_or_else(ruim)?;
        let dados = match met { 0 => c.to_vec(), 8 => miniz_oxide::inflate::decompress_to_vec_with_limit(c, un).map_err(|_| ruim())?, _ => return Err("esse .zip usa um formato que não conheço".into()) };
        let a = partes.iter().fold(d.to_path_buf(), |a, s| a.join(s));
        if let Some(x) = a.parent() { std::fs::create_dir_all(x).map_err(|e| e.to_string())?; }
        std::fs::write(a, dados).map_err(|e| e.to_string())?;
    }
    Ok(())
}
/// Todas as pastas com um papel dentro, e as fotos e videos soltos.
fn achar_tudo(d: &Path, n: u32, cenas: &mut Vec<PathBuf>, soltos: &mut Vec<PathBuf>) {
    if d.join("project.json").is_file() || d.join("scene.pkg").is_file() || d.join("scene.json").is_file() { cenas.push(d.into()); return; }
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let p = e.path();
        if e.file_name().to_string_lossy().starts_with('.') || e.file_name() == "__MACOSX" { continue; }
        if p.is_dir() { if n > 0 { achar_tudo(&p, n - 1, cenas, soltos); } } else if tipo_de(&p).is_some() || ext(&p) == "pkg" { soltos.push(p); }
    }
}
/// Traz o que houver num .zip ou numa pasta: uma cena, varias, ou fotos e videos.
pub fn importar_varios(o: &Path) -> Result<Vec<Papel>, String> {
    if !o.is_dir() && ext(o) != "zip" { return importar(o).map(|p| vec![p]); }
    let base = pasta().join("cenas");
    std::fs::create_dir_all(&base).map_err(|e| e.to_string())?;
    let t = base.join(format!(".zip{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&t);
    let de = if o.is_dir() { o.to_path_buf() } else { if let Err(e) = abrir_zip(o, &t) { let _ = std::fs::remove_dir_all(&t); return Err(e); } t.clone() };
    let (mut cenas, mut soltos) = (vec![], vec![]);
    achar_tudo(&de, 6, &mut cenas, &mut soltos);
    let (mut l, mut erro) = (vec![], None);
    for c in cenas.iter().take(200) {
        // o nome da pasta, ou o do .zip quando ele e a propria cena
        let n = if *c == t { o.file_stem() } else { c.file_name() }.unwrap_or_default().to_string_lossy().to_string();
        match cena_de(c, &n) { Ok(p) => l.push(p), Err(e) => erro = Some(e) }
    }
    for a in soltos.iter().take(200) { match importar(a) { Ok(p) => l.push(p), Err(e) => erro = Some(e) } }
    let _ = std::fs::remove_dir_all(&t);
    if l.is_empty() { Err(erro.unwrap_or("não achei papel de parede aí dentro".into())) } else { Ok(l) }
}
/// Copia a pasta de uma cena para o acervo e confere se o motor abre.
fn cena_de(o: &Path, nome: &str) -> Result<Papel, String> {
    let base = pasta().join("cenas");
    let d = (1..).map(|k| base.join(if k == 1 { limpo(nome) } else { format!("{} {k}", limpo(nome)) })).find(|p| !p.exists()).unwrap();
    let r = copiar_pasta(o, &d).map_err(|e| e.to_string()).and_then(|_| pronta(&d, nome));
    if r.is_err() { let _ = std::fs::remove_dir_all(&d); }
    r
}
fn pronta(d: &Path, nome: &str) -> Result<Papel, String> {
    if !d.join("project.json").is_file() { std::fs::write(d.join("project.json"), json!({ "title": nome, "type": "scene", "file": "scene.json" }).to_string()).map_err(|e| e.to_string())?; }
    let p = projeto(d).ok_or("isso não parece um papel de parede")?;
    if p.tipo == Tipo::Cena && !crate::cena::serve(d) { return Err("essa cena é 3D ou está incompleta, o motor próprio ainda não abre".into()); }
    Ok(Papel { we: false, id: String::new(), ..p })
}
/// Traz uma cena que a pessoa ja tem em arquivo (pasta ou .pkg). Nao precisa do Wallpaper Engine.
fn importar_cena(o: &Path) -> Result<Papel, String> {
    let er = |e: std::io::Error| e.to_string();
    let solto = ext(o) == "pkg";
    let raiz = if solto && o.parent().is_none_or(|d| !d.join("project.json").is_file()) { o.file_stem() } else { o.parent().and_then(|d| d.file_name()) }.unwrap_or_default().to_string_lossy().to_string();
    let base = pasta().join("cenas");
    std::fs::create_dir_all(&base).map_err(er)?;
    let d = (1..).map(|k| base.join(if k == 1 { limpo(&raiz) } else { format!("{} {k}", limpo(&raiz)) })).find(|p| !p.exists()).unwrap();
    let r = (|| -> Result<Papel, String> {
        if solto && !o.with_file_name("project.json").is_file() {
            std::fs::create_dir_all(&d).map_err(er)?;
            std::fs::copy(o, d.join("scene.pkg")).map_err(er)?;
        } else { copiar_pasta(o.parent().ok_or("caminho estranho")?, &d).map_err(er)?; }
        pronta(&d, &raiz)
    })();
    if r.is_err() { let _ = std::fs::remove_dir_all(&d); }
    r
}
/// Copia um arquivo do PC para o acervo.
pub fn importar(o: &Path) -> Result<Papel, String> {
    if ext(o) == "zip" { return importar_varios(o)?.into_iter().next().ok_or("não achei papel de parede aí dentro".into()); }
    if ext(o) == "pkg" || o.file_name().is_some_and(|n| n.eq_ignore_ascii_case("project.json")) { return importar_cena(o); }
    let tipo = tipo_de(o).ok_or("esse tipo de arquivo não serve de papel de parede")?;
    let d = livre(&o.file_stem().unwrap_or_default().to_string_lossy(), &ext(o));
    std::fs::copy(o, &d).map_err(|e| e.to_string())?;
    Ok(Papel { nome: d.file_stem().unwrap_or_default().to_string_lossy().into(), previa: PathBuf::new(), arq: d, tipo, we: false, id: String::new() })
}
pub fn limpo(nome: &str) -> String {
    let n: String = nome.chars().map(|c| if c.is_alphanumeric() || " -_.()".contains(c) { c } else { ' ' }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    if n.is_empty() { "papel".into() } else { n.chars().take(70).collect::<String>().trim_end_matches([' ', '.']).to_string() }
}
fn livre(nome: &str, e: &str) -> PathBuf {
    let n = limpo(nome);
    (0..).map(|k| pasta().join(if k == 0 { format!("{n}.{e}") } else { format!("{n} {}.{e}", k + 1) })).find(|p| !p.exists()).unwrap()
}

// links -----------------------------------------------------------
pub struct Resp { tipo: String, pub corpo: Vec<u8> }
fn pegar(url: &str, ate: usize, andou: &dyn Fn(usize, usize)) -> Result<Resp, String> { pedir("GET", url, "", &[], ate, andou) }
/// Conversa por HTTPS com o que ja vem no Windows. `ate` limita o tamanho em bytes.
pub fn pedir(metodo: &str, url: &str, cab: &str, manda: &[u8], ate: usize, andou: &dyn Fn(usize, usize)) -> Result<Resp, String> {
    #[cfg(feature = "teste")]
    if let Ok(d) = std::env::var("GC_REDE") { std::thread::sleep(std::time::Duration::from_millis(60)); let c = url[8..].split(['/', '?']).next().unwrap_or("").to_string(); let _ = (metodo, cab, manda); let mut q = Path::new(&d).join(&c); if q.is_dir() { q = q.join(url.split('?').next().unwrap_or("").rsplit('/').next().unwrap_or("")); } return std::fs::read(q).map(|b| Resp { tipo: String::new(), corpo: b }).map_err(|_| "sem conexão com esse site".into()); }
    use windows::Win32::Networking::WinHttp::*;
    let sem = |_: windows::core::Error| "sem conexão com esse site".to_string();
    let r = url.strip_prefix("https://").ok_or("só abro links https")?;
    let (casa, resto) = r.split_once('/').unwrap_or((r, ""));
    if casa.contains('@') || casa.contains(':') { return Err("link estranho".into()); }
    struct H(*mut core::ffi::c_void);
    impl Drop for H { fn drop(&mut self) { unsafe { let _ = WinHttpCloseHandle(self.0); } } }
    unsafe {
        let s = H(WinHttpOpen(w!("GustavoCustomizer/4 (Windows; uso pessoal)"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0));
        if s.0.is_null() { return Err("sem internet".into()); }
        let _ = WinHttpSetTimeouts(s.0, 10000, 10000, 20000, 30000);
        let c = H(WinHttpConnect(s.0, &HSTRING::from(casa), 443, 0));
        let q = H(WinHttpOpenRequest(c.0, &HSTRING::from(metodo), &HSTRING::from(format!("/{resto}")), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_FLAG_SECURE));
        if q.0.is_null() { return Err("sem internet".into()); }
        let cb: Vec<u16> = cab.encode_utf16().collect();
        WinHttpSendRequest(q.0, (!cb.is_empty()).then_some(&cb[..]), (!manda.is_empty()).then_some(manda.as_ptr() as *const _), manda.len() as u32, manda.len() as u32, 0).map_err(sem)?;
        WinHttpReceiveResponse(q.0, std::ptr::null_mut()).map_err(sem)?;
        let num = |k: u32| { let (mut v, mut n) = (0u32, 4u32); WinHttpQueryHeaders(q.0, k | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut v as *mut _ as *mut _), &mut n, std::ptr::null_mut()).is_ok().then_some(v) };
        match num(WINHTTP_QUERY_STATUS_CODE) { Some(200) => {} Some(404) => return Err("esse link não existe mais".into()), Some(401 | 403) => return Err("o site não deixou baixar".into()), Some(429) => return Err("o site pediu para esperar um pouco".into()), n => return Err(format!("o site respondeu {}", n.unwrap_or(0))) }
        let total = num(WINHTTP_QUERY_CONTENT_LENGTH).unwrap_or(0) as usize;
        if total > ate { return Err("arquivo grande demais".into()); }
        let (mut b, mut n) = ([0u16; 200], 400u32);
        let tipo = if WinHttpQueryHeaders(q.0, WINHTTP_QUERY_CONTENT_TYPE, PCWSTR::null(), Some(b.as_mut_ptr() as *mut _), &mut n, std::ptr::null_mut()).is_ok() { String::from_utf16_lossy(&b[..n as usize / 2]).to_lowercase() } else { String::new() };
        let mut corpo = Vec::with_capacity(total);
        let mut t = vec![0u8; 1 << 16];
        loop {
            let mut l = 0u32;
            WinHttpReadData(q.0, t.as_mut_ptr() as *mut _, t.len() as u32, &mut l).map_err(|_| "a conexão caiu no meio".to_string())?;
            if l == 0 { break; }
            corpo.extend_from_slice(&t[..l as usize]);
            if corpo.len() > ate { return Err("arquivo grande demais".into()); }
            andou(corpo.len(), total);
        }
        if total > 0 && corpo.len() < total { return Err("a conexão caiu no meio".into()); }
        Ok(Resp { tipo, corpo })
    }
}
/// Pelo conteudo, nao pelo nome.
fn formato(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0xff, 0xd8, 0xff]) { Some("jpg") } else if b.starts_with(b"\x89PNG") { Some("png") } else if b.len() > 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" { Some("webp") } else if b.starts_with(b"GIF8") { Some("gif") } else if b.len() > 12 && &b[4..8] == b"ftyp" { Some("mp4") } else if b.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) { Some("webm") } else { None }
}
const MB: usize = 1 << 20;

pub enum Pedido { Pronto(Papel), /// Item da oficina que ainda nao esta no PC: a Steam baixa e a gente espera.
    Steam(String) }

pub fn id_oficina(l: &str) -> Option<String> {
    if !l.contains("steamcommunity.com/") { return None; }
    let i: String = l.split(['?', '&']).find_map(|p| p.strip_prefix("id="))?.chars().take_while(|c| c.is_ascii_digit()).collect();
    (!i.is_empty()).then_some(i)
}

pub fn do_link(l: &str, andou: &dyn Fn(usize, usize)) -> Result<Pedido, String> {
    let l = l.trim().trim_matches('"');
    if Path::new(l).is_file() { return importar(Path::new(l)).map(Pedido::Pronto); }
    let l = l.replacen("http://", "https://", 1);
    if !l.starts_with("https://") || l.contains(char::is_whitespace) { return Err("copie um link primeiro".into()); }
    if let Some(i) = id_oficina(&l) {
        if let Some(p) = acervo().into_iter().find(|p| p.we && p.id == i) { return Ok(Pedido::Pronto(p)); }
        if motor_deles().is_none() && crate::oficina::usuario().is_empty() { return Err("diga a sua conta em Descobrir > Oficina da Steam. Ela precisa ter o Wallpaper Engine".into()); }
        return Ok(Pedido::Steam(i));
    }
    let casa = l[8..].split('/').next().unwrap_or("").trim_start_matches("www.").to_string();
    let ult = |u: &str| u.split(['?', '#']).next().unwrap_or("").trim_end_matches('/').rsplit('/').next().unwrap_or("").to_string();
    if casa == "wallhaven.cc" || casa == "whvn.cc" {
        let i = ult(&l);
        if i.is_empty() || i.len() > 12 || !i.chars().all(|c| c.is_ascii_alphanumeric()) || casa == "wallhaven.cc" && !l.contains("/w/") { return Err("abra o papel de parede no Wallhaven e copie o link dele".into()); }
        let j: Value = serde_json::from_slice(&pegar(&format!("https://wallhaven.cc/api/v1/w/{i}"), MB, &|_, _| ()).map_err(|e| if e.contains("não deixou") { "o Wallhaven só mostra esse para quem tem conta".to_string() } else { e })?.corpo).map_err(|_| "o Wallhaven respondeu algo estranho".to_string())?;
        let u = j["data"]["path"].as_str().ok_or("o Wallhaven não disse onde está a imagem")?.to_string();
        return salvar(&u, &format!("wallhaven {i}"), andou);
    }
    let nome = ult(&l);
    let nome = nome.rsplit_once('.').map_or(nome.clone(), |(a, _)| a.to_string());
    let r = pegar(&l, 700 * MB, andou)?;
    if let Some(e) = formato(&r.corpo) { return guardar(&nome, e, &r.corpo); }
    if !r.tipo.contains("html") { return Err("esse link não é de imagem nem de vídeo".into()); }
    // pagina comum: usa o video ou a imagem que ela mesma indica para compartilhar
    let h = String::from_utf8_lossy(&r.corpo).to_string();
    let achado = meta(&h, "og:video:secure_url").or(meta(&h, "og:video:url")).or(meta(&h, "og:video")).filter(|u| [".mp4", ".webm"].iter().any(|e| u.contains(e))).or_else(|| fonte(&h)).or(meta(&h, "og:image")).ok_or("não achei papel de parede nessa página. Tente o link direto do arquivo")?;
    let u = if achado.starts_with("//") { format!("https:{achado}") } else if achado.starts_with('/') { format!("https://{}{achado}", l[8..].split('/').next().unwrap()) } else { achado.replacen("http://", "https://", 1) };
    salvar(&u, &nome, andou)
}
pub fn salvar(u: &str, nome: &str, andou: &dyn Fn(usize, usize)) -> Result<Pedido, String> { let r = pegar(u, 700 * MB, andou)?; guardar(nome, formato(&r.corpo).ok_or("o arquivo não é imagem nem vídeo")?, &r.corpo) }
fn guardar(nome: &str, e: &str, b: &[u8]) -> Result<Pedido, String> {
    let d = livre(nome, e);
    let t = d.with_extension("baixando");
    std::fs::write(&t, b).and_then(|_| std::fs::rename(&t, &d)).map_err(|e| e.to_string())?;
    Ok(Pedido::Pronto(Papel { nome: d.file_stem().unwrap_or_default().to_string_lossy().into(), previa: PathBuf::new(), tipo: tipo_de(&d).unwrap(), arq: d, we: false, id: String::new() }))
}
pub fn attr(tag: &str, k: &str) -> Option<String> { let i = tag.find(&format!("{k}="))? + k.len() + 1; let q = tag[i..].chars().next()?; let v = if q == '"' || q == '\'' { tag[i + 1..].split(q).next()? } else { tag[i..].split([' ', '>', '\n']).next()? }; Some(v.replace("&amp;", "&")) }
fn meta(h: &str, p: &str) -> Option<String> { h.split("<meta").skip(1).filter_map(|t| t.split('>').next()).find(|t| attr(t, "property").or(attr(t, "name")).as_deref() == Some(p)).and_then(|t| attr(t, "content")).filter(|s| !s.is_empty()) }
fn fonte(h: &str) -> Option<String> { h.split(['<']).filter(|t| t.starts_with("source") || t.starts_with("video")).filter_map(|t| t.split('>').next()).filter_map(|t| attr(t, "src")).find(|u| u.contains(".mp4") || u.contains(".webm")) }

/// Espera a Steam terminar de baixar o item (ate 15 minutos).
pub fn esperar_steam(i: &str) -> Option<Papel> {
    for _ in 0..450 {
        std::thread::sleep(std::time::Duration::from_secs(2));
        if let Some(p) = acervo().into_iter().find(|p| p.we && p.id == i && p.arq.is_file()) { std::thread::sleep(std::time::Duration::from_secs(2)); return Some(p); }
    }
    None
}

// motor -----------------------------------------------------------
/// A camada que fica entre o papel de parede e os icones.
pub fn atras_dos_icones() -> Option<HWND> {
    unsafe {
        if let Some(h) = camada() { if crate::regras::classe(h) == "WorkerW" { return Some(h); } } // ja existe: pedir de novo pode desmontar o que esta nela
        if let Ok(pm) = FindWindowW(w!("Progman"), None) { let _ = SendMessageTimeoutW(pm, 0x052C, WPARAM(0xD), LPARAM(1), SMTO_NORMAL, 1000, None); }
        camada()
    }
}
/// A mesma camada, sem pedir para o Windows criar.
pub fn camada() -> Option<HWND> {
    unsafe {
        if std::env::args().any(|a| a == "--teste-mesa") || cfg!(feature = "teste") && std::env::var("GC_MESA").is_ok() { return Some(GetDesktopWindow()); }
        let pm = FindWindowW(w!("Progman"), None).ok()?;
        extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL { unsafe { if FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), None).is_ok_and(|d| !d.is_invalid()) { if let Ok(n) = FindWindowExW(None, Some(h), w!("WorkerW"), None) { *(l.0 as *mut HWND) = n; } } } TRUE }
        let mut o = HWND::default();
        let _ = EnumWindows(Some(cb), LPARAM(&mut o as *mut _ as isize));
        if o.is_invalid() { o = FindWindowExW(Some(pm), None, w!("WorkerW"), None).unwrap_or(pm); } // Windows 11 novo: fica dentro do Progman
        Some(o)
    }
}

static AVISO: AtomicU32 = AtomicU32::new(0); // 1 pronto, 2 acabou, 3 erro
#[implement(IMFPMediaPlayerCallback)]
struct Ouvinte { vez: u32 }
impl IMFPMediaPlayerCallback_Impl for Ouvinte_Impl {
    fn OnMediaPlayerEvent(&self, e: *const MFP_EVENT_HEADER) {
        if self.vez != VEZ.load(Relaxed) { return; } // aviso do video que esta saindo
        let e = unsafe { &*e };
        if e.hrEvent.is_err() { anotar(&format!("tocador: {:?} no aviso {}", e.hrEvent, e.eEventType.0)); AVISO.store(3, Relaxed); } else if e.eEventType == MFP_EVENT_TYPE_PLAYBACK_ENDED { AVISO.store(2, Relaxed); } else if e.eEventType == MFP_EVENT_TYPE_MEDIAITEM_SET { AVISO.store(1, Relaxed); }
    }
}

struct Tela { h: HWND, q: RECT, tocador: Option<IMFPMediaPlayer> }
extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe { match m { WM_ERASEBKGND => LRESULT(1), WM_PAINT => { let mut p = PAINTSTRUCT::default(); BeginPaint(h, &mut p); let _ = EndPaint(h, &p); LRESULT(0) } _ => DefWindowProcW(h, m, wp, lp) } }
}
extern "system" fn proc_ouvido(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT { if m == WM_POWERBROADCAST { regras::energia_msg(wp, lp); return LRESULT(1); } unsafe { DefWindowProcW(h, m, wp, lp) } }
/// Som, velocidade e encaixe escolhidos nos ajustes. So a primeira tela tem som, senao faria eco.
unsafe fn afinar(t: &Tela, i: usize, c: &Value, a: Ac) {
    let Some(p) = &t.tocador else { return };
    let v = regras::n(c, "volume", 50).clamp(0, 100) as f32 / 100.0;
    let _ = p.SetVolume(v);
    let _ = p.SetMute(i > 0 || c["mudo"] != false || v == 0.0 || a >= Ac::Mudo);
    let _ = p.SetRate((regras::n(c, "velocidade", 100).clamp(25, 200) as f32) / 100.0);
    cobrir(p, &t.q, &regras::s(c, "encaixe"));
}
/// Uma janela maximizada ou em tela cheia esconde este monitor?
pub fn coberto(q: &RECT) -> bool {
    unsafe {
        let f = GetForegroundWindow();
        if f.is_invalid() || f == GetDesktopWindow() || IsIconic(f).as_bool() { return false; }
        let mut b = [0u16; 64];
        let n = GetClassNameW(f, &mut b) as usize;
        let c = String::from_utf16_lossy(&b[..n]);
        if ["Progman", "WorkerW", "Shell_TrayWnd", "VisualCleanSeletor", "VisualCleanCena", "VisualCleanPagina", "VisualCleanPapel", "VisualCleanClipe", "VisualCleanFoto"].contains(&c.as_str()) { return false; }
        let mut r = RECT::default();
        let _ = GetWindowRect(f, &mut r);
        let m = (r.left.max(q.left), r.top.max(q.top), r.right.min(q.right), r.bottom.min(q.bottom));
        let (a, t) = ((m.2 - m.0).max(0) as i64 * (m.3 - m.1).max(0) as i64, (q.right - q.left) as i64 * (q.bottom - q.top) as i64);
        a * 100 >= t * 93
    }
}

/// O motor de papel de parede: troca entre video e cena sem fechar.
pub fn motor() {
    let a: Vec<String> = std::env::args().collect();
    if let Some(i) = a.iter().position(|x| x == "musica") { return motor_musica(a.get(i + 1).map_or("", |s| s), a.get(i + 2).map_or("", |s| s)); }
    unsafe {
        let _m = CreateMutexW(None, false, w!("VisualClean_papel"));
        if GetLastError() == ERROR_ALREADY_EXISTS { return; }
        let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        loop { if match estado()["tipo"].as_str() { Some("video") => motor_video(), Some("cena") => crate::palco::rodar(), Some("pagina") => crate::pagina::rodar(), _ => true } { break; } }
        limpar_velhas();
    }
}
/// O papel de uma musica, numa camada que entra e sai devagar por cima do papel de parede.
fn motor_musica(tipo: &str, arq: &str) {
    crate::camada::MODO.store(true, Relaxed);
    *MEU.lock().unwrap() = json!({"tipo": tipo, "arq": arq, "pausado": false, "simples": false});
    unsafe {
        let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    crate::camada::ouvir();
    anotar(&format!("papel da musica: {arq}"));
    let nova = loop { match estado()["tipo"].as_str() { Some("video") => if motor_video() { break true; }, Some("cena") => if crate::palco::rodar() { break true; }, Some("imagem") => if let Err(e) = foto_na_camada(Path::new(arq)) { anotar(&format!("foto da musica: {}", e.message())); gravar("tipo", json!("erro")); }, _ => break false } };
    if !nova { println!("erro papel"); } // com versao nova a barra tambem reinicia e abre de novo
}
struct Fotos { l: i32, a: i32, px: Vec<u8> }
static mut FOTO: Option<Fotos> = None;
#[allow(static_mut_refs)]
extern "system" fn proc_foto(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe { match m {
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut p = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut p);
            if let Some(f) = &FOTO {
                let mut c = RECT::default();
                let _ = GetClientRect(h, &mut c);
                let (w, a, modo) = (c.right, c.bottom, regras::s(&regras::ler(), "encaixe"));
                let (ex, ey) = (w as f32 / f.l as f32, a as f32 / f.a as f32);
                let e = if modo == "caber" { ex.min(ey) } else { ex.max(ey) };
                let (dw, dh) = if modo == "esticar" { (w, a) } else { ((f.l as f32 * e).round() as i32, (f.a as f32 * e).round() as i32) };
                if dw < w || dh < a { FillRect(dc, &c, HBRUSH(GetStockObject(BLACK_BRUSH).0)); }
                SetStretchBltMode(dc, HALFTONE);
                let b = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: f.l, biHeight: -f.a, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
                StretchDIBits(dc, (w - dw) / 2, (a - dh) / 2, dw, dh, 0, 0, f.l, f.a, Some(f.px.as_ptr() as *const _), &b, DIB_RGB_COLORS, SRCCOPY);
            }
            let _ = EndPaint(h, &p);
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, wp, lp),
    } }
}
fn foto_na_camada(arq: &Path) -> windows::core::Result<()> {
    let (l, a, px) = pontos(arq)?;
    unsafe {
        FOTO = Some(Fotos { l: l as i32, a: a as i32, px });
        let inst = GetModuleHandleW(None)?;
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc_foto), hInstance: inst.into(), lpszClassName: w!("VisualCleanFoto"), ..Default::default() });
        let mut ts: Vec<(HWND, RECT)> = vec![];
        let (mut m, exe) = (MSG::default(), crate::fundo::hora_exe());
        loop {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); }
            let q = telas();
            if q.len() != ts.len() || q.iter().zip(&ts).any(|(a, b)| *a != b.1 || !IsWindow(Some(b.0)).as_bool()) {
                for t in ts.drain(..) { let _ = DestroyWindow(t.0); }
                let Some(pai) = atras_dos_icones() else { std::thread::sleep(std::time::Duration::from_secs(1)); continue };
                for q in q {
                    let mut c = [POINT { x: q.left, y: q.top }];
                    MapWindowPoints(None, Some(pai), &mut c);
                    let h = CreateWindowExW(WS_EX_NOACTIVATE | crate::camada::estilo(), w!("VisualCleanFoto"), w!(""), WS_CHILD, c[0].x, c[0].y, q.right - q.left, q.bottom - q.top, Some(pai), None, Some(inst.into()), None)?;
                    crate::camada::preparar(h);
                    crate::camada::mostrar(h, pai);
                    let _ = UpdateWindow(h);
                    ts.push((h, q));
                }
            }
            if exe.is_some() && crate::fundo::hora_exe().is_some_and(|x| Some(x) != exe) { gravar("tipo", json!("fim")); return Ok(()); }
            let _ = MsgWaitForMultipleObjects(None, false, 1000, QS_ALLINPUT);
        }
    }
}
/// Papel que estava com o Wallpaper Engine: passa para o nosso motor. O deles so continua se a pessoa ligou essa opcao.
pub fn assumir() {
    let e = estado();
    let a = e["arq"].as_str().unwrap_or("").to_string();
    if e["tipo"] != "we" { return; }
    let d = Path::new(&a).parent().unwrap_or(Path::new("")).to_path_buf();
    let t = match projeto(&d).map(|p| p.tipo) { Some(Tipo::Pagina) if crate::pagina::tem() => "pagina", Some(Tipo::Cena) if crate::cena::serve(&d) && (e["fica_we"] != true || !usa_we()) => "cena", _ if usa_we() => return, _ => "imagem" };
    anotar(&format!("papel do Wallpaper Engine agora e nosso: {t}"));
    gravar_tudo(&[("tipo", json!(t)), ("fica_we", json!(false))]);
    if aberto("wallpaper64") || aberto("wallpaper32") { deles(&["-control", "closeWallpaper"]); }
    ligar_motor();
}
/// O nosso motor nao deu conta. Fica a ultima imagem parada; o Wallpaper Engine so entra se a pessoa ligou essa opcao.
pub fn reserva(arq: &str) {
    if crate::camada::modo() { return gravar("tipo", json!("erro")); }
    if atual() != arq { return; }
    if usa_we() { gravar("fica_we", json!(true)); if deles(&["-control", "openWallpaper", "-file", arq]) { return gravar("tipo", json!("we")); } }
    gravar("tipo", json!("imagem"));
    let _ = std::fs::write(dados().join("recado.txt"), "Esse papel não abriu. Escolha outro");
}
/// Guarda um quadro da cena como papel parado do Windows: aparece ao ligar o PC e quando o motor para.
pub fn parado_da_cena(w: usize, h: usize, px: Vec<u8>) { if crate::camada::modo() { return; } std::thread::spawn(move || { let d = dados().join("papel-parado.bmp"); if bmp(&d, w, h, &px).is_ok() { let _ = por_no_windows(&d); } }); }
/// Igual, a partir de uma imagem ja salva.
pub fn parado_do_arquivo(o: &Path) { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } let d = dados().join("papel-parado.bmp"); match converter(o, &d) { Ok(()) => { let _ = por_no_windows(&d); } Err(e) => anotar(&format!("foto da pagina: {}", e.message())) } let _ = std::fs::remove_file(o); }
fn motor_video() -> bool {
    let mut sair = false;
    unsafe {
        let inst = GetModuleHandleW(None).unwrap();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: w!("VisualCleanPapel"), ..Default::default() });
        let (mut arq, mut ts): (String, Vec<Tela>) = (String::new(), vec![]);
        let mut pai = HWND::default();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc_ouvido), hInstance: inst.into(), lpszClassName: w!("VisualCleanOuvido"), ..Default::default() });
        if let Ok(o) = CreateWindowExW(WS_EX_TOOLWINDOW, w!("VisualCleanOuvido"), w!(""), WS_POPUP, 0, 0, 0, 0, None, None, Some(inst.into()), None) { regras::ouvir_tela(o); }
        let (mut lido, mut parado_) = (if crate::camada::modo() { Some(std::time::UNIX_EPOCH) } else { None }, false);
        let (mut vg, mut cfg, mut cfg_h) = (regras::Vigia::novo(), regras::ler(), regras::hora());
        let mut acs: Vec<Ac> = vec![]; // o que cada tela esta fazendo
        let (mut livre, mut pausado) = (false, false); // livre: parou e soltou a memoria
        let exe = crate::fundo::hora_exe();
        let mut volta = 0u32;
        let (mut troca, mut falta_parado) = (std::time::Instant::now(), false);
        let mut abriu: Option<std::time::Instant> = None; // ainda esperando o tocador responder
        let mut ver: Option<std::time::Instant> = None; // falta conferir se apareceu
        let (mut volta_em, mut demoras, mut erros): (Option<std::time::Instant>, u32, u32) = (None, 0, 0); // quando tentar de novo o tocador da placa
        let mut m = MSG::default();
        loop {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); }
            if volta % 80 == 79 && exe.is_some() && crate::fundo::hora_exe().is_some_and(|x| Some(x) != exe) { sair = true; break; } // versao nova: o fundo abre de novo
            if volta % 2 == 0 {
                let q = std::fs::metadata(dados().join("papel.json")).and_then(|m| m.modified()).ok();
                let mudou_tela = !ts.is_empty() && { let v = telas(); v.len() != ts.len() || v.iter().zip(&ts).any(|(a, b)| *a != b.q) };
                let mut caiu = !ts.is_empty() && !IsWindow(Some(ts[0].h)).as_bool(); // o Explorer reiniciou e levou a janela junto
                if !parado_ && !livre && volta_em.is_some_and(|t| t <= std::time::Instant::now()) { volta_em = None; if !ts.is_empty() { anotar("voltando para a placa de video"); caiu = true; } }
                let h = regras::hora();
                if h != cfg_h { cfg_h = h; cfg = regras::ler(); for (i, t) in ts.iter().enumerate() { afinar(t, i, &cfg, acs.get(i).copied().unwrap_or(Ac::Nada)); } }
                if q != lido || mudou_tela || caiu {
                    lido = q;
                    let e = estado();
                    if e["tipo"] != "video" { if matches!(e["tipo"].as_str(), Some("cena" | "pagina")) { for t in ts.drain(..) { guardar_velha(t); } } break; }
                    pausado = e["pausado"] == true;
                    let novo = e["arq"].as_str().unwrap_or("").to_string();
                    if (novo != arq || mudou_tela || caiu) && !livre {
                        let mudou = novo != arq;
                        if mudou { (demoras, erros) = (0, 0); volta_em = None; }
                        for t in ts.drain(..) { if mudou && !caiu { guardar_velha(t); } else { if let Some(p) = &t.tocador { let _ = p.Shutdown(); } let _ = DestroyWindow(t.h); } }
                        arq = novo;
                        VEZ.fetch_add(1, Relaxed);
                        PINTOU.store(false, Relaxed);
                        (abriu, ver, troca, falta_parado) = (None, None, std::time::Instant::now(), mudou);
                        anotar(&format!("abrindo {arq}"));
                        parado_ = false;
                        acs.clear();
                        let Some(p) = atras_dos_icones() else { anotar("nao achei a camada dos icones"); std::thread::sleep(std::time::Duration::from_secs(3)); (lido, arq) = (None, String::new()); continue };
                        pai = p;
                        for q in telas() {
                            let mut c = [POINT { x: q.left, y: q.top }];
                            MapWindowPoints(None, Some(pai), &mut c);
                            let Ok(h) = CreateWindowExW(WS_EX_NOACTIVATE | crate::camada::estilo(), w!("VisualCleanPapel"), w!(""), WS_CHILD, c[0].x, c[0].y, q.right - q.left, q.bottom - q.top, Some(pai), None, Some(inst.into()), None) else { continue };
                            crate::camada::preparar(h);
                            let mut t = Tela { h, q, tocador: None };
                            AVISO.store(0, Relaxed);
                            let ou: IMFPMediaPlayerCallback = Ouvinte { vez: VEZ.load(Relaxed) }.into();
                            let mut o = None;
                            if e["simples"] == true { AVISO.store(3, Relaxed); } else { match MFPCreateMediaPlayer(&HSTRING::from(arq.as_str()), false, MFP_OPTION_NONE, &ou, Some(h), Some(&mut o)) { Ok(()) => t.tocador = o, Err(e) => { anotar(&format!("sem o tocador: {}", e.message())); AVISO.store(3, Relaxed); } } }
                            if let Some(p) = &t.tocador { let _ = p.SetMute(true); let _ = p.Play(); }
                            afinar(&t, ts.len(), &cfg, Ac::Nada);
                            if !crate::camada::modo() { crate::camada::mostrar(h, pai); } // na camada so entra com o primeiro quadro pronto
                            ts.push(t);
                        }
                        abriu = Some(std::time::Instant::now());
                    }
                }
            }
            let mut av = AVISO.swap(0, Relaxed);
            #[cfg(feature = "teste")] if matches!(av, 1 | 3) && std::fs::remove_file(dados().join("finge_lento")).is_ok() { av = 0; }
            // o antigo so sai quando o novo ja tem imagem
            if tem_velhas() && (ver.is_some_and(|t| t.elapsed().as_millis() > 250) || PINTOU.load(Relaxed) && abriu.is_none() || troca.elapsed().as_secs() > 6) { limpar_velhas(); }
            if falta_parado && ver.is_some_and(|t| t.elapsed().as_millis() > 1200) { falta_parado = false; if !crate::camada::modo() { let a = arq.clone(); std::thread::spawn(move || { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); if atual() != a { return; } let d = dados().join("papel-parado.bmp"); if parado(Path::new(&a), &d, GetSystemMetrics(SM_CXSCREEN) as usize, GetSystemMetrics(SM_CYSCREEN) as usize).is_ok() && atual() == a { let _ = por_no_windows(&d); } }); } }
            if av == 1 { abriu = None; ver = Some(std::time::Instant::now()); }
            if av == 0 && !parado_ && ver.is_some_and(|t| t.elapsed().as_millis() > 2500) { ver = None; if ts.first().is_some_and(|t| preto(&t.q)) { anotar("tela preta: mudando de caminho"); if atual() == arq { gravar("simples", json!(true)); } lido = std::fs::metadata(dados().join("papel.json")).and_then(|m| m.modified()).ok(); av = 3; } }
            if av == 0 && abriu.is_some_and(|t| t.elapsed().as_secs() > 15) {
                anotar("o tocador nao respondeu");
                av = 3;
                // foi demora, nao recusa: o plano B usa o processador e nao pode virar definitivo
                volta_em = Some(std::time::Instant::now() + std::time::Duration::from_secs((30u64 << demoras.min(5)).min(900)));
                demoras += 1;
            }
            if av == 1 { demoras = 0; volta_em = None; }
            match av {
                2 => for (i, t) in ts.iter().enumerate() { if let Some(p) = &t.tocador { let _ = p.SetPosition(&GUID::zeroed(), &windows::Win32::System::Com::StructuredStorage::PROPVARIANT::from(0i64)); if acs.get(i).is_none_or(|a| *a < Ac::Pausar) { let _ = p.Play(); } } },
                1 => for (i, t) in ts.iter().enumerate() { let a = acs.get(i).copied().unwrap_or(Ac::Nada); afinar(t, i, &cfg, a); if let Some(p) = &t.tocador { if a < Ac::Pausar { let _ = p.Play(); } } },
                3 if abriu.is_some() || ts.iter().any(|t| t.tocador.is_some()) => { // passa para o plano B
                    abriu = None;
                    // um erro pode ser passageiro (a placa reiniciou, o PC acordou): tenta mais duas vezes e so entao desiste
                    if volta_em.is_none() && erros < 2 && estado()["simples"] != true { volta_em = Some(std::time::Instant::now() + std::time::Duration::from_secs([120, 900][erros as usize])); erros += 1; }
                    for t in ts.iter_mut() { if let Some(p) = t.tocador.take() { let _ = p.Shutdown(); } }
                    PARADO.store(parado_, Relaxed);
                    na_mao(arq.clone(), ts.iter().map(|t| (t.h.0 as isize, t.q.right - t.q.left, t.q.bottom - t.q.top)).collect(), VEZ.load(Relaxed));
                }
                3 if crate::camada::modo() => { gravar("tipo", json!("erro")); break; }
                3 => for t in ts.iter() { let _ = ShowWindow(t.h, SW_HIDE); }, // fica a imagem parada por baixo
                _ => {}
            }
            if volta % 2 == 0 && (livre || !ts.is_empty()) {
                let mut n = vg.ver(&if livre { telas() } else { ts.iter().map(|t| t.q).collect() }, &cfg);
                if pausado || regras::clipe_na_mesa(pai) { for a in &mut n { *a = (*a).max(Ac::Pausar); } }
                let todas = !n.is_empty() && n.iter().all(|a| *a == Ac::Parar);
                if todas && !livre { // solta a memoria; fica a imagem parada do Windows
                    anotar("parou");
                    livre = true;
                    VEZ.fetch_add(1, Relaxed);
                    (abriu, ver) = (None, None);
                    for t in ts.drain(..) { if let Some(p) = &t.tocador { let _ = p.Shutdown(); } let _ = DestroyWindow(t.h); }
                    let _ = InvalidateRect(Some(pai), None, true);
                } else if !todas && livre { livre = false; arq.clear(); lido = None; volta = 7; }
                if !livre && n != acs && n.len() == ts.len() {
                    for (i, t) in ts.iter().enumerate() {
                        if acs.get(i) == Some(&n[i]) { continue; }
                        if let Some(p) = &t.tocador { let _ = p.SetMute(i > 0 || cfg["mudo"] != false || regras::n(&cfg, "volume", 50) == 0 || n[i] >= Ac::Mudo); if n[i] >= Ac::Pausar { let _ = p.Pause(); } else if acs.get(i).is_none_or(|a| *a >= Ac::Pausar) { let _ = p.Play(); } }
                    }
                    anotar(&format!("agora: {n:?}"));
                    acs = n;
                    parado_ = acs.iter().all(|a| *a >= Ac::Pausar);
                    PARADO.store(parado_, Relaxed);
                }
            }
            if crate::camada::modo() && (PINTOU.load(Relaxed) || ver.is_some_and(|t| t.elapsed().as_millis() > 300)) { for t in &ts { crate::camada::mostrar(t.h, pai); } }
            volta += 1;
            let _ = MsgWaitForMultipleObjects(None, false, if crate::camada::modo() && !PINTOU.load(Relaxed) { 30 } else { 125 }, QS_ALLINPUT);
        }
        VEZ.fetch_add(1, Relaxed);
        for t in ts { if let Some(p) = &t.tocador { let _ = p.Shutdown(); } let _ = DestroyWindow(t.h); }
        if !tem_velhas() { let _ = InvalidateRect(Some(pai), None, true); }
    }
    sair
}
thread_local! { static VELHAS: std::cell::RefCell<Vec<Box<dyn FnOnce()>>> = const { std::cell::RefCell::new(vec![]) }; }
/// O papel antigo fica na tela, mudo, ate o novo aparecer: sem piscar o fundo do Windows no meio.
pub fn guardar_para_depois(f: impl FnOnce() + 'static) { VELHAS.with(|v| v.borrow_mut().push(Box::new(f))); }
pub fn limpar_velhas() { for f in VELHAS.with(|v| std::mem::take(&mut *v.borrow_mut())) { f(); } }
fn tem_velhas() -> bool { VELHAS.with(|v| !v.borrow().is_empty()) }
fn guardar_velha(t: Tela) { if let Some(p) = &t.tocador { unsafe { let _ = p.SetMute(true); } } guardar_para_depois(move || unsafe { if let Some(p) = &t.tocador { let _ = p.Shutdown(); } let _ = DestroyWindow(t.h); }); }
/// O video esta mesmo aparecendo? Olha pontos da tela: tudo preto com um video que nao e preto quer dizer que falhou.
fn preto(q: &RECT) -> bool {
    let claro = std::fs::read(dados().join("papel-parado.bmp")).is_ok_and(|b| b.len() > 60_000 && b[54..].iter().step_by(1009).filter(|x| **x > 24).count() * 4 > b.len() / 1009 / 4);
    if !claro { return false; }
    unsafe {
        let dc = GetDC(None);
        let mut ok = true;
        for y in 1..9 { for x in 1..9 { let c = GetPixel(dc, q.left + (q.right - q.left) * x / 9, q.top + (q.bottom - q.top) * y / 9).0; if c != 0 && c != u32::MAX { ok = false; } } }
        ReleaseDC(None, dc);
        ok
    }
}

/// Plano B: sem o tocador do Windows, le e desenha os quadros aqui mesmo.
fn na_mao(arq: String, ts: Vec<(isize, i32, i32)>, vez: u32) {
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let l = match Leitor::novo(Path::new(&arq)) { Ok(l) => l, Err(e) => { anotar(&format!("nem na mao: {}", e.message())); AVISO.store(3, Relaxed); return; } };
        let _ = windows::Win32::System::Threading::SetThreadPriority(windows::Win32::System::Threading::GetCurrentThread(), windows::Win32::System::Threading::THREAD_PRIORITY_BELOW_NORMAL);
        let vale = || VEZ.load(Relaxed) == vez;
        let mut t0 = crate::som::agora();
        let mut feito = f64::MIN; // aqui e tudo no processador: 30 quadros por segundo bastam
        while vale() {
            if PARADO.load(Relaxed) { let q = crate::som::agora(); while vale() && PARADO.load(Relaxed) { std::thread::sleep(std::time::Duration::from_millis(100)); } t0 += crate::som::agora() - q; }
            let Some((t, s)) = l.proximo() else { if crate::som::agora() - t0 < 0.2 { std::thread::sleep(std::time::Duration::from_secs(1)); } l.ir(0.0); t0 = crate::som::agora(); continue };
            let falta = t - (crate::som::agora() - t0);
            if falta < -0.25 { t0 -= falta; } else if falta < -0.05 { std::thread::sleep(std::time::Duration::from_millis(1)); continue; }
            if t > feito && t - feito < 0.031 { continue; }
            feito = t;
            if falta > 0.0 { std::thread::sleep(std::time::Duration::from_secs_f64(falta.min(0.5))); }
            let mut ult: Option<crate::video::Quadro> = None;
            for (h, w, a) in &ts {
                let (w, a) = (*w, *a);
                if ult.as_ref().is_none_or(|q| q.w != w as usize || q.h != a as usize) { ult = l.quadro(&s, w as usize, a as usize); }
                let (Some(q), h) = (&ult, HWND(*h as *mut _)) else { continue };
                let b = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -a, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
                let dc = GetDC(Some(h));
                SetDIBitsToDevice(dc, 0, 0, w as u32, a as u32, 0, 0, 0, a as u32, q.px.as_ptr() as *const _, &b, DIB_RGB_COLORS);
                ReleaseDC(Some(h), dc);
            }
            PINTOU.store(true, Relaxed);
        }
    });
}
static PINTOU: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static VEZ: AtomicU32 = AtomicU32::new(0);
static PARADO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn anotar(s: &str) { use std::io::Write; let p = dados().join("papel.log"); if std::fs::metadata(&p).is_ok_and(|m| m.len() > 60_000) { let _ = std::fs::remove_file(&p); } if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(p) { let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }; let _ = writeln!(f, "{:02}/{:02} {:02}:{:02}:{:02} {s}", t.wDay, t.wMonth, t.wHour, t.wMinute, t.wSecond); } }

/// Preenche a tela cortando as sobras, sem faixas pretas.
unsafe fn cobrir(p: &IMFPMediaPlayer, q: &RECT, modo: &str) {
    if modo != "cobrir" { // inteiro com faixas, ou esticado
        let _ = p.SetVideoSourceRect(&MFVideoNormalizedRect { left: 0.0, top: 0.0, right: 1.0, bottom: 1.0 });
        let _ = p.SetAspectRatioMode(if modo == "caber" { MFVideoARMode_PreservePicture.0 as u32 } else { MFVideoARMode_None.0 as u32 });
        return;
    }
    let (mut s, mut a) = (SIZE::default(), SIZE::default());
    if p.GetNativeVideoSize(Some(&mut s), Some(&mut a)).is_err() || s.cx <= 0 || s.cy <= 0 { return; }
    let (v, t) = (s.cx as f32 / s.cy as f32, (q.right - q.left) as f32 / (q.bottom - q.top) as f32);
    let r = if v > t { let l = t / v; MFVideoNormalizedRect { left: (1.0 - l) / 2.0, top: 0.0, right: (1.0 + l) / 2.0, bottom: 1.0 } } else { let l = v / t; MFVideoNormalizedRect { left: 0.0, top: (1.0 - l) / 2.0, right: 1.0, bottom: (1.0 + l) / 2.0 } };
    let _ = p.SetVideoSourceRect(&r);
    let _ = p.SetAspectRatioMode(MFVideoARMode_None.0 as u32);
}
#[allow(dead_code)]
fn _usa(x: IMF2DBuffer) -> windows::core::Result<IMFMediaBuffer> { x.cast() }
