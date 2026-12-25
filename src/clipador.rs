//! Clipes: a tela vai da placa de video direto para o codificador dela, e os ultimos segundos ficam na memoria.
//! O processador quase nao trabalha; apertar a tecla so escreve no disco o que ja esta pronto.
use crate::mp4::{self, Pac};
use crate::som::agora;
use crate::{captura, regras, win};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::mem::ManuallyDrop;
use std::path::{Path, PathBuf};
use std::sync::{atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed}, Arc, Mutex};
use std::time::Duration;
use windows::core::{w, Interface, GUID};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Direct3D::*, Direct3D11::*, Dxgi::{Common::*, *}, Gdi::*};
use windows::Win32::Media::{Audio::*, MediaFoundation::*};
use windows::Win32::System::{Com::*, LibraryLoader::GetModuleHandleW, Threading::*, Variant::VARIANT};
use windows::Win32::UI::{HiDpi::*, WindowsAndMessaging::*};

type Res<T> = windows::core::Result<T>;
pub fn anotar(s: &str) { use std::io::Write; let p = crate::ajustes::dados().join("clipes.log"); if std::fs::metadata(&p).is_ok_and(|m| m.len() > 120_000) { let _ = std::fs::remove_file(&p); } if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(p) { let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }; let _ = writeln!(f, "{:02}/{:02} {:02}:{:02}:{:02} {s}", t.wDay, t.wMonth, t.wHour, t.wMinute, t.wSecond); } }

/// O que a pessoa escolheu.
#[derive(Clone, PartialEq, Debug)] pub struct Aj { pub seg: f64, pub alt: u32, pub fps: u32, pub mbps: u32, pub som: bool, pub mic: bool, pub vol: f32, pub vol_mic: f32, pub cursor: bool, pub jogos: bool, pub tela: String }
pub fn aj(c: &Value) -> Aj { Aj { seg: regras::n(c, "gr_seg", 30).clamp(5, 600) as f64, alt: regras::n(c, "gr_alt", 0).clamp(0, 4320) as u32, fps: regras::n(c, "gr_fps", 60).clamp(15, 144) as u32, mbps: regras::n(c, "gr_mbps", 0).clamp(0, 150) as u32, som: c["gr_som"] != false, mic: c["gr_mic"] == true, vol: regras::n(c, "gr_vol", 100) as f32 / 100.0, vol_mic: regras::n(c, "gr_vol_mic", 100) as f32 / 100.0, cursor: c["gr_cursor"] != false, jogos: c["gr_quando"] == "jogos", tela: c["dev_tela"].as_str().unwrap_or("").to_string() } }
/// Taxa em bits por segundo. No automatico, a mesma faixa que o Medal usa em qualidade alta.
pub fn taxa(a: &Aj, w: u32, h: u32) -> u32 { if a.mbps > 0 { a.mbps * 1_000_000 } else {
    // 60 quadros e a referencia: dobrar os quadros nao pede o dobro, porque um e quase igual ao outro. E o que fica na memoria tem teto
    let b = w as f64 * h as f64 * 60.0 * 0.32 * (a.fps as f64 / 60.0).powf(0.6);
    b.clamp(6e6, 80e6).min((MEM as f64 * 8.0 * 1048576.0 / a.seg).max(8e6)) as u32
} }
/// Teto de memoria do replay no modo automatico, em MB.
pub const MEM: u32 = 220;
/// Programa que e um jogo: pasta das lojas, ou um dos mais conhecidos.
fn navegador(e: &str) -> bool { ["chrome", "brave", "msedge", "firefox", "opera", "vivaldi", "discord", "spotify", "vlc", "mpc-hc64", "claude", "code"].contains(&win::base(e).as_str()) }
fn jogo(e: &str) -> bool {
    let e = e.to_lowercase();
    let b = win::base(&e);
    const FORA: [&str; 9] = ["steam", "steamwebhelper", "epicgameslauncher", "riotclientux", "riotclientservices", "wallpaper32", "wallpaper64", "ui32", "launcher"];
    if FORA.contains(&b.as_str()) { return false; }
    [r"\steamapps\common\", r"\epic games\", r"\riot games\", r"\rockstar games\", r"\ubisoft game launcher\games", r"\gog games\", r"\ea games\", r"\xboxgames\", r"\roblox\versions\"].iter().any(|p| e.contains(p)) && !e.contains("wallpaper_engine")
        || ["robloxplayerbeta", "fivem", "gta5", "javaw", "minecraft.windows", "cs2", "valorant-win64-shipping", "league of legends", "fortniteclient-win64-shipping", "osu!"].contains(&b.as_str()) || b.starts_with("fivem_")
}

pub enum Dado { Video(Pac), Som(Pac) }

// imagem --------------------------------------------------------------------------
struct Placa { d: ID3D11Device, c: ID3D11DeviceContext, vd: ID3D11VideoDevice, vc: ID3D11VideoContext, ger: IMFDXGIDeviceManager }
impl Placa {
    fn de(ad: Option<&IDXGIAdapter1>) -> Res<Placa> {
        unsafe {
            let (mut d, mut c) = (None, None);
            let f = D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT;
            match ad { Some(a) => D3D11CreateDevice(a, D3D_DRIVER_TYPE_UNKNOWN, HMODULE::default(), f, None, D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c))?, None => D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), f, None, D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c))? }
            let (d, c) = (d.unwrap(), c.unwrap());
            let _ = c.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true); // o codificador usa a mesma placa em outra linha
            if let Ok(x) = d.cast::<IDXGIDevice>() { let _ = x.SetGPUThreadPriority(5); } // jogo pesado nao pode atrasar a captura
            let (mut tk, mut g) = (0, None);
            MFCreateDXGIDeviceManager(&mut tk, &mut g)?;
            let g = g.unwrap();
            g.ResetDevice(&d, tk)?;
            Ok(Placa { vd: d.cast()?, vc: c.cast()?, d, c, ger: g })
        }
    }
    fn luid(&self) -> Option<[u8; 8]> { unsafe { let l = self.d.cast::<IDXGIDevice>().ok()?.GetAdapter().ok()?.GetDesc().ok()?.AdapterLuid; let mut b = [0u8; 8]; b[..4].copy_from_slice(&l.LowPart.to_le_bytes()); b[4..].copy_from_slice(&l.HighPart.to_le_bytes()); Some(b) } }
    fn nome(&self) -> String { unsafe { self.d.cast::<IDXGIDevice>().and_then(|d| d.GetAdapter()).and_then(|a| a.GetDesc()).map(|d| String::from_utf16_lossy(&d.Description[..d.Description.iter().position(|c| *c == 0).unwrap_or(128)])).unwrap_or_default() } }
    /// A placa do monitor principal: num PC com duas, a primeira da lista pode ser a outra.
    fn da_tela() -> Res<Placa> {
        unsafe {
            let f: IDXGIFactory1 = CreateDXGIFactory1()?;
            let mut ad = vec![]; let mut boa = None;
            for a in 0.. { let Ok(x) = f.EnumAdapters1(a) else { break }; let mut t = vec![]; for i in 0.. { let Ok(o) = x.EnumOutputs(i) else { break }; if let Ok(k) = o.GetDesc() { let q = k.DesktopCoordinates; t.push(format!("{}x{} em {},{}", q.right - q.left, q.bottom - q.top, q.left, q.top)); if q.left == 0 && q.top == 0 { boa = Some(x.clone()); } } } if let Ok(d) = x.GetDesc1() { ad.push(format!("{} [{}]", String::from_utf16_lossy(&d.Description[..d.Description.iter().position(|c| *c == 0).unwrap_or(128)]), t.join(" | "))); } }
            static JA: std::sync::Once = std::sync::Once::new(); JA.call_once(|| anotar(&format!("placas: {}", ad.join("; "))));
            Placa::de(boa.as_ref())
        }
    }
    fn tex(&self, w: u32, h: u32, f: DXGI_FORMAT, uso: D3D11_USAGE, liga: i32, cpu: i32, misc: i32) -> Res<ID3D11Texture2D> { unsafe { let mut t = None; self.d.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: f, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: uso, BindFlags: liga as u32, CPUAccessFlags: cpu as u32, MiscFlags: misc as u32 }, None, Some(&mut t))?; Ok(t.unwrap()) } }
}
/// Muda de RGB para o formato do codificador e de tamanho, tudo na placa.
struct Troca { en: ID3D11VideoProcessorEnumerator, vp: ID3D11VideoProcessor, ent: ID3D11VideoProcessorInputView, sai: Vec<(ID3D11Texture2D, ID3D11VideoProcessorOutputView)>, k: usize }
impl Troca {
    fn nova(p: &Placa, de: &ID3D11Texture2D, q: RECT, w: u32, h: u32, fps: u32) -> Res<Troca> {
        unsafe {
            let mut d = D3D11_TEXTURE2D_DESC::default();
            de.GetDesc(&mut d);
            let r = DXGI_RATIONAL { Numerator: fps, Denominator: 1 };
            let en = p.vd.CreateVideoProcessorEnumerator(&D3D11_VIDEO_PROCESSOR_CONTENT_DESC { InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE, InputFrameRate: r, InputWidth: d.Width, InputHeight: d.Height, OutputFrameRate: r, OutputWidth: w, OutputHeight: h, Usage: D3D11_VIDEO_USAGE_PLAYBACK_NORMAL })?;
            let vp = p.vd.CreateVideoProcessor(&en, 0)?;
            let mut ent = None;
            p.vd.CreateVideoProcessorInputView(de, &en, &D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC { FourCC: 0, ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D, Anonymous: D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_VPIV { MipSlice: 0, ArraySlice: 0 } } }, Some(&mut ent))?;
            let mut sai = vec![];
            for _ in 0..12 { // o codificador segura alguns ao mesmo tempo
                let t = p.tex(w, h, DXGI_FORMAT_NV12, D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_VIDEO_ENCODER.0, 0, 0).or_else(|_| p.tex(w, h, DXGI_FORMAT_NV12, D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET.0, 0, 0))?;
                let mut v = None;
                p.vd.CreateVideoProcessorOutputView(&t, &en, &D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC { ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D, Anonymous: D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_VPOV { MipSlice: 0 } } }, Some(&mut v))?;
                sai.push((t, v.unwrap()));
            }
            p.vc.VideoProcessorSetStreamFrameFormat(&vp, 0, D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE);
            p.vc.VideoProcessorSetStreamAutoProcessingMode(&vp, 0, false); // sem "melhorias" do driver
            p.vc.VideoProcessorSetStreamSourceRect(&vp, 0, true, Some(&q));
            // o video tem sempre o mesmo tamanho: o que e de outra forma entra inteiro, com faixas pretas
            let (sw, sh) = ((q.right - q.left).max(1) as f64, (q.bottom - q.top).max(1) as f64);
            let k = (w as f64 / sw).min(h as f64 / sh);
            let (dw, dh) = (((sw * k).round() as i32 + 1 & !1).min(w as i32), ((sh * k).round() as i32 + 1 & !1).min(h as i32));
            let (dx, dy) = ((w as i32 - dw) / 2 & !1, (h as i32 - dh) / 2 & !1);
            if dw != w as i32 || dh != h as i32 { // so quando sobra faixa: no caso comum fica como o driver ja faz
            p.vc.VideoProcessorSetStreamDestRect(&vp, 0, true, Some(&RECT { left: dx, top: dy, right: dx + dw, bottom: dy + dh }));
            p.vc.VideoProcessorSetOutputBackgroundColor(&vp, true, &D3D11_VIDEO_COLOR { Anonymous: D3D11_VIDEO_COLOR_0 { YCbCr: D3D11_VIDEO_COLOR_YCbCrA { Y: 16.0 / 255.0, Cb: 0.5, Cr: 0.5, A: 1.0 } } });
            }
            // entra RGB inteiro, sai BT.709 na faixa de video (16 a 235)
            p.vc.VideoProcessorSetStreamColorSpace(&vp, 0, &D3D11_VIDEO_PROCESSOR_COLOR_SPACE { _bitfield: 0 });
            p.vc.VideoProcessorSetOutputColorSpace(&vp, &D3D11_VIDEO_PROCESSOR_COLOR_SPACE { _bitfield: 1 << 2 | 1 << 4 });
            Ok(Troca { en, vp, ent: ent.unwrap(), sai, k: 0 })
        }
    }
    fn fazer(&mut self, p: &Placa) -> Res<ID3D11Texture2D> {
        unsafe {
            let _ = &self.en;
            self.k = (self.k + 1) % self.sai.len();
            let (t, v) = &self.sai[self.k];
            let mut s = [D3D11_VIDEO_PROCESSOR_STREAM { Enable: true.into(), pInputSurface: ManuallyDrop::new(Some(self.ent.clone())), ..Default::default() }];
            let r = p.vc.VideoProcessorBlt(&self.vp, v, 0, &s);
            ManuallyDrop::drop(&mut s[0].pInputSurface);
            r?;
            Ok(t.clone())
        }
    }
}
/// A tela, copiada na placa (Desktop Duplication).
struct Tela { p: Placa, o: IDXGIOutput1, s: Option<IDXGIOutputDuplication>, limpa: ID3D11Texture2D, pronta: ID3D11Texture2D, x: i32, y: i32, tem: bool, cur: (isize, i32, i32), /** desde quando a tela nao abre */ sem: Option<f64> }
impl Tela {
    fn nova(px: i32, py: i32) -> Res<Tela> {
        unsafe {
            let f: IDXGIFactory1 = CreateDXGIFactory1()?;
            for a in 0.. {
                let ad = f.EnumAdapters1(a)?;
                for i in 0.. {
                    let Ok(o) = ad.EnumOutputs(i) else { break };
                    let k = o.GetDesc()?;
                    let q = k.DesktopCoordinates;
                    if !(px >= q.left && py >= q.top && px < q.right && py < q.bottom) { continue; }
                    if !matches!(k.Rotation, DXGI_MODE_ROTATION_IDENTITY | DXGI_MODE_ROTATION_UNSPECIFIED) { return Err(E_NOTIMPL.into()); }
                    let p = Placa::de(Some(&ad))?;
                    let o: IDXGIOutput1 = o.cast()?;
                    let s = o.DuplicateOutput(&p.d)?;
                    let (w, h) = ((q.right - q.left) as u32, (q.bottom - q.top) as u32);
                    let limpa = p.tex(w, h, DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0, 0, 0)?;
                    let pronta = p.tex(w, h, DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0, 0, D3D11_RESOURCE_MISC_GDI_COMPATIBLE.0)?;
                    return Ok(Tela { p, o, s: Some(s), limpa, pronta, x: q.left, y: q.top, tem: false, cur: (0, 0, 0), sem: None });
                }
            }
            Err(E_FAIL.into())
        }
    }
    fn medida(&self) -> (u32, u32) { let mut d = D3D11_TEXTURE2D_DESC::default(); unsafe { self.limpa.GetDesc(&mut d) }; (d.Width, d.Height) }
    /// O jogo trocou a resolucao da tela: refaz so as copias, na mesma placa. O codificador nem fica sabendo.
    fn refazer(&mut self) -> Res<()> {
        unsafe {
            let q = self.o.GetDesc()?.DesktopCoordinates;
            let (w, h) = ((q.right - q.left) as u32, (q.bottom - q.top) as u32);
            self.s = None;
            self.limpa = self.p.tex(w, h, DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0, 0, 0)?;
            self.pronta = self.p.tex(w, h, DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0, 0, D3D11_RESOURCE_MISC_GDI_COMPATIBLE.0)?;
            (self.x, self.y, self.tem) = (q.left, q.top, false);
            Ok(())
        }
    }
    /// Atualiza `pronta`. Diz se algo mudou; erro quando a tela mudou de tamanho.
    fn pegar(&mut self, cursor: bool) -> Res<bool> {
        unsafe {
            if self.s.is_none() { self.s = self.o.DuplicateOutput(&self.p.d).ok(); if self.s.is_none() { self.sem.get_or_insert_with(agora); return Ok(false); } self.sem = None; }
            let s = self.s.clone().unwrap();
            let (mut inf, mut res) = (DXGI_OUTDUPL_FRAME_INFO::default(), None);
            let mut mudou = false;
            match s.AcquireNextFrame(if self.tem { 0 } else { 300 }, &mut inf, &mut res) {
                Ok(()) => {
                    let r = (|| -> Res<bool> {
                        if self.tem && inf.LastPresentTime == 0 { return Ok(false); } // so o mouse andou
                        let t: ID3D11Texture2D = res.as_ref().ok_or(E_FAIL)?.cast()?;
                        let mut d = D3D11_TEXTURE2D_DESC::default();
                        t.GetDesc(&mut d);
                        if (d.Width, d.Height) != self.medida() || d.Format != DXGI_FORMAT_B8G8R8A8_UNORM { return Err(DXGI_ERROR_MODE_CHANGE_IN_PROGRESS.into()); }
                        self.p.c.CopyResource(&self.limpa, &t);
                        Ok(true)
                    })();
                    let _ = s.ReleaseFrame();
                    mudou = r?;
                    self.tem |= mudou;
                }
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => {}
                Err(_) => { self.s = None; return Ok(false); } // troca de resolucao, tela do administrador, jogo em tela cheia
            }
            if !self.tem { return Ok(false); }
            let mut c = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
            let ve = cursor && GetCursorInfo(&mut c).is_ok() && c.flags == CURSOR_SHOWING;
            let k = if ve { (c.hCursor.0 as isize, c.ptScreenPos.x, c.ptScreenPos.y) } else { (0, 0, 0) };
            if !mudou && k == self.cur { return Ok(false); }
            self.cur = k;
            self.p.c.CopyResource(&self.pronta, &self.limpa);
            if ve { if let Ok(g) = self.pronta.cast::<IDXGISurface1>() { if let Ok(dc) = g.GetDC(false) {
                let mut i = ICONINFO::default();
                if GetIconInfo(c.hCursor.into(), &mut i).is_ok() {
                    let _ = DrawIconEx(dc, c.ptScreenPos.x - self.x - i.xHotspot as i32, c.ptScreenPos.y - self.y - i.yHotspot as i32, c.hCursor.into(), 0, 0, 0, None, DI_NORMAL);
                    let _ = DeleteObject(i.hbmMask.into());
                    if !i.hbmColor.is_invalid() { let _ = DeleteObject(i.hbmColor.into()); }
                }
                let _ = g.ReleaseDC(None);
            } } }
            Ok(true)
        }
    }
}

// codificador ---------------------------------------------------------------------
fn par(a: u32, b: u32) -> u64 { (a as u64) << 32 | b as u64 }
/// O codificador da placa parou de responder: grava pelo processador ate o programa fechar.
static SO_CPU: AtomicBool = AtomicBool::new(false);
const NIVEL: u32 = 1; const QP: u32 = 2; const CAPRICHO: u32 = 4; const CBR: u32 = 8; const CABAC: u32 = 16;
/// As que passaram na prova desta versao, nesta placa. Sem prova, nenhuma: cada driver trava com uma coisa diferente.
fn melhorias() -> u32 { let p = prova(); if p["versao"] == env!("CARGO_PKG_VERSION") && p["ok"] == true { p["melhorias"].as_u64().unwrap_or(0) as u32 } else { 0 } }
struct Cod { t: IMFTransform, ev: Option<IMFMediaEventGenerator>, cred: u32, pub nome: String, sps: Vec<u8>, pps: Vec<u8>, copia: Option<ID3D11Texture2D>, dentro: u32, ca: Option<ICodecAPI>, chave: f64 }
impl Cod {
    /// Tenta os da placa de video primeiro e, no fim, o do Windows no processador.
    fn novo(p: &Placa, w: u32, h: u32, fps: u32, taxa: u32, exata: bool, m: Option<u32>, cpu: bool) -> Result<Cod, String> {
        let mut erros = vec![];
        for placa in [true, false] {
            if placa && cpu { continue; }
            unsafe {
                let (mut l, mut n) = (std::ptr::null_mut(), 0u32);
                let (e, s) = (MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: MFVideoFormat_NV12 }, MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: MFVideoFormat_H264 });
                // com duas placas no PC, o codificador tem que ser o da mesma placa da tela: o da outra aceita os quadros e nunca devolve nada
                let mut achou = false;
                if placa { if let Some(id) = p.luid() {
                    let mut at = None;
                    if MFCreateAttributes(&mut at, 1).is_ok() { if let Some(at) = at { if at.SetBlob(&MFT_ENUM_ADAPTER_LUID, &id).is_ok() { achou = MFTEnum2(MFT_CATEGORY_VIDEO_ENCODER, MFT_ENUM_FLAG_HARDWARE | MFT_ENUM_FLAG_SORTANDFILTER, Some(&e), Some(&s), &at, &mut l, &mut n).is_ok() && !l.is_null() && n > 0; } } }
                } }
                if !achou && MFTEnumEx(MFT_CATEGORY_VIDEO_ENCODER, if placa { MFT_ENUM_FLAG_HARDWARE | MFT_ENUM_FLAG_SORTANDFILTER } else { MFT_ENUM_FLAG_SYNCMFT | MFT_ENUM_FLAG_SORTANDFILTER }, Some(&e), Some(&s), &mut l, &mut n).is_err() || l.is_null() { continue; }
                let v: Vec<Option<IMFActivate>> = (0..n as usize).map(|i| std::ptr::read(l.add(i))).collect();
                CoTaskMemFree(Some(l as *const _));
                for a in v.into_iter().flatten() {
                    let mut b = [0u16; 128]; let mut k = 0;
                    let _ = a.GetString(&MFT_FRIENDLY_NAME_Attribute, &mut b, Some(&mut k));
                    let nome = String::from_utf16_lossy(&b[..k as usize]);
                    match Cod::abrir(&a, p, w, h, fps, taxa, exata, m, placa) { Ok(mut c) => { c.nome = nome; return Ok(c); } Err(e) => { let _ = a.ShutdownObject(); erros.push(format!("{nome}: {} {}", e.code(), e.message())); } }
                }
            }
        }
        Err(if erros.is_empty() { "este Windows não tem codificador de vídeo".into() } else { erros.join("; ") })
    }
    #[allow(clippy::too_many_arguments)]
    unsafe fn abrir(a: &IMFActivate, p: &Placa, w: u32, h: u32, fps: u32, taxa: u32, exata: bool, m: Option<u32>, placa: bool) -> Res<Cod> {
        let t: IMFTransform = a.ActivateObject()?;
        let at = t.GetAttributes().ok();
        let sinc = !at.as_ref().is_some_and(|a| a.GetUINT32(&MF_TRANSFORM_ASYNC).unwrap_or(0) != 0);
        if !sinc { at.as_ref().unwrap().SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1)?; }
        if placa { t.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, p.ger.as_raw() as usize)?; }
        if let Some(a) = &at { let _ = a.SetUINT32(&MF_LOW_LATENCY, 1); }
        let ca = t.cast::<ICodecAPI>().ok();
        let por = |g: &GUID, v: u32| if let Some(c) = &ca { let _ = c.SetValue(g, &VARIANT::from(v)); };
        let liga = |g: &GUID, v: bool| if let Some(c) = &ca { let _ = c.SetValue(g, &VARIANT::from(v)); };
        let m = m.unwrap_or_else(melhorias);
        let leve = w as u64 * h as u64 * fps as u64 <= 126_000_000; // ate 1080p60 sobra placa para caprichar
        let ajustes = || {
            por(&CODECAPI_AVEncCommonRateControlMode, if exata && m & CBR != 0 { eAVEncCommonRateControlMode_CBR } else { eAVEncCommonRateControlMode_PeakConstrainedVBR }.0 as u32);
            por(&CODECAPI_AVEncCommonMeanBitRate, taxa); por(&CODECAPI_AVEncCommonMaxBitRate, taxa / 2 * 3); por(&CODECAPI_AVEncMPVGOPSize, fps); por(&CODECAPI_AVEncMPVDefaultBPictureCount, 0); liga(&CODECAPI_AVLowLatencyMode, true);
            if m & QP != 0 { por(&CODECAPI_AVEncVideoMinQP, if exata { 6 } else { 14 }); }
            if m & CAPRICHO != 0 && leve { por(&CODECAPI_AVEncCommonQualityVsSpeed, 90); }
            if m & CABAC != 0 { liga(&CODECAPI_AVEncH264CABACEnable, true); }
        };
        ajustes();
        let o = MFCreateMediaType()?;
        o.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        o.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)?;
        o.SetUINT32(&MF_MT_AVG_BITRATE, taxa)?;
        o.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)?;
        let base = |t: &IMFMediaType| -> Res<()> { t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?; t.SetUINT64(&MF_MT_FRAME_SIZE, par(w, h))?; t.SetUINT64(&MF_MT_FRAME_RATE, par(fps, 1))?; t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, par(1, 1))?; t.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?; t.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?; t.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)?; t.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32) };
        base(&o)?;
        if m & NIVEL != 0 { // sem o nivel certo, alguns drivers cortam a taxa no limite do nivel que escolhem sozinhos
            o.SetUINT32(&MF_MT_MPEG2_LEVEL, if taxa > 60_000_000 || w as u64 * h as u64 * fps as u64 > 260_000_000 { 52 } else if taxa > 24_000_000 || !leve { 51 } else { 42 })?;
            if t.SetOutputType(0, &o, 0).is_err() { o.DeleteItem(&MF_MT_MPEG2_LEVEL)?; t.SetOutputType(0, &o, 0)?; }
        } else { t.SetOutputType(0, &o, 0)?; }
        let e = MFCreateMediaType()?;
        e.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        e.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;
        if !placa { e.SetUINT32(&MF_MT_DEFAULT_STRIDE, w)?; }
        base(&e)?;
        t.SetInputType(0, &e, 0)?;
        ajustes(); // alguns drivers so aceitam depois dos formatos
        let copia = if placa { None } else { Some(p.tex(w, h, DXGI_FORMAT_NV12, D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0, 0)?) };
        let mut c = Cod { ev: if sinc { None } else { Some(t.cast()?) }, t, cred: 0, nome: String::new(), sps: vec![], pps: vec![], copia, dentro: 0, ca, chave: 0.0 };
        c.ficha();
        c.t.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
        c.t.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;
        Ok(c)
    }
    /// Alguns entregam SPS e PPS so no formato, nao no fluxo.
    unsafe fn ficha(&mut self) { if let Ok(t) = self.t.GetOutputCurrentType(0) { if let Ok(n) = t.GetBlobSize(&MF_MT_MPEG_SEQUENCE_HEADER) { let mut b = vec![0u8; n as usize]; if n > 0 && t.GetBlob(&MF_MT_MPEG_SEQUENCE_HEADER, &mut b, None).is_ok() { mp4::arrumar(&b, &mut self.sps, &mut self.pps); } } } }
    fn cabe(&self) -> bool { self.ev.is_none() || self.cred > 0 }
    unsafe fn entra(&mut self, p: &Placa, t: &ID3D11Texture2D, h: u32, q: f64, d: f64) -> Res<()> {
        let b = if let Some(c) = &self.copia {
            p.c.CopyResource(c, t);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            p.c.Map(c, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            let mut k = D3D11_TEXTURE2D_DESC::default(); c.GetDesc(&mut k);
            let w = k.Width as usize;
            let n = w * h as usize * 3 / 2;
            let b = MFCreateMemoryBuffer(n as u32)?;
            let mut o = std::ptr::null_mut();
            b.Lock(&mut o, None, None)?;
            for y in 0..h as usize * 3 / 2 { std::ptr::copy_nonoverlapping((m.pData as *const u8).add(y * m.RowPitch as usize), o.add(y * w), w); }
            b.Unlock()?; b.SetCurrentLength(n as u32)?;
            p.c.Unmap(c, 0);
            b
        } else {
            let b = MFCreateDXGISurfaceBuffer(&ID3D11Texture2D::IID, t, 0, false)?;
            let n = b.cast::<IMF2DBuffer>()?.GetContiguousLength()?;
            b.SetCurrentLength(n)?;
            b
        };
        let s = MFCreateSample()?;
        s.AddBuffer(&b)?;
        s.SetSampleTime((q * 1e7).round() as i64)?;
        s.SetSampleDuration((d * 1e7).round() as i64)?;
        // com a tela parada entram poucos quadros: o quadro inteiro vai pelo relogio, para o corte ficar preciso
        if q - self.chave >= 1.0 { self.chave = q; if let Some(c) = &self.ca { let _ = c.SetValue(&CODECAPI_AVEncVideoForceKeyFrame, &VARIANT::from(1u32)); } }
        self.t.ProcessInput(0, &s, 0)?;
        self.cred = self.cred.saturating_sub(1);
        self.dentro += 1;
        Ok(())
    }
    /// Um quadro pronto, se houver.
    unsafe fn sai(&mut self) -> Res<Option<Pac>> {
        let inf = self.t.GetOutputStreamInfo(0)?;
        let traz = inf.dwFlags & (MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 | MFT_OUTPUT_STREAM_CAN_PROVIDE_SAMPLES.0) as u32 != 0;
        let minha = if traz { None } else { let s = MFCreateSample()?; s.AddBuffer(&MFCreateMemoryBuffer(inf.cbSize.max(1 << 20))?)?; Some(s) };
        let mut o = [MFT_OUTPUT_DATA_BUFFER { dwStreamID: 0, pSample: ManuallyDrop::new(minha), dwStatus: 0, pEvents: ManuallyDrop::new(None) }];
        let mut st = 0;
        let r = self.t.ProcessOutput(0, &mut o, &mut st);
        let s = ManuallyDrop::take(&mut o[0].pSample);
        ManuallyDrop::drop(&mut o[0].pEvents);
        match r {
            Ok(()) => {}
            Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(None),
            Err(e) if e.code() == MF_E_TRANSFORM_STREAM_CHANGE => { let t = self.t.GetOutputAvailableType(0, 0)?; self.t.SetOutputType(0, &t, 0)?; self.ficha(); return Ok(None); }
            Err(e) => return Err(e),
        }
        let Some(s) = s else { return Ok(None) };
        let b = s.ConvertToContiguousBuffer()?;
        let (mut p, mut n) = (std::ptr::null_mut(), 0);
        b.Lock(&mut p, None, Some(&mut n))?;
        let (d, chave) = mp4::arrumar(std::slice::from_raw_parts(p, n as usize), &mut self.sps, &mut self.pps);
        let _ = b.Unlock();
        self.dentro = self.dentro.saturating_sub(1);
        if self.sps.is_empty() { self.ficha(); }
        Ok(Some(Pac { t: s.GetSampleTime()? as f64 / 1e7, chave, d: Arc::new(d) }))
    }
    /// Recolhe tudo que ficou pronto.
    unsafe fn colher(&mut self, f: &mut dyn FnMut(Pac)) -> Res<()> {
        let Some(ev) = self.ev.clone() else { while let Some(p) = self.sai()? { if !p.d.is_empty() { f(p); } } return Ok(()) };
        loop {
            match ev.GetEvent(MF_EVENT_FLAG_NO_WAIT) {
                Ok(e) => { let t = e.GetType()?; if t == METransformNeedInput.0 as u32 { self.cred += 1; } else if t == METransformHaveOutput.0 as u32 { if let Some(p) = self.sai()? { if !p.d.is_empty() { f(p); } } } else if t == MEError.0 as u32 { e.GetStatus()?.ok()?; } }
                Err(e) if e.code() == MF_E_NO_EVENTS_AVAILABLE => return Ok(()),
                Err(e) => return Err(e),
            }
        }
    }
}
impl Drop for Cod { fn drop(&mut self) { unsafe { let _ = self.t.ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0); let _ = self.t.ProcessMessage(MFT_MESSAGE_NOTIFY_END_STREAMING, 0); if let Ok(s) = self.t.cast::<IMFShutdown>() { let _ = s.Shutdown(); } } } }

// som -----------------------------------------------------------------------------
type Fila = Arc<Mutex<VecDeque<f32>>>;
/// O que toca no PC ou o microfone, em 48 kHz estereo. Se o aparelho mudar, comeca de novo no novo.
fn ouvir(mic: bool, fila: Fila, vivo: Arc<AtomicBool>) {
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        while vivo.load(Relaxed) {
            let _ = (|| -> Res<()> {
                let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                let ap = crate::aparelhos::abrir(&en, mic)?;
                let quem = ap.GetId()?.to_string().unwrap_or_default();
                let c: IAudioClient = ap.Activate(CLSCTX_ALL, None)?;
                let pf = c.GetMixFormat()?;
                let fm = std::ptr::read_unaligned(pf);
                let (can, taxa, bits) = (fm.nChannels as usize, fm.nSamplesPerSec as f64, fm.wBitsPerSample);
                c.Initialize(AUDCLNT_SHAREMODE_SHARED, if mic { 0 } else { AUDCLNT_STREAMFLAGS_LOOPBACK }, 5_000_000, 0, pf, None)?;
                CoTaskMemFree(Some(pf as *const _));
                let g: IAudioCaptureClient = c.GetService()?;
                c.Start()?;
                let (passo, mut fase, mut ant, mut olhou) = (taxa / 48000.0, 0f64, [0f32; 2], agora());
                while vivo.load(Relaxed) {
                    std::thread::sleep(Duration::from_millis(10));
                    while g.GetNextPacketSize()? > 0 {
                        let (mut p, mut n, mut fl) = (std::ptr::null_mut(), 0u32, 0u32);
                        g.GetBuffer(&mut p, &mut n, &mut fl, None, None)?;
                        let mudo = fl & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
                        let um = |i: usize, k: usize| -> f32 { let j = i * can + k.min(can - 1); if mudo { 0.0 } else if bits == 32 { (p as *const f32).add(j).read_unaligned() } else if bits == 16 { (p as *const i16).add(j).read_unaligned() as f32 / 32768.0 } else { 0.0 } };
                        let mut o = fila.lock().unwrap();
                        for i in 0..n as usize { let a = [um(i, 0), um(i, 1)]; while fase < 1.0 { for k in 0..2 { o.push_back(ant[k] + (a[k] - ant[k]) * fase as f32); } fase += passo; } fase -= 1.0; ant = a; }
                        let sobra = o.len().saturating_sub(96000); if sobra > 0 { o.drain(..sobra & !1); }
                        drop(o);
                        g.ReleaseBuffer(n)?;
                    }
                    if agora() - olhou > 3.0 { olhou = agora(); if crate::aparelhos::abrir(&en, mic)?.GetId()?.to_string().unwrap_or_default() != quem { break; } }
                }
                c.Stop()
            })();
            if vivo.load(Relaxed) { std::thread::sleep(Duration::from_millis(700)); }
        }
    });
}
struct Aac { t: IMFTransform, feito: usize, zero: Option<f64> }
impl Aac {
    unsafe fn novo() -> Res<Aac> {
        let t: IMFTransform = CoCreateInstance(&AACMFTEncoder, None, CLSCTX_INPROC_SERVER)?;
        let tp = |s: &GUID| -> Res<IMFMediaType> { let t = MFCreateMediaType()?; t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?; t.SetGUID(&MF_MT_SUBTYPE, s)?; t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, 48000)?; t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?; t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?; Ok(t) };
        let e = tp(&MFAudioFormat_PCM)?;
        e.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?; e.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 192000)?;
        t.SetInputType(0, &e, 0)?;
        let o = tp(&MFAudioFormat_AAC)?;
        o.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 24000)?; o.SetUINT32(&MF_MT_AAC_PAYLOAD_TYPE, 0)?;
        t.SetOutputType(0, &o, 0)?;
        t.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
        Ok(Aac { t, feito: 0, zero: None })
    }
    /// Recebe os proximos pontos e devolve os blocos de 1024 que ficaram prontos.
    unsafe fn por(&mut self, pcm: &[i16], q: f64, f: &mut dyn FnMut(Pac)) -> Res<()> {
        let z = *self.zero.get_or_insert(q);
        let b = MFCreateMemoryBuffer(pcm.len() as u32 * 2)?;
        let mut p = std::ptr::null_mut();
        b.Lock(&mut p, None, None)?;
        std::ptr::copy_nonoverlapping(pcm.as_ptr() as *const u8, p, pcm.len() * 2);
        b.Unlock()?; b.SetCurrentLength(pcm.len() as u32 * 2)?;
        let s = MFCreateSample()?;
        s.AddBuffer(&b)?;
        s.SetSampleTime(((q - z) * 1e7) as i64)?; s.SetSampleDuration((pcm.len() as f64 / 96000.0 * 1e7) as i64)?;
        self.t.ProcessInput(0, &s, 0)?;
        loop {
            let i = self.t.GetOutputStreamInfo(0)?;
            let s = MFCreateSample()?; s.AddBuffer(&MFCreateMemoryBuffer(i.cbSize.max(8192))?)?;
            let mut o = [MFT_OUTPUT_DATA_BUFFER { dwStreamID: 0, pSample: ManuallyDrop::new(Some(s)), dwStatus: 0, pEvents: ManuallyDrop::new(None) }];
            let mut st = 0;
            let r = self.t.ProcessOutput(0, &mut o, &mut st);
            let s = ManuallyDrop::take(&mut o[0].pSample);
            ManuallyDrop::drop(&mut o[0].pEvents);
            match r { Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(()), Err(e) => return Err(e), Ok(()) => {} }
            let Some(s) = s else { return Ok(()) };
            let b = s.ConvertToContiguousBuffer()?;
            let (mut p, mut n) = (std::ptr::null_mut(), 0);
            b.Lock(&mut p, None, Some(&mut n))?;
            let d = std::slice::from_raw_parts(p, n as usize).to_vec();
            let _ = b.Unlock();
            if !d.is_empty() { f(Pac { t: z + self.feito as f64 * 1024.0 / 48000.0, chave: true, d: Arc::new(d) }); self.feito += 1; }
        }
    }
}
/// Junta PC e microfone no relogio do video, completando o silencio.
struct Mesa { a: Fila, b: Fila, aac: Aac, n: usize, z: f64, vol: (f32, f32) }
impl Mesa {
    unsafe fn andar(&mut self, t: f64, f: &mut dyn FnMut(Pac)) -> Res<()> {
        let ate = ((t - self.z - 0.12).max(0.0) * 48000.0) as usize; // folga para o som chegar
        if ate < self.n + 960 { return Ok(()); }
        if ate > self.n + 96000 { self.n = ate - 960; self.aac = Aac::novo()?; } // o PC dormiu
        let falta = ate - self.n;
        let tirar = |f: &Fila| -> Vec<f32> { let mut f = f.lock().unwrap(); let sobra = f.len().saturating_sub((falta + 9600) * 2); if sobra > 0 { f.drain(..sobra & !1); } let k = f.len().min(falta * 2); f.drain(..k).collect() };
        let (a, b) = (tirar(&self.a), tirar(&self.b));
        let pcm: Vec<i16> = (0..falta * 2).map(|k| ((a.get(k).unwrap_or(&0.0) * self.vol.0 + b.get(k).unwrap_or(&0.0) * self.vol.1).clamp(-1.0, 1.0) * 32767.0) as i16).collect();
        let q = self.z + self.n as f64 / 48000.0;
        self.n = ate;
        self.aac.por(&pcm, q, f)
    }
}

// tudo junto ------------------------------------------------------------------------
pub struct Conta { pub quadros: AtomicU64, pub perdidos: AtomicU64, pub us: AtomicU64 }
pub static CONTA: Conta = Conta { quadros: AtomicU64::new(0), perdidos: AtomicU64::new(0), us: AtomicU64::new(0) };
pub enum Fim { Parou, Mudou, Erro(String) }
fn medida(w: u32, h: u32, alt: u32) -> (u32, u32) { let (w, h) = if alt == 0 || alt >= h { (w, h) } else { ((w as f64 * alt as f64 / h as f64).round() as u32, alt) }; ((w & !1).max(64), (h & !1).max(64)) }
/// Grava a tela que tem o ponto `px,py` (ou so a area) ate `vivo` cair. `relogio` da o tempo do video; `None` e pausa.
/// `ficha` recebe o formato assim que ele e conhecido, antes do primeiro quadro.
#[allow(clippy::too_many_arguments)]
pub fn rodar(px: i32, py: i32, area: Option<[i32; 4]>, segue: Option<&dyn Fn() -> Option<[i32; 4]>>, a: &Aj, relogio: &dyn Fn() -> Option<f64>, vivo: &Arc<AtomicBool>, ficha: &mut dyn FnMut(mp4::Trilha), sai: &mut dyn FnMut(Dado)) -> Fim {
    let er = |e: windows::core::Error| Fim::Erro(format!("{} {}", e.code(), e.message()));
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        if let Err(e) = MFStartup(MF_VERSION, MFSTARTUP_FULL) { return er(e); }
        let mut n = 0u32;
        let _ = AvSetMmThreadCharacteristicsW(w!("Capture"), &mut n);
        SO_CPU.store(presa(&prova()), Relaxed); // ja se sabe que a placa esta presa: nem espera por ela
        let mut achada = Tela::nova(px, py);
        for _ in 0..6 { if achada.is_ok() || !vivo.load(Relaxed) { break; } std::thread::sleep(Duration::from_millis(400)); achada = Tela::nova(px, py); } // logo depois de ligar um monitor o Windows ainda esta arrumando as telas
        if let (Err(e), Some(_)) = (&achada, segue) { anotar(&format!("esse monitor nao deu para copiar ({}): usando o principal", e.message())); achada = Tela::nova(10, 10); }
        let mut tela = match achada { Ok(t) => t, Err(e) => return Fim::Erro(format!("tela: {} {}", e.code(), e.message())) };
        // 120 num monitor de 73 Hz so repete quadros fora de hora: acompanha o monitor
        let hz = { let mut n = tela.o.GetDesc().map(|d| d.DeviceName).unwrap_or_default(); n[31] = 0; let mut d = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() }; if EnumDisplaySettingsW(windows::core::PCWSTR(n.as_ptr()), ENUM_CURRENT_SETTINGS, &mut d).as_bool() { d.dmDisplayFrequency } else { 0 } };
        let fps = if hz >= 30 && a.fps > hz { hz } else { a.fps };
        let corte = |t: &Tela, area: Option<[i32; 4]>| { let (tw, th) = t.medida(); area.map_or(RECT { left: 0, top: 0, right: tw as i32, bottom: th as i32 }, |[x, y, w, h]| RECT { left: (x - t.x).clamp(0, tw as i32 - 64), top: (y - t.y).clamp(0, th as i32 - 64), right: (x - t.x + w).clamp(64, tw as i32), bottom: (y - t.y + h).clamp(64, th as i32) }) };
        // `segue`: o video tem o tamanho da tela e so o pedaco mostrado muda. Assim nada recomeca quando o jogo muda de janela
        let mut area = if let Some(f) = segue { f() } else { area };
        let q = corte(&tela, if segue.is_some() { None } else { area });
        let (w, h) = medida((q.right - q.left) as u32, (q.bottom - q.top) as u32, a.alt);
        let mut tr = match Troca::nova(&tela.p, &tela.pronta, corte(&tela, area), w, h, fps) { Ok(t) => t, Err(e) => return Fim::Erro(format!("conversao: {} {}", e.code(), e.message())) };
        let mut cod = match Cod::novo(&tela.p, w, h, fps, taxa(a, w, h), a.mbps > 0, None, SO_CPU.load(Relaxed)) { Ok(c) => c, Err(e) => return Fim::Erro(e) };
        anotar(&format!("gravando {w}x{h} a {} quadros, {} Mb/s, com {} na {}", fps, taxa(a, w, h) / 1_000_000, cod.nome, tela.p.nome()));
        let viva = Arc::new(AtomicBool::new(true));
        struct Solta(Arc<AtomicBool>); impl Drop for Solta { fn drop(&mut self) { self.0.store(false, Relaxed); } }
        let _s = Solta(viva.clone());
        let mut mesa = None;
        if a.som || a.mic { match Aac::novo() { Ok(aac) => { let m = Mesa { a: Default::default(), b: Default::default(), aac, n: 0, z: relogio().unwrap_or(0.0), vol: (a.vol, a.vol_mic) }; if a.som { ouvir(false, m.a.clone(), viva.clone()); } if a.mic { ouvir(true, m.b.clone(), viva.clone()); } mesa = Some(m); } Err(e) => anotar(&format!("sem som: {} {}", e.code(), e.message())) } }
        let d = 1.0 / fps as f64;
        let (mut prox, mut ult, mut avisou) = (0.0f64, -9.0f64, false);
        let mut vivo_em = -9.0f64;
        let (mut saiu, mut primeiro) = (false, None::<f64>);
        let (mut olhei, mut parada) = (agora(), None::<f64>);
        while vivo.load(Relaxed) {
            let Some(t) = relogio() else { std::thread::sleep(Duration::from_millis(20)); continue };
            if t < prox { std::thread::sleep(Duration::from_secs_f64((prox - t).min(0.02))); continue; }
            let q0 = agora();
            prox = ((t / d).floor() + 1.0) * d;
            let mut mudou = match tela.pegar(a.cursor) {
                Ok(m) => { if m { parada = None; } if tela.sem.is_some_and(|i| agora() - i > 1.5) { anotar("a tela mudou (monitor ligado ou desligado): abrindo de novo"); return Fim::Mudou; } m }
                Err(_) => { // outra resolucao ou outro formato: tenta de novo por um tempo, sem perder o que ja esta guardado
                    let i = *parada.get_or_insert_with(agora);
                    if agora() - i > 20.0 { return Fim::Mudou; }
                    std::thread::sleep(Duration::from_millis(120));
                    if tela.refazer().is_ok() { if let Ok(n) = Troca::nova(&tela.p, &tela.pronta, corte(&tela, area), w, h, fps) { tr = n; } }
                    false
                }
            };
            if let (Some(f), true) = (segue, agora() - olhei > 0.25) { olhei = agora(); let n = f(); if n != area { if let Ok(x) = Troca::nova(&tela.p, &tela.pronta, corte(&tela, n), w, h, fps) { tr = x; area = n; mudou = tela.tem; } } }
            let mut prontos = vec![];
            if let Err(e) = cod.colher(&mut |p| prontos.push(p)) { return er(e); }
            // tela parada quase nao gasta: so um quadro de vez em quando
            // com movimento, um quadro em cada batida, mesmo repetido: editores como o CapCut precisam do ritmo certo
            if mudou { vivo_em = t; }
            if tela.tem && (mudou || t - vivo_em < 0.4 || t - ult > 0.25) {
                if cod.cabe() && cod.dentro < 10 {
                    let r = tr.fazer(&tela.p).and_then(|x| cod.entra(&tela.p, &x, h, t, d));
                    if let Err(e) = r { return er(e); }
                    ult = t;
                    CONTA.quadros.fetch_add(1, Relaxed);
                    if let Err(e) = cod.colher(&mut |p| prontos.push(p)) { return er(e); }
                } else { CONTA.perdidos.fetch_add(1, Relaxed); }
            }
            // entrou imagem e nao saiu nada: a placa travou (outro programa usando, ou driver preso)
            if !prontos.is_empty() { saiu = true; }
            if cod.dentro > 0 && primeiro.is_none() { primeiro = Some(agora()); }
            if !saiu && !SO_CPU.load(Relaxed) && primeiro.is_some_and(|i| agora() - i > 3.0) {
                SO_CPU.store(true, Relaxed);
                anotar(&format!("{} nao respondeu em 3 s: passando para o processador", cod.nome));
                match Cod::novo(&tela.p, w, h, fps, taxa(a, w, h).min(30_000_000), false, Some(0), true) { Ok(c) => { std::mem::forget(std::mem::replace(&mut cod, c)); } Err(e) => return Fim::Erro(e) }
            }
            for p in prontos { if !avisou && !cod.sps.is_empty() && !cod.pps.is_empty() { avisou = true; ficha(mp4::ficha_video(w, h, &cod.sps, &cod.pps)); } if avisou { sai(Dado::Video(p)); } }
            if let Some(m) = &mut mesa { if let Err(e) = m.andar(t, &mut |p| sai(Dado::Som(p))) { anotar(&format!("som parou: {} {}", e.code(), e.message())); mesa = None; } }
            CONTA.us.fetch_add(((agora() - q0) * 1e6) as u64, Relaxed);
        }
        // o que ainda estava dentro do codificador
        for _ in 0..20 { if cod.dentro == 0 { break; } std::thread::sleep(Duration::from_millis(8)); let _ = cod.colher(&mut |p| if avisou { sai(Dado::Video(p)) }); }
        Fim::Parou
    }
}
/// Gravacao comum, direto para um arquivo. `Err` antes de gravar algo: quem chamou usa o jeito antigo.
pub fn gravar_em(arq: &Path, area: [i32; 4], a: &Aj, relogio: &dyn Fn() -> Option<f64>, vivo: &Arc<AtomicBool>) -> Result<(), String> {
    let mut e: Option<mp4::Escritor> = None;
    let mut ruim = None;
    let com = a.som || a.mic;
    let mut fc = None;
    let mut formato: Option<mp4::Trilha> = None;
    let mut tentou = 0;
    let r = loop {
        let mut outro = false;
        let r = rodar(area[0] + area[2] / 2, area[1] + area[3] / 2, Some(area), None, a, relogio, vivo, &mut |f| fc_por(&FICHA, f), &mut |d| {
            if let Some(f) = FICHA.lock().unwrap().take() {
                match &formato { Some(v) if !v.igual(&f) => { outro = true; vivo.store(false, Relaxed); } _ => {} }
                if formato.is_none() { formato = Some(f.clone()); if e.is_none() && ruim.is_none() { match mp4::Escritor::novo(arq, f, com) { Ok(x) => e = Some(x), Err(x) => ruim = Some(x.to_string()) } } }
            }
            if outro { return; }
            if let Some(x) = &mut e { let r = match &d { Dado::Video(p) => x.por(false, p), Dado::Som(p) => x.por(true, p) }; if let Err(q) = r { ruim = Some(q.to_string()); vivo.store(false, Relaxed); } }
        });
        tentou += 1;
        if matches!(r, Fim::Mudou) && vivo.load(Relaxed) && !outro && tentou < 40 { continue; } // mudou a tela: segue no mesmo arquivo
        break r;
    };
    if let Fim::Erro(x) = r { fc = Some(x); }
    match e { Some(x) => x.fim().map(|_| ()).map_err(|q| q.to_string()).and(ruim.map_or(Ok(()), Err)), None => { let _ = std::fs::remove_file(arq); Err(ruim.or(fc).unwrap_or("a tela não deu imagem".into())) } }
}
static FICHA: Mutex<Option<mp4::Trilha>> = Mutex::new(None);
fn fc_por(m: &Mutex<Option<mp4::Trilha>>, f: mp4::Trilha) { *m.lock().unwrap() = Some(f); }

// processo dos clipes -----------------------------------------------------------------
#[derive(Default)] struct Anel { v: VecDeque<Pac>, s: VecDeque<Pac>, ficha: Option<mp4::Trilha>, fps: f64 }
impl Anel {
    fn por(&mut self, d: Dado, seg: f64) {
        let t = match d { Dado::Video(p) => { let t = p.t; self.v.push_back(p); t } Dado::Som(p) => { let t = p.t; self.s.push_back(p); t } };
        // sai um grupo inteiro por vez, para o que fica sempre comecar num quadro completo
        while let Some(i) = self.v.iter().skip(1).position(|p| p.chave).map(|i| i + 1) { if self.v[i].t < t - seg - 0.2 { self.v.drain(..i); } else { break; } }
        let v0 = self.v.front().map_or(t - seg - 2.0, |p| p.t);
        while self.s.front().is_some_and(|p| p.t < v0 - 0.1) { self.s.pop_front(); }
    }
}
/// Pedaco da tela que e do jogo agora.
static AREA: Mutex<Option<[i32; 4]>> = Mutex::new(None);
/// Quantos segundos guardar: muda na hora, sem recomecar.
static SEG: AtomicU64 = AtomicU64::new(0);
static ANEL: Mutex<Option<Anel>> = Mutex::new(None);
static NOME: Mutex<String> = Mutex::new(String::new()); // jogo ou programa da frente
static SALVANDO: AtomicU32 = AtomicU32::new(0);
fn relogio() -> Option<f64> { Some(agora()) }
pub fn pasta(c: &Value) -> PathBuf { captura::pasta(c, true).join("Clipes") }
fn limpo(s: &str) -> String { let s: String = s.chars().map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { ' ' } else { c }).collect(); let s = s.trim().trim_end_matches('.').trim().to_string(); if s.is_empty() { "Área de trabalho".into() } else { s.chars().take(60).collect() } }
/// Dois toques curtos: da para saber que salvou sem tirar o olho do jogo.
fn toque(bom: bool) {
    static mut W: Vec<u8> = vec![];
    let n = 48000 * 26 / 100;
    let mut o = Vec::with_capacity(n * 2 + 44);
    o.extend(b"RIFF"); o.extend((n as u32 * 2 + 36).to_le_bytes()); o.extend(b"WAVEfmt "); o.extend(16u32.to_le_bytes()); o.extend([1, 0, 1, 0]); o.extend(48000u32.to_le_bytes()); o.extend(96000u32.to_le_bytes()); o.extend([2, 0, 16, 0]); o.extend(b"data"); o.extend((n as u32 * 2).to_le_bytes());
    let (f1, f2) = if bom { (880.0, 1318.5) } else { (440.0, 330.0) };
    for i in 0..n { let t = i as f32 / 48000.0; let nota = |f: f32, d: f32| if t < d { 0.0 } else { let q = t - d; (q * f * std::f32::consts::TAU).sin() * (-q * 22.0).exp() * (q * 400.0).min(1.0) }; o.extend((((nota(f1, 0.0) + nota(f2, 0.09)) * 0.22).clamp(-1.0, 1.0) * 32767.0).to_i16().to_le_bytes()); }
    #[allow(static_mut_refs)] unsafe { let _ = PlaySoundW(None, None, SND_ASYNC); W = o; let _ = PlaySoundW(windows::core::PCWSTR(W.as_ptr() as *const u16), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT); }
}
trait I16 { fn to_i16(self) -> i16; } impl I16 for f32 { fn to_i16(self) -> i16 { self as i16 } }
fn recado(bom: bool, s: &str) { crate::fundo::eu(&["--clipe-aviso", if bom { "bom" } else { "ruim" }, s]); }
fn salvar(c: Value, seg: f64) {
    if SALVANDO.swap(1, Relaxed) != 0 { return; }
    let ag = agora();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(180)); // o som dos ultimos instantes ainda esta chegando
        let (f, v, s, fps) = { let a = ANEL.lock().unwrap(); match &*a { Some(a) if a.ficha.is_some() => (a.ficha.clone().unwrap(), a.v.iter().cloned().collect::<Vec<_>>(), a.s.iter().cloned().collect::<Vec<_>>(), a.fps), _ => { drop(a); SALVANDO.store(0, Relaxed); toque(false); return recado(false, "Ainda não há nada guardado\nO replay começa quando o jogo abre"); } } };
        let v: Vec<Pac> = v.into_iter().filter(|p| p.t <= ag).collect();
        let s: Vec<Pac> = s.into_iter().filter(|p| p.t <= ag).collect();
        let nome = limpo(&NOME.lock().unwrap());
        let d = pasta(&c).join(&nome);
        let _ = std::fs::create_dir_all(&d);
        let arq = captura::nome_novo(&d, &nome, "mp4");
        let r = mp4::salvar(&arq, f, &v, &s, ag - seg, fps);
        SALVANDO.store(0, Relaxed);
        match r {
            Ok(t) => { let mb = std::fs::metadata(&arq).map_or(0, |m| m.len()) as f64; anotar(&format!("clipe de {t:.1} s, {:.0} MB, {:.0} Mb/s de verdade, em {:.0} ms: {}", mb / 1048576.0, mb * 8.0 / 1e6 / t.max(0.1), (agora() - ag) * 1000.0 - 180.0, arq.display())); if c["gr_bip"] != false { toque(true); } recado(true, &format!("Clipe salvo\n{t:.0} s de {nome}")); }
            Err(e) => { anotar(&format!("clipe nao salvou: {e}")); let _ = std::fs::remove_file(&arq); toque(false); recado(false, "O clipe não salvou\nVeja se há espaço no disco"); }
        }
    });
}
/// A parte de dentro da janela do jogo, na tela. `None` quando ela ja e a tela toda.
fn area_do(h: HWND) -> Option<[i32; 4]> {
    use windows::Win32::Graphics::Gdi::*;
    unsafe {
        let mut c = RECT::default();
        GetClientRect(h, &mut c).ok()?;
        let mut p = POINT::default();
        let _ = ClientToScreen(h, &mut p);
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() { return None; }
        let m = mi.rcMonitor;
        let (x, y, d, b) = (p.x.max(m.left), p.y.max(m.top), (p.x + c.right).min(m.right), (p.y + c.bottom).min(m.bottom));
        let (w, a) = ((d - x) & !1, (b - y) & !1);
        if w < 320 || a < 240 || w >= m.right - m.left - 2 && a >= m.bottom - m.top - 2 { None } else { Some([x, y, w, a]) }
    }
}
fn mandar(m: u32) -> bool { unsafe { FindWindowW(w!("VisualCleanClipes"), None).is_ok_and(|h| !h.is_invalid() && PostMessageW(Some(h), WM_APP + m, WPARAM(0), LPARAM(0)).is_ok()) } }
/// A tecla de clipar.
pub fn clipar() { if !mandar(1) { if regras::ler()["gr_on"] == true { ligar(); recado(false, "O replay estava fechado\nAbri de novo. Tente em alguns segundos"); } else { recado(false, "O replay está desligado\nLigue no painel de captura"); } } }
pub fn ligar() { if !rodando() { crate::fundo::eu(&["--clipes"]); } }
pub fn rodando() -> bool { #[cfg(feature = "teste")] if crate::ajustes::dados().join("finge_replay").exists() { return true; } unsafe { FindWindowW(w!("VisualCleanClipes"), None).is_ok_and(|h| !h.is_invalid()) } }
extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT { if m == WM_APP + 1 { let c = regras::ler(); let s = aj(&c).seg; salvar(c, s); return LRESULT(0); } unsafe { DefWindowProcW(h, m, wp, lp) } }
fn hora_cfg() -> Option<std::time::SystemTime> { std::fs::metadata(crate::ajustes::dados().join("papel_ajustes.json")).and_then(|m| m.modified()).ok() }
pub fn estado() -> Value { std::fs::read_to_string(crate::ajustes::dados().join("clipes_estado.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({})) }
fn dizer_estado(v: Value) { let _ = std::fs::write(crate::ajustes::dados().join("clipes_estado.json"), v.to_string()); }
/// `--clipes`: fica gravando na memoria enquanto a opcao estiver ligada.
pub fn abrir() {
    unsafe {
        let _m = CreateMutexW(None, false, w!("VisualClean_clipes"));
        if GetLastError() == ERROR_ALREADY_EXISTS { return; }
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let _ = windows::Win32::Media::timeBeginPeriod(1);
        let i = GetModuleHandleW(None).unwrap();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: i.into(), lpszClassName: w!("VisualCleanClipes"), ..Default::default() });
        let _h = CreateWindowExW(WS_EX_TOOLWINDOW, w!("VisualCleanClipes"), w!(""), WS_POPUP, 0, 0, 0, 0, None, None, Some(i.into()), None);
        let exe = crate::fundo::hora_exe();
        let (mut c, mut hora) = (regras::ler(), hora_cfg());
        let mut m = MSG::default();
        let (mut fio, mut vivo): (Option<std::thread::JoinHandle<()>>, Arc<AtomicBool>) = (None, Arc::new(AtomicBool::new(false)));
        let (mut usado, mut volta, mut quieto, mut falhas, mut espera): (Option<Aj>, u32, u32, u32, f64) = (None, 0, 0, 0, 0.0);
        let mut gira = (0f64, 0f64);
        // em jogo, so o pedaco da tela que e dele; fora, a tela inteira
        let (mut onde, mut novo, mut firme): (Option<[i32; 4]>, Option<[i32; 4]>, u32) = (None, None, 0);
        static ERRO: Mutex<Option<String>> = Mutex::new(None);
        loop {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); }
            let _ = MsgWaitForMultipleObjects(None, false, 500, QS_ALLINPUT);
            volta += 1;
            if hora_cfg() != hora { hora = hora_cfg(); c = regras::ler(); falhas = 0; espera = 0.0; }
            if c["gr_on"] != true || exe.is_some() && volta % 6 == 0 && crate::fundo::hora_exe().is_some_and(|x| Some(x) != exe) { break; }
            let a = aj(&c);
            crate::aparelhos::usar(&c);
            let fixa = crate::aparelhos::tela(&a.tela); // monitor escolhido a dedo
            // de quem e o clipe: o programa da frente
            let f = win::frente();
            let nosso = f.is_invalid() || win::pid(f) == std::process::id() || win::da_mesa(f) || regras::classe(f).starts_with("VisualClean");
            if !nosso { let e = win::exe(f); let n = win::nome_app(&e); if !n.is_empty() { *NOME.lock().unwrap() = n; } }
            let cheia = !nosso && win::tela_cheia();
            let joga = !nosso && !win::minimizada(f) && (cheia && !navegador(&win::exe(f)) || jogo(&win::exe(f)));
            quieto = if joga { 0 } else { quieto.saturating_add(1) };
            let quer = (!a.jogos || quieto < 20) && agora() > espera; // 10 s de tolerancia para um Alt+Tab
            // saiu do jogo e nao clipou: devolve a memoria depois de 40 s
            if a.jogos && quieto > 100 && fio.is_none() && SALVANDO.load(Relaxed) == 0 { let mut g = ANEL.lock().unwrap(); if g.is_some() { *g = None; usado = None; dizer_estado(json!({"grava": false, "seg": 0, "mb": 0})); let _ = windows::Win32::System::ProcessStatus::K32EmptyWorkingSet(GetCurrentProcess()); } }
            let quero = if joga && fixa.is_some_and(|m| { let q = win::retangulo(f); let (x, y) = ((q.left + q.right) / 2, (q.top + q.bottom) / 2); x < m.left || x >= m.right || y < m.top || y >= m.bottom }) { None } else if joga { area_do(f) } else if quieto > 20 { None } else { novo };
            if quero != novo { novo = quero; firme = 0; } else { firme += 1; }
            let trocou = novo != onde && firme >= 3;
            if trocou { onde = novo; *AREA.lock().unwrap() = onde; }
            SEG.store(a.seg.to_bits(), Relaxed);
            // tempo e "quando guardar" nao mexem no video: so o resto obriga a comecar outro
            let so_video = |a: &Aj| Aj { seg: 0.0, jogos: false, ..a.clone() };
            let mudou = usado.as_ref().is_some_and(|u| so_video(u) != so_video(&a));
            let morreu = fio.as_ref().is_some_and(|f| f.is_finished());
            if (mudou || !quer || morreu) && fio.is_some() {
                vivo.store(false, Relaxed);
                let _ = fio.take().unwrap().join();
                if let Some(e) = ERRO.lock().unwrap().take() { falhas += 1; espera = agora() + (falhas as f64 * 4.0).min(60.0); anotar(&format!("parou: {e}")); if falhas == 3 { dizer_estado(json!({"erro": e})); } }
                if mudou { *ANEL.lock().unwrap() = None; }
            }
            if quer && fio.is_none() && agora() > espera {
                vivo = Arc::new(AtomicBool::new(true));
                // voltou logo depois de uma parada curta: continua o que ja estava guardado
                { let mut g = ANEL.lock().unwrap(); if !g.as_ref().and_then(|x| x.v.back()).is_some_and(|p| agora() - p.t < 6.0) { *g = Some(Anel { fps: a.fps as f64, ..Default::default() }); } }
                usado = Some(a.clone());
                let q = if let Some(m) = fixa { m } else if nosso { win::principal() } else { win::retangulo(f) };
                let (px, py, v) = ((q.left + q.right) / 2, (q.top + q.bottom) / 2, vivo.clone());
                fio = Some(std::thread::spawn(move || {
                    let r = rodar(px, py, None, Some(&|| *AREA.lock().unwrap()), &a, &relogio, &v, &mut |f| if let Some(x) = &mut *ANEL.lock().unwrap() { if x.ficha.as_ref().is_some_and(|v| !v.igual(&f)) { x.v.clear(); x.s.clear(); } x.ficha = Some(f); }, &mut |d| if let Some(x) = &mut *ANEL.lock().unwrap() { x.por(d, f64::from_bits(SEG.load(Relaxed))); });
                    if let Fim::Erro(e) = r { *ERRO.lock().unwrap() = Some(e); }
                }));
            }
            if volta % 4 == 0 { let g = ANEL.lock().unwrap(); if let Some(x) = &*g { if let (Some(p), Some(u)) = (x.v.front(), x.v.back()) { let b: usize = x.v.iter().chain(&x.s).map(|p| p.d.len()).sum(); let tem = u.t - p.t; if gira.0 == 0.0 || tem < gira.1 - 2.0 { gira.0 = p.t; } gira.1 = tem; /* desde quando grava sem parar: o contador do painel da voltas com isto */ if falhas < 3 { dizer_estado(json!({"seg": tem.round(), "desde": gira.0, "mb": b >> 20, "nome": *NOME.lock().unwrap(), "jogo": quieto < 20, "grava": fio.is_some()})); } } } }
            if volta % 600 == 0 { let (q, p, us) = (CONTA.quadros.swap(0, Relaxed), CONTA.perdidos.swap(0, Relaxed), CONTA.us.swap(0, Relaxed)); if q > 0 { anotar(&format!("5 min: {q} quadros, {p} perdidos, {:.2} ms de processador por quadro", us as f64 / q as f64 / 1000.0)); } }
        }
        vivo.store(false, Relaxed);
        if let Some(f) = fio { let _ = f.join(); }
        for _ in 0..50 { if SALVANDO.load(Relaxed) == 0 { break; } std::thread::sleep(Duration::from_millis(100)); }
        let _ = std::fs::remove_file(crate::ajustes::dados().join("clipes_estado.json"));
    }
}
fn arq_prova() -> PathBuf { crate::ajustes::dados().join("clipes_prova.json") }
pub fn prova() -> Value { std::fs::read_to_string(arq_prova()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({})) }
/// Minuto em que o PC foi ligado: reiniciar solta um codificador preso, entao a prova vale so ate la.
fn ligou() -> i64 { let a = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64; (a - unsafe { windows::Win32::System::SystemInformation::GetTickCount64() } as i64 / 1000) / 60 }
/// Os monitores ligados agora. Com um monitor virtual (spacedesk), o codificador da placa pode ficar ocupado.
fn monitores() -> String { crate::regras::telas().iter().map(|r| format!("{}x{}+{}", r.right - r.left, r.bottom - r.top, r.left)).collect::<Vec<_>>().join(" ") }
fn presa(p: &Value) -> bool { p["cpu"] == true && p["telas"] == monitores().as_str() && (p["ligou"].as_i64().unwrap_or(0) - ligou()).abs() <= 3 }
pub fn falta_prova() -> bool { let p = prova(); p["versao"] != env!("CARGO_PKG_VERSION") || p["cpu"] == true && !presa(&p) }
/// Uma vez por versao, num processo separado: se o driver cair, so ele cai.
pub fn fazer_prova() {
    let g = |v: Value| { let _ = std::fs::write(arq_prova(), v.to_string()); };
    g(json!({"versao": env!("CARGO_PKG_VERSION"), "ok": false, "texto": "não terminou"}));
    let r = provar();
    anotar(&match &r { Ok(s) => format!("prova {}: {s}", env!("CARGO_PKG_VERSION")), Err(e) => format!("prova {} falhou: {e}", env!("CARGO_PKG_VERSION")) });
    if let Ok(s) = &r { g(json!({"versao": env!("CARGO_PKG_VERSION"), "melhorias": 0, "ok": true, "texto": s.split(':').next().unwrap_or("")})); } // se uma melhoria derrubar o programa, o basico continua valendo
    let m = if r.as_ref().is_ok_and(|s| !s.contains("pelo processador")) { escolher() } else { 0 };
    g(json!({"versao": env!("CARGO_PKG_VERSION"), "melhorias": m, "cpu": r.as_ref().is_ok_and(|s| s.contains("pelo processador")), "ligou": ligou(), "telas": monitores(), "ok": r.is_ok(), "texto": match r { Ok(s) => s.split(':').next().unwrap_or("").to_string(), Err(e) => e }}));
}
/// Confere o codificador com quadros inventados, sem olhar a tela: serve para saber se este PC da conta.
pub fn provar() -> Result<String, String> { provar2(false).or_else(|e| { anotar(&format!("a placa falhou na prova: {e}")); let (t, r) = std::sync::mpsc::channel(); std::thread::spawn(move || { let _ = t.send(provar2(true)); }); r.recv_timeout(Duration::from_secs(25)).unwrap_or(Err("travou".into())).map(|s| format!("{s} (pelo processador)")) }) }
fn provar2(cpu: bool) -> Result<String, String> {
    let er = |e: windows::core::Error| format!("{} {}", e.code(), e.message());
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(er)?;
        let p = Placa::da_tela().map_err(|e| format!("placa: {}", er(e)))?;
        let (w, h, fps) = (1920u32, 1080u32, 60u32);
        let t = p.tex(w, h, DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0, 0, 0).map_err(er)?;
        let mut v = None;
        p.d.CreateRenderTargetView(&t, None, Some(&mut v)).map_err(er)?;
        let mut tr = Troca::nova(&p, &t, RECT { left: 0, top: 0, right: w as i32, bottom: h as i32 }, w, h, fps).map_err(|e| format!("conversao: {}", er(e)))?;
        let mut cod = Cod::novo(&p, w, h, fps, 20_000_000, false, Some(0), cpu)?;
        let mut l = vec![];
        let i = agora();
        let mut n = 0;
        while n < 120 && agora() - i < 8.0 {
            cod.colher(&mut |p| l.push(p)).map_err(er)?;
            if !cod.cabe() || cod.dentro >= 10 { std::thread::sleep(Duration::from_millis(1)); continue; }
            let k = n as f32 / 120.0;
            p.c.ClearRenderTargetView(v.as_ref().unwrap(), &[k, 0.3, 1.0 - k, 1.0]);
            let x = tr.fazer(&p).map_err(|e| format!("conversao: {}", er(e)))?;
            cod.entra(&p, &x, h, n as f64 / fps as f64, 1.0 / fps as f64).map_err(|e| format!("entrada: {}", er(e)))?;
            n += 1;
        }
        for _ in 0..60 { if l.len() >= n { break; } std::thread::sleep(Duration::from_millis(5)); cod.colher(&mut |p| l.push(p)).map_err(er)?; }
        let g = (agora() - i) * 1000.0;
        if l.is_empty() || cod.sps.is_empty() { return Err(format!("{} nao devolveu imagem ({n} quadros entraram)", cod.nome)); }
        let mut aac = Aac::novo().map_err(|e| format!("som: {}", er(e)))?;
        let mut s = vec![];
        for k in 0..100 { aac.por(&[0i16; 1920], k as f64 * 0.02, &mut |p| s.push(p)).map_err(|e| format!("som: {}", er(e)))?; }
        let arq = std::env::temp_dir().join("gustavo-prova.mp4");
        let d = mp4::salvar(&arq, mp4::ficha_video(w, h, &cod.sps, &cod.pps), &l, &s, 0.5, fps as f64).map_err(|e| e.to_string())?;
        // le de volta com o leitor do Windows: prova que o arquivo toca
        let lei = crate::video::Leitor::novo(&arq).map_err(|e| format!("o arquivo de prova nao abriu: {}", er(e)))?;
        let mut ab = 0; while lei.proximo().is_some() && ab < 500 { ab += 1; }
        let _ = std::fs::remove_file(&arq);
        Ok(format!("{}: {} de {n} quadros em {g:.0} ms, {} inteiros, {} blocos de som, arquivo de {d:.2} s com {ab} quadros", cod.nome, l.len(), l.iter().filter(|p| p.chave).count(), s.len()))
    }
}
/// Mede a taxa que a placa entrega de verdade, so com os ajustes que ela sempre aceitou.
/// Nivel, QP minimo e capricho ficam de fora: na RX 580 a primeira prova com eles deixou o codificador preso ate reiniciar o PC.
pub fn escolher() -> u32 {
    let n: Vec<String> = [15_000_000u32, 40_000_000, 80_000_000].iter().map(|t| match medir(0, *t) { Ok(m) => format!("{} pedidos dao {:.0} Mb/s, {:.1} dB", t / 1_000_000, m.0, m.1), Err(e) => format!("{}: {e}", t / 1_000_000) }).collect();
    anotar(&format!("taxa: {}", n.join("; ")));
    0
}
/// Numa linha separada e com prazo: um ajuste que o driver nao aceita pode prender a chamada para sempre.
fn medir(m: u32, taxa: u32) -> Result<(f64, f64), String> { let (t, r) = std::sync::mpsc::channel(); std::thread::spawn(move || unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); let _ = t.send(medir2(m, taxa)); }); r.recv_timeout(Duration::from_secs(9)).unwrap_or(Err("travou".into())) }
unsafe fn medir2(m: u32, taxa: u32) -> Result<(f64, f64), String> {
    let er = |e: windows::core::Error| e.message();
    let (w, h, fps) = (1280u32, 720u32, 60u32);
    let p = Placa::da_tela().map_err(er)?;
    let mut x = 0x2545f491u32;
    let grao: Vec<u8> = (0..1024 * 1024).map(|_| { x ^= x << 13; x ^= x >> 17; x ^= x << 5; (x >> 24) as u8 }).collect();
    let mut ts = vec![];
    for k in 0..6usize {
        let mut b = vec![0u8; (w * h * 4) as usize];
        for y in 0..h as usize { for c in 0..w as usize {
            let u = c + k * 6;
            let v = 128.0 + 60.0 * ((u as f32 * 0.021).sin() * (y as f32 * 0.017).cos()) + if (u / 40 + y / 40) % 2 == 0 { 22.0 } else { -22.0 } + (grao[(y / 2 % 1024) * 1024 + u / 2 % 1024] as f32 - 128.0) * 0.22;
            let v = v.clamp(16.0, 239.0) as u8; let i = (y * w as usize + c) * 4;
            b[i] = v; b[i + 1] = v; b[i + 2] = v; b[i + 3] = 255;
        } }
        let t = p.tex(w, h, DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0, 0, 0).map_err(er)?;
        p.c.UpdateSubresource(&t, 0, None, b.as_ptr() as *const _, w * 4, 0);
        let c = Troca::nova(&p, &t, RECT { left: 0, top: 0, right: w as i32, bottom: h as i32 }, w, h, fps).map_err(er)?;
        ts.push((b, t, c));
    }
    let mut cod = Cod::novo(&p, w, h, fps, taxa, true, Some(m), false)?;
    let (mut l, i, mut n) = (vec![], agora(), 0u32);
    while n < 90 && agora() - i < 2.5 {
        cod.colher(&mut |p| l.push(p)).map_err(er)?;
        if !cod.cabe() || cod.dentro >= 10 { std::thread::sleep(Duration::from_millis(1)); continue; }
        let k = n as usize % ts.len();
        let y = ts[k].2.fazer(&p).map_err(er)?;
        cod.entra(&p, &y, h, n as f64 / fps as f64, 1.0 / fps as f64).map_err(er)?;
        n += 1;
    }
    for _ in 0..80 { if l.len() >= n as usize { break; } std::thread::sleep(Duration::from_millis(5)); cod.colher(&mut |p| l.push(p)).map_err(er)?; }
    if n < 90 || l.len() < 85 || cod.sps.is_empty() { return Err(format!("{} de {n} quadros", l.len())); }
    let mb = l.iter().map(|p| p.d.len()).sum::<usize>() as f64 * 8.0 / 1e6 / (l.len() as f64 / fps as f64);
    let arq = std::env::temp_dir().join("gustavo-prova2.mp4");
    mp4::salvar(&arq, mp4::ficha_video(w, h, &cod.sps, &cod.pps), &l, &[], 0.0, fps as f64).map_err(|e| e.to_string())?;
    let le = crate::video::Leitor::novo(&arq).map_err(er)?;
    let (mut e, mut c) = (0f64, 0u32);
    while let Some((t, s)) = le.proximo() {
        let k = (t * fps as f64).round() as i64;
        if k < 20 || k % 7 != 0 { continue; }
        let Some(q) = le.quadro(&s, w as usize, h as usize) else { continue };
        let o = &ts[k as usize % ts.len()].0;
        for i in (1..o.len().min(q.px.len())).step_by(52) { let d = o[i] as f64 - q.px[i] as f64; e += d * d; c += 1; }
        if k > 84 { break; }
    }
    let _ = std::fs::remove_file(&arq);
    if c == 0 { return Err("nao deu para ler de volta".into()); }
    Ok((mb, 10.0 * (65025.0 / (e / c as f64).max(0.01)).log10()))
}
