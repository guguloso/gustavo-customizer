//! Toca um video dentro da janela: imagem no relogio certo, som junto e pulo para qualquer ponto.
use crate::video::{Leitor, Quadro};
use std::path::{Path, PathBuf};
use std::sync::{atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed}, Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::{GUID, HSTRING};
use windows::Win32::Media::{Audio::*, KernelStreaming::WAVE_FORMAT_EXTENSIBLE, MediaFoundation::*};
use windows::Win32::System::Com::{StructuredStorage::PROPVARIANT, *};

/// O relogio: de onde partiu e quando. Parado, vale `pos`.
struct Rel { pos: f64, desde: Option<Instant>, a: f64, b: f64 }
struct St { vivo: AtomicBool, rel: Mutex<Rel>, ger: AtomicU64, vol: AtomicU32, quadro: Mutex<Option<Quadro>>, ver: AtomicU64, erro: AtomicBool }
impl St { fn agora(&self) -> f64 { let r = self.rel.lock().unwrap(); r.pos + r.desde.map_or(0.0, |d| d.elapsed().as_secs_f64()) } fn toca(&self) -> bool { self.rel.lock().unwrap().desde.is_some() } }
pub struct Tocador { s: Arc<St>, pub dur: f64, visto: u64 }
/// Som de um arquivo, no formato em que ele sai do decodificador.
pub struct Som { r: IMFSourceReader, pub taxa: u32, pub can: usize }
const AUD: u32 = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
impl Som {
    pub fn novo(p: &Path) -> windows::core::Result<Som> {
        unsafe {
            MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET)?;
            let r = MFCreateSourceReaderFromURL(&HSTRING::from(p.as_os_str()), None)?;
            r.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
            r.SetStreamSelection(AUD, true)?;
            let t = MFCreateMediaType()?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            t.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_Float)?;
            r.SetCurrentMediaType(AUD, None, &t)?;
            let t = r.GetCurrentMediaType(AUD)?;
            Ok(Som { taxa: t.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)?, can: t.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)?.max(1) as usize, r })
        }
    }
    pub fn ir(&self, t: f64) { unsafe { let _ = self.r.SetCurrentPosition(&GUID::zeroed(), &PROPVARIANT::from((t.max(0.0) * 1e7) as i64)); } }
    /// Tempo e pontos intercalados. None quando acabou.
    pub fn proximo(&self) -> Option<(f64, Vec<f32>)> {
        for _ in 0..50 {
            unsafe {
                let (mut fl, mut ts, mut s) = (0u32, 0i64, None);
                self.r.ReadSample(AUD, 0, None, Some(&mut fl), Some(&mut ts), Some(&mut s)).ok()?;
                if let Some(s) = s { let b = s.ConvertToContiguousBuffer().ok()?; let (mut p, mut n) = (std::ptr::null_mut(), 0); b.Lock(&mut p, None, Some(&mut n)).ok()?; let v = std::slice::from_raw_parts(p as *const f32, n as usize / 4).to_vec(); let _ = b.Unlock(); return Some((ts as f64 / 1e7, v)); }
                if fl & 3 != 0 { return None; }
            }
        }
        None
    }
}
/// Alguns leitores ignoram o pedaco escondido do comeco: quanto somar para cair no mesmo ponto.
pub fn desvio(p: &Path, dur_lida: f64) -> f64 { crate::mp4::ler(p).ok().map_or(0.0, |l| { let (d, pula) = (crate::mp4::duracao(&l), l[0].pula as f64 / l[0].escala as f64); if pula > 0.02 && (dur_lida - d - pula).abs() < (dur_lida - d).abs() { pula } else { 0.0 } }) }
impl Tocador {
    pub fn novo(p: &Path, w: usize, h: usize, acorda: impl Fn() + Send + 'static) -> Result<Tocador, String> {
        let l = Leitor::novo(p).map_err(|e| e.message())?;
        let dv = desvio(p, l.dur);
        let dur = crate::mp4::ler(p).map(|l| crate::mp4::duracao(&l)).unwrap_or(l.dur).max(0.05);
        drop(l);
        let s = Arc::new(St { vivo: AtomicBool::new(true), rel: Mutex::new(Rel { pos: 0.0, desde: None, a: 0.0, b: dur }), ger: AtomicU64::new(1), vol: AtomicU32::new(1f32.to_bits()), quadro: Mutex::new(None), ver: AtomicU64::new(0), erro: AtomicBool::new(false) });
        let (a, b, q): (_, _, PathBuf) = (s.clone(), s.clone(), p.into());
        std::thread::spawn(move || imagem(&a, &q, w, h, dv, &acorda));
        let q: PathBuf = p.into();
        std::thread::spawn(move || { let _ = som(&b, &q, dv); });
        Ok(Tocador { s, dur, visto: 0 })
    }
    pub fn pos(&self) -> f64 { self.s.agora().clamp(0.0, self.dur) }
    pub fn tocando(&self) -> bool { self.s.toca() }
    pub fn ir(&self, t: f64) { let mut r = self.s.rel.lock().unwrap(); r.pos = t.clamp(0.0, self.dur); if r.desde.is_some() { r.desde = Some(Instant::now()); } drop(r); self.s.ger.fetch_add(1, Relaxed); }
    /// Arrastando: so pula se o ponto mudou.
    pub fn ir_se(&self, t: f64) { if (self.pos() - t.clamp(0.0, self.dur)).abs() > 0.004 { self.ir(t); } }
    pub fn tocar(&self, on: bool) { let p = self.pos(); let mut r = self.s.rel.lock().unwrap(); r.pos = if on && (p < r.a - 0.01 || p > r.b - 0.05) { r.a } else { p }; r.desde = on.then(Instant::now); drop(r); self.s.ger.fetch_add(1, Relaxed); }
    /// Trecho que fica repetindo.
    pub fn trecho(&self, a: f64, b: f64) { let mut r = self.s.rel.lock().unwrap(); r.a = a; r.b = b; }
    pub fn volume(&self, v: f32) { self.s.vol.store(v.to_bits(), Relaxed); }
    /// Quadro novo, se chegou um.
    pub fn quadro(&mut self) -> Option<Quadro> { let v = self.s.ver.load(Relaxed); if v == self.visto { return None; } self.visto = v; self.s.quadro.lock().unwrap().take() }
    pub fn falhou(&self) -> bool { self.s.erro.load(Relaxed) }
}
impl Drop for Tocador { fn drop(&mut self) { self.s.vivo.store(false, Relaxed); } }
fn imagem(s: &St, p: &Path, w: usize, h: usize, dv: f64, acorda: &dyn Fn()) {
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); let _ = windows::Win32::Media::timeBeginPeriod(1); }
    let Ok(l) = Leitor::novo(p) else { s.erro.store(true, Relaxed); return acorda() };
    let (mut ger, mut na_mao, mut lido): (u64, Option<(f64, IMFSample)>, f64) = (0, None, 0.0);
    let por = |q: &IMFSample| { if let Some(q) = l.quadro(q, w, h) { *s.quadro.lock().unwrap() = Some(q); s.ver.fetch_add(1, Relaxed); acorda(); } };
    while s.vivo.load(Relaxed) {
        { // chegou no fim do trecho: volta ao comeco dele
            let mut r = s.rel.lock().unwrap();
            if let Some(d) = r.desde { if r.pos + d.elapsed().as_secs_f64() >= r.b { r.pos = r.a; r.desde = Some(Instant::now()); s.ger.fetch_add(1, Relaxed); } }
        }
        let g = s.ger.load(Relaxed);
        let t = s.agora() + dv;
        if g != ger {
            ger = g;
            if !(t >= lido - 0.001 && t - lido < 0.4 && lido > 0.0 && s.toca()) { l.ir(t); na_mao = None; }
            // anda ate o ponto pedido, mostrando so o ultimo
            let mut q = na_mao.take();
            for _ in 0..1200 { let Some(n) = l.proximo() else { break }; let passou = n.0 > t + 0.004; if passou && q.is_some() { na_mao = Some(n); break; } q = Some(n); if passou || s.ger.load(Relaxed) != g { break; } }
            if let Some(q) = q { lido = q.0; por(&q.1); }
            continue;
        }
        if !s.toca() { std::thread::sleep(Duration::from_millis(8)); continue; }
        if na_mao.is_none() { na_mao = l.proximo(); if na_mao.is_none() { std::thread::sleep(Duration::from_millis(10)); continue; } }
        let q = na_mao.as_ref().unwrap().0;
        if q > t { std::thread::sleep(Duration::from_secs_f64((q - t).clamp(0.001, 0.012))); continue; }
        let q = na_mao.take().unwrap();
        lido = q.0;
        if t - q.0 < 0.06 { por(&q.1); } // atrasado: pula sem desenhar
    }
}
fn som(s: &St, p: &Path, dv: f64) -> windows::core::Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let l = Som::novo(p)?;
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let c: IAudioClient = en.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
        let f = WAVEFORMATEXTENSIBLE { Format: WAVEFORMATEX { wFormatTag: WAVE_FORMAT_EXTENSIBLE as u16, nChannels: l.can as u16, nSamplesPerSec: l.taxa, nAvgBytesPerSec: l.taxa * l.can as u32 * 4, nBlockAlign: l.can as u16 * 4, wBitsPerSample: 32, cbSize: 22 }, Samples: WAVEFORMATEXTENSIBLE_0 { wValidBitsPerSample: 32 }, dwChannelMask: if l.can == 1 { 4 } else { 3 }, SubFormat: MFAudioFormat_Float };
        c.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, 1_500_000, 0, &f as *const _ as *const WAVEFORMATEX, None)?;
        let r: IAudioRenderClient = c.GetService()?;
        let cabe = c.GetBufferSize()?;
        let (mut ger, mut resto, mut anda, mut fim): (u64, Vec<f32>, bool, bool) = (0, vec![], false, false);
        while s.vivo.load(Relaxed) {
            let (g, toca) = (s.ger.load(Relaxed), s.toca());
            if g != ger || toca != anda {
                ger = g;
                if anda { let _ = c.Stop(); let _ = c.Reset(); anda = false; }
                resto.clear(); fim = false;
                if toca {
                    let t = s.agora() + dv;
                    l.ir(t);
                    // descarta o que vem antes do ponto
                    while let Some((q, v)) = l.proximo() { let n = (((s.agora() + dv - q) * l.taxa as f64).max(0.0) as usize * l.can).min(v.len()); resto = v[n..].to_vec(); if !resto.is_empty() { break; } }
                    c.Start()?;
                    anda = true;
                }
                continue;
            }
            if !toca { std::thread::sleep(Duration::from_millis(12)); continue; }
            let livre = cabe - c.GetCurrentPadding()?;
            if livre < cabe / 3 { std::thread::sleep(Duration::from_millis(8)); continue; }
            while resto.len() < livre as usize * l.can && !fim { match l.proximo() { Some((_, v)) => resto.extend(v), None => fim = true } }
            let n = (resto.len() / l.can).min(livre as usize);
            if n == 0 { std::thread::sleep(Duration::from_millis(10)); continue; }
            let d = r.GetBuffer(n as u32)? as *mut f32;
            let v = f32::from_bits(s.vol.load(Relaxed));
            for (k, x) in resto.drain(..n * l.can).enumerate() { *d.add(k) = x * v; }
            r.ReleaseBuffer(n as u32, 0)?;
        }
        let _ = c.Stop();
        Ok(())
    }
}
