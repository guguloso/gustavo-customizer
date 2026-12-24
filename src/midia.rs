//! Musica que esta tocando: titulo, capa, posicao, comandos, letra sincronizada (lrclib) e o videoclipe da pasta.
use crate::casca::{avisar, Ev};
use crate::{papel::pedir, som::agora};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{mpsc::{channel, Receiver, RecvTimeoutError, Sender}, Arc, Mutex, OnceLock};
use std::time::Duration;
use windows::Media::Control::*;
use windows::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime;

#[derive(Clone, Copy, PartialEq, Debug, Default)] pub enum Est { #[default] Nada, Pausa, Toca }
#[derive(Clone, Default)]
pub struct Faixa { pub est: Est, pub titulo: String, pub artista: String, pub capa: Option<Arc<Vec<u8>>>, pub dur: f64, base: f64, quando: f64, pub letra: Arc<Vec<(f64, String)>> }
impl Faixa {
    pub fn pos(&self) -> f64 { let p = if self.est == Est::Toca { self.base + agora() - self.quando } else { self.base }; if self.dur > 0.0 { p.clamp(0.0, self.dur) } else { p.max(0.0) } }
    /// Verso de agora: indice ou -1.
    pub fn linha(&self) -> i32 { let p = self.pos() + 0.3; self.letra.iter().take_while(|l| l.0 <= p).count() as i32 - 1 }
}
pub static F: Mutex<Option<Faixa>> = Mutex::new(None);
pub fn faixa() -> Faixa { F.lock().unwrap().clone().unwrap_or_default() }
pub enum Cmd { Tocar, Prox, Ant, Ir(f64), Nada }
static CMD: OnceLock<Sender<Cmd>> = OnceLock::new();
pub fn manda(c: Cmd) { if let Some(t) = CMD.get() { let _ = t.send(c); } }

pub fn sem_acento(t: &str) -> String { t.to_lowercase().chars().map(|c| match c { 'á' | 'à' | 'â' | 'ã' | 'ä' => 'a', 'é' | 'ê' | 'è' | 'ë' => 'e', 'í' | 'ì' | 'ï' | 'î' => 'i', 'ó' | 'ô' | 'õ' | 'ò' | 'ö' => 'o', 'ú' | 'ü' | 'ù' | 'û' => 'u', 'ç' => 'c', 'ñ' => 'n', c => c }).collect() }
pub fn chave(t: &str) -> String { sem_acento(t).chars().filter(|c| c.is_ascii_alphanumeric()).collect() }
/// Tira (Official Video), feat., prod. e afins, que atrapalham a busca.
pub fn limpar(t: &str) -> String {
    let (mut o, mut d) = (String::new(), 0);
    for c in t.chars() { match c { '(' | '[' => { d += 1; o.push(' '); } ')' | ']' => d = (d - 1i32).max(0), c if d == 0 => o.push(c), _ => {} } }
    let mut v: Vec<&str> = vec![];
    for p in o.split_whitespace() {
        let q = p.to_lowercase(); let q = q.trim_end_matches('.');
        if ["feat", "ft", "part", "prod"].contains(&q) { break; }
        if !["official", "oficial", "music", "video", "clipe", "audio", "visualizer", "lyrics", "lyric", "letra"].contains(&q) { v.push(p); }
    }
    v.join(" ").trim_matches([' ', '-', '|']).to_string()
}
fn lrc(t: &str) -> Vec<(f64, String)> {
    let mut v: Vec<(f64, String)> = t.lines().filter_map(|l| { let (a, b) = l.strip_prefix('[')?.split_once(']')?; let (m, s) = a.split_once(':')?; Some((m.parse::<f64>().ok()? * 60.0 + s.parse::<f64>().ok()?, b.trim().to_string())) }).collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v
}
/// `None` quando nao deu para perguntar; vazio quando a musica nao tem letra sincronizada.
fn buscar(artista: &str, titulo: &str, dur: f64) -> Option<Vec<(f64, String)>> {
    let art = limpar(artista.trim_end_matches(" - Topic").trim_end_matches("VEVO"));
    let tit = limpar(titulo);
    let mut pares = if let Some((a, b)) = tit.split_once(" - ") { vec![(a.to_string(), b.to_string()), (art.clone(), b.to_string()), (art.clone(), tit.clone())] } else { vec![(art.clone(), tit.clone())] };
    let pri = art.split([',', '&']).next().unwrap_or("").split(" x ").next().unwrap_or("").split(" e ").next().unwrap_or("").trim().to_string();
    if pri != art { let t = pares[0].1.clone(); pares.push((pri, t)); }
    let u = crate::hub::url;
    let mut ok = false;
    let corta = |s: &str| chave(s).chars().take(6).collect::<String>();
    for (a, t) in pares {
        if t.is_empty() { continue; }
        for q in [format!("track_name={}&artist_name={}", u(&t), u(&a)), format!("q={}", u(&format!("{a} {t}")))] {
            let Ok(r) = pedir("GET", &format!("https://lrclib.net/api/search?{q}"), "", &[], 4 << 20, &|_, _| ()) else { continue };
            let Ok(Value::Array(l)) = serde_json::from_slice(&r.corpo) else { continue };
            ok = true;
            let s = |x: &Value, k: &str| chave(x[k].as_str().unwrap_or(""));
            let mut b: Vec<&Value> = l.iter().filter(|x| x["syncedLyrics"].as_str().is_some_and(|s| !s.is_empty()) && { let (n, m) = (s(x, "trackName"), chave(&t)); n.contains(&m) || m.contains(&n) } && { let (n, m) = (s(x, "artistName"), chave(&a)); n.contains(&corta(&a)) || m.contains(&n.chars().take(6).collect::<String>()) }).collect();
            let d = |x: &Value| (x["duration"].as_f64().unwrap_or(0.0) - dur).abs();
            if dur > 0.0 { b.retain(|x| d(x) < 12.0); b.sort_by(|x, y| d(x).total_cmp(&d(y))); }
            if let Some(x) = b.first() { return Some(lrc(x["syncedLyrics"].as_str().unwrap())); }
        }
    }
    ok.then(Vec::new)
}
fn agora_win() -> i64 { let f = unsafe { GetSystemTimePreciseAsFileTime() }; ((f.dwHighDateTime as i64) << 32) | f.dwLowDateTime as i64 }
fn capa(p: &GlobalSystemMediaTransportControlsSessionMediaProperties) -> Option<Vec<u8>> {
    use windows::Storage::Streams::*;
    let s = p.Thumbnail().ok()?.OpenReadAsync().ok()?.get().ok()?;
    let n = s.Size().ok()? as u32;
    if n == 0 || n > 20 << 20 { return None; }
    let r = DataReader::CreateDataReader(&s.GetInputStreamAt(0).ok()?).ok()?;
    r.LoadAsync(n).ok()?.get().ok()?;
    let mut b = vec![0u8; n as usize];
    r.ReadBytes(&mut b).ok()?;
    Some(b)
}
pub fn ligar() {
    let (tx, rx) = channel();
    if CMD.set(tx).is_err() { return; }
    #[cfg(feature = "teste")] if let Ok(t) = std::env::var("GC_MUSICA") { std::thread::spawn(move || fingir(&t, &rx)); return; }
    std::thread::spawn(move || {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        loop { if rodar(&rx).is_err() { por(Faixa::default()); std::thread::sleep(Duration::from_secs(4)); } }
    });
}
/// Musica, aviso e clima de mentira para ver as telas: "titulo|artista|capa".
#[cfg(feature = "teste")]
fn fingir(t: &str, rx: &Receiver<Cmd>) {
    if let Some(q) = t.strip_prefix('@') { return fingir_de(q, rx); }
    let p: Vec<&str> = t.split('|').collect();
    let mut f = Faixa { est: Est::Toca, titulo: p[0].into(), artista: p[1].into(), capa: std::fs::read(p[2]).ok().map(Arc::new), dur: 187.0, base: 41.0, quando: agora(), letra: Arc::new((0..60).map(|k| (k as f64 * 3.0, format!("Verso de teste numero {k} da letra"))).collect()) };
    std::thread::sleep(Duration::from_secs(3));
    let c = crate::ic::SOL;
    avisar(Ev::Clima(Box::new(crate::monitores::Tempo { cidade: "São Paulo".into(), temp: "24°".into(), desc: "Poucas nuvens", icone: c, horas: (0..5).map(|h| (format!("{}h", 14 + h), format!("{}°", 24 - h), c)).collect() })));
    por(f.clone());
    let (mut linha, t0, mut v) = (-2, agora(), false);
    loop {
        match rx.recv_timeout(Duration::from_millis(120)) { Ok(Cmd::Tocar) => { f.base = f.pos(); f.quando = agora(); f.est = if f.est == Est::Toca { Est::Pausa } else { Est::Toca }; por(f.clone()); } Ok(Cmd::Ir(t)) => { f.base = t; f.quando = agora(); por(f.clone()); *F.lock().unwrap() = Some(f.clone()); } Err(RecvTimeoutError::Disconnected) => return, _ => {} }
        if !v && std::env::var("GC_AVISO").is_ok_and(|x| agora() - t0 > x.parse().unwrap_or(9.0)) { v = true; avisar(Ev::Aviso(crate::monitores::Aviso { app: "WhatsApp".into(), titulo: "Maria".into(), texto: "Bora jogar hoje de noite? Chama todo mundo".into() })); }
        let k = f.linha(); if k != linha { linha = k; avisar(Ev::Letra); }
        avisar(Ev::Andou);
    }
}
/// Prova: um arquivo diz o que toca, `t|titulo|artista` (t toca, p pausa, vazio nada).
#[cfg(feature = "teste")]
fn fingir_de(q: &str, rx: &Receiver<Cmd>) {
    let mut ant = String::from("?");
    loop {
        if let Err(RecvTimeoutError::Disconnected) = rx.recv_timeout(Duration::from_millis(120)) { return; }
        let t = std::fs::read_to_string(q).unwrap_or_default().trim().to_string();
        if t != ant { let p: Vec<&str> = t.split('|').collect(); let f = if p.len() < 3 { Faixa::default() } else { Faixa { est: if p[0] == "p" { Est::Pausa } else { Est::Toca }, titulo: p[1].into(), artista: p[2].into(), dur: 187.0, base: 20.0, quando: agora(), capa: p.get(3).and_then(|c| std::fs::read(c).ok()).map(Arc::new), ..Default::default() } }; ant = t; por(f.clone()); }
        avisar(Ev::Andou);
    }
}
fn por(n: Faixa) -> bool { let mut f = F.lock().unwrap(); let v = f.as_ref(); let m = v.is_none_or(|v| v.est != n.est || v.titulo != n.titulo || v.artista != n.artista || v.capa.as_ref().map(|c| c.len()) != n.capa.as_ref().map(|c| c.len())); *f = Some(n); drop(f); if m { avisar(Ev::Midia); } m }
/// O que toca agora, no formato que os scripts dos papeis esperam. Para sozinho quando ninguem mais usa.
pub fn espiar() -> Arc<Mutex<serde_json::Value>> {
    let a = Arc::new(Mutex::new(serde_json::Value::Null));
    let b = a.clone();
    std::thread::spawn(move || {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let ver = || -> windows::core::Result<serde_json::Value> {
            let s = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.get()?.GetCurrentSession()?;
            let e = match s.GetPlaybackInfo()?.PlaybackStatus()?.0 { 4 => 1, 5 => 2, _ => 0 };
            let p = s.TryGetMediaPropertiesAsync()?.get()?;
            Ok(serde_json::json!({"state": e, "title": p.Title()?.to_string(), "artist": p.Artist()?.to_string(), "albumTitle": p.AlbumTitle()?.to_string(), "albumArtist": p.AlbumArtist()?.to_string(), "subTitle": "", "genres": "", "contentType": "music", "hasThumbnail": false}))
        };
        while Arc::strong_count(&b) > 1 {
            let v = ver().unwrap_or(serde_json::json!({"state": 0, "title": "", "artist": "", "albumTitle": "", "hasThumbnail": false}));
            *b.lock().unwrap() = v;
            std::thread::sleep(std::time::Duration::from_millis(1000));
        }
    });
    a
}
fn rodar(rx: &Receiver<Cmd>) -> windows::core::Result<()> {
    let g = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.get()?;
    let letras: Arc<Mutex<HashMap<(String, String), Arc<Vec<(f64, String)>>>>> = Default::default();
    let (mut f, mut linha, mut volta, mut recapa, mut pedi) = (faixa(), -2, 0u32, 0.0, (String::new(), String::new(), 0.0));
    loop {
        let c = match rx.recv_timeout(Duration::from_millis(if f.est == Est::Toca { 120 } else { 500 })) { Ok(c) => c, Err(RecvTimeoutError::Timeout) => Cmd::Nada, Err(_) => return Ok(()) };
        let s = g.GetCurrentSession().ok();
        if let Some(s) = &s { match c { Cmd::Tocar => { let _ = s.TryTogglePlayPauseAsync(); } Cmd::Prox => { let _ = s.TrySkipNextAsync(); } Cmd::Ant => { let _ = s.TrySkipPreviousAsync(); } Cmd::Ir(t) => { let _ = s.TryChangePlaybackPositionAsync((t * 1e7) as i64); } Cmd::Nada => {} } }
        volta += 1;
        let mut n = f.clone();
        n.est = match s.as_ref().and_then(|s| s.GetPlaybackInfo().ok()).and_then(|i| i.PlaybackStatus().ok()) { Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing) => Est::Toca, Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Paused) => Est::Pausa, _ => Est::Nada };
        if n.est == Est::Nada { n = Faixa::default(); } else if let Some(s) = &s {
            if volta % 4 == 0 || f.est == Est::Nada || agora() > recapa && recapa > 0.0 {
                if let Ok(p) = s.TryGetMediaPropertiesAsync().and_then(|a| a.get()) {
                    let (t, a) = (p.Title().unwrap_or_default().to_string(), p.Artist().unwrap_or_default().to_string());
                    let trocou = t != f.titulo || a != f.artista || f.est == Est::Nada;
                    if trocou { recapa = agora() + 1.2; } else if agora() > recapa && recapa > 0.0 { recapa = 0.0; }
                    if trocou || recapa == 0.0 && volta % 4 != 0 { n.capa = capa(&p).map(Arc::new).or(if trocou { None } else { n.capa }); }
                    if trocou { n.letra = Arc::default(); linha = -2; }
                    (n.titulo, n.artista) = (t, a);
                }
            }
            if let Ok(t) = s.GetTimelineProperties() {
                n.dur = t.EndTime().map_or(0.0, |d| d.Duration as f64 / 1e7).max(0.0);
                let p = t.Position().map_or(0.0, |d| d.Duration as f64 / 1e7);
                let atraso = t.LastUpdatedTime().map_or(0.0, |u| (agora_win() - u.UniversalTime) as f64 / 1e7);
                n.quando = agora();
                n.base = if n.est == Est::Toca && (0.0..36000.0).contains(&atraso) { p + atraso } else { p };
            }
            let ch = (n.artista.clone(), n.titulo.clone());
            if !n.titulo.is_empty() {
                if let Some(l) = letras.lock().unwrap().get(&ch) { n.letra = l.clone(); }
                else if (&pedi.0, &pedi.1) != (&ch.0, &ch.1) || agora() - pedi.2 > 90.0 {
                    pedi = (ch.0.clone(), ch.1.clone(), agora());
                    let l = letras.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(450)); // da tempo de a duracao da musica nova chegar
                        if let Some(v) = buscar(&ch.0, &ch.1, faixa().dur) { let mut l = l.lock().unwrap(); if l.len() > 60 { l.clear(); } l.insert(ch, Arc::new(v)); }
                    });
                }
            }
        }
        f = n.clone();
        let k = f.linha();
        por(n);
        if k != linha { linha = k; avisar(Ev::Letra); }
        avisar(Ev::Andou);
    }
}

// videoclipe -------------------------------------------------------------------
const OUTRA: [&str; 9] = ["sped", "slowed", "speed up", "speedup", "nightcore", "remix", "acelerad", "instrumental", "karaok"]; // outro andamento: o video nao casaria
fn outra(t: &str) -> bool { let t = t.to_lowercase(); OUTRA.iter().any(|o| t.contains(o)) }
pub fn solto(t: &str) -> String { let c = chave(&limpar(t)); c.strip_suffix('s').unwrap_or(&c).to_string() } // 13 Bala e 13 Balas sao a mesma musica
fn anuncio(t: &str, a: &str, dur: f64) -> bool { let c = chave(t); ["advertisement", "anuncio", "publicidade", "spotify", "spotifyfree", "propaganda"].contains(&c.as_str()) || ["spotify", "advertisement"].contains(&chave(a).as_str()) || !c.is_empty() && a.is_empty() && dur > 0.0 && dur <= 61.0 }
pub fn pasta_clipes() -> Option<PathBuf> { std::env::current_exe().ok()?.parent().map(|p| p.join("clipes")) }
fn achar(t: &str, a: &str) -> Option<PathBuf> {
    if t.is_empty() || outra(t) { return None; }
    let (k, q) = (chave(t), chave(a) + &chave(t));
    std::fs::read_dir(pasta_clipes()?).ok()?.flatten().map(|e| e.path()).find(|p| {
        let e = p.extension().unwrap_or_default().to_string_lossy().to_lowercase();
        let n = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
        let Some((quem, mus)) = n.split_once(" - ") else { return false };
        ["mp4", "mkv", "webm", "mov", "m4v"].contains(&e.as_str()) && !solto(mus).is_empty() && k.contains(&solto(mus)) && q.contains(&chave(quem))
    })
}
pub fn tem_clipe(t: &str, a: &str) -> bool { achar(t, a).is_some() }
/// Se o video original esta em Downloads, Videos ou Area de trabalho, usa ele no lugar da copia menor.
pub fn original() {
    let (Some(p), Some(c)) = (pasta_clipes(), std::env::var_os("USERPROFILE").map(PathBuf::from)) else { return };
    let l: Vec<PathBuf> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).collect();
    for f in l.iter().filter(|f| f.to_string_lossy().contains(".parte")) { let _ = std::fs::remove_file(f); }
    for v in l.iter().filter(|f| f.extension().is_some_and(|e| e == "mp4")) {
        let n = v.file_stem().unwrap_or_default().to_string_lossy().to_string();
        let Some((quem, mus)) = n.split_once(" - ") else { continue };
        let tam = |f: &PathBuf| std::fs::metadata(f).map_or(0, |m| m.len());
        for f in ["Downloads", "Videos", "Desktop"].iter().flat_map(|d| std::fs::read_dir(c.join(d)).into_iter().flatten().flatten().map(|e| e.path())).filter(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("mp4"))) {
            let s = f.file_stem().unwrap_or_default().to_string_lossy().to_string();
            if chave(&s).contains(&chave(quem)) && chave(&s).contains(&solto(mus)) && !outra(&s) && tam(&f) > tam(v) * 6 / 5 { let t = v.with_extension("copiando"); if std::fs::copy(&f, &t).is_ok() { let _ = std::fs::rename(t, v); } }
        }
    }
}
#[derive(Default)]
pub struct Clipe { p: Option<(Child, ChildStdin)>, nome: String, fechado: String, pub oculto: bool, quieto: u32, falhas: u32, ult: (String, String), v: Option<Alvo>, vez: u32, lista: Vec<Value>, lido: Option<std::time::SystemTime>, olhou: f64, parou: f64, nasceu: f64, anotada: (String, String, bool) }
/// O que entra no lugar do papel de parede: um papel escolhido ou o videoclipe da pasta.
#[derive(Clone, PartialEq)]
struct Alvo { nome: String, tipo: String }
impl Clipe {
    /// Chamado varias vezes por segundo com o que o player diz.
    /// `pausa`: segundos com a musica parada ate o papel de antes voltar.
    pub fn tempo(&mut self, on: bool, onde: &str, pausa: f64) {
        let f = faixa();
        self.anotar(&f);
        if !on { return self.fim(); }
        let mut releu = false;
        if agora() - self.olhou > 1.0 { self.olhou = agora(); let h = crate::musicas::hora(); if h != self.lido { self.lido = h; self.lista = crate::musicas::lista(); releu = true; } }
        let nova = (&f.titulo, &f.artista) != (&self.ult.0, &self.ult.1);
        if nova || releu {
            self.ult = (f.titulo.clone(), f.artista.clone());
            if nova && self.falhas > 2 { self.falhas = 0; }
            let v = crate::musicas::papel(&self.lista, &f.titulo, &f.artista).map(|(tipo, nome)| Alvo { nome, tipo: if tipo == "clipe" { String::new() } else { tipo } }).or_else(|| achar(&f.titulo, &f.artista).map(|p| Alvo { nome: p.to_string_lossy().into(), tipo: String::new() }));
            if releu && v != self.v { self.falhas = 0; self.fechado.clear(); } // a pessoa acabou de escolher outro: vale de novo
            self.v = v;
        }
        let (oc, mu) = (self.oculto, format!("{} {}", chave(&f.artista), solto(&f.titulo)));
        let d = move |toca: bool, an: bool, pos: f64, dur: f64| json!({"pos": pos, "dur": dur, "tocando": toca, "anuncio": an, "oculto": oc, "musica": mu});
        let toca = f.est == Est::Toca;
        if let Some(v) = self.v.clone() {
            self.quieto = 0;
            let n = v.nome.clone();
            if self.fechado == n || self.falhas > 2 { return; }
            if toca || agora() < self.parou { self.parou = agora(); }
            let fica = toca || onde != "papel" && v.tipo.is_empty() || agora() - self.parou < pausa;
            if self.p.is_some() && !fica { return self.fim(); }
            if self.p.is_some() && self.nome != n { self.trocar(); }
            if self.p.is_none() && toca { self.abrir(&v, onde); }
            let m = d(toca, false, f.pos(), f.dur);
            self.manda(m);
        } else if self.p.is_some() {
            if anuncio(&f.titulo, &f.artista, f.dur) { let m = d(toca, true, 0.0, 0.0); self.manda(m); }
            else if f.titulo.is_empty() || f.est == Est::Nada { self.quieto += 1; if self.quieto >= 8 { return self.fim(); } let m = d(false, true, 0.0, 0.0); self.manda(m); }
            else { self.fim(); }
        } else if !f.titulo.is_empty() && !anuncio(&f.titulo, &f.artista, f.dur) { self.fechado.clear(); }
    }
    /// Lembra o que tocou, para a pessoa escolher o papel depois.
    fn anotar(&mut self, f: &Faixa) {
        let tem = !f.titulo.is_empty() && f.est != Est::Nada && !anuncio(&f.titulo, &f.artista, f.dur);
        let k = if tem { (f.titulo.clone(), f.artista.clone(), f.capa.is_some()) } else { Default::default() };
        if k == self.anotada { return; }
        self.anotada = k;
        let f = tem.then(|| f.clone());
        std::thread::spawn(move || { static UM: Mutex<()> = Mutex::new(()); let _u = UM.lock(); crate::musicas::tocou(f.as_ref()); });
    }
    fn abrir(&mut self, v: &Alvo, onde: &str) {
        use std::os::windows::process::CommandExt;
        let Ok(e) = std::env::current_exe() else { return };
        let Ok(mut p) = Command::new(e).args(if v.tipo.is_empty() { ["--clipe", &v.nome, onde, ""] } else { ["--motor", "musica", &v.tipo, &v.nome] }).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(0x08000000).spawn() else { return };
        self.vez += 1;
        let (vez, o, i) = (self.vez, p.stdout.take(), p.stdin.take());
        if let (Some(o), Some(i)) = (o, i) {
            std::thread::spawn(move || { for l in std::io::BufReader::new(o).lines().map_while(Result::ok) { avisar(Ev::Clipe(vez, l.trim().into())); } avisar(Ev::Clipe(vez, "saiu".into())); });
            self.p = Some((p, i));
            self.nasceu = agora();
            self.nome = v.nome.clone();
        }
    }
    /// Devolve `Some(cheia?)` quando muda a tela cheia.
    pub fn disse(&mut self, vez: u32, t: &str) -> Option<bool> {
        let meu = vez == self.vez;
        if t == "alternar" && meu { manda(Cmd::Tocar); } else if t.starts_with("cheia") { return Some(t.ends_with('1')); } else if t == "fechou" { self.fechado = self.nome.clone(); }
        else if t.starts_with("erro") { self.falhas = 9; } else if t.starts_with("pronto") { self.falhas = 0; }
        else if t == "saiu" { if meu && self.p.is_some() { if let Some((mut p, _)) = self.p.take() { let _ = p.wait(); } if self.fechado.is_empty() && self.falhas < 9 { self.falhas = if agora() - self.nasceu > 8.0 { 0 } else { self.falhas + 1 }; } } return Some(false); }
        None
    }
    fn manda(&mut self, v: Value) { if let Some((_, i)) = &mut self.p { let _ = writeln!(i, "{v}").and_then(|_| i.flush()); } }
    /// Outra musica entra por cima; esta so sai depois de coberta.
    fn trocar(&mut self) { self.manda(json!({"troca": 1})); self.fim(); }
    pub fn fim(&mut self) { if let Some((mut p, i)) = self.p.take() { drop(i); std::thread::spawn(move || { let _ = p.wait(); }); } }
}
