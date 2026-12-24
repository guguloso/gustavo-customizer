//! Texto das cenas (relogio, data, frases) virando textura.
use crate::cena::{Figura, Gpu};
use crate::we::{Fm, Mip};
use windows::core::{w, Interface, PCWSTR};
use windows::Win32::Graphics::{Direct2D::Common::*, Direct2D::*, DirectWrite::*, Dxgi::Common::*, Imaging::*};
use windows::Win32::System::Com::*;

fn colecao(dw: &IDWriteFactory, b: &[u8]) -> Option<(IDWriteFontCollection, Vec<u16>)> {
    unsafe {
        let d5: IDWriteFactory5 = dw.cast().ok()?;
        let p = std::env::temp_dir().join(format!("gc-fonte-{:x}.ttf", b.iter().step_by(97).fold(b.len() as u64, |h, x| h.wrapping_mul(1099511628211) ^ *x as u64)));
        if !p.exists() { std::fs::write(&p, b).ok()?; }
        let l: Vec<u16> = p.to_string_lossy().encode_utf16().chain([0]).collect();
        let f = d5.CreateFontFileReference(PCWSTR(l.as_ptr()), None).ok()?;
        let s: IDWriteFontSetBuilder1 = d5.CreateFontSetBuilder().ok()?;
        s.AddFontFile(&f).ok()?;
        let c = d5.CreateFontCollectionFromFontSet(&s.CreateFontSet().ok()?).ok()?;
        let n = c.GetFontFamily(0).ok()?.GetFamilyNames().ok()?;
        let mut v = vec![0u16; n.GetStringLength(0).ok()? as usize + 1];
        n.GetString(0, &mut v).ok()?;
        Some((c.cast().ok()?, v))
    }
}
/// Desenha o texto em branco; a cor entra depois, na cena.
pub fn figura(g: &Gpu, s: &str, fonte: Option<&[u8]>, nome: &str, tam: f32, al: &str, larg: f32) -> Option<Figura> {
    unsafe {
        let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).ok()?;
        let (col, fam) = match fonte.and_then(|b| colecao(&dw, b)) { Some((c, n)) => (Some(c), n), None => { let n = if nome.is_empty() || nome.contains('/') { "Segoe UI" } else { nome }; (None, n.encode_utf16().chain([0]).collect()) } };
        let f = dw.CreateTextFormat(PCWSTR(fam.as_ptr()), col.as_ref(), DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, tam.clamp(4.0, 1200.0), w!("pt-br")).ok()?;
        let t: Vec<u16> = s.encode_utf16().collect();
        let l = dw.CreateTextLayout(&t, &f, if larg > 0.0 { larg } else { 16000.0 }, 16000.0).ok()?;
        let mut m = DWRITE_TEXT_METRICS::default();
        l.GetMetrics(&mut m).ok()?;
        l.SetMaxWidth(m.widthIncludingTrailingWhitespace.max(1.0)).ok()?;
        l.SetTextAlignment(match al { "left" => DWRITE_TEXT_ALIGNMENT_LEADING, "right" => DWRITE_TEXT_ALIGNMENT_TRAILING, _ => DWRITE_TEXT_ALIGNMENT_CENTER }).ok()?;
        let (wd, h) = ((m.widthIncludingTrailingWhitespace + 32.0).ceil().clamp(1.0, 8192.0) as u32, (m.height + 32.0).ceil().clamp(1.0, 8192.0) as u32);
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let b = wic.CreateBitmap(wd, h, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnDemand).ok()?;
        let d2: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).ok()?;
        let r = d2.CreateWicBitmapRenderTarget(&b, &D2D1_RENDER_TARGET_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0, ..Default::default() }).ok()?;
        r.BeginDraw();
        r.Clear(Some(&D2D1_COLOR_F::default()));
        r.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        let br = r.CreateSolidColorBrush(&D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }, None).ok()?;
        r.DrawTextLayout(windows_numerics::Vector2 { X: 16.0, Y: 16.0 }, &l, &br, D2D1_DRAW_TEXT_OPTIONS_NONE);
        r.EndDraw(None, None).ok()?;
        let mut px = vec![0u8; (wd * h * 4) as usize];
        b.CopyPixels(std::ptr::null(), wd * 4, &mut px).ok()?;
        for p in px.chunks_exact_mut(4) { p[0] = 255; p[1] = 255; p[2] = 255; }
        let v = g.textura(wd, h, Fm::Rgba, &[Mip { w: wd, h, b: px }]).ok()?;
        Some(Figura { v, w: wd as f32, h: h as f32, tw: wd as f32, th: h as f32, fm: Fm::Rgba, fixa: true, pontos: false, anim: None, video: None })
    }
}
