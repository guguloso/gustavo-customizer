//! Le qualquer video que o Windows saiba abrir e entrega quadros prontos no tamanho da janela.
use std::cell::Cell;
use std::path::Path;
use windows::core::{Interface, GUID, HSTRING};
use windows::Win32::Media::MediaFoundation::*;

pub struct Leitor { r: IMFSourceReader, pub w: usize, pub h: usize, cod: Cell<(usize, usize)>, pub dur: f64, hd: bool }
pub struct Quadro { pub w: usize, pub h: usize, pub px: Vec<u8> }
const VID: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;

fn medida(t: &IMFMediaType) -> windows::core::Result<(usize, usize)> { let s = unsafe { t.GetUINT64(&MF_MT_FRAME_SIZE)? }; Ok(((s >> 32) as usize, (s & 0xffffffff) as usize)) }

impl Leitor {
    pub fn novo(p: &Path) -> windows::core::Result<Leitor> {
        unsafe {
            MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET)?;
            let r = MFCreateSourceReaderFromURL(&HSTRING::from(p.as_os_str()), None)?;
            let _ = r.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false);
            r.SetStreamSelection(VID, true)?;
            let nat = medida(&r.GetNativeMediaType(VID, 0)?)?;
            let t = MFCreateMediaType()?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;
            r.SetCurrentMediaType(VID, None, &t)?;
            let cod = medida(&r.GetCurrentMediaType(VID)?)?;
            let d = r.GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION)?;
            Ok(Leitor { r, w: nat.0.min(cod.0), h: nat.1.min(cod.1), cod: Cell::new(cod), dur: u64::try_from(&d).unwrap_or(0) as f64 / 1e7, hd: nat.1 >= 720 })
        }
    }
    pub fn ir(&self, t: f64) { unsafe { let _ = self.r.SetCurrentPosition(&GUID::zeroed(), &windows::Win32::System::Com::StructuredStorage::PROPVARIANT::from((t.max(0.0) * 1e7) as i64)); } }
    /// None quando acabou.
    pub fn proximo(&self) -> Option<(f64, IMFSample)> {
        for _ in 0..50 {
            let (mut fl, mut ts, mut s) = (0u32, 0i64, None);
            unsafe { self.r.ReadSample(VID, 0, None, Some(&mut fl), Some(&mut ts), Some(&mut s)) }.ok()?;
            if fl & 0x20 != 0 { if let Ok(m) = unsafe { self.r.GetCurrentMediaType(VID) }.and_then(|t| medida(&t)) { self.cod.set(m); } }
            if let Some(s) = s { return Some((ts as f64 / 1e7, s)); }
            if fl & 3 != 0 { return None; }
        }
        None
    }
    /// Quadro em BGRA cobrindo w x h (corta o que sobra).
    pub fn quadro(&self, s: &IMFSample, w: usize, h: usize) -> Option<Quadro> {
        let (cw, ch) = self.cod.get();
        unsafe {
            let b = if s.GetBufferCount().unwrap_or(1) == 1 { s.GetBufferByIndex(0) } else { s.ConvertToContiguousBuffer() }.ok()?;
            let mut p = std::ptr::null_mut();
            let px = if let Ok(d) = b.cast::<IMF2DBuffer>() {
                let mut st = 0i32;
                d.Lock2D(&mut p, &mut st).ok()?;
                let v = nv12(p, st as usize, ch, self.w, self.h, w, h, self.hd);
                let _ = d.Unlock2D();
                v
            } else {
                let mut n = 0u32;
                b.Lock(&mut p, None, Some(&mut n)).ok()?;
                let v = if n as usize >= cw * ch * 3 / 2 { nv12(p, cw, ch, self.w, self.h, w, h, self.hd) } else { vec![0; w * h * 4] };
                let _ = b.Unlock();
                v
            };
            Some(Quadro { w, h, px })
        }
    }
}

/// NV12 para BGRA ja reduzindo por media (sem serrilhar) ou esticando.
#[allow(clippy::too_many_arguments)]
unsafe fn nv12(p: *const u8, st: usize, hc: usize, sw: usize, sh: usize, w: usize, h: usize, hd: bool) -> Vec<u8> {
    let uv = p.add(st * hc);
    let mut o = vec![255u8; w * h * 4];
    let e = (sw as f32 / w as f32).min(sh as f32 / h as f32); // pontos do video por ponto da tela
    let (ox, oy) = ((sw as f32 - w as f32 * e) / 2.0, (sh as f32 - h as f32 * e) / 2.0);
    let n = (e.round() as usize).max(1);
    let xs: Vec<usize> = (0..w).map(|x| ((ox + x as f32 * e) as usize).min(sw - n)).collect();
    let (rv, gu, gv, bu) = if hd { (459i32, 55, 136, 541) } else { (409, 100, 208, 516) };
    let suave = e < 0.98;
    let mut ly = vec![0u32; w];
    for y in 0..h {
        let y0 = ((oy + y as f32 * e) as usize).min(sh - n);
        if n > 1 {
            ly.fill(0);
            for k in 0..n { let l = std::slice::from_raw_parts(p.add((y0 + k) * st), sw); for (s, x) in ly.iter_mut().zip(&xs) { let mut a = 0u32; for v in &l[*x..*x + n] { a += *v as u32; } *s += a; } }
            let q = (n * n) as u32;
            for s in ly.iter_mut() { *s /= q; }
        } else if suave { // tela maior que o video: mistura os vizinhos
            let fy = (oy + (y as f32 + 0.5) * e - 0.5).clamp(0.0, sh as f32 - 1.01);
            let (a, b, t) = (p.add(fy as usize * st), p.add((fy as usize + 1) * st), (fy.fract() * 256.0) as u32);
            for (x, s) in ly.iter_mut().enumerate() { let fx = (ox + (x as f32 + 0.5) * e - 0.5).clamp(0.0, sw as f32 - 1.01); let (i, u) = (fx as usize, (fx.fract() * 256.0) as u32); let g = |l: *const u8| *l.add(i) as u32 * (256 - u) + *l.add(i + 1) as u32 * u; *s = (g(a) * (256 - t) + g(b) * t) >> 16; }
        } else { let l = std::slice::from_raw_parts(p.add(y0 * st), sw); for (s, x) in ly.iter_mut().zip(&xs) { *s = l[*x] as u32; } }
        let c = std::slice::from_raw_parts(uv.add((y0 + n / 2).min(sh - 1) / 2 * st), st);
        for ((s, x), d) in ly.iter().zip(&xs).zip(o[y * w * 4..].chunks_exact_mut(4)) {
            let i = (x + n / 2) & !1;
            let i = i.min(sw - 2);
            let (l, u, v) = ((*s as i32 - 16) * 298 + 128, c[i] as i32 - 128, c[i + 1] as i32 - 128);
            d[0] = ((l + bu * u) >> 8).clamp(0, 255) as u8;
            d[1] = ((l - gu * u - gv * v) >> 8).clamp(0, 255) as u8;
            d[2] = ((l + rv * v) >> 8).clamp(0, 255) as u8;
        }
    }
    o
}
