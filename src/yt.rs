//! Videoclipe por link do YouTube, com o yt-dlp (programa livre, baixado da pagina oficial dele e conferido).
//! Vem imagem e som em dois arquivos; o proprio Windows junta os dois sem refazer o video.
use crate::{ajustes::dados, papel::{abrir_zip, pedir}};
use serde_json::{json, Value};
use std::{io::BufRead, path::{Path, PathBuf}, process::{Command, Stdio}};
use std::sync::atomic::Ordering::Relaxed;
use windows::core::{Interface, HSTRING};
use windows::Win32::Media::MediaFoundation::*;

/// O codigo de 11 letras do video, venha o link de onde vier (site, celular, music, shorts).
pub fn codigo(l: &str) -> Option<String> {
    let l = l.trim();
    let s = l.strip_prefix("https://").or_else(|| l.strip_prefix("http://")).unwrap_or(l);
    let (casa, resto) = s.split_once('/')?;
    let casa = casa.to_lowercase();
    let casa = casa.trim_start_matches("www.").trim_start_matches("m.").trim_start_matches("music.");
    let c = match casa {
        "youtu.be" => resto,
        "youtube.com" | "youtube-nocookie.com" => if let Some(r) = ["shorts/", "embed/", "live/", "v/"].iter().find_map(|p| resto.strip_prefix(p)) { r } else { resto.split(['?', '&']).find_map(|p| p.strip_prefix("v="))? },
        _ => return None,
    };
    let c: String = c.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
    (c.len() == 11).then_some(c)
}
fn casa() -> PathBuf { let p = dados().join("yt"); let _ = std::fs::create_dir_all(&p); p }
/// Baixa a ferramenta da pagina oficial, so se a impressao digital bater.
fn ferramenta(repo: &str, arq: &str, sai: &str, dias: u64, diz: &dyn Fn(String)) -> Result<PathBuf, String> {
    let p = casa().join(sai);
    if std::fs::metadata(&p).and_then(|m| m.modified()).ok().and_then(|m| m.elapsed().ok()).is_some_and(|d| d.as_secs() < dias * 86400) { return Ok(p); }
    let baixa = || -> Result<(), String> {
        let r = pedir("GET", &format!("https://api.github.com/repos/{repo}/releases/latest"), "Accept: application/vnd.github+json\r\n", &[], 8 << 20, &|_, _| ())?;
        let j: Value = serde_json::from_slice(&r.corpo).map_err(|_| "o GitHub respondeu algo estranho".to_string())?;
        let v = j["tag_name"].as_str().unwrap_or("");
        let marca = p.with_extension("versao");
        if p.is_file() && std::fs::read_to_string(&marca).is_ok_and(|m| m == v) { if let Ok(f) = std::fs::File::options().append(true).open(&p) { let _ = f.set_modified(std::time::SystemTime::now()); } return Ok(()); }
        let a = j["assets"].as_array().into_iter().flatten().find(|a| a["name"] == arq).ok_or("a página oficial não tem o arquivo esperado")?;
        let u = a["browser_download_url"].as_str().unwrap_or("");
        let sha = a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).unwrap_or("");
        if !u.starts_with(&format!("https://github.com/{repo}/releases/download/")) || sha.len() != 64 { return Err("não deu para conferir a ferramenta".into()); }
        let ult = std::cell::Cell::new(101);
        let r = pedir("GET", u, "", &[], 200 << 20, &|n, t| { let k = if t > 0 { n * 100 / t } else { 0 }; if k != ult.get() { ult.set(k); diz(format!("Preparando (só na primeira vez) {k}%")); } })?;
        if !crate::atualiza::digital(&r.corpo).eq_ignore_ascii_case(sha) { return Err("a ferramenta veio diferente da publicada e foi descartada".into()); }
        let er = |_| "não consegui gravar a ferramenta".to_string();
        if arq.ends_with(".zip") { let z = casa().join("baixado.zip"); std::fs::write(&z, &r.corpo).map_err(er)?; let r = abrir_zip(&z, &casa()); let _ = std::fs::remove_file(&z); r?; } else { let t = p.with_extension("baixando"); std::fs::write(&t, &r.corpo).map_err(er)?; std::fs::rename(&t, &p).map_err(er)?; }
        let _ = std::fs::write(marca, v);
        Ok(())
    };
    match baixa() { Err(e) if !p.is_file() => Err(e), _ => Ok(p) } // sem internet para conferir a versao: usa a que ja tem
}
/// Devolve o arquivo pronto dentro de `pasta`.
pub fn baixar(cod: &str, pasta: &Path, nome: &str, diz: &dyn Fn(String)) -> Result<PathBuf, String> {
    use std::os::windows::process::CommandExt;
    unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
    let ini = relogio();
    diz("Preparando...".into());
    let yt = ferramenta("yt-dlp/yt-dlp", "yt-dlp.exe", "yt-dlp.exe", 5, diz)?;
    let deno = ferramenta("denoland/deno", "deno-x86_64-pc-windows-msvc.zip", "deno.exe", 60, diz)?; // o YouTube exige rodar um script dele
    let t = casa().join("tmp");
    let _ = std::fs::remove_dir_all(&t);
    std::fs::create_dir_all(&t).map_err(|e| e.to_string())?;
    diz("Procurando o vídeo...".into());
    let mut p = Command::new(yt).current_dir(&t)
        .args(["--ignore-config", "--no-playlist", "--no-update", "--no-mtime", "--no-part", "--newline", "--color", "never", "--fixup", "never", "--max-filesize", "1500M", "--socket-timeout", "15", "--retries", "5", "--fragment-retries", "5", "-N", "4", "--http-chunk-size", "10M", "--js-runtimes"]).arg(format!("deno:{}", deno.display()))
        .args(["-f", "bv[vcodec^=avc1][ext=mp4][height<=1080],ba[ext=m4a]/b[ext=mp4]", "-o", "%(vcodec.:3)s.%(ext)s", "--"]).arg(format!("https://www.youtube.com/watch?v={cod}"))
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).creation_flags(0x08000000).spawn().map_err(|_| "a ferramenta não abriu. O antivírus pode ter bloqueado".to_string())?;
    let e = p.stderr.take().unwrap();
    // sem nenhuma noticia por 90 s: encerra, em vez de deixar o app esperando para sempre
    let vivo = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(relogio()));
    let (v2, morto) = (vivo.clone(), std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)));
    let (m2, pid) = (morto.clone(), p.id());
    std::thread::spawn(move || loop { std::thread::sleep(std::time::Duration::from_secs(2)); let u = v2.load(Relaxed); if u == 0 { return; } if relogio().saturating_sub(u) > 90 { m2.store(true, Relaxed); matar(pid); return; } });
    let ruim = std::thread::spawn(move || std::io::BufReader::new(e).lines().map_while(Result::ok).filter(|l| l.starts_with("ERROR")).last().unwrap_or_default());
    let mut parte = 0;
    for l in std::io::BufReader::new(p.stdout.take().unwrap()).split(b'\n').map_while(Result::ok) {
        vivo.store(relogio(), Relaxed);
        let l = String::from_utf8_lossy(&l).trim().to_string();
        if l.starts_with("[youtube") && parte == 0 { diz("Falando com o YouTube...".into()); }
        if l.contains("Destination:") { parte += 1; }
        if let Some(x) = l.strip_prefix("[download]").and_then(|x| x.split('%').next()).and_then(|x| x.trim().parse::<f32>().ok()) { diz(format!("Baixando {} {x:.0}%", if parte < 2 { "o vídeo" } else { "o som" })); }
    }
    let ok = p.wait().is_ok_and(|s| s.success());
    vivo.store(0, Relaxed);
    let er = ruim.join().unwrap_or_default();
    let l: Vec<PathBuf> = std::fs::read_dir(&t).into_iter().flatten().flatten().map(|e| e.path()).collect();
    let v = l.iter().find(|p| p.extension().is_some_and(|e| e == "mp4"));
    let s = l.iter().find(|p| p.extension().is_some_and(|e| e == "m4a"));
    let Some(v) = v else {
        crate::clipador::anotar(&format!("youtube: ok {ok} {er}"));
        if morto.load(Relaxed) { return Err("o YouTube parou de responder. Tente de novo".into()); }
        let m = er.to_lowercase();
        return Err(if m.contains("private") { "esse vídeo é privado" } else if m.contains("age") && m.contains("confirm") { "o YouTube pede idade confirmada nesse vídeo" } else if m.contains("not a bot") { "o YouTube pediu para confirmar que não é um robô. Tente mais tarde" } else if m.contains("unavailable") { "esse vídeo não está disponível" } else if m.contains("requested format") { "esse vídeo não tem versão em MP4" } else { "o YouTube não entregou o vídeo" }.into());
    };
    diz("Juntando imagem e som...".into());
    std::fs::create_dir_all(pasta).map_err(|e| e.to_string())?;
    let n: String = nome.chars().filter(|c| !"\\/:*?\"<>|".contains(*c) && !c.is_control()).take(120).collect();
    let d = pasta.join(format!("{}.mp4", n.trim().trim_end_matches('.')));
    let novo = d.with_extension("parte.mp4");
    let junto = match s { Some(s) => juntar(v, s, &novo).map_err(|e| crate::clipador::anotar(&format!("juntar: {} {}", e.code(), e.message()))).is_ok(), None => false };
    if !junto { let _ = std::fs::remove_file(&novo); std::fs::copy(v, &novo).map_err(|e| e.to_string())?; } // sem o som ele ainda acompanha pelo tempo do player
    // o clipe antigo desta musica pode estar tocando agora: ai o novo fica com outro nome
    let _ = std::fs::remove_file(&d);
    let d = if d.exists() { (2..).map(|k| pasta.join(format!("{} {k}.mp4", n.trim().trim_end_matches('.')))).find(|p| !p.exists()).unwrap() } else { d };
    std::fs::rename(&novo, &d).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&t);
    diz("Aprendendo o som do clipe...".into());
    let i = crate::som::do_video(&d).map_or(0, |i| i.len());
    crate::clipador::anotar(&format!("youtube {cod}: pronto em {} s, juntou {junto}, som {:.0} s", relogio() - ini, i as f32 / crate::som::FPS));
    Ok(d)
}
fn relogio() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_secs()) }
fn matar(pid: u32) { use windows::Win32::{Foundation::CloseHandle, System::Threading::*}; unsafe { if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, pid) { let _ = TerminateProcess(h, 1); let _ = CloseHandle(h); } } }
/// Copia as amostras como estao, sem decodificar: rapido e sem perder qualidade.
fn juntar(v: &Path, s: &Path, d: &Path) -> windows::core::Result<()> {
    unsafe {
        MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
        let abre = |p: &Path, q: u32| -> windows::core::Result<(IMFSourceReader, IMFMediaType)> { let r = MFCreateSourceReaderFromURL(&HSTRING::from(p.as_os_str()), None)?; r.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?; r.SetStreamSelection(q, true)?; let t = r.GetNativeMediaType(q, 0)?; r.SetCurrentMediaType(q, None, &t)?; Ok((r, t)) };
        const V: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        const A: u32 = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
        let ((rv, tv), (rs, ts)) = (abre(v, V)?, abre(s, A)?);
        let mut at = None;
        MFCreateAttributes(&mut at, 2)?;
        let at = at.unwrap();
        at.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4)?;
        at.SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING, 1)?;
        let w = MFCreateSinkWriterFromURL(&HSTRING::from(d.as_os_str()), None, &at)?;
        let iv = w.AddStream(&tv)?; w.SetInputMediaType(iv, &tv, None)?;
        let is = w.AddStream(&ts)?; w.SetInputMediaType(is, &ts, None)?;
        w.BeginWriting()?;
        let le = |r: &IMFSourceReader, q: u32| -> windows::core::Result<Option<(i64, IMFSample)>> { loop { let (mut f, mut t, mut x) = (0u32, 0i64, None); r.ReadSample(q, 0, None, Some(&mut f), Some(&mut t), Some(&mut x))?; if let Some(x) = x { return Ok(Some((t, x))); } if f & 3 != 0 { return Ok(None); } } };
        let (mut a, mut b) = (le(&rv, V)?, le(&rs, A)?);
        let mut n = 0u64;
        // sempre a que esta mais atras, para o arquivo tocar sem engasgar
        loop {
            match (&a, &b) {
                (Some(x), y) if y.as_ref().is_none_or(|y| x.0 <= y.0) => { w.WriteSample(iv, &x.1)?; a = le(&rv, V)?; n += 1; }
                (_, Some(y)) => { w.WriteSample(is, &y.1)?; b = le(&rs, A)?; }
                _ => break,
            }
        }
        if n == 0 { return Err(MF_E_INVALIDREQUEST.into()); }
        w.Finalize()?;
        let _ = w.cast::<windows::core::IUnknown>();
        Ok(())
    }
}
/// Videos que ja estao no PC: os da pasta de clipes primeiro, depois Videos e Downloads, do mais novo ao mais velho.
pub fn no_pc() -> Vec<Value> {
    let c = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default();
    let mut l: Vec<(u8, std::time::SystemTime, PathBuf)> = vec![];
    for (k, d) in [crate::midia::pasta_clipes().unwrap_or_default(), crate::papel::pasta(), c.join("Videos"), c.join("Downloads"), c.join("Desktop")].into_iter().enumerate() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if !p.extension().is_some_and(|x| ["mp4", "mkv", "webm", "mov", "m4v"].contains(&x.to_string_lossy().to_lowercase().as_str())) || p.to_string_lossy().contains(".parte.") { continue; }
            if let Ok(m) = e.metadata() { if m.len() > 200_000 { l.push(((k > 0) as u8, m.modified().unwrap_or(std::time::UNIX_EPOCH), p)); } }
        }
    }
    l.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
    l.into_iter().take(60).map(|(_, _, p)| json!({"arq": p.to_string_lossy(), "nome": p.file_stem().unwrap_or_default().to_string_lossy(), "mini": mini(&p).to_string_lossy()})).collect()
}
pub fn mini(p: &Path) -> PathBuf { let m = std::fs::metadata(p).map_or(0, |m| m.len()); dados().join("clipes_mus").join(format!("{:016x}.jpg", crate::ui::id(&format!("{}{m}", p.display())))) }
/// Cria as miniaturas que faltam; avisa a cada uma.
pub fn minis(l: &[Value], pronta: impl Fn()) {
    unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
    let _ = std::fs::create_dir_all(dados().join("clipes_mus"));
    for v in l {
        let (a, m) = (v["arq"].as_str().unwrap_or(""), v["mini"].as_str().unwrap_or(""));
        if m.is_empty() || Path::new(m).exists() { continue; }
        let Ok(r) = crate::video::Leitor::novo(Path::new(a)) else { let _ = std::fs::write(m, ""); continue };
        r.ir(r.dur * 0.3);
        if let Some(b) = r.proximo().and_then(|(_, s)| r.quadro(&s, 400, 225)).and_then(|q| crate::captura::codificar(&q.px, 400, 225, true).ok()) { let _ = std::fs::write(m, b); pronta(); }
    }
}
#[cfg(test)]
mod prova {
    use super::codigo;
    #[test] fn links() {
        let c = Some("dQw4w9WgXcQ".to_string());
        for l in ["https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=RD1", "youtu.be/dQw4w9WgXcQ?si=abc", "https://m.youtube.com/watch?app=x&v=dQw4w9WgXcQ", "https://music.youtube.com/watch?v=dQw4w9WgXcQ", "https://youtube.com/shorts/dQw4w9WgXcQ"] { assert_eq!(codigo(l), c, "{l}"); }
        for l in ["https://evil.com/watch?v=dQw4w9WgXcQ", "https://youtube.com.evil.com/watch?v=dQw4w9WgXcQ", "--exec calc", "https://youtu.be/curto", ""] { assert_eq!(codigo(l), None, "{l}"); }
    }
}
