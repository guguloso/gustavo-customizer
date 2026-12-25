//! Gravador de tela: MP4 (H.264 + AAC) com o que o Windows ja traz, usando a placa de video quando da.
use crate::captura;
use crate::clipe::Imagem;
use crate::som::agora;
use crate::{ic, regras, ui::*};
use serde_json::Value;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use windows::core::{w, Interface, HSTRING};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Direct3D::*, Direct3D11::*, Dxgi::{Common::*, *}, Gdi::*};
use windows::Win32::Media::{Audio::*, MediaFoundation::*};
use windows::Win32::System::{Com::*, LibraryLoader::GetModuleHandleW, Threading::*};
use windows::Win32::UI::{HiDpi::*, WindowsAndMessaging::*};

static VIVO: AtomicBool = AtomicBool::new(true);
static PAUSA: AtomicBool = AtomicBool::new(false);
static QUADROS: AtomicU64 = AtomicU64::new(0);
/// Tempo de gravacao, sem as pausas: (ja contado, inicio do trecho).
static TEMPO: Mutex<(f64, Option<f64>)> = Mutex::new((0.0, None));
fn tempo() -> f64 { let t = TEMPO.lock().unwrap(); t.0 + t.1.map_or(0.0, |i| agora() - i) }
fn pausar(p: bool) { let mut t = TEMPO.lock().unwrap(); let q = agora(); if p { if let Some(i) = t.1.take() { t.0 += q - i; } } else if t.1.is_none() { t.1 = Some(q); } PAUSA.store(p, Relaxed); }

/// O atalho de gravar tambem para uma gravacao aberta.
pub static PAUSADA: &str = "gravando_pausa";
pub fn pausar_aberta() { unsafe { if let Ok(h) = FindWindowW(w!("VisualCleanGrava"), None) { if !h.is_invalid() { let _ = PostMessageW(Some(h), WM_APP + 2, WPARAM(0), LPARAM(0)); } } } }
pub fn parar_aberta() -> bool { unsafe { FindWindowW(w!("VisualCleanGrava"), None).is_ok_and(|h| !h.is_invalid() && PostMessageW(Some(h), WM_APP + 1, WPARAM(0), LPARAM(0)).is_ok()) } }
pub fn tela() {
    if parar_aberta() { return; }
    unsafe { let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
    let q = crate::aparelhos::tela(regras::ler()["dev_tela"].as_str().unwrap_or("")).unwrap_or_else(captura::monitor_do_rato);
    gravar([q.left, q.top, q.right - q.left, q.bottom - q.top]);
}

// imagem ---------------------------------------------------------------
/// Copia direta da placa de video (Desktop Duplication).
struct Dup { d: ID3D11Device, c: ID3D11DeviceContext, o: IDXGIOutput1, s: Option<IDXGIOutputDuplication>, t: ID3D11Texture2D, q: RECT, tem: bool }
impl Dup {
    fn novo(x: i32, y: i32, w: i32, h: i32) -> windows::core::Result<Dup> {
        unsafe {
            let f: IDXGIFactory1 = CreateDXGIFactory1()?;
            for a in 0.. {
                let ad = f.EnumAdapters1(a)?;
                for i in 0.. {
                    let Ok(o) = ad.EnumOutputs(i) else { break };
                    let k = o.GetDesc()?;
                    let q = k.DesktopCoordinates;
                    if !(x >= q.left && y >= q.top && x + w <= q.right && y + h <= q.bottom) { continue; }
                    if !matches!(k.Rotation, DXGI_MODE_ROTATION_IDENTITY | DXGI_MODE_ROTATION_UNSPECIFIED) { return Err(E_FAIL.into()); }
                    let (mut d, mut c) = (None, None);
                    D3D11CreateDevice(&ad, D3D_DRIVER_TYPE_UNKNOWN, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c))?;
                    let (d, c) = (d.unwrap(), c.unwrap());
                    let mut t = None;
                    d.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: w as u32, Height: h as u32, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, MiscFlags: 0 }, None, Some(&mut t))?;
                    let o: IDXGIOutput1 = o.cast()?;
                    let s = o.DuplicateOutput(&d)?;
                    return Ok(Dup { d, c, o, s: Some(s), t: t.unwrap(), q: RECT { left: x - q.left, top: y - q.top, right: x - q.left + w, bottom: y - q.top + h }, tem: false });
                }
            }
            Err(E_FAIL.into())
        }
    }
    /// Atualiza `i` se a tela mudou. Falso: ainda nao ha nenhum quadro.
    fn pegar(&mut self, i: &Imagem) -> bool {
        unsafe {
            if self.s.is_none() { self.s = self.o.DuplicateOutput(&self.d).ok(); } // troca de resolucao, UAC, jogo em tela cheia
            let Some(s) = &self.s else { return self.tem };
            let (mut inf, mut res) = (DXGI_OUTDUPL_FRAME_INFO::default(), None);
            match s.AcquireNextFrame(if self.tem { 0 } else { 200 }, &mut inf, &mut res) {
                Ok(()) => {
                    let ok = (|| -> windows::core::Result<()> {
                        let tx: ID3D11Texture2D = res.as_ref().ok_or(E_FAIL)?.cast()?;
                        let q = &self.q;
                        self.c.CopySubresourceRegion(&self.t, 0, 0, 0, 0, &tx, 0, Some(&D3D11_BOX { left: q.left as u32, top: q.top as u32, front: 0, right: q.right as u32, bottom: q.bottom as u32, back: 1 }));
                        let mut m = D3D11_MAPPED_SUBRESOURCE::default();
                        self.c.Map(&self.t, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
                        let l = i.w as usize * 4;
                        for y in 0..i.h as usize { std::ptr::copy_nonoverlapping((m.pData as *const u8).add(y * m.RowPitch as usize), i.px.add(y * l), l); }
                        self.c.Unmap(&self.t, 0);
                        Ok(())
                    })().is_ok();
                    let _ = s.ReleaseFrame();
                    self.tem |= ok;
                }
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => {}
                Err(_) => self.s = None,
            }
            self.tem
        }
    }
}
struct Camera { dup: Option<Dup>, limpa: Imagem, pronta: Imagem, x: i32, y: i32, cursor: bool }
impl Camera {
    fn nova([x, y, w, h]: [i32; 4], cursor: bool) -> Camera {
        let (mut limpa, mut pronta) = (Imagem::nova(), Imagem::nova());
        limpa.medir(w, h);
        pronta.medir(w, h);
        Camera { dup: Dup::novo(x, y, w, h).ok(), limpa, pronta, x, y, cursor }
    }
    /// Um quadro em BGRA, com o cursor.
    fn quadro(&mut self) -> &[u8] {
        let (w, h) = (self.pronta.w, self.pronta.h);
        unsafe {
            let foi = self.dup.as_mut().is_some_and(|d| d.pegar(&self.limpa));
            if foi { std::ptr::copy_nonoverlapping(self.limpa.px, self.pronta.px, (w * h * 4) as usize); } else {
                let d = GetDC(None);
                let _ = BitBlt(self.pronta.dc, 0, 0, w, h, Some(d), self.x, self.y, SRCCOPY);
                ReleaseDC(None, d);
            }
            if self.cursor {
                let mut c = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
                if GetCursorInfo(&mut c).is_ok() && c.flags == CURSOR_SHOWING {
                    let mut i = ICONINFO::default();
                    if GetIconInfo(c.hCursor.into(), &mut i).is_ok() {
                        let _ = DrawIconEx(self.pronta.dc, c.ptScreenPos.x - self.x - i.xHotspot as i32, c.ptScreenPos.y - self.y - i.yHotspot as i32, c.hCursor.into(), 0, 0, 0, None, DI_NORMAL);
                        let _ = DeleteObject(i.hbmMask.into());
                        if !i.hbmColor.is_invalid() { let _ = DeleteObject(i.hbmColor.into()); }
                    }
                }
            }
            let _ = GdiFlush();
            std::slice::from_raw_parts(self.pronta.px, (w * h * 4) as usize)
        }
    }
}
/// BGRA para NV12 (BT.709, faixa limitada). w e h pares.
pub fn para_nv12(p: &[u8], w: usize, h: usize, o: &mut [u8]) {
    let (ly, uv) = o.split_at_mut(w * h);
    for (l, d) in p.chunks_exact(w * 4).zip(ly.chunks_exact_mut(w)) {
        for (p, d) in l.chunks_exact(4).zip(d) { *d = ((47 * p[2] as u32 + 157 * p[1] as u32 + 16 * p[0] as u32 + 4224) >> 8) as u8; }
    }
    for (par, d) in p.chunks_exact(w * 8).zip(uv.chunks_exact_mut(w)) {
        let (a, b) = par.split_at(w * 4);
        for ((a, b), d) in a.chunks_exact(8).zip(b.chunks_exact(8)).zip(d.chunks_exact_mut(2)) {
            let s = |k: usize| a[k] as i32 + a[k + 4] as i32 + b[k] as i32 + b[k + 4] as i32;
            let (bl, g, r) = (s(0), s(1), s(2));
            d[0] = ((-26 * r - 86 * g + 112 * bl + 131584) >> 10).clamp(0, 255) as u8;
            d[1] = ((112 * r - 102 * g - 10 * bl + 131584) >> 10).clamp(0, 255) as u8;
        }
    }
}

// som ------------------------------------------------------------------
/// Uma entrada de som (o que toca no PC, ou o microfone), em 48 kHz estereo.
fn ouvir(mic: bool, fila: Arc<Mutex<Vec<f32>>>) {
    std::thread::spawn(move || {
        let f = || -> windows::core::Result<()> { unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let c: IAudioClient = crate::aparelhos::abrir(&en, mic)?.Activate(CLSCTX_ALL, None)?;
            let pf = c.GetMixFormat()?;
            let fm = std::ptr::read_unaligned(pf);
            let (can, taxa, bits) = (fm.nChannels as usize, fm.nSamplesPerSec as f64, fm.wBitsPerSample);
            c.Initialize(AUDCLNT_SHAREMODE_SHARED, if mic { 0 } else { AUDCLNT_STREAMFLAGS_LOOPBACK }, 5_000_000, 0, pf, None)?;
            CoTaskMemFree(Some(pf as *const _));
            let g: IAudioCaptureClient = c.GetService()?;
            c.Start()?;
            let (passo, mut fase, mut ant) = (taxa / 48000.0, 0f64, [0f32; 2]);
            while VIVO.load(Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(10));
                while g.GetNextPacketSize()? > 0 {
                    let (mut p, mut n, mut fl) = (std::ptr::null_mut(), 0u32, 0u32);
                    g.GetBuffer(&mut p, &mut n, &mut fl, None, None)?;
                    let mudo = fl & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
                    let um = |i: usize, k: usize| -> f32 { let j = i * can + k.min(can - 1); if mudo { 0.0 } else if bits == 32 { (p as *const f32).add(j).read_unaligned() } else if bits == 16 { (p as *const i16).add(j).read_unaligned() as f32 / 32768.0 } else { 0.0 } };
                    let mut o = Vec::with_capacity(n as usize * 2);
                    for i in 0..n as usize {
                        let a = [um(i, 0), um(i, 1)];
                        while fase < 1.0 { for k in 0..2 { o.push(ant[k] + (a[k] - ant[k]) * fase as f32); } fase += passo; }
                        fase -= 1.0;
                        ant = a;
                    }
                    g.ReleaseBuffer(n)?;
                    if !PAUSA.load(Relaxed) { fila.lock().unwrap().extend(o); }
                }
            }
            c.Stop()
        } };
        let _ = f();
    });
}

// arquivo --------------------------------------------------------------
pub struct Saida { pub w: IMFSinkWriter, pub v: u32, pub a: Option<u32> }
unsafe impl Send for Saida {}
impl Saida {
    pub fn nova(p: &Path, w: u32, h: u32, fps: u32, taxa: u32, som: bool, placa: bool) -> windows::core::Result<Saida> {
        unsafe {
            MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
            let mut at = None;
            MFCreateAttributes(&mut at, 3)?;
            let at = at.unwrap();
            at.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, placa as u32)?;
            at.SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING, 1)?;
            at.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4)?;
            let s = MFCreateSinkWriterFromURL(&HSTRING::from(p.as_os_str()), None, &at)?;
            let par = |a: u32, b: u32| (a as u64) << 32 | b as u64;
            let t = MFCreateMediaType()?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)?;
            t.SetUINT32(&MF_MT_AVG_BITRATE, taxa)?;
            t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            t.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)?;
            let base = |t: &IMFMediaType| -> windows::core::Result<()> { t.SetUINT64(&MF_MT_FRAME_SIZE, par(w, h))?; t.SetUINT64(&MF_MT_FRAME_RATE, par(fps, 1))?; t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, par(1, 1))?; t.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?; t.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?; t.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)?; t.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32) };
            base(&t)?;
            let v = s.AddStream(&t)?;
            let e = MFCreateMediaType()?;
            e.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            e.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;
            e.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            e.SetUINT32(&MF_MT_DEFAULT_STRIDE, w)?;
            base(&e)?;
            s.SetInputMediaType(v, &e, None)?;
            let a = if som {
                let som = |sub: &windows::core::GUID| -> windows::core::Result<IMFMediaType> { let t = MFCreateMediaType()?; t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?; t.SetGUID(&MF_MT_SUBTYPE, sub)?; t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, 48000)?; t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?; t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?; Ok(t) };
                let t = som(&MFAudioFormat_AAC)?;
                t.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 24000)?;
                let a = s.AddStream(&t)?;
                let e = som(&MFAudioFormat_PCM)?;
                e.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
                e.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 192000)?;
                s.SetInputMediaType(a, &e, None)?;
                Some(a)
            } else { None };
            s.BeginWriting()?;
            Ok(Saida { w: s, v, a })
        }
    }
    pub fn por(&self, i: u32, t: f64, d: f64, n: usize, f: impl FnOnce(&mut [u8])) -> windows::core::Result<()> {
        unsafe {
            let b = MFCreateMemoryBuffer(n as u32)?;
            let mut p = std::ptr::null_mut();
            b.Lock(&mut p, None, None)?;
            f(std::slice::from_raw_parts_mut(p, n));
            b.Unlock()?;
            b.SetCurrentLength(n as u32)?;
            let s = MFCreateSample()?;
            s.AddBuffer(&b)?;
            s.SetSampleTime((t * 1e7).round() as i64)?;
            s.SetSampleDuration((d * 1e7).round() as i64)?;
            self.w.WriteSample(i, &s)
        }
    }
}

/// Le os ajustes, grava ate mandarem parar e devolve o arquivo (ou "erro:...").
fn trabalhar(q: [i32; 4], cf: Value) -> String {
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL); }
    let q = [q[0], q[1], (q[2] & !1).max(64), (q[3] & !1).max(64)]; // o H.264 so aceita medidas pares
    crate::aparelhos::usar(&cf);
    let fps = regras::n(&cf, "video_fps", 60).clamp(10, 120) as u32;
    let qual = match cf["video_qualidade"].as_str() { Some("leve") => 0.045, Some("maxima") => 0.16, _ => 0.15 };
    let taxa = match regras::n(&cf, "video_mbps", 0) { m if m > 0 => m as u32 * 1_000_000, _ => (q[2] as f64 * q[3] as f64 * fps as f64 * qual).clamp(1.5e6, 80e6) as u32 };
    let (pc, mic) = (cf["video_som"] != false, cf["video_mic"] == true);
    let bruto = std::env::args().any(|a| a == "--bruto"); // teste: sem codificador
    let arq = captura::nome_novo(&captura::pasta(&cf, true), "Video", if bruto { "y4m" } else { "mp4" });
    let mut cru = if bruto { let mut f = std::io::BufWriter::new(std::fs::File::create(&arq).unwrap()); use std::io::Write; let _ = write!(f, "YUV4MPEG2 W{} H{} F{fps}:1 Ip A1:1 C420jpeg\n", q[2], q[3]); Some(f) } else { None };
    let mut arq = arq;
    if !bruto { // primeiro pela placa de video, sem passar a imagem pela memoria
        use crate::clipador as cp;
        let alt = regras::n(&cf, "video_alt", 0).clamp(0, 4320) as u32;
        let (a, l) = if alt == 0 || alt >= q[3] as u32 { (q[3] as f64, q[2] as f64) } else { (alt as f64, q[2] as f64 * alt as f64 / q[3] as f64) };
        let aj = cp::Aj { seg: 0.0, alt, fps, mbps: match regras::n(&cf, "video_mbps", 0) { m if m > 0 => (m as u32).min(150), _ => ((a * l * fps as f64 * qual * 1.15 / 1e6).round() as u32).clamp(3, 120) }, som: pc, mic, vol: regras::n(&cf, "video_vol_pc", 100) as f32 / 100.0, vol_mic: regras::n(&cf, "video_vol_mic", 100) as f32 / 100.0, cursor: cf["video_cursor"] != false, jogos: false, tela: String::new() };
        let vivo = Arc::new(AtomicBool::new(true));
        let v = vivo.clone();
        std::thread::spawn(move || { while VIVO.load(Relaxed) && v.load(Relaxed) { std::thread::sleep(std::time::Duration::from_millis(15)); } v.store(false, Relaxed); });
        pausar(false);
        let r = cp::gravar_em(&arq, q, &aj, &|| (!PAUSA.load(Relaxed)).then(tempo), &vivo);
        vivo.store(false, Relaxed);
        match r {
            Ok(()) => { VIVO.store(false, Relaxed); return arq.to_string_lossy().into(); }
            Err(e) => { cp::anotar(&format!("gravador pela placa: {e}")); if !VIVO.load(Relaxed) || arq.exists() { VIVO.store(false, Relaxed); return if arq.exists() { arq.to_string_lossy().into() } else { format!("erro:{e}") }; } *TEMPO.lock().unwrap() = (0.0, None); }
        }
    }
    let mut s = None;
    if !bruto {
        // placa de video primeiro; se ela nao aceitar o tamanho, o processador; por ultimo, sem som
        let mut primeiro = None;
        for (som, placa) in [(pc || mic, true), (pc || mic, false), (false, false)] {
            match Saida::nova(&arq, q[2] as u32, q[3] as u32, fps, taxa, som, placa) {
                Ok(x) => { s = Some(Arc::new(x)); break; }
                Err(e) => { primeiro.get_or_insert(e); let _ = std::fs::remove_file(&arq); arq = captura::nome_novo(&captura::pasta(&cf, true), &format!("Video {}", if placa { "B" } else { "C" }), "mp4"); }
            }
        }
        if s.is_none() { let e = primeiro.unwrap(); return format!("erro:{}", if e.code() == MF_E_TOPO_CODEC_NOT_FOUND || e.code() == MF_E_INVALIDMEDIATYPE { "este Windows não tem o codificador de vídeo".into() } else { e.message() }); }
    }
    let (f1, f2) = (Arc::new(Mutex::new(vec![])), Arc::new(Mutex::new(vec![])));
    let com_som = s.as_ref().is_some_and(|s| s.a.is_some());
    if com_som { if pc { ouvir(false, f1.clone()); } if mic { ouvir(true, f2.clone()); } }
    let mut cam = Camera::nova(q, cf["video_cursor"] != false);
    pausar(false);
    let (w, h) = (q[2] as usize, q[3] as usize);
    let (d, mut n, mut som_t) = (1.0 / fps as f64, 0u64, 0usize);
    let mut erro = None;
    let (gp, gm) = (regras::n(&cf, "video_vol_pc", 100) as f32 / 100.0, regras::n(&cf, "video_vol_mic", 100) as f32 / 100.0);
    let mut escrever_som = |s: &Saida, t: f64, fim: bool| -> windows::core::Result<()> {
        let Some(i) = s.a else { return Ok(()) };
        // o PC em silencio nao manda nada: completa com silencio ate o relogio do video, com folga de 0,25 s
        let ate = ((t - if fim { 0.0 } else { 0.25 }).max(0.0) * 48000.0) as usize;
        if ate < som_t + 480 && !fim || ate <= som_t { return Ok(()); }
        let falta = ate - som_t;
        let tirar = |f: &Mutex<Vec<f32>>| -> Vec<f32> { let mut f = f.lock().unwrap(); let sobra = f.len().saturating_sub((falta + 14400) * 2); if sobra > 0 { let s = sobra & !1; f.drain(..s); } let k = f.len().min(falta * 2); f.drain(..k).collect() };
        let (a, b) = (tirar(&f1), tirar(&f2));
        s.por(i, som_t as f64 / 48000.0, falta as f64 / 48000.0, falta * 4, |o| for k in 0..falta * 2 { let v = a.get(k).unwrap_or(&0.0) * gp + b.get(k).unwrap_or(&0.0) * gm; o[k * 2..k * 2 + 2].copy_from_slice(&((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()); })?;
        som_t = ate;
        Ok(())
    };
    while VIVO.load(Relaxed) {
        if PAUSA.load(Relaxed) { std::thread::sleep(std::time::Duration::from_millis(30)); continue; }
        let t = tempo();
        let alvo = n as f64 * d;
        if t < alvo { std::thread::sleep(std::time::Duration::from_secs_f64((alvo - t).min(0.02))); continue; }
        if t > alvo + 4.0 * d { n = (t / d) as u64; } // ficou para tras: pula quadros, mas o tempo continua certo
        let p = cam.quadro();
        let r = if let Some(s) = &s { s.por(s.v, n as f64 * d, d, w * h * 3 / 2, |o| para_nv12(p, w, h, o)).and_then(|_| escrever_som(s, tempo(), false)) } else {
            use std::io::Write;
            let mut o = vec![0u8; w * h * 3 / 2];
            para_nv12(p, w, h, &mut o);
            let f = cru.as_mut().unwrap();
            let _ = f.write_all(b"FRAME\n"); let _ = f.write_all(&o[..w * h]);
            for k in 0..2 { let _ = f.write_all(&o[w * h..].iter().skip(k).step_by(2).copied().collect::<Vec<_>>()); }
            Ok(())
        };
        if let Err(e) = r { erro = Some(e.message()); break; }
        n += 1;
        QUADROS.fetch_add(1, Relaxed);
    }
    VIVO.store(false, Relaxed);
    if let Some(s) = &s {
        let _ = escrever_som(s, tempo(), true);
        if let Err(e) = unsafe { s.w.Finalize() } { erro = Some(e.message()); }
    }
    match erro { Some(e) => format!("erro:{e}"), None => arq.to_string_lossy().into() }
}

// controle na tela -----------------------------------------------------
struct Pil { ui: Ui, im: Imagem, e: f32, x: i32, y: i32, conta: f64, arr: Option<(i32, i32, i32, i32)>, feito: Arc<Mutex<Option<String>>>, q: [i32; 4], cf: Value, borda: HWND, comecou: bool, dito: u64, pilula: bool }
static mut P: Option<Pil> = None;
#[allow(static_mut_refs)]
fn pl() -> Option<&'static mut Pil> { unsafe { P.as_mut() } }

pub fn gravar(q: [i32; 4]) {
    unsafe {
        let _m = CreateMutexW(None, false, w!("VisualClean_grava"));
        if GetLastError() == ERROR_ALREADY_EXISTS { return; }
        let cf = regras::ler();
        let inst = GetModuleHandleW(None).unwrap();
        for (n, p) in [(w!("VisualCleanGrava"), proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT), (w!("VisualCleanBorda"), proc_nada)] { RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(p), hInstance: inst.into(), lpszClassName: n, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() }); }
        let mon = { let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() }; let _ = GetMonitorInfoW(MonitorFromPoint(POINT { x: q[0] + q[2] / 2, y: q[1] + q[3] / 2 }, MONITOR_DEFAULTTONEAREST), &mut m); m.rcMonitor };
        let cheia = q[2] >= mon.right - mon.left && q[3] >= mon.bottom - mon.top;
        let Ok(h) = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("VisualCleanGrava"), w!("Gravador"), WS_POPUP, mon.left, mon.top, 10, 10, None, None, Some(inst.into()), None) else { return };
        let _ = SetWindowDisplayAffinity(h, WDA_EXCLUDEFROMCAPTURE); // o controle nao aparece no video
        let e = GetDpiForWindow(h).max(96) as f32 / 96.0;
        let mut borda = HWND::default();
        if !cheia { // moldura em volta da area, por fora do que e gravado
            if let Ok(b) = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT, w!("VisualCleanBorda"), w!(""), WS_POPUP, 0, 0, 10, 10, None, None, Some(inst.into()), None) {
                let g = 3i32;
                let mut i = Imagem::nova();
                i.medir(q[2] + 2 * g, q[3] + 2 * g);
                let px = std::slice::from_raw_parts_mut(i.px as *mut u32, (i.w * i.h) as usize);
                px.fill(0);
                for y in 0..i.h { for x in 0..i.w { if x < g || y < g || x >= i.w - g || y >= i.h - g { px[(y * i.w + x) as usize] = 0xffff3b30; } else if (g + 1..=q[2]).contains(&x) && y > g && y < q[3] { break; } } for x in i.w - g..i.w { px[(y * i.w + x) as usize] = 0xffff3b30; } }
                let _ = UpdateLayeredWindow(b, None, Some(&POINT { x: q[0] - g, y: q[1] - g }), Some(&SIZE { cx: i.w, cy: i.h }), Some(i.dc), Some(&POINT::default()), COLORREF(0), Some(&BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 1 }), ULW_ALPHA);
                let _ = SetWindowDisplayAffinity(b, WDA_EXCLUDEFROMCAPTURE);
                let _ = ShowWindow(b, SW_SHOWNOACTIVATE);
                borda = b;
            }
        }
        let Ok(ui) = Ui::novo() else { return };
        let mut im = Imagem::nova();
        im.medir((232.0 * e) as i32, (64.0 * e) as i32);
        let (x, y) = (mon.left + (mon.right - mon.left - im.w) / 2, mon.bottom - im.h - (96.0 * e) as i32);
        let conta = regras::n(&cf, "video_conta", 3).clamp(0, 10) as f64;
        P = Some(Pil { ui, im, e, x, y, conta: agora() + conta, arr: None, feito: Arc::new(Mutex::new(None)), q, pilula: cf["video_pilula"] == true, cf, borda, comecou: false, dito: u64::MAX });
        pl().unwrap().tique(h);
        if conta > 0.0 || pl().unwrap().pilula { let _ = ShowWindow(h, SW_SHOWNOACTIVATE); }
        SetTimer(Some(h), 1, 100, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { DispatchMessageW(&m); }
        let s = pl().unwrap().feito.lock().unwrap().clone();
        P = None;
        if let Some(s) = s { captura::avisar(s, None); }
    }
}
impl Pil {
    fn tique(&mut self, h: HWND) {
        if !self.comecou && agora() >= self.conta {
            self.comecou = true;
            if !self.pilula { // nada na tela enquanto grava: o tempo e o parar ficam no painel de captura
                unsafe { let _ = ShowWindow(h, SW_HIDE); }
                let t = |k: &str| crate::fundo::nome(crate::fundo::tecla(&self.cf, k));
                if self.cf["print_aviso"] != false { crate::fundo::eu(&["--clipe-aviso", "grava", &format!("Gravando\n{} para ver o tempo ou parar", t("faz:painel"))]); }
            }
            let (f, q, c) = (self.feito.clone(), self.q, self.cf.clone());
            let hh = h.0 as isize;
            std::thread::spawn(move || { let s = trabalhar(q, c); *f.lock().unwrap() = Some(s); unsafe { let _ = PostMessageW(Some(HWND(hh as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0)); } });
        }
        if self.comecou && !self.pilula { let t = tempo() as u64; if t != self.dito { self.dito = t; let _ = std::fs::write(crate::ajustes::dados().join("gravando.txt"), t.to_string()); } return; }
        let e = self.e;
        let u = &mut self.ui;
        if u.comecar_em(self.im.dc, self.im.w, self.im.h, e * 96.0).is_err() { return; }
        let (w, a) = (self.im.w as f32 / e, self.im.h as f32 / e);
        let q = r(8.0, 8.0, w - 16.0, a - 16.0);
        for k in 0..5 { u.ret(q.dentro(-(k as f32)), 24.0 + k as f32, Cor(1, 0.06)); }
        u.ret(q, 24.0, Cor(0x1b1c1f, 0.98));
        u.borda(q, 24.0, Cor(0xfffffe, 0.12), 1.0);
        let p = PAUSA.load(Relaxed);
        let mut agir = 0;
        if !self.comecou {
            let f = (self.conta - agora()).ceil().max(0.0);
            u.bola(q.x + 24.0, q.y + 24.0, 13.0, Cor(0xff3b30, 1.0));
            u.txt(r(q.x + 10.0, q.y + 10.0, 28.0, 28.0), &format!("{f:.0}"), 14.0, 700, Cor(0xfffffe, 1.0), Al::C);
            u.txt(r(q.x + 48.0, q.y, 110.0, 48.0), "Vai gravar...", 13.0, 600, Cor(0xfffffe, 0.95), Al::E);
        } else {
            let pulso = if p { 0.35 } else { 0.65 + 0.35 * (agora() * 3.0).sin() as f32 };
            u.bola(q.x + 24.0, q.y + 24.0, 6.0, Cor(0xff3b30, pulso));
            let t = tempo() as u64;
            if t != self.dito { self.dito = t; let _ = std::fs::write(crate::ajustes::dados().join("gravando.txt"), t.to_string()); }
            u.txt(r(q.x + 42.0, q.y, 80.0, 48.0), &if t >= 3600 { format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60) } else { format!("{:02}:{:02}", t / 60, t % 60) }, 16.0, 600, Cor(0xfffffe, if p { 0.55 } else { 1.0 }), Al::E);
            let b = r(q.x + q.w - 88.0, q.y + 6.0, 36.0, 36.0);
            let (s, c) = u.area(b);
            if s { u.ret(b, 18.0, Cor(0xfffffe, 0.12)); }
            u.ico(b.x + 18.0, b.y + 18.0, 17.0, if p { ic::PLAY } else { ic::PAUSE }, Cor(0xfffffe, 0.95));
            if c { agir = 1; }
        }
        let b = r(q.x + q.w - 46.0, q.y + 6.0, 36.0, 36.0);
        let (s, c) = u.area(b);
        u.ret(b, 18.0, Cor(0xff3b30, if s { 1.0 } else { 0.9 }));
        u.ico(b.x + 18.0, b.y + 18.0, 15.0, if self.comecou { ic::PARAR } else { ic::FECHAR }, Cor(0xfffffe, 1.0));
        if c { agir = 2; }
        u.acabar();
        unsafe {
            let _ = GdiFlush();
            let _ = UpdateLayeredWindow(h, None, Some(&POINT { x: self.x, y: self.y }), Some(&SIZE { cx: self.im.w, cy: self.im.h }), Some(self.im.dc), Some(&POINT::default()), COLORREF(0), Some(&BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 1 }), ULW_ALPHA);
        }
        match agir { 1 => pausar(!p), 2 => self.parar(h), _ => {} }
    }
    fn parar(&mut self, h: HWND) { if self.comecou { VIVO.store(false, Relaxed); } else { unsafe { let _ = DestroyWindow(h); } } }
}
unsafe extern "system" fn proc_nada(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT { DefWindowProcW(h, m, wp, lp) }
unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let Some(j) = pl() else { return DefWindowProcW(h, m, wp, lp) };
    let pt = ((lp.0 & 0xffff) as i16 as f32 / j.e, (lp.0 >> 16 & 0xffff) as i16 as f32 / j.e);
    let mut p = POINT::default();
    match m {
        WM_TIMER => j.tique(h),
        WM_MOUSEMOVE => { j.ui.mouse = pt; if let Some((cx, cy, x, y)) = j.arr { let _ = GetCursorPos(&mut p); j.x = x + p.x - cx; j.y = y + p.y - cy; } j.tique(h); }
        WM_LBUTTONDOWN => { j.ui.mouse = pt; j.ui.baixo = true; if !j.ui.mao { let _ = GetCursorPos(&mut p); j.arr = Some((p.x, p.y, j.x, j.y)); } windows::Win32::UI::Input::KeyboardAndMouse::SetCapture(h); }
        WM_LBUTTONUP => { let _ = windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture(); j.ui.baixo = false; if j.arr.take().is_none() { j.ui.clique = true; } j.tique(h); }
        x if x == WM_APP + 1 => j.parar(h),
        x if x == WM_APP + 2 => { if j.comecou { let v = !PAUSA.load(Relaxed); pausar(v); let p = crate::ajustes::dados().join(PAUSADA); if v { let _ = std::fs::write(p, ""); } else { let _ = std::fs::remove_file(p); } } }
        WM_CLOSE => { let _ = DestroyWindow(h); }
        WM_DESTROY => { let _ = std::fs::remove_file(crate::ajustes::dados().join(PAUSADA)); if !j.borda.is_invalid() { let _ = DestroyWindow(j.borda); } PostQuitMessage(0); }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    LRESULT(0)
}
