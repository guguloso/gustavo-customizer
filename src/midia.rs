//! Musica que esta tocando: titulo, capa, posicao, comandos, letra sincronizada (lrclib) e o videoclipe da pasta.
use crate::casca::{avisar, Ev};
use crate::som::agora;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{mpsc::{channel, Receiver, RecvTimeoutError, Sender}, Arc, Mutex, OnceLock};
use std::sync::atomic::{AtomicU8, Ordering::SeqCst};
use std::time::Duration;
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::*;
use windows::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime;

#[derive(Clone, Copy, PartialEq, Debug, Default)] pub enum Est { #[default] Nada, Pausa, Toca }
#[derive(Clone, Default)]
pub struct Faixa { pub est: Est, pub titulo: String, pub artista: String, pub capa: Option<Arc<Vec<u8>>>, pub dur: f64, base: f64, quando: f64, pub preso: bool, pub ajuste: f64, pub letra: Arc<Vec<(f64, String)>> }
impl Faixa {
    pub fn pos(&self) -> f64 { let p = if self.est == Est::Toca && !self.preso { self.base + agora() - self.quando } else { self.base }; if self.dur > 0.0 { p.clamp(0.0, self.dur) } else { p.max(0.0) } }
    /// Verso de agora: indice ou -1.
    /// Mudou o tempo: mostra ja, sem esperar o player.
    pub fn ir(&mut self, t: f64) { self.base = t; self.quando = agora(); }
    pub fn linha(&self) -> i32 { let p = self.pos() + 0.3 + self.ajuste + ADIANTA.load(Relaxed) as f64 / 1000.0; self.letra.iter().take_while(|l| l.0 <= p).count() as i32 - 1 }
}
pub static APP: Mutex<String> = Mutex::new(String::new()); // nome que o player deu ao Windows
pub static F: Mutex<Option<Faixa>> = Mutex::new(None);
pub fn faixa() -> Faixa { F.lock().unwrap().clone().unwrap_or_default() }
pub enum Cmd { Tocar, Prox, Ant, Ir(f64), Nada }
static CMD: OnceLock<Sender<Cmd>> = OnceLock::new();
pub fn manda(c: Cmd) { if let Some(t) = CMD.get() { let _ = t.send(c); } }

pub fn sem_acento(t: &str) -> String { t.to_lowercase().chars().map(|c| match c { 'á' | 'à' | 'â' | 'ã' | 'ä' => 'a', 'é' | 'ê' | 'è' | 'ë' => 'e', 'í' | 'ì' | 'ï' | 'î' => 'i', 'ó' | 'ô' | 'õ' | 'ò' | 'ö' => 'o', 'ú' | 'ü' | 'ù' | 'û' => 'u', 'ç' => 'c', 'ñ' => 'n', c => c }).collect() }
pub fn chave(t: &str) -> String { sem_acento(t).chars().filter(|c| c.is_ascii_alphanumeric()).collect() }
/// Tira (Official Video), feat., prod. e afins, que atrapalham a busca.
/// Ajuste geral da letra, em milesimos (a pessoa escolhe).
pub static ADIANTA: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
use std::sync::atomic::Ordering::Relaxed;
/// Pede para a barra procurar a letra de novo (pode vir da janela do app, que e outro processo).
pub fn reler_letra() { let _ = std::fs::write(crate::ajustes::dados().join("letra_reler"), ""); }
/// Deixa escrito o que toca e de onde veio a letra, para o app mostrar.
fn contar(n: &Faixa, de: &str, achou: Option<usize>) { let _ = std::fs::write(crate::ajustes::dados().join("letra_atual.json"), json!({"titulo": n.titulo, "artista": n.artista, "de": de, "versos": achou}).to_string()); }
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
/// "Dois Lados - Remix" vira "Dois Lados" e "Remix". So quando o fim e mesmo uma versao, e nao parte do nome.
pub fn versao(t: &str) -> (String, String) {
    const V: [&str; 14] = ["remix", "ao vivo", "live", "remaster", "acustico", "acoustic", "radio edit", "edit", "version", "versao", "deluxe", "bonus track", "single", "extended"];
    let e = |x: &str| { let x = sem_acento(x); V.iter().any(|v| x.contains(v)) };
    if let Some((a, b)) = t.rsplit_once(" - ") { if e(b) && !a.trim().is_empty() { return (a.trim().into(), b.trim().into()); } }
    if let (Some(k), true) = (t.rfind(['(', '[']), t.trim_end().ends_with([')', ']'])) { if k > 0 && e(&t[k..]) { return (t[..k].trim().into(), t[k..].trim_matches(['(', ')', '[', ']', ' ']).into()); } }
    (t.trim().into(), String::new())
}
fn agora_win() -> i64 { let f = unsafe { GetSystemTimePreciseAsFileTime() }; ((f.dwHighDateTime as i64) << 32) | f.dwLowDateTime as i64 }
/// Espera a resposta do player sem ficar preso se ele travou.
macro_rules! espera { ($op:expr) => {{ let t = agora(); $op.and_then(|o| loop { if o.Status()?.0 != 0 { break o.GetResults(); } if agora() - t > 1.5 { let _ = o.Cancel(); break Err(windows::core::Error::empty()); } std::thread::sleep(Duration::from_millis(4)); }) }} }
type Sess = GlobalSystemMediaTransportControlsSession;
const PROPS: u8 = 1; const ESTADO: u8 = 2; const TEMPO: u8 = 4; const TROCA: u8 = 8;
/// Um player acompanhado pelos avisos dele: so se pergunta alguma coisa quando ele diz que mudou.
struct Seguido { s: Sess, id: String, t: [i64; 3] }
impl Seguido {
    fn novo(s: Sess, b: &Arc<AtomicU8>) -> Seguido {
        let (x, y, z) = (b.clone(), b.clone(), b.clone());
        let t = [s.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| { x.fetch_or(PROPS, SeqCst); Ok(()) })).unwrap_or(0), s.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| { y.fetch_or(ESTADO, SeqCst); Ok(()) })).unwrap_or(0), s.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| { z.fetch_or(TEMPO, SeqCst); Ok(()) })).unwrap_or(0)];
        b.fetch_or(PROPS | ESTADO | TEMPO, SeqCst);
        Seguido { id: s.SourceAppUserModelId().map(|i| i.to_string()).unwrap_or_default(), s, t }
    }
}
impl Drop for Seguido { fn drop(&mut self) { let _ = self.s.RemoveMediaPropertiesChanged(self.t[0]); let _ = self.s.RemovePlaybackInfoChanged(self.t[1]); let _ = self.s.RemoveTimelinePropertiesChanged(self.t[2]); } }
fn estado(s: &Sess) -> Est { match s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).map_or(0, |s| s.0) { 4 => Est::Toca, 5 => Est::Pausa, _ => Est::Nada } }
/// Qual player seguir: fica no mesmo enquanto ele toca; senao, o que estiver tocando; senao, o que o Windows aponta.
fn escolher(g: &GlobalSystemMediaTransportControlsSessionManager, a: Option<&Seguido>) -> Option<Sess> {
    let l: Vec<Sess> = g.GetSessions().map(|v| v.into_iter().collect()).unwrap_or_default();
    let id = |s: &Sess| s.SourceAppUserModelId().map(|i| i.to_string()).unwrap_or_default();
    if let Some(a) = a { if let Some(s) = l.iter().find(|s| id(s) == a.id && estado(s) == Est::Toca) { return Some(s.clone()); } }
    let w = g.GetCurrentSession().ok();
    if w.as_ref().is_some_and(|s| estado(s) == Est::Toca) { return w; }
    l.iter().find(|s| estado(s) == Est::Toca).cloned().or(w)
}
/// Ouve se o Spotify esta mesmo fazendo som, pelo misturador do Windows.
#[derive(Default)] struct Medidor { l: Vec<(windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation, windows::Win32::Media::Audio::ISimpleAudioVolume)>, quando: f64 }
impl Medidor {
    fn ouve(&mut self) -> bool {
        use windows::Win32::{Media::Audio::*, System::Com::*};
        use windows::core::Interface;
        if self.l.is_empty() || agora() - self.quando > 12.0 {
            self.quando = agora(); self.l.clear();
            let _ = (|| -> windows::core::Result<()> { unsafe {
                let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                let ds = en.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
                for k in 0..ds.GetCount()? {
                    let Ok(m) = ds.Item(k)?.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { continue };
                    let l = m.GetSessionEnumerator()?;
                    for i in 0..l.GetCount()? { let Ok(c) = l.GetSession(i).and_then(|c| c.cast::<IAudioSessionControl2>()) else { continue }; if crate::win::exe_pid(c.GetProcessId().unwrap_or(0)).to_lowercase().contains("spotify") { if let (Ok(a), Ok(b)) = (c.cast(), c.cast()) { self.l.push((a, b)); } } }
                }
                Ok(())
            } })();
        }
        self.l.iter().any(|(m, v)| unsafe { m.GetPeakValue().is_ok_and(|p| p > 0.00005) || v.GetMute().is_ok_and(|m| m.as_bool()) || v.GetMasterVolume().is_ok_and(|v| v < 0.001) }) // mudo de proposito nao conta como travado
    }
}
/// Registro curto do que o player fez e do que foi pedido a ele.
fn nota(s: &str) {
    let p = crate::ajustes::dados().join("musica.log");
    if std::fs::metadata(&p).is_ok_and(|m| m.len() > 60_000) { let _ = std::fs::remove_file(&p); }
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) { let _ = writeln!(f, "{:02}/{:02} {:02}:{:02}:{:02} {s}", t.wDay, t.wMonth, t.wHour, t.wMinute, t.wSecond); }
}
/// Por que a ultima capa nao veio: 1 o player nao pos nenhuma, 2 nao deu para ler.
static SEM: AtomicU8 = AtomicU8::new(0);
fn capa(p: &GlobalSystemMediaTransportControlsSessionMediaProperties) -> Option<Vec<u8>> {
    use windows::Storage::Streams::*;
    let Ok(t) = p.Thumbnail() else { SEM.store(1, Relaxed); return None };
    SEM.store(2, Relaxed);
    let s = espera!(t.OpenReadAsync()).ok()?;
    let n = s.Size().ok()? as u32;
    if n == 0 || n > 20 << 20 { return None; }
    let r = DataReader::CreateDataReader(&s.GetInputStreamAt(0).ok()?).ok()?;
    espera!(r.LoadAsync(n)).ok()?;
    let mut b = vec![0u8; n as usize];
    r.ReadBytes(&mut b).ok()?;
    Some(b)
}
/// Capa pelo nome da musica, nas buscas publicas do iTunes e da Deezer. So quando o player nao manda a dele, e so se artista e titulo baterem.
fn capa_da_rede(artista: &str, titulo: &str) -> Option<(&'static str, Vec<u8>)> {
    if artista.is_empty() { return None; }
    let um = artista.split([',', ';', '&']).next().unwrap_or(artista).trim(); // com varios artistas, o primeiro acha melhor
    let q = crate::hub::url(&format!("{um} {}", limpar(titulo)));
    let (a, t) = (chave(artista), chave(&limpar(titulo)));
    let bate = |x: &serde_json::Value, y: &serde_json::Value| { let (x, y) = (chave(x.as_str().unwrap_or("")), chave(&limpar(y.as_str().unwrap_or("")))); !x.is_empty() && !y.is_empty() && !t.is_empty() && (a.contains(&x) || x.contains(&a)) && (t.contains(&y) || y.contains(&t)) };
    let ler = |u: &str| -> Option<serde_json::Value> { serde_json::from_slice(&crate::papel::pedir("GET", u, "", &[], 1 << 20, &|_, _| ()).ok()?.corpo).ok() };
    let baixa = |u: String| -> Option<Vec<u8>> { if !u.starts_with("https://") { return None; } crate::papel::pedir("GET", &u, "", &[], 4 << 20, &|_, _| ()).ok().map(|r| r.corpo).filter(|c| c.len() > 500) };
    let itunes = || baixa(ler(&format!("https://itunes.apple.com/search?media=music&entity=song&country=BR&limit=8&term={q}"))?["results"].as_array()?.iter().find(|m| bate(&m["artistName"], &m["trackName"]))?["artworkUrl100"].as_str()?.replace("100x100", "300x300"));
    let deezer = || baixa(ler(&format!("https://api.deezer.com/search?limit=8&q={q}"))?["data"].as_array()?.iter().find(|m| bate(&m["artist"]["name"], &m["title"]))?["album"]["cover_medium"].as_str()?.to_string());
    itunes().map(|c| ("iTunes", c)).or_else(|| deezer().map(|c| ("Deezer", c)))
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
    let mut f = Faixa { est: Est::Toca, titulo: p[0].into(), artista: p[1].into(), capa: std::fs::read(p[2]).ok().map(Arc::new), dur: 187.0, base: 41.0, quando: agora(), preso: false, ajuste: 0.0, letra: Arc::new((0..60).map(|k| (k as f64 * 3.0, format!("Verso de teste numero {k} da letra"))).collect()) };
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
fn por(n: Faixa) -> bool { let mut f = F.lock().unwrap(); let v = f.as_ref(); let m = v.is_none_or(|v| v.est != n.est || v.preso != n.preso || (v.pos() - n.pos()).abs() > 0.6 || (v.dur - n.dur).abs() > 0.5 || v.ajuste != n.ajuste || v.letra.len() != n.letra.len() || v.titulo != n.titulo || v.artista != n.artista || v.capa.as_ref().map(|c| c.len()) != n.capa.as_ref().map(|c| c.len())); *f = Some(n); drop(f); if m { avisar(Ev::Midia); } m }
/// O que toca agora, no formato que os scripts dos papeis esperam. Para sozinho quando ninguem mais usa.
pub fn espiar() -> Arc<Mutex<serde_json::Value>> {
    let a = Arc::new(Mutex::new(serde_json::Value::Null));
    let b = a.clone();
    std::thread::spawn(move || {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let nada = || serde_json::json!({"state": 0, "title": "", "artist": "", "albumTitle": "", "hasThumbnail": false});
        let bits = Arc::new(AtomicU8::new(TROCA));
        let (mut g, mut s, mut v, mut k) = (None, None::<Seguido>, nada(), 0u32);
        while Arc::strong_count(&b) > 1 {
            if g.is_none() { g = espera!(GlobalSystemMediaTransportControlsSessionManager::RequestAsync()).ok(); }
            if let Some(g) = &g {
                let n = escolher(g, s.as_ref());
                if n.as_ref().and_then(|n| n.SourceAppUserModelId().ok()).map(|i| i.to_string()) != s.as_ref().map(|s| s.id.clone()) { s = n.map(|n| Seguido::novo(n, &bits)); v = nada(); }
                if let Some(s) = &s {
                    let e = match estado(&s.s) { Est::Toca => 1, Est::Pausa => 2, _ => 0 };
                    if bits.swap(0, SeqCst) & PROPS != 0 || k % 20 == 0 { if let Ok(p) = espera!(s.s.TryGetMediaPropertiesAsync()) { let t = |r: windows::core::Result<windows::core::HSTRING>| r.map(|x| x.to_string()).unwrap_or_default(); v = serde_json::json!({"state": e, "title": t(p.Title()), "artist": t(p.Artist()), "albumTitle": t(p.AlbumTitle()), "albumArtist": t(p.AlbumArtist()), "subTitle": "", "genres": "", "contentType": "music", "hasThumbnail": false}); } }
                    v["state"] = e.into();
                }
            }
            k += 1;
            *b.lock().unwrap() = v.clone();
            std::thread::sleep(std::time::Duration::from_millis(1000));
        }
    });
    a
}
fn rodar(rx: &Receiver<Cmd>) -> windows::core::Result<()> {
    let g = espera!(GlobalSystemMediaTransportControlsSessionManager::RequestAsync())?;
    let bits = Arc::new(AtomicU8::new(TROCA));
    let (x, y) = (bits.clone(), bits.clone());
    let _ = g.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| { x.fetch_or(TROCA, SeqCst); Ok(()) }));
    let _ = g.SessionsChanged(&TypedEventHandler::new(move |_, _| { y.fetch_or(TROCA, SeqCst); Ok(()) }));
    let letras: Arc<Mutex<HashMap<(String, String, i64), (Arc<Vec<(f64, String)>>, String)>>> = Default::default();
    let mut novidade = 0.0f64;
    let mut pulo: Option<(f64, i64)> = None; // a pessoa mudou o tempo: ate o player contar de novo, vale o que ela escolheu
    let mut contada = (String::new(), String::new(), usize::MAX);
    let mut s: Option<Seguido> = None;
    let mut tent = 0usize; // quantas vezes ja perguntou pela capa desta musica
    let capas: Arc<Mutex<HashMap<(String, String), Option<Arc<Vec<u8>>>>>> = Default::default(); // achadas na internet quando o player nao manda
    let (mut f, mut linha, mut recapa, mut pedi) = (faixa(), -2, 0.0, (String::new(), String::new(), -1i64, 0.0f64));
    let (mut olhou, mut conferiu, mut sumiu, mut quer) = (0.0, 0.0, f64::MAX, None::<(bool, f64)>);
    // som de verdade: quando parou, ultima vez que o player disse que andou, quanto tempo a musica ficou presa, hora da ultima posicao
    let (mut med, mut mediu, mut mudo_em, mut andou, mut perdido, mut hora_pos) = (Medidor::default(), 0.0, f64::MAX, 0.0, 0.0, 0i64);
    loop {
        let c = match rx.recv_timeout(Duration::from_millis(if f.est == Est::Toca { 120 } else { 400 })) { Ok(c) => c, Err(RecvTimeoutError::Timeout) => Cmd::Nada, Err(_) => return Ok(()) };
        let ag = agora();
        if let Some(s) = &s {
            match c {
                Cmd::Tocar => { // diz o que quer em vez de "inverta": dois pedidos juntos nao se atropelam
                    let q = !quer.filter(|q| ag - q.1 < 1.5).map_or(f.est == Est::Toca, |q| q.0);
                    quer = Some((q, ag));
                    let ok = if q { espera!(s.s.TryPlayAsync()) } else { espera!(s.s.TryPauseAsync()) };
                    nota(&format!("pedido: {} -> {ok:?}", if q { "tocar" } else { "pausar" }));
                    if !matches!(ok, Ok(true)) { let _ = s.s.TryTogglePlayPauseAsync(); }
                }
                Cmd::Prox => { nota("pedido: proxima"); let _ = s.s.TrySkipNextAsync(); }
                Cmd::Ant => { nota("pedido: anterior"); let _ = s.s.TrySkipPreviousAsync(); }
                Cmd::Ir(t) => { let ok = espera!(s.s.TryChangePlaybackPositionAsync((t * 1e7) as i64)); nota(&format!("pedido: ir para {t:.0} s -> {ok:?}")); if !matches!(ok, Ok(false)) { f.base = t; f.quando = agora(); f.preso = false; mudo_em = f64::MAX; pulo = Some((ag, s.s.GetTimelineProperties().and_then(|t| t.LastUpdatedTime()).map_or(0, |u| u.UniversalTime))); } }
                Cmd::Nada => {}
            }
        }
        // de tempo em tempo confere sem depender dos avisos: alguns players esquecem de mandar
        if (ag * 2.0) as i64 % 2 == 0 && crate::ajustes::dados().join("letra_reler").exists() { let _ = std::fs::remove_file(crate::ajustes::dados().join("letra_reler")); letras.lock().unwrap().clear(); pedi.3 = 0.0; f.ajuste = crate::letras::ajuste(&f.artista, &f.titulo); }
        if ag - conferiu > 5.0 { conferiu = ag; bits.fetch_or(TROCA | ESTADO | TEMPO, SeqCst); }
        if ag - olhou > 30.0 || recapa > 0.0 && ag > recapa { bits.fetch_or(PROPS, SeqCst); }
        let mut b = bits.swap(0, SeqCst);
        if ag - novidade < 3.0 || f.est != Est::Nada && f.dur < 1.0 && (ag * 2.0) as i64 % 3 == 0 { b |= TEMPO; } // a duracao da musica nova chega um pouco depois do nome
        if b & (TROCA | ESTADO) != 0 {
            let n = escolher(&g, s.as_ref());
            if n.as_ref().and_then(|n| n.SourceAppUserModelId().ok()).map(|i| i.to_string()) != s.as_ref().map(|s| s.id.clone()) { s = n.map(|n| Seguido::novo(n, &bits)); *APP.lock().unwrap() = s.as_ref().map_or(String::new(), |s| s.id.clone()); nota(&format!("player: {}", s.as_ref().map_or("nenhum", |s| s.id.as_str()))); f.est = Est::Nada; b |= PROPS | ESTADO | TEMPO; }
        }
        let mut n = f.clone();
        if b & ESTADO != 0 {
            n.est = s.as_ref().map_or(Est::Nada, |s| estado(&s.s));
            // entre uma musica e outra o player some por um instante: espera antes de acreditar
            if n.est == Est::Nada && f.est != Est::Nada { if sumiu == f64::MAX { sumiu = ag; } if ag - sumiu < 0.8 { n.est = f.est; bits.fetch_or(ESTADO, SeqCst); } } else { sumiu = f64::MAX; }
        }
        if n.est != f.est { nota(&format!("estado: {:?}", n.est)); b |= TEMPO | if f.est == Est::Nada { PROPS } else { 0 }; mudo_em = f64::MAX; }
        if n.est == Est::Nada { n = Faixa::default(); } else if let Some(s) = &s {
            if b & PROPS != 0 {
                olhou = ag;
                if let Ok(p) = espera!(s.s.TryGetMediaPropertiesAsync()) {
                    let (t, a) = (p.Title().unwrap_or_default().to_string(), p.Artist().unwrap_or_default().to_string());
                    let trocou = t != f.titulo || a != f.artista || f.est == Est::Nada;
                    if trocou { recapa = ag + 1.2; novidade = ag; tent = 0; } else if ag > recapa { recapa = 0.0; }
                    let mut veio = capa(&p);
                    // a sessao que ja estava aberta as vezes fica com a resposta velha: pergunta por uma nova
                    if veio.is_none() && tent > 0 && !trocou { veio = espera!(GlobalSystemMediaTransportControlsSessionManager::RequestAsync()).ok().and_then(|g| g.GetSessions().ok()).and_then(|l| l.into_iter().find(|x| x.SourceAppUserModelId().is_ok_and(|i| i.to_string() == s.id))).and_then(|x| espera!(x.TryGetMediaPropertiesAsync()).ok()).filter(|q| q.Title().is_ok_and(|x| x.to_string() == t)).and_then(|q| capa(&q)); if veio.is_some() { nota("capa: veio da sessao nova"); } }
                    if veio.is_some() && tent > 1 { nota(&format!("capa: veio na tentativa {}", tent + 1)); }
                    let veio = veio.map(Arc::new);
                    n.capa = veio.clone().or(if trocou { None } else { n.capa });
                    if veio.is_none() && !t.is_empty() { // o player ainda nao tem a capa: pergunta de novo logo, sem esperar 30 segundos
                        const DAQUI: [f64; 9] = [0.25, 0.35, 0.5, 0.8, 1.2, 2.0, 3.0, 5.0, 8.0];
                        if tent < DAQUI.len() { recapa = ag + DAQUI[tent]; tent += 1; }
                        if (tent == 3 || tent == 8) && n.capa.is_none() {
                            let (l, ch, sem) = (capas.clone(), (a.clone(), t.clone()), SEM.load(Relaxed));
                            if !matches!(l.lock().unwrap().get(&ch), Some(Some(_))) { std::thread::spawn(move || { let c = capa_da_rede(&ch.0, &ch.1); nota(&format!("capa: o player {}; {}", if sem == 1 { "nao mandou" } else { "mandou uma que nao abre" }, c.as_ref().map_or("tambem nao achei na internet".to_string(), |c| format!("achei na {}", c.0)))); let mut l = l.lock().unwrap(); if l.len() > 40 { l.clear(); } l.insert(ch, c.map(|c| Arc::new(c.1))); }); }
                        }
                    }
                    if trocou { nota("musica nova"); pulo = None; n.preso = false; n.ajuste = crate::letras::ajuste(&a, &t); n.letra = Arc::default(); linha = -2; b |= TEMPO; perdido = 0.0; andou = 0.0; mudo_em = f64::MAX; }
                    (n.titulo, n.artista) = (t, a);
                }
            }
            if b & TEMPO != 0 { if let Ok(t) = s.s.GetTimelineProperties() {
                n.dur = t.EndTime().map_or(0.0, |d| d.Duration as f64 / 1e7).max(0.0);
                let p = t.Position().map_or(0.0, |d| d.Duration as f64 / 1e7);
                let h = t.LastUpdatedTime().map_or(0, |u| u.UniversalTime);
                if h != hora_pos { if p > f.base + 0.3 { andou = ag; n.preso = false; } // ele mesmo disse que andou: pode estar tocando em outro aparelho
                    hora_pos = h; perdido = 0.0; }
                if let Some((q, antes)) = pulo { let certo = if n.est == Est::Toca { f.base + ag - f.quando } else { f.base }; if h != antes && ((p + (agora_win() - h) as f64 / 1e7 - certo).abs() < 3.0 || ag - q > 2.5) { pulo = None; } }
                let atraso = (agora_win() - h) as f64 / 1e7 - perdido;
                if !n.preso && pulo.is_none() { n.quando = agora(); n.base = if n.est == Est::Toca && (0.0..36000.0).contains(&atraso) { p + atraso } else { p }; }
            } }
            // o Spotify diz que toca mas nao sai som: a letra e o clipe esperam por ele em vez de seguir sozinhos
            if n.est != Est::Toca { n.preso = false; } else if s.id.to_lowercase().contains("spotify") && ag - mediu > if n.preso { 0.25 } else { 0.7 } {
                mediu = ag;
                if med.ouve() {
                    mudo_em = f64::MAX;
                    if n.preso { perdido += ag - n.quando; n.preso = false; n.quando = ag; nota("o som voltou"); bits.fetch_or(TEMPO, SeqCst); }
                } else {
                    if mudo_em == f64::MAX { mudo_em = ag; }
                    if !n.preso && ag - mudo_em > 3.0 && ag - andou > 8.0 { let volta = (ag - mudo_em).min(4.0); n.base = (n.base + mudo_em.max(ag - volta) - n.quando).max(0.0); n.quando = ag - volta; n.preso = true; nota(&format!("sem som ha {:.0} s com o player dizendo que toca (parado em {:.0} s)", ag - mudo_em, n.base)); }
                }
            }
            if n.capa.is_none() { if let Some(Some(c)) = capas.lock().unwrap().get(&(n.artista.clone(), n.titulo.clone())) { n.capa = Some(c.clone()); } }
            let ch = (n.artista.clone(), n.titulo.clone(), (n.dur / 2.0).round() as i64); // a duracao pode chegar depois: muda a chave e procura de novo
            if !n.titulo.is_empty() {
                if let Some((l, de)) = letras.lock().unwrap().get(&ch) { n.letra = l.clone(); if (&contada.0, &contada.1, contada.2) != (&ch.0, &ch.1, l.len()) { contada = (ch.0.clone(), ch.1.clone(), l.len()); contar(&n, de, Some(l.len())); } }
                else if ag - novidade < 1.3 {} // a duracao ainda pode ser a da musica anterior
                else if (&pedi.0, &pedi.1, pedi.2) != (&ch.0, &ch.1, ch.2) || ag - pedi.3 > 90.0 {
                    if (&pedi.0, &pedi.1) != (&ch.0, &ch.1) { contar(&n, "", None); contada.2 = usize::MAX; }
                    pedi = (ch.0.clone(), ch.1.clone(), ch.2, ag);
                    let dur = n.dur;
                    let l = letras.clone();
                    std::thread::spawn(move || {
                        
                        if let Some(crate::letras::Achada { l: v, de }) = crate::letras::buscar(&ch.0, &ch.1, dur) { nota(&if v.is_empty() { format!("sem letra com tempo para {} - {} ({dur:.0} s)", ch.0, ch.1) } else { format!("letra: {} versos, de {de}", v.len()) }); let mut l = l.lock().unwrap(); if l.len() > 60 { l.clear(); } l.insert(ch, (Arc::new(v), de)); }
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
        let toca = f.est == Est::Toca && !f.preso;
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
