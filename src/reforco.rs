//! Volume so da musica, Equalizador e Boost: passa de 100% sem instalar driver.
//! O Windows nao deixa um programa passar de 100%. Entao o app escuta so o player (e mais nada), baixa o volume dele a 1% e toca o mesmo som mais alto, com um limitador para nao estourar.
use crate::{ajustes::dados, casca::{avisar, log, Ev}, limitador::{Eq, Limite, FAIXAS}, midia, monitores::{self as mon, Som}, win};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering::Relaxed};
use std::sync::{mpsc::{channel, RecvTimeoutError, Sender}, Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::{implement, Interface, IUnknown, Ref, HRESULT};
use windows::Win32::Foundation::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{StructuredStorage::PROPVARIANT, *};
use windows::Win32::System::Threading::*;

pub static VOLM: AtomicI32 = AtomicI32::new(-1); // volume da musica; -1: nao achei o player, os botoes mexem no som do PC
pub static GANHO: AtomicI32 = AtomicI32::new(100);
pub static VENDO: AtomicBool = AtomicBool::new(false); // a ilha esta aberta na musica
static VIRT: AtomicU32 = AtomicU32::new(0); // volume que a pessoa ve enquanto o de verdade esta em 1%
static QUEM: Mutex<String> = Mutex::new(String::new()); // programa com o Boost ligado
const BAIXO: f32 = 0.01;
const TAXA: usize = 48000;
/// Musica guardada antes de tocar: cobre um engasgo do PC sem ninguem ouvir.
const FOLGA: usize = TAXA * 75 / 1000;
pub const PASSOS: [i32; 4] = [100, 150, 200, 300];
/// Equalizador em decimos de dB por faixa.
static EQ: [AtomicI32; FAIXAS] = [const { AtomicI32::new(0) }; FAIXAS];
pub const ESTILOS: [(&str, &str, [f32; FAIXAS]); 6] = [("normal", "Normal", [0.0; FAIXAS]), ("grave", "Grave", [7.0, 5.0, 2.0, 0.0, -1.0, 0.0, 1.0, 1.0]), ("voz", "Voz", [-4.0, -2.0, 1.0, 4.0, 4.0, 2.0, 0.0, -1.0]), ("agudo", "Agudo", [-2.0, -1.0, 0.0, 1.0, 2.0, 4.0, 6.0, 6.0]), ("festa", "Festa", [6.0, 4.0, -1.0, -2.0, 0.0, 3.0, 5.0, 5.0]), ("noite", "Noite", [-6.0, -3.0, 0.0, 2.0, 2.0, 1.0, -2.0, -4.0])];
pub fn eq() -> [f32; FAIXAS] { std::array::from_fn(|k| EQ[k].load(Relaxed) as f32 / 10.0) }
pub fn por_eq(v: &[f32; FAIXAS]) { let antes = usa_eq(); for k in 0..FAIXAS { EQ[k].store((v[k].clamp(-12.0, 12.0) * 10.0).round() as i32, Relaxed); } if antes != usa_eq() { manda(P::Ganho); } }
pub fn usa_eq() -> bool { EQ.iter().any(|e| e.load(Relaxed) != 0) }
/// O que esta guardado: um estilo pronto ou as faixas da pessoa.
pub fn eq_de(c: &crate::barra::Cfg) -> [f32; FAIXAS] { let n = c.s("eq_nome", "normal"); ESTILOS.iter().find(|e| e.0 == n).map(|e| e.2).unwrap_or_else(|| std::array::from_fn(|k| c.g("eq").and_then(|v| v[k].as_f64()).unwrap_or(0.0) as f32)) }
fn ligado() -> bool { GANHO.load(Relaxed) > 100 || usa_eq() }
enum P { Mais(i32), Por, Ganho, Parar(Sender<()>) }
static PED: OnceLock<Sender<P>> = OnceLock::new();
fn manda(p: P) { if let Some(t) = PED.get() { let _ = t.send(p); } }
pub fn mais(d: i32) { manda(P::Mais(d)); }
static QUERO: AtomicI32 = AtomicI32::new(-1);
/// Poe o volume so da musica. Arrastando a regua, so o ultimo pedido e atendido.
pub fn por_volume(v: i32) { let v = v.clamp(0, 100); if VOLM.load(Relaxed) < 0 { return mon::som(Som::Por(v)); } VOLM.store(v, Relaxed); if QUERO.swap(v, Relaxed) < 0 { manda(P::Por); } }
/// O volume da musica; sem player, o do PC.
pub fn volume() -> i32 { let v = VOLM.load(Relaxed); if v >= 0 { v } else { mon::VOL.load(Relaxed) } }
/// Cala so a musica, ou volta ao que estava.
pub fn mudo() { static ANTES: AtomicI32 = AtomicI32::new(50); if VOLM.load(Relaxed) < 0 { return mon::som(Som::Mudo); } let v = volume(); if v > 0 { ANTES.store(v, Relaxed); por_volume(0); } else { por_volume(ANTES.load(Relaxed).max(5)); } }
pub fn boost(g: i32) { GANHO.store(g, Relaxed); manda(P::Ganho); }
pub fn proximo() { let g = GANHO.load(Relaxed); boost(PASSOS[(PASSOS.iter().position(|x| *x == g).unwrap_or(0) + 1) % PASSOS.len()]); }
/// Antes de fechar: devolve o volume do player.
pub fn parar() { let (a, b) = channel(); if PED.get().is_some() { manda(P::Parar(a)); let _ = b.recv_timeout(Duration::from_millis(1500)); } }
/// O volume que o misturador deve mostrar para este programa, se o Boost estiver nele.
pub fn volume_de(exe: &str) -> Option<i32> { let q = QUEM.lock().unwrap(); (!q.is_empty() && q.eq_ignore_ascii_case(exe)).then(|| (f32::from_bits(VIRT.load(Relaxed)) * 100.0).round() as i32) }
pub fn por_de(exe: &str, v: i32) -> bool { if volume_de(exe).is_none() { return false; } VIRT.store((v.clamp(0, 100) as f32 / 100.0).to_bits(), Relaxed); true }

struct Ses { exe: String, pid: u32, toca: bool, v: ISimpleAudioVolume }
impl Ses {
    fn vol(&self) -> f32 { unsafe { if self.v.GetMute().is_ok_and(|m| m.as_bool()) { 0.0 } else { self.v.GetMasterVolume().unwrap_or(1.0) } } }
    fn por(&self, x: f32) { unsafe { let _ = self.v.SetMasterVolume(x.clamp(0.0, 1.0), std::ptr::null()); let _ = self.v.SetMute(false, std::ptr::null()); } }
}
fn sessoes() -> windows::core::Result<Vec<Ses>> {
    unsafe {
        let m: IAudioSessionManager2 = mon::saida()?.Activate(CLSCTX_ALL, None)?;
        let l = m.GetSessionEnumerator()?;
        let mut o = vec![];
        for i in 0..l.GetCount()? {
            let Ok(c) = l.GetSession(i).and_then(|c| c.cast::<IAudioSessionControl2>()) else { continue };
            let s = c.GetState().unwrap_or(AudioSessionStateExpired);
            let pid = c.GetProcessId().unwrap_or(0);
            if s == AudioSessionStateExpired || pid == 0 || pid == std::process::id() { continue; }
            let exe = win::exe_pid(pid);
            if exe.is_empty() || win::base(&exe).starts_with("gustavocustomizer") { continue; }
            if let Ok(v) = c.cast() { o.push(Ses { exe, pid, toca: s == AudioSessionStateActive, v }); }
        }
        Ok(o)
    }
}
/// Qual das sessoes e a do player da musica. O nome que ele da ao Windows quase sempre tem o nome do programa dentro.
fn escolher(id: &str, l: &[(String, bool)]) -> Option<usize> {
    let i = id.to_lowercase();
    if i.is_empty() { return None; }
    let bate = |e: &str| { let b = win::base(e); b.len() > 2 && i.contains(&b) || b == "msedge" && i.contains("edge") };
    if let Some(k) = l.iter().position(|s| s.1 && bate(&s.0)).or_else(|| l.iter().position(|s| bate(&s.0))) { return Some(k); }
    let t: Vec<usize> = (0..l.len()).filter(|k| l[*k].1).collect();
    (t.len() == 1).then(|| t[0]) // nome estranho (Firefox): so vale se um unico programa esta com som
}
fn alvo() -> Option<Ses> {
    let mut l = sessoes().ok()?;
    let k = escolher(&midia::APP.lock().unwrap().clone(), &l.iter().map(|s| (s.exe.clone(), s.toca)).collect::<Vec<_>>())?;
    Some(l.swap_remove(k))
}

// volumes a devolver -------------------------------------------------------
// Se o app cair com o Boost ligado, o player ficaria em 1%. O volume certo fica anotado ate ser devolvido.
fn arq() -> std::path::PathBuf { dados().join("boost.json") }
fn dever() -> serde_json::Map<String, Value> { std::fs::read_to_string(arq()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }
fn anotar(exe: &str, v: Option<f32>) { let mut m = dever(); match v { Some(v) => { m.insert(exe.to_lowercase(), json!(v)); } None => { m.remove(&exe.to_lowercase()); } } if m.is_empty() { let _ = std::fs::remove_file(arq()); } else { let _ = std::fs::write(arq(), Value::Object(m).to_string()); } }
/// Tem de bater com o que `motor` deixou: volume mexido depois pela pessoa nao e trocado.
fn devolver(fora: Option<&str>) {
    let d = dever();
    if d.is_empty() { return; }
    let l = sessoes().unwrap_or_default();
    for (e, v) in d {
        if fora.is_some_and(|f| f.eq_ignore_ascii_case(&e)) { continue; }
        let mut achou = false;
        for s in l.iter().filter(|s| s.exe.eq_ignore_ascii_case(&e)) { achou = true; if (s.vol() - BAIXO).abs() < 0.004 { s.por(v.as_f64().unwrap_or(1.0) as f32); } }
        if achou { anotar(&e, None); }
    }
}

// quem manda ----------------------------------------------------------------
struct Motor { vivo: Arc<AtomicBool>, exe: String, pid: u32, fio: std::thread::JoinHandle<Result<(), String>>, desde: Instant }
impl Motor {
    fn novo(s: &Ses) -> Motor {
        let vivo = Arc::new(AtomicBool::new(true));
        VIRT.store(s.vol().max(0.01).to_bits(), Relaxed);
        *QUEM.lock().unwrap() = s.exe.clone();
        let (v, e, p) = (vivo.clone(), s.exe.clone(), s.pid);
        Motor { vivo, exe: s.exe.clone(), pid: s.pid, desde: Instant::now(), fio: std::thread::spawn(move || motor(&v, &e, p).map_err(|e| format!("{} ({:#x})", e.message(), e.code().0))) }
    }
    fn fim(self) -> Result<(), String> { self.vivo.store(false, Relaxed); let r = self.fio.join().unwrap_or(Ok(())); QUEM.lock().unwrap().clear(); r }
}
pub fn ligar() {
    let (tx, rx) = channel();
    if PED.set(tx).is_err() { return; }
    std::thread::spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        #[cfg(feature = "teste")] if std::env::var("GC_MUSICA").is_ok() { VOLM.store(72, Relaxed); while let Ok(p) = rx.recv() { match p { P::Mais(d) => VOLM.store((VOLM.load(Relaxed) + d).clamp(0, 100), Relaxed), P::Por => { QUERO.store(-1, Relaxed); } P::Parar(t) => { let _ = t.send(()); } _ => {} } avisar(Ev::Musica(String::new())); } return; }
        let mut m: Option<Motor> = None;
        let (mut volta, mut falhas) = (0u32, 0u32);
        let mut uso = Instant::now();
        let mut desiste = Instant::now();
        loop {
            let c = match rx.recv_timeout(Duration::from_millis(450)) { Ok(c) => Some(c), Err(RecvTimeoutError::Timeout) => None, Err(_) => return };
            volta += 1;
            if let Some(P::Parar(t)) = c { if let Some(m) = m.take() { let _ = m.fim(); } let _ = t.send(()); return; }
            if volta % 8 == 1 { devolver(m.as_ref().map(|m| m.exe.as_str())); }
            // passar rapido por "desligado" ao trocar de forca nao para o motor: parar e voltar corta o som
            if ligado() { uso = Instant::now(); }
            let ligado = ligado() || uso.elapsed().as_millis() < 2500 && m.is_some();
            if matches!(c, Some(P::Ganho)) { desiste = Instant::now(); }
            if c.is_none() && !ligado && !VENDO.load(Relaxed) { continue; }
            let a = alvo();
            let mut aviso = String::new();
            // o motor acompanha o player: para com ele, muda junto e volta se o aparelho de som trocar
            let troca = m.as_ref().is_some_and(|m| !ligado || m.fio.is_finished() || a.as_ref().is_some_and(|a| a.pid != m.pid && a.toca));
            if troca {
                let k = m.take().unwrap();
                let curto = k.desde.elapsed().as_secs() < 20;
                if let Err(e) = k.fim() { log(&format!("boost: parou: {e}")); falhas = if curto { falhas + 1 } else { 1 }; }
                if falhas >= 3 { falhas = 0; GANHO.store(100, Relaxed); desiste = Instant::now() + Duration::from_secs(120); aviso = "O som deste programa não deixou ajustar".into(); }
            }
            if self::ligado() && m.is_none() && desiste <= Instant::now() { match &a { Some(s) if s.toca => m = Some(Motor::novo(s)), _ => if matches!(c, Some(P::Ganho)) && GANHO.load(Relaxed) > 100 { GANHO.store(100, Relaxed); aviso = "Dê play em alguma música primeiro".into(); } } }
            if let Some(P::Por) = c {
                let v = QUERO.swap(-1, Relaxed);
                if let (Some(s), 0..) = (&a, v) { if !por_de(&s.exe, v) { for x in sessoes().unwrap_or_default().iter().filter(|x| x.exe.eq_ignore_ascii_case(&s.exe)) { x.por(v as f32 / 100.0); } } }
            }
            if let Some(P::Mais(d)) = c { match &a {
                Some(s) => { let v = ((volume_de(&s.exe).unwrap_or((s.vol() * 100.0).round() as i32) + d) as f32 / 5.0).round() as i32 * 5; let v = v.clamp(0, 100); if !por_de(&s.exe, v) { for x in sessoes().unwrap_or_default().iter().filter(|x| x.exe.eq_ignore_ascii_case(&s.exe)) { x.por(v as f32 / 100.0); } } }
                None => mon::som(Som::Por((mon::VOL.load(Relaxed) + d).clamp(0, 100))),
            } }
            let v = a.as_ref().map_or(-1, |s| volume_de(&s.exe).unwrap_or_else(|| (s.vol() * 100.0).round() as i32));
            if VOLM.swap(v, Relaxed) != v || !aviso.is_empty() || c.is_some() { avisar(Ev::Musica(aviso)); }
        }
    });
}

// o motor -------------------------------------------------------------------
#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Pronto(Arc<(Mutex<bool>, Condvar)>);
impl IActivateAudioInterfaceCompletionHandler_Impl for Pronto_Impl { fn ActivateCompleted(&self, _: Ref<'_, IActivateAudioInterfaceAsyncOperation>) -> windows::core::Result<()> { *self.0.0.lock().unwrap() = true; self.0.1.notify_all(); Ok(()) } }
/// Escuta so um programa (e os filhos dele).
fn escuta(pid: u32) -> windows::core::Result<IAudioClient> {
    #[repr(C)] struct Pv { vt: u16, r: [u16; 3], n: u32, p: *const AUDIOCLIENT_ACTIVATION_PARAMS } // PROPVARIANT com um bloco de bytes
    const _: () = assert!(size_of::<Pv>() == size_of::<PROPVARIANT>());
    let a = AUDIOCLIENT_ACTIVATION_PARAMS { ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK, Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 { ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS { TargetProcessId: pid, ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE } } };
    let pv = Pv { vt: 65, r: [0; 3], n: size_of_val(&a) as u32, p: &a };
    let s = Arc::new((Mutex::new(false), Condvar::new()));
    let h: IActivateAudioInterfaceCompletionHandler = Pronto(s.clone()).into();
    unsafe {
        let op = ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some(&pv as *const Pv as *const PROPVARIANT), &h)?;
        let g = s.1.wait_timeout_while(s.0.lock().unwrap(), Duration::from_secs(3), |p| !*p).unwrap();
        if !*g.0 { return Err(windows::core::Error::from(HRESULT(0x800705B4u32 as i32))); }
        let (mut r, mut i) = (HRESULT(0), None::<IUnknown>);
        op.GetActivateResult(&mut r, &mut i)?;
        r.ok()?;
        i.ok_or_else(windows::core::Error::empty)?.cast()
    }
}
struct Solta(HANDLE); impl Drop for Solta { fn drop(&mut self) { unsafe { let _ = CloseHandle(self.0); } } }
fn motor(vivo: &AtomicBool, exe: &str, pid: u32) -> windows::core::Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        let mut tarefa = 0u32;
        let _ = AvSetMmThreadCharacteristicsW(windows::core::w!("Pro Audio"), &mut tarefa); // o Windows guarda a vez desta linha, mesmo com jogo aberto
        let f = WAVEFORMATEX { wFormatTag: 3, nChannels: 2, nSamplesPerSec: TAXA as u32, nAvgBytesPerSec: TAXA as u32 * 8, nBlockAlign: 8, wBitsPerSample: 32, cbSize: 0 };
        let e = escuta(pid)?;
        e.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, 2_000_000, 0, &f, None)?;
        let g: IAudioCaptureClient = e.GetService()?;
        let c: IAudioClient = mon::saida()?.Activate(CLSCTX_ALL, None)?;
        c.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, 300_000, 0, &f, None)?;
        let ev = Solta(CreateEventW(None, false, false, None)?);
        c.SetEventHandle(ev.0)?;
        let o: IAudioRenderClient = c.GetService()?;
        let cabe = c.GetBufferSize()? as usize;
        let meus: Vec<Ses> = sessoes()?.into_iter().filter(|s| s.pid == pid).collect();
        if meus.is_empty() { return Err(windows::core::Error::empty()); }
        e.Start()?; c.Start()?;
        let mut r = Volta { exe, meus, baixou: false };
        let mut lim = Limite::novo(TAXA as f32);
        let mut eqz = Eq::novo(TAXA as f32);
        let (mut fila, mut corre): (VecDeque<[f32; 2]>, bool) = (VecDeque::new(), false);
        let mut fase = Fase::Mede(0.0, 0);
        let (mut depois, mut g0, mut mudo) = (true, 0f32, 0usize);
        let (mut sobe, mut cortes, mut conta) = (0usize, 0u32, Instant::now());
        while vivo.load(Relaxed) {
            WaitForSingleObject(ev.0, 25);
            if conta.elapsed().as_secs() >= 60 { if cortes > 0 { log(&format!("boost: a reserva acabou {cortes} vezes no ultimo minuto")); } (cortes, conta) = (0, Instant::now()); }
            while g.GetNextPacketSize()? > 0 {
                let (mut p, mut n, mut fl) = (std::ptr::null_mut(), 0u32, 0u32);
                // o volume de verdade vem antes do pedaco: se o player mexer nele, a conta ja sabe
                let v = r.meus[0].vol();
                g.GetBuffer(&mut p, &mut n, &mut fl, None, None)?;
                let l: Vec<[f32; 2]> = if fl & 2 != 0 || p.is_null() { vec![[0.0; 2]; n as usize] } else { let s = std::slice::from_raw_parts(p as *const f32, n as usize * 2); s.chunks_exact(2).map(|c| [c[0], c[1]]).collect() };
                g.ReleaseBuffer(n)?;
                let soma: f32 = l.iter().map(|x| x[0] * x[0] + x[1] * x[1]).sum();
                let pico = l.iter().flatten().fold(0f32, |a, b| a.max(b.abs()));
                match &mut fase {
                    // quanto o player toca agora, para saber se o Windows entrega o som antes ou depois do volume dele
                    Fase::Mede(s, k) => { if pico > 0.002 { *s += soma; *k += l.len(); } if *k > TAXA / 8 { let a = (*s / *k as f32).sqrt(); let v0 = r.meus[0].vol().max(BAIXO); r.baixar(f32::from_bits(VIRT.load(Relaxed))); fase = Fase::Espera(a, v0, TAXA / 9); } }
                    Fase::Espera(a, v0, k) => { if *k > l.len() { *k -= l.len(); } else { fase = Fase::Compara(*a, *v0, 0.0, 0); } }
                    Fase::Compara(a, v0, s, k) => { *s += soma; *k += l.len(); if *k > TAXA / 20 { let b = (*s / *k as f32).sqrt(); depois = b / *a < (BAIXO / *v0).sqrt(); log(&format!("boost: {} ({pid}) em {}%, som {} do volume dele ({:.4} virou {:.5})", win::base(exe), GANHO.load(Relaxed), if depois { "depois" } else { "antes" }, a, b)); fase = Fase::Toca; } }
                    Fase::Toca => {
                        if (v - BAIXO).abs() > 0.002 { VIRT.store(v.to_bits(), Relaxed); r.baixar(v); mudo = TAXA / 12; } // o proprio player mudou o volume: aprende o novo e baixa de novo
                        if depois && pico > BAIXO * 1.6 && mudo == 0 { depois = false; log("boost: o som veio antes do volume"); mudo = TAXA / 12; }
                        let alvo = if mudo > 0 { 0.0 } else { f32::from_bits(VIRT.load(Relaxed)) * GANHO.load(Relaxed) as f32 / 100.0 / if depois { BAIXO } else { 1.0 } };
                        mudo = mudo.saturating_sub(l.len());
                        let passo = (alvo - g0) / l.len().max(1) as f32;
                        eqz.para(&eq());
                        let reto = eqz.reto();
                        for x in &l { g0 += passo; let y = [x[0] * g0, x[1] * g0]; fila.push_back(lim.passo(if reto { y } else { eqz.passo(y) })); }
                        g0 = alvo;
                        // os dois relogios de som andam quase iguais: tira ou repete um ponto de vez em quando
acertar(&mut fila, corre);
                    }
                }
            }
            let livre = cabe - (c.GetCurrentPadding()? as usize).min(cabe);
            if !corre && fila.len() >= FOLGA { corre = true; sobe = 0; }
            // so entrega o que tem: completar com silencio e o que estala
            let livre = if corre { livre.min(fila.len()) } else { 0 };
            if livre > 0 {
                let p = o.GetBuffer(livre as u32)? as *mut f32;
                let seca = livre == fila.len(); // acabou a reserva: desce macio e volta macio
                for k in 0..livre {
                    let x = fila.pop_front().unwrap_or([0.0; 2]);
                    let mut v = (sobe as f32 / RAMPA as f32).min(1.0);
                    if seca { v = v.min((livre - 1 - k) as f32 / RAMPA as f32); }
                    sobe = (sobe + 1).min(RAMPA);
                    *p.add(k * 2) = x[0] * v; *p.add(k * 2 + 1) = x[1] * v;
                }
                if seca { corre = false; cortes += 1; }
                o.ReleaseBuffer(livre as u32, 0)?;
            }
        }
        let _ = c.Stop(); let _ = e.Stop();
        drop(r);
        Ok(())
    }
}
const RAMPA: usize = 240;
/// Os dois relogios de som andam quase iguais: junta dois pontos num so, ou cria um no meio, de vez em quando. Muito atrasado, pula para perto com uma passagem macia.
fn acertar(f: &mut VecDeque<[f32; 2]>, corre: bool) {
    let n = f.len();
    let meio = |a: [f32; 2], b: [f32; 2]| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    if n > TAXA / 4 {
        let k = n - FOLGA;
        for i in 0..RAMPA * 2 { let v = i as f32 / (RAMPA * 2) as f32; let (a, b) = (f[i], f[k + i]); f[k + i] = [a[0] * (1.0 - v) + b[0] * v, a[1] * (1.0 - v) + b[1] * v]; }
        f.drain(..k);
    } else if n > FOLGA { if let (Some(b), Some(a)) = (f.pop_back(), f.pop_back()) { f.push_back(meio(a, b)); } }
    else if corre && n > 2 && n < FOLGA / 4 { let b = f.pop_back().unwrap(); let a = *f.back().unwrap(); f.push_back(meio(a, b)); f.push_back(b); }
}
enum Fase { Mede(f32, usize), Espera(f32, f32, usize), Compara(f32, f32, f32, usize), Toca }
/// Sai do motor por qualquer caminho: o volume do player volta.
struct Volta<'a> { exe: &'a str, meus: Vec<Ses>, baixou: bool }
impl Volta<'_> { fn baixar(&mut self, v: f32) { anotar(self.exe, Some(v)); self.baixou = true; for s in &self.meus { s.por(BAIXO); } } }
impl Drop for Volta<'_> { fn drop(&mut self) { if self.baixou { let v = f32::from_bits(VIRT.load(Relaxed)); for s in &self.meus { s.por(v); } if self.meus.iter().any(|s| (s.vol() - v).abs() < 0.02) { anotar(self.exe, None); } } } }
#[cfg(test)] mod reserva {
    use super::*;
    #[test] fn acerta() {
        let onda = |n: usize| (0..n).map(|i| { let x = (i as f32 * 0.05).sin(); [x, x] }).collect::<VecDeque<_>>();
        let salto = |f: &VecDeque<[f32; 2]>| f.iter().zip(f.iter().skip(1)).map(|(a, b)| (a[0] - b[0]).abs()).fold(0.0, f32::max);
        let mut f = onda(TAXA / 3); acertar(&mut f, true); assert_eq!(f.len(), FOLGA); assert!(salto(&f) < 0.11, "{}", salto(&f));
        let mut f = onda(FOLGA + 9); acertar(&mut f, true); assert_eq!(f.len(), FOLGA + 8);
        let mut f = onda(FOLGA / 8); acertar(&mut f, true); assert_eq!(f.len(), FOLGA / 8 + 1); assert!(salto(&f) < 0.11);
    }
}
