//! Desenho e pecas da janela, direto em Direct2D e DirectWrite.
use std::collections::HashMap;
use windows::core::{Interface, Result, HSTRING};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::{Common::*, *};
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct R { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
pub fn r(x: f32, y: f32, w: f32, h: f32) -> R { R { x, y, w, h } }
impl R {
    pub fn tem(&self, p: (f32, f32)) -> bool { p.0 >= self.x && p.0 < self.x + self.w && p.1 >= self.y && p.1 < self.y + self.h }
    pub fn dentro(&self, d: f32) -> R { r(self.x + d, self.y + d, self.w - 2.0 * d, self.h - 2.0 * d) }
    fn d(&self) -> D2D_RECT_F { D2D_RECT_F { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + self.h } }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Cor(pub u32, pub f32);
pub const BR: u32 = 0xffffff;
pub const FUNDO: u32 = 0x0a0a0b;
pub const LADO: u32 = 0x111214;
pub const CARTAO: u32 = 0x17181a;
pub const VERDE: u32 = 0x30d158;
pub const AMARELO: u32 = 0xffb340;
pub const VERMELHO: u32 = 0xff453a;
/// Aparencia do app: cor de destaque e tema claro.
static ACENTO: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x0a84ff);
static CLARO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn acento() -> u32 { ACENTO.load(std::sync::atomic::Ordering::Relaxed) }
/// O que a pessoa escolheu para tudo que e desenhado: paineis, letra e ritmo das animacoes.
#[derive(Clone)] pub struct Estilo { pub painel: Option<u32>, pub borda: Option<u32>, pub opac: Option<f32>, pub canto: f32, pub barra_txt: Option<u32>, pub ilha_txt: Option<u32>, pub fonte: String, pub letra: f32 }
/// "Tirar a transparencia de tudo": barra, dock, ilha e paineis ficam lisos.
pub static SOLIDO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn solido() -> bool { SOLIDO.load(std::sync::atomic::Ordering::Relaxed) }
static ESTILO: std::sync::RwLock<Estilo> = std::sync::RwLock::new(Estilo { painel: None, borda: None, opac: None, canto: 1.0, barra_txt: None, ilha_txt: None, fonte: String::new(), letra: 1.0 });
static FONTE_VEZ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
pub fn estilo() -> Estilo { ESTILO.read().unwrap().clone() }
pub fn por_estilo(n: Estilo) { let mut e = ESTILO.write().unwrap(); if (&e.fonte, e.letra) != (&n.fonte, n.letra) { FONTE_VEZ.fetch_add(1, std::sync::atomic::Ordering::Relaxed); } *e = n; }
/// Fundo de menu, painel e janelinha: do tema, ou como a pessoa escolheu. Devolve o canto usado.
pub fn painel(u: &Ui, q: R, canto: f32, base: Cor) -> f32 {
    let e = ESTILO.read().unwrap();
    let z = (canto * e.canto).min(q.h / 2.0);
    u.ret(q, z, Cor(e.painel.unwrap_or(base.0), e.opac.unwrap_or(base.1)));
    match e.borda { Some(b) => u.borda(q, z, Cor(b, 0.9), 1.2), None => u.borda(q, z, Cor(BR, 0.13), 1.0) }
    z
}
pub fn claro() -> bool { CLARO.load(std::sync::atomic::Ordering::Relaxed) }
pub fn aparencia(ac: u32, cl: bool) { ACENTO.store(ac, std::sync::atomic::Ordering::Relaxed); CLARO.store(cl, std::sync::atomic::Ordering::Relaxed); }
/// No tema claro os tons neutros se invertem. 0xfffffe e 0x000001 nunca mudam (branco e preto de verdade).
fn tom(c: Cor) -> Cor {
    if !claro() || c.0 == 0xfffffe || c.0 == 1 { return c; }
    let (r, g, b) = ((c.0 >> 16 & 255) as i32, (c.0 >> 8 & 255) as i32, (c.0 & 255) as i32);
    if r.max(g).max(b) - r.min(g).min(b) > 12 { return if luz(c.0) > 0.52 && c.1 > 0.5 { Cor(mistura(c.0, 0, (luz(c.0) - 0.40).min(0.4)), c.1) } else { c }; } // cor clara some no fundo branco
    let l = (r + g + b) / 3;
    match l { 0..=11 => Cor(0xf2f2f6, c.1), 12..=20 => Cor(0xe9e9ee, c.1), 21..=40 => Cor(0xfffffe, c.1), _ => { let v = (255 - l + 14).clamp(16, 240) as u32; Cor(v << 16 | v << 8 | v + 2, if c.1 < 0.12 { c.1 * 0.9 } else { c.1 }) } }
}
fn cor(c: Cor) -> D2D1_COLOR_F { crua(tom(c)) }
fn crua(c: Cor) -> D2D1_COLOR_F { D2D1_COLOR_F { r: (c.0 >> 16 & 255) as f32 / 255.0, g: (c.0 >> 8 & 255) as f32 / 255.0, b: (c.0 & 255) as f32 / 255.0, a: c.1 } }
pub fn luz(c: u32) -> f32 { ((c >> 16 & 255) as f32 * 0.299 + (c >> 8 & 255) as f32 * 0.587 + (c & 255) as f32 * 0.114) / 255.0 }
pub fn mistura(a: u32, b: u32, t: f32) -> u32 {
    let f = |s: u32| { let (x, y) = ((a >> s & 255) as f32, (b >> s & 255) as f32); ((x + (y - x) * t).round() as u32) << s };
    f(16) | f(8) | f(0)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Al { E, C, D }

struct Mola { v: f32, vel: f32, alvo: f32, k: f32, c: f32 }

pub fn id(s: &str) -> u64 { s.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)) }

pub struct Ui {
    d2: ID2D1Factory, vez: u32, dw: IDWriteFactory5, fam: IDWriteFontCollection, wic: IWICImagingFactory,
    pub rt: Option<ID2D1RenderTarget>, hw: Option<ID2D1HwndRenderTarget>, dc: Option<ID2D1DCRenderTarget>, pincel: Option<ID2D1SolidColorBrush>,
    formatos: HashMap<(u32, u32, Al, bool), IDWriteTextFormat>, imagens: HashMap<String, Option<ID2D1Bitmap>>,
    molas: HashMap<u64, Mola>, pub dt: f32, pub animando: bool,
    org: (f32, f32), pub mouse: (f32, f32), pub clique: bool, pub baixo: bool, pub roda: f32, pub preso: Option<u64>, pub mao: bool,
    recorte: Vec<R>,
    /// Campo de texto em uso e o que foi digitado desde o ultimo quadro.
    pub fixo: bool, pub foco: Option<u64>, pub teclas: Vec<char>, tudo: bool,
    /// Tamanho maximo das fotos e quantas podem ser abertas por quadro.
    pub lim: f32, pub carga: u32,
}

static INTER: [&[u8]; 4] = [include_bytes!("../res/Inter-Regular.otf"), include_bytes!("../res/Inter-Medium.otf"), include_bytes!("../res/Inter-SemiBold.otf"), include_bytes!("../res/Inter-Bold.otf")];
static ICONES: &[u8] = include_bytes!("../res/icones.ttf");

/// O maior desenho do arquivo: um .ico traz varios tamanhos.
fn quadro(d: &IWICBitmapDecoder) -> windows::core::Result<IWICBitmapFrameDecode> {
    unsafe {
        let n = if d.GetContainerFormat().is_ok_and(|g| g == GUID_ContainerFormatIco) { d.GetFrameCount().unwrap_or(1) } else { 1 };
        let larg = |k: u32| d.GetFrame(k).and_then(|f| { let (mut w, mut h) = (0, 0); f.GetSize(&mut w, &mut h)?; Ok(w) }).unwrap_or(0);
        d.GetFrame(if n > 1 { (0..n).max_by_key(|k| larg(*k)).unwrap_or(0) } else { 0 })
    }
}
impl Ui {
    pub fn novo() -> Result<Ui> { if let Some(u) = crate::espera::tirar_ui() { return Ok(u); } Ui::do_zero() }
    /// Desenha uma coisinha escondida: o Windows ja deixa carregadas as fontes e a parte da placa de video.
    pub fn aquecer(mut self) -> Ui {
        unsafe {
            use windows::Win32::Graphics::Gdi::*;
            let dc = CreateCompatibleDC(None);
            let mut p = std::ptr::null_mut();
            let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: 64, biHeight: -32, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            if let Ok(b) = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut p, None, 0) {
                let v = SelectObject(dc, b.into());
                if self.comecar_em(dc, 64, 32, 96.0).is_ok() { for q in [400, 500, 600, 700] { self.txt(r(0.0, 0.0, 64.0, 32.0), "Aa", 13.0, q, Cor(BR, 1.0), Al::E); } self.ico(20.0, 16.0, 14.0, crate::ic::LUPA, Cor(BR, 1.0)); self.degrade(r(0.0, 0.0, 30.0, 30.0), 8.0, Cor(1, 1.0), Cor(BR, 1.0), true); self.acabar(); }
                SelectObject(dc, v); let _ = DeleteObject(b.into());
            }
            let _ = DeleteDC(dc);
        }
        self.rt = None; self.dc = None; self.pincel = None; self.hw = None; self.imagens.clear(); self.animando = false;
        self
    }
    fn do_zero() -> Result<Ui> {
        unsafe {
            let d2: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dw: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let carga = dw.CreateInMemoryFontFileLoader()?;
            dw.RegisterFontFileLoader(&carga)?;
            let b = dw.CreateFontSetBuilder()?;
            for f in INTER.iter().copied().chain([ICONES]) {
                let a = carga.CreateInMemoryFontFileReference(&dw, f.as_ptr() as *const _, f.len() as u32, None)?;
                b.AddFontFile(&a)?;
            }
            let fam: IDWriteFontCollection = dw.CreateFontCollectionFromFontSet(&b.CreateFontSet()?)?.cast()?;
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            Ok(Ui { org: (0.0, 0.0), d2, vez: 0, dw, fam, wic, rt: None, hw: None, dc: None, pincel: None, formatos: HashMap::new(), imagens: HashMap::new(), molas: HashMap::new(), dt: 0.016, animando: false,
                mouse: (-1.0, -1.0), clique: false, baixo: false, roda: 0.0, preso: None, mao: false, recorte: vec![], fixo: false, foco: None, teclas: vec![], tudo: false, lim: 1000.0, carga: 99 })
        }
    }

    pub fn comecar(&mut self, h: HWND, w: u32, a: u32, dpi: f32) -> Result<()> {
        unsafe {
            let t = D2D_SIZE_U { width: w, height: a };
            if self.rt.is_none() {
                let rt = self.d2.CreateHwndRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE }, ..Default::default() },
                    &D2D1_HWND_RENDER_TARGET_PROPERTIES { hwnd: h, pixelSize: t, presentOptions: D2D1_PRESENT_OPTIONS_NONE })?;
                rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
                self.pincel = Some(rt.CreateSolidColorBrush(&cor(Cor(BR, 1.0)), None)?);
                self.rt = Some(rt.cast()?);
                self.hw = Some(rt);
            }
            let rt = self.hw.as_ref().unwrap();
            let s = rt.GetPixelSize();
            if s.width != w || s.height != a { rt.Resize(&t)?; }
            rt.SetDpi(dpi, dpi);
            rt.BeginDraw();
            rt.Clear(Some(&cor(Cor(FUNDO, 1.0))));
        }
        self.animando = false;
        self.mao = false;
        self.recorte.clear();
        Ok(())
    }
    /// Desenha numa imagem transparente na memoria (depois se mistura com o fundo).
    /// Nomes das fontes instaladas no Windows.
    pub fn fontes(&self) -> Vec<String> {
        unsafe {
            let mut c: Option<IDWriteFontCollection> = None;
            if self.dw.cast::<IDWriteFactory>().and_then(|d| d.GetSystemFontCollection(&mut c, false)).is_err() { return vec![]; }
            let Some(c) = c else { return vec![] };
            let mut v: Vec<String> = (0..c.GetFontFamilyCount()).filter_map(|k| { let n = c.GetFontFamily(k).ok()?.GetFamilyNames().ok()?; let mut b = vec![0u16; n.GetStringLength(0).ok()? as usize + 1]; n.GetString(0, &mut b).ok()?; Some(String::from_utf16_lossy(&b).trim_end_matches('\0').to_string()) }).filter(|n| !n.starts_with('@')).collect();
            v.sort_by_key(|s| s.to_lowercase()); v.dedup();
            v
        }
    }
    pub fn comecar_em(&mut self, dc: windows::Win32::Graphics::Gdi::HDC, w: i32, h: i32, dpi: f32) -> Result<()> { self.comecar_parte(dc, RECT { left: 0, top: 0, right: w, bottom: h }, dpi) }
    /// Desenha so o pedaco `q` (em pontos da imagem): o resto fica como estava. As medidas continuam as da imagem inteira.
    pub fn comecar_parte(&mut self, dc: windows::Win32::Graphics::Gdi::HDC, q: RECT, dpi: f32) -> Result<()> {
        unsafe {
            if self.dc.is_none() {
                let rt = self.d2.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, ..Default::default() })?;
                rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
                self.pincel = Some(rt.CreateSolidColorBrush(&cor(Cor(BR, 1.0)), None)?);
                self.rt = Some(rt.cast()?);
                self.dc = Some(rt);
            }
            let rt = self.dc.as_ref().unwrap();
            rt.BindDC(dc, &q)?;
            rt.SetDpi(dpi, dpi);
            rt.BeginDraw();
            rt.Clear(Some(&cor(Cor(0, 0.0))));
            self.org = (-q.left as f32 * 96.0 / dpi, -q.top as f32 * 96.0 / dpi);
            rt.SetTransform(&windows_numerics::Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: self.org.0, M32: self.org.1 });
        }
        self.animando = false;
        self.mao = false;
        self.recorte.clear();
        Ok(())
    }
    /// Desenha numa foto na memoria e devolve os pontos (BGRA).
    pub fn em_foto(&mut self, w: u32, h: u32, f: impl FnOnce(&mut Ui)) -> Option<Vec<u8>> {
        unsafe {
            let b = self.wic.CreateBitmap(w, h, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad).ok()?;
            let rt = self.d2.CreateWicBitmapRenderTarget(&b, &D2D1_RENDER_TARGET_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0, ..Default::default() }).ok()?;
            let pincel = rt.CreateSolidColorBrush(&cor(Cor(BR, 1.0)), None).ok()?;
            let antes = (self.rt.replace(rt.clone()), self.pincel.replace(pincel), std::mem::take(&mut self.imagens));
            let org = std::mem::take(&mut self.org);
            rt.BeginDraw();
            f(self);
            let ok = rt.EndDraw(None, None).is_ok();
            (self.rt, self.pincel, self.imagens) = antes;
            self.org = org;
            if !ok { return None; }
            let mut px = vec![0u8; (w * h * 4) as usize];
            b.CopyPixels(std::ptr::null(), w * 4, &mut px).ok()?;
            Some(px)
        }
    }
    pub fn bitmap(&self, px: &[u8], w: u32, h: u32) -> Option<ID2D1Bitmap> { unsafe { self.t().CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(px.as_ptr() as *const _), w * 4, &D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE }, dpiX: 96.0, dpiY: 96.0 }) }.ok() }
    /// Dos pontos que `em_foto` devolve, com a transparencia ja aplicada.
    pub fn pronto(&self, px: &[u8], w: u32, h: u32) -> Option<ID2D1Bitmap> { unsafe { self.t().CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(px.as_ptr() as *const _), w * 4, &D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0 }) }.ok() }
    pub fn bmp(&self, b: &ID2D1Bitmap, d: R, s: Option<R>, nitido: bool) { let s = s.map(|s| s.d()); unsafe { self.t().DrawBitmap(b, Some(&d.d()), 1.0, if nitido { D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR } else { D2D1_BITMAP_INTERPOLATION_MODE_LINEAR }, s.as_ref().map(|s| s as *const _)) } }
    /// Linha solta passando pelos pontos, com pontas redondas.
    pub fn trilha(&self, p: &[(f32, f32)], c: Cor, l: f32) {
        if p.len() < 2 { if let Some(p) = p.first() { self.bola(p.0, p.1, l / 2.0, c); } return; }
        unsafe {
            let Ok(g) = self.d2.CreatePathGeometry() else { return };
            let Ok(s) = g.Open() else { return };
            s.BeginFigure(windows_numerics::Vector2 { X: p[0].0, Y: p[0].1 }, D2D1_FIGURE_BEGIN_HOLLOW);
            for q in &p[1..] { s.AddLine(windows_numerics::Vector2 { X: q.0, Y: q.1 }); }
            s.EndFigure(D2D1_FIGURE_END_OPEN);
            let _ = s.Close();
            let e = self.d2.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 1.0, ..Default::default() }, None);
            self.t().DrawGeometry(&g, self.p(c), l, e.ok().as_ref());
        }
    }
    /// Setinha: 0 direita, 1 baixo, 2 esquerda, 3 cima.
    pub fn divisa(&self, x: f32, y: f32, t: f32, d: u8, c: Cor) { let p = |a: f32, b: f32| match d { 0 => (x + a, y + b), 1 => (x + b, y + a), 2 => (x - a, y + b), _ => (x + b, y - a) }; self.trilha(&[p(-t * 0.5, -t), p(t * 0.5, 0.0), p(-t * 0.5, t)], c, t * 0.32 + 0.5); }
    /// Botao so com uma setinha.
    pub fn bt_divisa(&mut self, q: R, d: u8, pode: bool) -> bool { let c = self.botao(q, "", 0, pode); self.divisa(q.x + q.w / 2.0, q.y + q.h / 2.0, 5.0, d, Cor(BR, if pode { 0.9 } else { 0.3 })); c }
    pub fn acabar(&mut self) {
        let e = unsafe { self.rt.as_ref().unwrap().EndDraw(None, None) };
        if e.is_err() { self.rt = None; self.hw = None; self.dc = None; self.pincel = None; self.imagens.clear(); self.animando = true; }
        self.clique = false;
        self.teclas.clear();
        self.roda = 0.0;
        if !self.baixo { self.preso = None; }
    }

    // animacao ------------------------------------------------
    pub fn mola(&mut self, id: u64, alvo: f32, k: f32, c: f32) -> f32 {
        let dt = self.dt.min(0.033);
        let m = self.molas.entry(id).or_insert(Mola { v: alvo, vel: 0.0, alvo, k, c });
        m.alvo = alvo; m.k = k; m.c = c;
        for _ in 0..4 { m.vel += ((m.alvo - m.v) * m.k - m.vel * m.c) * dt / 4.0; m.v += m.vel * dt / 4.0; }
        if (m.alvo - m.v).abs() < 0.002 * alvo.abs().max(1.0) && m.vel.abs() < 0.02 * alvo.abs().max(1.0) { m.v = m.alvo; m.vel = 0.0; } else { self.animando = true; }
        m.v
    }
    pub fn pular(&mut self, id: u64, v: f32) { self.molas.insert(id, Mola { v, vel: 0.0, alvo: v, k: 1.0, c: 1.0 }); }
    fn sobre(&mut self, id: u64, q: bool) -> f32 { self.mola(id ^ 0x5151, q as u8 as f32, 420.0, 34.0) }

    // entrada -------------------------------------------------
    pub fn em(&self, q: R) -> bool { q.tem(self.mouse) && self.recorte.last().is_none_or(|c| c.tem(self.mouse)) }
    pub fn area(&mut self, q: R) -> (bool, bool) { let s = self.em(q); if s { self.mao = true; } (s, s && self.clique) }

    // desenho -------------------------------------------------
    fn p(&self, c: Cor) -> &ID2D1SolidColorBrush { let p = self.pincel.as_ref().unwrap(); unsafe { p.SetColor(&if self.fixo { crua(c) } else { cor(c) }) }; p }
    fn t(&self) -> &ID2D1RenderTarget { self.rt.as_ref().unwrap() }
    pub fn ret(&self, q: R, raio: f32, c: Cor) {
        if q.w <= 0.0 || q.h <= 0.0 { return; }
        unsafe { if raio <= 0.0 { self.t().FillRectangle(&q.d(), self.p(c)) } else { self.t().FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: q.d(), radiusX: raio, radiusY: raio }, self.p(c)) } }
    }
    pub fn borda(&self, q: R, raio: f32, c: Cor, l: f32) { unsafe { self.t().DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: q.dentro(l / 2.0).d(), radiusX: raio, radiusY: raio }, self.p(c), l, None) } }
    pub fn risco(&self, a: (f32, f32), b: (f32, f32), c: Cor, l: f32) { unsafe { self.t().DrawLine(windows_numerics::Vector2 { X: a.0, Y: a.1 }, windows_numerics::Vector2 { X: b.0, Y: b.1 }, self.p(c), l, None) } }
    pub fn bola(&self, x: f32, y: f32, raio: f32, c: Cor) { unsafe { self.t().FillEllipse(&D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: x, Y: y }, radiusX: raio, radiusY: raio }, self.p(c)) } }
    /// Degrade diagonal de duas cores.
    pub fn degrade(&self, q: R, raio: f32, a: Cor, b: Cor, vertical: bool) {
        unsafe {
            let p = [D2D1_GRADIENT_STOP { position: 0.0, color: grad(if self.fixo { crua(a) } else { cor(a) }) }, D2D1_GRADIENT_STOP { position: 1.0, color: grad(if self.fixo { crua(b) } else { cor(b) }) }];
            let Ok(c) = self.t().CreateGradientStopCollection(&p, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
            let fim = if vertical { windows_numerics::Vector2 { X: q.x, Y: q.y + q.h } } else { windows_numerics::Vector2 { X: q.x + q.w, Y: q.y + q.h } };
            let g = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: windows_numerics::Vector2 { X: q.x, Y: q.y }, endPoint: fim };
            let Ok(b) = self.t().CreateLinearGradientBrush(&g, None, &c) else { return };
            self.t().FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: q.d(), radiusX: raio, radiusY: raio }, &b);
        }
    }
    /// Pedaco de anel a partir do alto, sem trilho por baixo. 1 e a volta inteira.
    pub fn arco(&self, x: f32, y: f32, raio: f32, l: f32, v: f32, c: Cor) {
        if v >= 0.999 { unsafe { self.t().DrawEllipse(&D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: x, Y: y }, radiusX: raio, radiusY: raio }, self.p(c), l, None); } return; }
        let a = v * std::f32::consts::TAU;
        let n = (a * 14.0).ceil().max(2.0) as usize;
        self.trilha(&(0..=n).map(|k| { let t = a * k as f32 / n as f32; (x + raio * t.sin(), y - raio * t.cos()) }).collect::<Vec<_>>(), c, l);
    }
    pub fn anel(&self, x: f32, y: f32, raio: f32, l: f32, v: f32, c: Cor) {
        unsafe {
            self.t().DrawEllipse(&D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: x, Y: y }, radiusX: raio, radiusY: raio }, self.p(Cor(BR, 0.08)), l, None);
            let v = v.clamp(0.0, 0.9999);
            if v < 0.003 { return; }
            let (Ok(g), a) = (self.d2.CreatePathGeometry(), v * std::f32::consts::TAU) else { return };
            let Ok(s) = g.Open() else { return };
            s.BeginFigure(windows_numerics::Vector2 { X: x, Y: y - raio }, D2D1_FIGURE_BEGIN_HOLLOW);
            let n = (a * 14.0).ceil().max(2.0) as usize;
            for k in 1..=n { let t = a * k as f32 / n as f32; s.AddLine(windows_numerics::Vector2 { X: x + raio * t.sin(), Y: y - raio * t.cos() }); }
            s.EndFigure(D2D1_FIGURE_END_OPEN);
            let _ = s.Close();
            let e = self.d2.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, miterLimit: 1.0, ..Default::default() }, None);
            self.t().DrawGeometry(&g, self.p(c), l, e.ok().as_ref());
        }
    }
    // formas livres, usadas na barra, no dock e na ilha ----------
    pub fn forma(&self, f: impl FnOnce(&ID2D1GeometrySink)) -> Option<ID2D1PathGeometry> { unsafe { let g = self.d2.CreatePathGeometry().ok()?; let s = g.Open().ok()?; f(&s); s.Close().ok()?; Some(g) } }
    /// Quadrado de cantos continuos (superelipse), como nos icones do macOS.
    pub fn esquilo(&self, q: R) -> Option<ID2D1PathGeometry> {
        let l = q.w.min(q.h);
        let k = l * 0.2237; // canto continuo: a curva comeca antes e entra aos poucos, sem a quina de um canto redondo comum
        const C: [(f32, f32); 9] = [(1.0885, 0.0), (0.8684, 0.0), (0.6699, 0.0655), (0.6315, 0.0749), (0.3728, 0.1691), (0.1691, 0.3728), (0.0749, 0.6315), (0.0, 0.8684), (0.0, 1.0885)];
        let (x0, y0, x1, y1) = (q.x, q.y, q.x + q.w, q.y + q.h);
        // cada canto com o mesmo desenho, girado
        let m = |c: usize, a: f32, b: f32| { let (a, b) = (a * k, b * k); let (x, y) = match c { 0 => (x1 - a, y0 + b), 1 => (x1 - b, y1 - a), 2 => (x0 + a, y1 - b), _ => (x0 + b, y0 + a) }; windows_numerics::Vector2 { X: x, Y: y } };
        self.forma(|s| unsafe {
            s.BeginFigure(m(3, 0.0, 1.5287), D2D1_FIGURE_BEGIN_FILLED);
            for c in 0..4 {
                let p = |i: usize| m(c, C[i].0, C[i].1);
                s.AddLine(m(c, 1.5287, 0.0));
                s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: p(0), point2: p(1), point3: p(2) });
                s.AddLine(p(3));
                s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: p(4), point2: p(5), point3: p(6) });
                s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: p(7), point2: p(8), point3: m(c, 0.0, 1.5287) });
            }
            s.EndFigure(D2D1_FIGURE_END_CLOSED);
        })
    }
    pub fn encher(&self, g: &ID2D1PathGeometry, c: Cor) { unsafe { self.t().FillGeometry(g, self.p(c), None) } }
    pub fn tracar(&self, g: &ID2D1PathGeometry, c: Cor, l: f32) { unsafe { self.t().DrawGeometry(g, self.p(c), l, None) } }
    /// Pincel de varias cores entre dois pontos.
    pub fn tinta(&self, a: (f32, f32), b: (f32, f32), l: &[(f32, Cor)], op: f32) -> Option<ID2D1LinearGradientBrush> {
        unsafe {
            let p: Vec<_> = l.iter().map(|x| D2D1_GRADIENT_STOP { position: x.0, color: grad(if self.fixo { crua(x.1) } else { cor(x.1) }) }).collect();
            let c = self.t().CreateGradientStopCollection(&p, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).ok()?;
            let b = self.t().CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: windows_numerics::Vector2 { X: a.0, Y: a.1 }, endPoint: windows_numerics::Vector2 { X: b.0, Y: b.1 } }, None, &c).ok()?;
            b.SetOpacity(op);
            Some(b)
        }
    }
    /// Pincel de imagem encaixada em `q`.
    pub fn tinta_foto(&self, b: &ID2D1Bitmap, q: R, op: f32) -> Option<ID2D1BitmapBrush> {
        unsafe {
            let s = b.GetSize();
            let p = self.t().CreateBitmapBrush(b, Some(&D2D1_BITMAP_BRUSH_PROPERTIES { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR }), None).ok()?;
            p.SetTransform(&windows_numerics::Matrix3x2 { M11: q.w / s.width, M12: 0.0, M21: 0.0, M22: q.h / s.height, M31: q.x, M32: q.y });
            p.SetOpacity(op);
            Some(p)
        }
    }
    pub fn encher_com(&self, g: &ID2D1PathGeometry, b: Option<impl windows::core::Param<ID2D1Brush>>) { if let Some(b) = b { unsafe { self.t().FillGeometry(g, b, None) } } }
    pub fn tracar_com(&self, g: &ID2D1PathGeometry, b: Option<impl windows::core::Param<ID2D1Brush>>, l: f32) { if let Some(b) = b { unsafe { self.t().DrawGeometry(g, b, l, None) } } }
    pub fn ret_com(&self, q: R, raio: f32, b: Option<impl windows::core::Param<ID2D1Brush>>) { if let Some(b) = b { unsafe { self.t().FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: q.d(), radiusX: raio, radiusY: raio }, b) } } }
    pub fn borda_com(&self, q: R, raio: f32, b: Option<impl windows::core::Param<ID2D1Brush>>, l: f32) { if let Some(b) = b { unsafe { self.t().DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: q.dentro(l / 2.0).d(), radiusX: raio, radiusY: raio }, b, l, None) } } }
    /// Tudo desenhado em `f` fica dentro da forma (e com esta opacidade).
    pub fn camada(&mut self, g: Option<&ID2D1PathGeometry>, op: f32, f: impl FnOnce(&mut Ui)) {
        unsafe {
            let mut p = D2D1_LAYER_PARAMETERS { contentBounds: D2D_RECT_F { left: f32::MIN, top: f32::MIN, right: f32::MAX, bottom: f32::MAX }, maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, maskTransform: windows_numerics::Matrix3x2::identity(), opacity: op.clamp(0.0, 1.0), ..Default::default() };
            if let Some(g) = g { p.geometricMask = std::mem::ManuallyDrop::new(g.cast::<ID2D1Geometry>().ok()); }
            self.t().PushLayer(&p, None);
            f(self);
            self.t().PopLayer();
            std::mem::ManuallyDrop::drop(&mut p.geometricMask);
        }
    }
    /// Aumenta ou diminui o que vier depois, em volta de um ponto. `1.0` volta ao normal.
    pub fn escala(&self, x: f32, y: f32, k: f32) { unsafe { self.t().SetTransform(&windows_numerics::Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: x - x * k + self.org.0, M32: y - y * k + self.org.1 }) } }
    /// Gira o que vier depois, em graus, em volta de um ponto. `escala(0, 0, 1)` volta ao normal.
    pub fn girar(&self, x: f32, y: f32, g: f32) { let (s, c) = g.to_radians().sin_cos(); unsafe { self.t().SetTransform(&windows_numerics::Matrix3x2 { M11: c, M12: s, M21: -s, M22: c, M31: x - x * c + y * s + self.org.0, M32: y - x * s - y * c + self.org.1 }) } }
    /// Imagem comum (BGRA com transparencia separada) para desenhar.
    pub fn de_pontos(&self, px: &[u8], w: i32, h: i32) -> Option<ID2D1Bitmap> {
        let p: Vec<u8> = px.chunks_exact(4).flat_map(|c| { let a = c[3] as u32; [(c[0] as u32 * a / 255) as u8, (c[1] as u32 * a / 255) as u8, (c[2] as u32 * a / 255) as u8, c[3]] }).collect();
        unsafe { self.t().CreateBitmap(D2D_SIZE_U { width: w as u32, height: h as u32 }, Some(p.as_ptr() as *const _), w as u32 * 4, &D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0 }).ok() }
    }
    pub fn bmp2(&self, b: &ID2D1Bitmap, d: R, s: Option<R>, op: f32) { let s = s.map(|s| s.d()); unsafe { self.t().DrawBitmap(b, Some(&d.d()), op.clamp(0.0, 1.0), D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, s.as_ref().map(|s| s as *const _)) } }
    /// Le uma imagem de um arquivo ou da memoria: BGRA com transparencia separada.
    pub fn abrir_pontos(&self, arq: Option<&str>, mem: &[u8]) -> Option<crate::win::Foto> {
        unsafe {
            let d = match arq { Some(a) => self.wic.CreateDecoderFromFilename(&HSTRING::from(a), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand).ok()?, None => { let s = self.wic.CreateStream().ok()?; s.InitializeFromMemory(mem).ok()?; self.wic.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnLoad).ok()? } };
            let c = self.wic.CreateFormatConverter().ok()?;
            c.Initialize(&quadro(&d).ok()?, &GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
            let (mut w, mut h) = (0, 0);
            c.GetSize(&mut w, &mut h).ok()?;
            if w == 0 || h == 0 || w > 8000 || h > 8000 { return None; }
            let mut p = vec![0u8; (w * h * 4) as usize];
            c.CopyPixels(std::ptr::null(), w * 4, &mut p).ok()?;
            Some(crate::win::Foto { px: p.into(), w: w as i32, h: h as i32 })
        }
    }
    /// Codifica PNG a partir de pontos com transparencia ja multiplicada.
    pub fn png(&self, px: &[u8], w: u32, h: u32) -> Option<Vec<u8>> {
        unsafe {
            let s = windows::Win32::UI::Shell::SHCreateMemStream(None)?;
            let e = self.wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null()).ok()?;
            e.Initialize(&s, WICBitmapEncoderNoCache).ok()?;
            let mut f = None;
            e.CreateNewFrame(&mut f, std::ptr::null_mut()).ok()?;
            let f = f?;
            f.Initialize(None).ok()?;
            f.SetSize(w, h).ok()?;
            let mut fm = GUID_WICPixelFormat32bppBGRA;
            f.SetPixelFormat(&mut fm).ok()?;
            let q: Vec<u8> = px.chunks_exact(4).flat_map(|c| { let a = c[3] as u32; let d = |v: u8| if a == 0 { 0 } else { (v as u32 * 255 / a).min(255) as u8 }; [d(c[0]), d(c[1]), d(c[2]), c[3]] }).collect();
            f.WritePixels(h, w * 4, &q).ok()?;
            f.Commit().ok()?; e.Commit().ok()?;
            let mut st = STATSTG::default();
            s.Stat(&mut st, STATFLAG_NONAME).ok()?;
            let mut o = vec![0u8; st.cbSize as usize];
            s.Seek(0, STREAM_SEEK_SET, None).ok()?;
            let mut n = 0u32;
            s.Read(o.as_mut_ptr() as *mut _, o.len() as u32, Some(&mut n)).ok().ok()?;
            Some(o)
        }
    }
    /// Tenta de novo uma foto que ainda nao existia.
    pub fn esquecer_vazia(&mut self, arq: &str) { if matches!(self.imagens.get(arq), Some(None)) { self.imagens.remove(arq); } }
    pub fn esquecer(&mut self, arq: &str) { self.imagens.remove(arq); }
    pub fn recortar(&mut self, q: R) { unsafe { self.t().PushAxisAlignedClip(&q.d(), D2D1_ANTIALIAS_MODE_ALIASED) }; self.recorte.push(q); }
    pub fn soltar(&mut self) { unsafe { self.t().PopAxisAlignedClip() }; self.recorte.pop(); }

    /// Foto cobrindo o retangulo com cantos redondos. Falso se nao abriu.
    /// Abre uma imagem antes da hora, para nao pesar quando a tela aparecer. Devolve se abriu agora.
    pub fn adiantar(&mut self, arq: &str) -> bool { if self.rt.is_none() || self.imagens.contains_key(arq) { return false; } let b = self.abrir(arq).ok(); self.imagens.insert(arq.into(), b); true }
    pub fn foto(&mut self, arq: &str, q: R, raio: f32) -> bool { self.foto2(arq, q, raio, 1.0) }
    pub fn foto2(&mut self, arq: &str, q: R, raio: f32, op: f32) -> bool {
        if !self.imagens.contains_key(arq) {
            if self.carga == 0 { self.animando = true; return false; }
            self.carga -= 1;
            self.animando = true;
            let b = self.abrir(arq).ok(); self.imagens.insert(arq.into(), b);
        }
        let Some(Some(b)) = self.imagens.get(arq) else { return false };
        unsafe {
            let s = b.GetSize();
            let e = (q.w / s.width).max(q.h / s.height);
            let m = windows_numerics::Matrix3x2 { M11: e, M12: 0.0, M21: 0.0, M22: e, M31: q.x + (q.w - s.width * e) / 2.0, M32: q.y + (q.h - s.height * e) / 2.0 };
            let Ok(p) = self.t().CreateBitmapBrush(b, Some(&D2D1_BITMAP_BRUSH_PROPERTIES { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR }), None) else { return false };
            p.SetTransform(&m);
            p.SetOpacity(op);
            self.t().FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: q.d(), radiusX: raio, radiusY: raio }, &p);
        }
        true
    }
    /// Animacao que comeca toda escura: monta os quadros ate aparecer alguma coisa. `None`: o primeiro ja serve.
    fn animada(&self, d: &IWICBitmapDecoder) -> Option<ID2D1Bitmap> {
        unsafe {
            let ler = |k: u32| -> Option<(Vec<u8>, usize, usize, IWICBitmapFrameDecode)> {
                let f = d.GetFrame(k).ok()?;
                let c = self.wic.CreateFormatConverter().ok()?;
                c.Initialize(&f, &GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
                let (mut w, mut h) = (0, 0);
                c.GetSize(&mut w, &mut h).ok()?;
                if w == 0 || h == 0 || w > 2000 || h > 2000 { return None; }
                let mut p = vec![0u8; (w * h * 4) as usize];
                c.CopyPixels(std::ptr::null(), w * 4, &mut p).ok()?;
                Some((p, w as usize, h as usize, f))
            };
            let luz = |p: &[u8]| p.chunks_exact(4).step_by(7).map(|c| if c[3] == 0 { 0 } else { c[0].max(c[1]).max(c[2]) as u64 }).sum::<u64>() / (p.len() as u64 / 28).max(1);
            let (mut tela, w, h, _) = ler(0)?;
            if luz(&tela) > 14 { return None; }
            for k in 1..d.GetFrameCount().ok()?.min(200) {
                let Some((p, a, b, f)) = ler(k) else { continue };
                let onde = |n: windows::core::PCWSTR| -> usize { (|| { let mut v = Default::default(); f.GetMetadataQueryReader().ok()?.GetMetadataByName(n, &mut v).ok()?; u32::try_from(&v).ok().or_else(|| u16::try_from(&v).ok().map(|x| x as u32)) })().unwrap_or(0) as usize };
                let (x, y) = if (a, b) == (w, h) { (0, 0) } else { (onde(windows::core::w!("/imgdesc/Left")), onde(windows::core::w!("/imgdesc/Top"))) };
                for j in 0..b.min(h.saturating_sub(y)) { for i in 0..a.min(w.saturating_sub(x)) { let o = (j * a + i) * 4; if p[o + 3] > 0 { let t = ((j + y) * w + i + x) * 4; tela[t..t + 4].copy_from_slice(&p[o..o + 4]); } } }
                if luz(&tela) > 40 { return self.de_pontos(&tela, w as i32, h as i32); }
            }
            None
        }
    }
    fn abrir(&self, arq: &str) -> Result<ID2D1Bitmap> {
        unsafe {
            let d = self.wic.CreateDecoderFromFilename(&HSTRING::from(arq), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
            let f = quadro(&d)?;
            if d.GetFrameCount().unwrap_or(1) > 1 { if let Some(b) = self.animada(&d) { return Ok(b); } }
            let (mut w, mut h) = (0, 0);
            f.GetSize(&mut w, &mut h)?;
            let e = (self.lim / w as f32).min(1.0);
            let s = self.wic.CreateBitmapScaler()?;
            s.Initialize(&f, (w as f32 * e) as u32, (h as f32 * e) as u32, WICBitmapInterpolationModeFant)?;
            let c = self.wic.CreateFormatConverter()?;
            c.Initialize(&s, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
            self.t().CreateBitmapFromWicBitmap(&c, None)
        }
    }

    fn formato(&mut self, tam: f32, peso: u32, al: Al, ic: bool) -> IDWriteTextFormat {
        let v = FONTE_VEZ.load(std::sync::atomic::Ordering::Relaxed);
        if v != self.vez { self.vez = v; self.formatos.clear(); }
        self.formatos.entry(((tam * 10.0) as u32, peso, al, ic)).or_insert_with(|| unsafe {
            let es = ESTILO.read().unwrap();
            let propria = !ic && !es.fonte.is_empty();
            let tam = if ic { tam } else { tam * es.letra };
            let f = self.dw.CreateTextFormat(&HSTRING::from(if ic { "Phosphor-Fill" } else if propria { es.fonte.as_str() } else { "Inter" }), if propria { None } else { Some(&self.fam) }, DWRITE_FONT_WEIGHT(if ic { 400 } else { peso as i32 }), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, tam, &HSTRING::from("pt-br")).unwrap();
            let _ = f.SetTextAlignment(match al { Al::E => DWRITE_TEXT_ALIGNMENT_LEADING, Al::C => DWRITE_TEXT_ALIGNMENT_CENTER, Al::D => DWRITE_TEXT_ALIGNMENT_TRAILING });
            f
        }).clone()
    }
    fn arranjo(&mut self, s: &str, tam: f32, peso: u32, al: Al, w: f32, h: f32, linhas: bool) -> Option<IDWriteTextLayout> {
        let f = self.formato(tam, peso, al, false);
        unsafe {
            let l = self.dw.CreateTextLayout(&s.encode_utf16().collect::<Vec<_>>(), &f, w.max(1.0), h).ok()?;
            if !linhas {
                let _ = l.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
                let _ = l.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
                if let Ok(e) = self.dw.CreateEllipsisTrimmingSign(&f) { let _ = l.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &e); }
            }
            Some(l)
        }
    }
    /// Uma linha, centrada na altura e com reticencias.
    pub fn txt(&mut self, q: R, s: &str, tam: f32, peso: u32, c: Cor, al: Al) {
        if let Some(l) = self.arranjo(s, tam, peso, al, q.w, q.h, false) { unsafe { self.t().DrawTextLayout(windows_numerics::Vector2 { X: q.x, Y: q.y }, &l, self.p(c), D2D1_DRAW_TEXT_OPTIONS_CLIP) } }
    }
    /// Varias linhas; devolve a altura usada.
    pub fn par(&mut self, x: f32, y: f32, w: f32, s: &str, tam: f32, peso: u32, c: Cor) -> f32 {
        let Some(l) = self.arranjo(s, tam, peso, Al::E, w, 2000.0, true) else { return 0.0 };
        let mut m = DWRITE_TEXT_METRICS::default();
        unsafe {
            let _ = l.GetMetrics(&mut m);
            if c.1 > 0.0 { self.t().DrawTextLayout(windows_numerics::Vector2 { X: x, Y: y }, &l, self.p(c), D2D1_DRAW_TEXT_OPTIONS_NONE); }
        }
        m.height
    }
    pub fn larg(&mut self, s: &str, tam: f32, peso: u32) -> f32 {
        let mut m = DWRITE_TEXT_METRICS::default();
        if let Some(l) = self.arranjo(s, tam, peso, Al::E, 4000.0, 40.0, false) { unsafe { let _ = l.GetMetrics(&mut m); } }
        m.widthIncludingTrailingWhitespace.ceil()
    }
    /// Ja da para criar imagem aqui?
    pub fn pronta(&self) -> bool { self.rt.is_some() }
    /// Forma fechada com os cantos arredondados.
    pub fn redondo(&self, p: &[(f32, f32)], raio: f32) -> Option<ID2D1PathGeometry> {
        let n = p.len();
        let v = |x: (f32, f32)| windows_numerics::Vector2 { X: x.0, Y: x.1 };
        let vai = |a: (f32, f32), b: (f32, f32)| { let (dx, dy) = (b.0 - a.0, b.1 - a.1); let l = (dx * dx + dy * dy).sqrt().max(0.001); let k = raio.min(l * 0.45) / l; (a.0 + dx * k, a.1 + dy * k) };
        self.forma(|s| unsafe {
            for k in 0..n {
                let (a, c, b) = (p[(k + n - 1) % n], p[k], p[(k + 1) % n]);
                let (i, f) = (vai(c, a), vai(c, b));
                if k == 0 { s.BeginFigure(v(i), D2D1_FIGURE_BEGIN_FILLED); } else { s.AddLine(v(i)); }
                let m = |q: (f32, f32)| (q.0 + (c.0 - q.0) * 0.62, q.1 + (c.1 - q.1) * 0.62);
                s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v(m(i)), point2: v(m(f)), point3: v(f) });
            }
            s.EndFigure(D2D1_FIGURE_END_CLOSED);
        })
    }
    /// Tocar, pausar, proxima e anterior: desenho nosso, com cantos macios, em qualquer tamanho.
    fn toque(&self, x: f32, y: f32, t: f32, i: char, c: Cor) -> bool {
        let tri = |x0: f32, x1: f32, h: f32, z: f32| if let Some(g) = self.redondo(&[(x + x0 * t, y - h * t), (x + x1 * t, y), (x + x0 * t, y + h * t)], z * t) { self.encher(&g, c); };
        match i {
            crate::ic::PLAY => tri(-0.30, 0.50, 0.45, 0.17),
            crate::ic::PAUSE => for d in [-0.225, 0.225] { self.ret(R { x: x + (d - 0.125) * t, y: y - 0.39 * t, w: 0.25 * t, h: 0.78 * t }, 0.085 * t, c); },
            crate::ic::AVANCA => { tri(-0.56, 0.05, 0.35, 0.12); tri(-0.02, 0.59, 0.35, 0.12); }
            crate::ic::VOLTA => { tri(0.56, -0.05, 0.35, 0.12); tri(0.02, -0.59, 0.35, 0.12); }
            _ => return false,
        }
        true
    }
    pub fn ico(&mut self, x: f32, y: f32, tam: f32, i: char, c: Cor) {
        if self.toque(x, y, tam, i, c) { return; }
        let f = self.formato(tam, 400, Al::C, true);
        let mut b = [0u16; 2];
        let s: &[u16] = i.encode_utf16(&mut b);
        unsafe { if let Ok(l) = self.dw.CreateTextLayout(s, &f, tam * 2.0, tam * 2.0) { let _ = l.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER); self.t().DrawTextLayout(windows_numerics::Vector2 { X: x - tam, Y: y - tam }, &l, self.p(c), D2D1_DRAW_TEXT_OPTIONS_NONE) } }
    }
    /// No ponto exato, sem o arredondamento do texto: para icone dentro de circulo.
    pub fn ico_c(&mut self, x: f32, y: f32, tam: f32, i: char, c: Cor) {
        if self.toque(x, y, tam, i, c) { return; }
        let f = self.formato(tam, 400, Al::C, true);
        let mut b = [0u16; 2];
        let s: &[u16] = i.encode_utf16(&mut b);
        unsafe { if let Ok(l) = self.dw.CreateTextLayout(s, &f, tam * 2.0, tam * 2.0) { let _ = l.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER); self.t().DrawTextLayout(windows_numerics::Vector2 { X: x - tam, Y: y - tam }, &l, self.p(c), D2D1_DRAW_TEXT_OPTIONS_NO_SNAP) } }
    }

    // pecas ---------------------------------------------------
    pub fn ladrilho(&mut self, x: f32, y: f32, t: f32, i: char, c: u32) {
        let f = std::mem::replace(&mut self.fixo, true);
        self.degrade(r(x, y, t, t), t * 0.27, Cor(mistura(c, BR, 0.12), 1.0), Cor(mistura(c, 0, 0.14), 1.0), true);
        self.ico(x + t / 2.0, y + t / 2.0, t * 0.56, i, Cor(if c == 0xffd60a { 1 } else { 0xfffffe }, 1.0));
        self.fixo = f;
    }
    pub fn chave(&mut self, id: u64, x: f32, y: f32, on: bool, pode: bool) -> bool {
        let q = r(x, y, 42.0, 25.0);
        let (s, cl) = if pode { self.area(q) } else { (false, false) };
        let v = self.mola(id, on as u8 as f32, 520.0, 34.0);
        let ap = self.mola(id ^ 0x77, (s && self.baixo) as u8 as f32, 600.0, 40.0);
        let a = if pode { 1.0 } else { 0.35 };
        let f = std::mem::replace(&mut self.fixo, true);
        self.ret(q, 12.5, Cor(mistura(if claro() { 0xd5d5db } else { 0x3a3a3e }, VERDE, v.clamp(0.0, 1.0)), a));
        let w = 21.0 + 4.0 * ap;
        self.ret(r(x + 2.0 + (38.0 - w) * v, y + 2.0, w, 21.0), 10.5, Cor(0xfffffe, a));
        self.fixo = f;
        cl
    }
    /// estilo: 0 comum, 1 principal, 2 perigo.
    pub fn botao(&mut self, q: R, s: &str, estilo: u8, pode: bool) -> bool {
        let i = id(s) ^ (q.x as u64) << 20 ^ (q.w as u64);
        let (so, cl) = if pode { self.area(q) } else { (false, false) };
        let h = self.sobre(i, so);
        let ap = self.mola(i ^ 0x99, if so && self.baixo { 0.96 } else { 1.0 }, 900.0, 34.0);
        let q = r(q.x + q.w * (1.0 - ap) / 2.0, q.y + q.h * (1.0 - ap) / 2.0, q.w * ap, q.h * ap);
        let a = if pode { 1.0 } else { 0.4 };
        let (f, t) = match estilo { 1 => (Cor(mistura(acento(), 0xffffff, 0.12 * h), a), if luz(acento()) > 0.66 { 1 } else { 0xfffffe }), 2 => (Cor(mistura(VERMELHO, 0xffffff, 0.12 * h), a), 0xfffffe), _ => (Cor(BR, (0.09 + 0.06 * h) * a), BR) };
        self.ret(q, 8.0, f);
        self.txt(q, s, 12.5, 600, Cor(t, a), Al::C);
        cl
    }
    pub fn regua(&mut self, id: u64, x: f32, y: f32, w: f32, v: f32, a: f32, b: f32) -> Option<f32> {
        let q = r(x - 8.0, y - 12.0, w + 16.0, 24.0);
        if self.em(q) { self.mao = true; if self.baixo && self.preso.is_none() { self.preso = Some(id); } }
        let meu = self.preso == Some(id);
        let novo = meu.then(|| (a + ((self.mouse.0 - x) / w).clamp(0.0, 1.0) * (b - a)).round());
        let f = ((novo.unwrap_or(v) - a) / (b - a)).clamp(0.0, 1.0);
        let e = self.mola(id ^ 0x33, if meu { 9.5 } else { 8.0 }, 600.0, 30.0);
        self.ret(r(x, y - 2.0, w, 4.0), 2.0, Cor(BR, 0.12));
        self.ret(r(x, y - 2.0, w * f, 4.0), 2.0, Cor(acento(), 1.0));
        self.bola(x + w * f, y, e + 0.8, Cor(1, 0.16));
        self.bola(x + w * f, y, e, Cor(0xfffffe, 1.0));
        novo.filter(|n| (*n - v).abs() >= 0.5)
    }
    pub fn seg(&mut self, idd: u64, x: f32, y: f32, op: &[&str], sel: usize) -> Option<usize> {
        let l: Vec<f32> = op.iter().map(|o| self.larg(o, 12.0, 500) + 24.0).collect();
        let t: f32 = l.iter().sum();
        let x = x - t - 4.0;
        self.ret(r(x, y, t + 4.0, 28.0), 8.0, Cor(BR, 0.07));
        let (mut o, mut out) = (x + 2.0, None);
        let px: f32 = x + 2.0 + l[..sel.min(l.len())].iter().sum::<f32>();
        let mx = self.mola(idd, px, 520.0, 38.0);
        let mw = self.mola(idd ^ 1, l.get(sel).copied().unwrap_or(0.0), 520.0, 38.0);
        self.ret(r(mx, y + 2.0, mw, 24.0), 6.5, Cor(BR, 0.17));
        for (k, s) in op.iter().enumerate() {
            let q = r(o, y, l[k], 28.0);
            if self.area(q).1 && k != sel { out = Some(k); }
            self.txt(q, s, 12.0, 500, Cor(BR, if k == sel { 1.0 } else { 0.6 }), Al::C);
            o += l[k];
        }
        out
    }
    /// Campo de uma linha. Some(true) com Enter, Some(false) quando o texto mudou.
    pub fn campo(&mut self, i: u64, q: R, v: &mut String, dica: &str, icone: Option<char>) -> Option<bool> {
        let (s, c) = self.area(q);
        if c { self.tudo = self.foco == Some(i) && !v.is_empty() && self.tudo; self.foco = Some(i); } else if self.clique && self.foco == Some(i) { self.foco = None; }
        let f = self.foco == Some(i);
        let h = self.mola(i ^ 0x41, f as u8 as f32, 420.0, 36.0);
        self.ret(q, 9.0, Cor(BR, if s { 0.085 } else { 0.065 }));
        if h > 0.01 { self.borda(q.dentro(-1.0), 10.0, Cor(acento(), 0.9 * h.min(1.0)), 1.6); }
        let mut m = None;
        if f {
            for t in std::mem::take(&mut self.teclas) {
                match t {
                    '\r' => m = Some(true),
                    '\u{1b}' => { if v.is_empty() { self.foco = None; } else { v.clear(); m = m.or(Some(false)); } }
                    '\u{8}' => { if self.tudo { v.clear(); } else { v.pop(); } m = m.or(Some(false)); }
                    '\u{7f}' => { v.clear(); m = m.or(Some(false)); }
                    '\u{1}' => { self.tudo = !v.is_empty(); continue; }
                    '\u{16}' => { if self.tudo { v.clear(); } if let Some(c) = crate::paginas::colado() { v.push_str(c.lines().next().unwrap_or("")); } m = m.or(Some(false)); }
                    t if !t.is_control() => { if self.tudo { v.clear(); } if v.chars().count() < 260 { v.push(t); } m = m.or(Some(false)); }
                    _ => {}
                }
                self.tudo = false;
            }
        }
        let e = if let Some(k) = icone { self.ico(q.x + 18.0, q.y + q.h / 2.0, 14.0, k, Cor(BR, 0.5)); 34.0 } else { 12.0 };
        let l = q.w - e - 12.0;
        if v.is_empty() { self.txt(r(q.x + e, q.y, l, q.h), dica, 12.5, 400, Cor(BR, 0.4), Al::E); }
        let t = self.larg(v, 12.5, 500);
        self.recortar(r(q.x + e - 2.0, q.y, l + 6.0, q.h));
        let x = q.x + e - (t - l).max(0.0);
        if f && self.tudo { self.ret(r(x - 1.0, q.y + q.h / 2.0 - 9.0, t + 2.0, 18.0), 3.0, Cor(acento(), 0.45)); }
        if !v.is_empty() { let vv = v.clone(); self.txt(r(x, q.y, t + 4.0, q.h), &vv, 12.5, 500, Cor(BR, 0.95), Al::E); }
        if f { self.ret(r(x + t + 1.0, q.y + q.h / 2.0 - 8.0, 1.5, 16.0), 0.0, Cor(acento(), 1.0)); }
        self.soltar();
        m
    }
    pub fn barra(&mut self, i: u64, q: R, v: f32, c: u32) {
        let f = self.mola(i, v.clamp(0.0, 1.0), 120.0, 20.0);
        self.ret(q, q.h / 2.0, Cor(BR, 0.09));
        self.ret(r(q.x, q.y, (q.w * f).max(q.h.min(q.w)), q.h), q.h / 2.0, Cor(c, 1.0));
    }
    pub fn etiqueta(&mut self, dir: f32, y: f32, s: &str, c: u32) -> f32 {
        let w = self.larg(s, 10.5, 600) + 14.0;
        self.ret(r(dir - w, y, w, 19.0), 6.0, Cor(c, 0.16));
        self.txt(r(dir - w, y, w, 19.0), s, 10.5, 600, Cor(mistura(c, BR, 0.25), 1.0), Al::C);
        w
    }
}

/// O Direct2D do Wine nao multiplica a cor do degrade pela transparencia; so nos testes.
#[cfg(feature = "teste")] fn grad(mut c: D2D1_COLOR_F) -> D2D1_COLOR_F { c.r *= c.a; c.g *= c.a; c.b *= c.a; c }
#[cfg(not(feature = "teste"))] #[inline(always)] fn grad(c: D2D1_COLOR_F) -> D2D1_COLOR_F { c }
