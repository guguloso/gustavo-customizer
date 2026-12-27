//! Quanto cada faixa do som do PC (musica, jogo, video) esta tocando agora, para a onda da barra liquida. So a forca de cada faixa e usada: nada do som e guardado.
use std::sync::{atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}, Once};
use std::time::{Duration, Instant};
use windows::Win32::{Media::Audio::*, System::Com::*};

pub const FAIXAS: usize = 26;
static NIVEL: [AtomicU32; FAIXAS] = [const { AtomicU32::new(0) }; FAIXAS];
static DISSE: AtomicBool = AtomicBool::new(false);
static QUER: AtomicBool = AtomicBool::new(false);
static UMA: Once = Once::new();
/// Liga ou desliga a escuta. Desligada, a linha dorme e o som nem e aberto.
pub fn querer(v: bool) { QUER.store(v, Relaxed); if v { UMA.call_once(|| { std::thread::spawn(linha); }); } }
/// De 0 a 1.
pub fn nivel() -> [f32; FAIXAS] { std::array::from_fn(|k| f32::from_bits(NIVEL[k].load(Relaxed))) }
/// Esta saindo algum som agora?
pub fn tem_som() -> bool { NIVEL.iter().any(|n| f32::from_bits(n.load(Relaxed)) > 0.004) }
fn por(v: &[f32; FAIXAS]) { for k in 0..FAIXAS { NIVEL[k].store(v[k].to_bits(), Relaxed); } }

fn linha() {
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
    loop {
        if !QUER.load(Relaxed) { por(&[0.0; FAIXAS]); std::thread::sleep(Duration::from_millis(150)); continue; }
        #[cfg(feature = "teste")] if std::env::var("GC_MUSICA").is_ok() { let t = crate::som::agora() as f32; por(&std::array::from_fn(|k| { let k = k as f32; ((t * 2.3 + k * 0.9).sin() * (t * 1.1 + k * 0.37).cos()).abs().powf(1.4) })); std::thread::sleep(Duration::from_millis(16)); continue; }
        if let Err(e) = escutar() { static AVISOS: AtomicU32 = AtomicU32::new(0); if AVISOS.fetch_add(1, Relaxed) < 5 { crate::casca::log(&format!("onda: nao abriu o som: {e}")); } } // trocou a saida de som ou fechou: abre de novo daqui a pouco
        std::thread::sleep(Duration::from_millis(600));
    }
}
const N: usize = 1024;
fn escutar() -> windows::core::Result<()> { unsafe {
    let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let dev = en.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
    let meu = dev.GetId().map(|p| { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as *const _)); s }).unwrap_or_default();
    let c: IAudioClient = dev.Activate(CLSCTX_ALL, None)?;
    let pf = c.GetMixFormat()?;
    let fm = std::ptr::read_unaligned(pf);
    let (can, taxa, bits) = (fm.nChannels as usize, fm.nSamplesPerSec as f32, fm.wBitsPerSample);
    let r = c.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 2_000_000, 0, pf, None);
    CoTaskMemFree(Some(pf as *const _));
    r?;
    let g: IAudioCaptureClient = c.GetService()?;
    c.Start()?;
    let jan: Vec<f32> = (0..N).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos()).collect();
    let lim: [f32; FAIXAS + 1] = std::array::from_fn(|k| 48.0 * (9000.0f32 / 48.0).powf(k as f32 / FAIXAS as f32) * N as f32 / taxa);
    let (mut anel, mut p) = (vec![0f32; N], 0usize);
    let (mut re, mut im) = (vec![0f32; N], vec![0f32; N]);
    let (mut teto, mut ult, mut olhou) = (0.02f32, Instant::now(), Instant::now());
    let (mut fraco, mut disse, comeco) = (0, false, Instant::now());
    while QUER.load(Relaxed) {
        std::thread::sleep(Duration::from_millis(if ult.elapsed().as_secs() >= 2 { 60 } else { 16 })); // calado ha um tempo: olha com menos pressa
        let mut veio = false;
        while g.GetNextPacketSize()? > 0 {
            let (mut d, mut n, mut fl) = (std::ptr::null_mut(), 0u32, 0u32);
            g.GetBuffer(&mut d, &mut n, &mut fl, None, None)?;
            for k in 0..n as usize {
                let mut v = 0f32;
                if fl & 2 == 0 { for ch in 0..can.min(2) { v += match bits { 32 => (d as *const f32).add(k * can + ch).read_unaligned(), 16 => (d as *const i16).add(k * can + ch).read_unaligned() as f32 / 32768.0, _ => 0.0 }; } }
                anel[p] = v * 0.5; p = (p + 1) % N;
            }
            g.ReleaseBuffer(n)?;
            veio = true;
        }
        if veio { ult = Instant::now(); } else if ult.elapsed().as_millis() > 180 { por(&[0.0; FAIXAS]); } // sem som nao chega nada
        if olhou.elapsed().as_secs() >= 3 { olhou = Instant::now(); let d = en.GetDefaultAudioEndpoint(eRender, eMultimedia)?; let i = d.GetId()?; let s = i.to_string().unwrap_or_default(); CoTaskMemFree(Some(i.0 as *const _)); if s != meu { break; } }
        if !veio { continue; }
        for i in 0..N { re[i] = anel[(p + i) % N] * jan[i]; im[i] = 0.0; }
        fft(&mut re, &mut im);
        let mut f = [0f32; FAIXAS];
        let mut maior = 0f32;
        for k in 0..FAIXAS {
            let (a, b) = (lim[k].floor().max(1.0) as usize, (lim[k + 1].ceil() as usize).min(N / 2));
            let m = (a..b.max(a + 1)).map(|i| (re[i] * re[i] + im[i] * im[i]).sqrt()).fold(0.0, f32::max) * 2.0 / N as f32;
            f[k] = m * (1.0 + k as f32 * 0.16); // os agudos tem menos forca: iguala
            maior = maior.max(f[k]);
        }
        // acompanha o volume: com o player em 1% ou em 100%, a onda aparece igual. Depois de um som alto, desce logo ate o da musica
        if maior < teto * 0.2 { fraco += 1; } else { fraco = 0; }
        teto = (teto * if fraco > 40 { 0.95 } else { 0.994 }).max(maior).max(0.000_02);
        if maior < 0.000_01 { por(&[0.0; FAIXAS]); } else { por(&f.map(|x| (x / teto).clamp(0.0, 1.0).powf(0.75))); }
        if !disse && !DISSE.load(Relaxed) && maior > 0.000_01 && comeco.elapsed().as_secs() >= 5 { disse = true; DISSE.store(true, Relaxed); crate::casca::log(&format!("onda: ouvindo, som em {teto:.5}")); }
    }
    let _ = c.Stop();
    Ok(())
} }
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n { let mut b = n >> 1; while j & b != 0 { j ^= b; b >>= 1; } j |= b; if i < j { re.swap(i, j); im.swap(i, j); } }
    let mut l = 2;
    while l <= n {
        let (ws, wc) = (-std::f32::consts::TAU / l as f32).sin_cos();
        for i in (0..n).step_by(l) {
            let (mut c, mut s) = (1f32, 0f32);
            for k in 0..l / 2 {
                let (a, b) = (i + k, i + k + l / 2);
                let (x, y) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                re[b] = re[a] - x; im[b] = im[a] - y; re[a] += x; im[a] += y;
                (c, s) = (c * wc - s * ws, c * ws + s * wc);
            }
        }
        l <<= 1;
    }
}
