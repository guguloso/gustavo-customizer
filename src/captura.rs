//! Print da tela: area, janela ou monitor, com lapis, seta, caixa e borrao. E o conta-gotas.
use crate::clipe::Imagem;
use crate::{gravador, ic, regras, ui::*};
use serde_json::Value;
use std::path::{Path, PathBuf};
use windows::core::{w, BOOL, HSTRING};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Direct2D::ID2D1Bitmap, Dwm::*, Gdi::*, Imaging::*};
use windows::Win32::System::{Com::{StructuredStorage::{CreateStreamOnHGlobal, GetHGlobalFromStream}, *}, DataExchange::*, LibraryLoader::GetModuleHandleW, Memory::*, Threading::CreateMutexW};
use windows::Win32::UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*};

pub struct Foto { pub x: i32, pub y: i32, pub w: i32, pub h: i32, pub px: Vec<u8> }
/// Copia um pedaco da tela.
pub fn fotografar(x: i32, y: i32, w: i32, h: i32) -> Foto {
    let mut i = Imagem::nova();
    i.medir(w, h);
    unsafe {
        let d = GetDC(None);
        let _ = BitBlt(i.dc, 0, 0, w, h, Some(d), x, y, ROP_CODE(SRCCOPY.0 | CAPTUREBLT.0));
        ReleaseDC(None, d);
        let _ = GdiFlush();
        let mut px = std::slice::from_raw_parts(i.px, (w * h * 4) as usize).to_vec();
        for p in px.chunks_exact_mut(4) { p[3] = 255; }
        Foto { x, y, w, h, px }
    }
}
/// Pasta das capturas: a escolhida, ou Imagens/Videos.
pub fn pasta(c: &Value, video: bool) -> PathBuf {
    let e = c[if video { "video_pasta" } else { "print_pasta" }].as_str().unwrap_or("");
    let p = if !e.is_empty() { PathBuf::from(e) } else {
        let b = unsafe { SHGetKnownFolderPath(if video { &FOLDERID_Videos } else { &FOLDERID_Pictures }, KF_FLAG_DEFAULT, None) }.ok().map(|p| { let s = unsafe { p.to_string() }.unwrap_or_default(); unsafe { CoTaskMemFree(Some(p.0 as *const _)) }; s }).filter(|s| !s.is_empty());
        b.map(PathBuf::from).unwrap_or_else(crate::ajustes::dados).join(crate::NOME)
    };
    let _ = std::fs::create_dir_all(&p);
    p
}
pub fn nome_novo(d: &Path, pre: &str, ext: &str) -> PathBuf {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let b = format!("{pre} {:04}-{:02}-{:02} {:02}h{:02}m{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
    (1..).map(|k| d.join(if k == 1 { format!("{b}.{ext}") } else { format!("{b} {k}.{ext}") })).find(|p| !p.exists()).unwrap()
}
pub fn codificar(px: &[u8], w: u32, h: u32, jpg: bool) -> windows::core::Result<Vec<u8>> {
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let s = CreateStreamOnHGlobal(HGLOBAL::default(), true)?;
        let e = f.CreateEncoder(if jpg { &GUID_ContainerFormatJpeg } else { &GUID_ContainerFormatPng }, std::ptr::null())?;
        e.Initialize(&s, WICBitmapEncoderNoCache)?;
        let mut q = None;
        e.CreateNewFrame(&mut q, std::ptr::null_mut())?;
        let q = q.unwrap();
        q.Initialize(None)?;
        q.SetSize(w, h)?;
        let mut fm = GUID_WICPixelFormat24bppBGR;
        q.SetPixelFormat(&mut fm)?;
        let b: Vec<u8> = px.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
        let st = (w * 3) as usize;
        q.WritePixels(h, st as u32, &b)?;
        q.Commit()?;
        e.Commit()?;
        let g = GetHGlobalFromStream(&s)?;
        let mut m = STATSTG::default();
        s.Stat(&mut m, STATFLAG_NONAME)?;
        let p = GlobalLock(g) as *const u8;
        let v = std::slice::from_raw_parts(p, m.cbSize as usize).to_vec();
        let _ = GlobalUnlock(g);
        Ok(v)
    }
}
unsafe fn por_area(fm: u32, b: &[u8]) { if let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, b.len()) { let p = GlobalLock(g) as *mut u8; if !p.is_null() { std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len()); let _ = GlobalUnlock(g); let _ = SetClipboardData(fm, Some(HANDLE(g.0))); } } }
fn abrir_area(h: HWND) -> bool { for _ in 0..12 { if unsafe { OpenClipboard(Some(h)) }.is_ok() { unsafe { let _ = EmptyClipboard(); } return true; } std::thread::sleep(std::time::Duration::from_millis(25)); } false }
fn copiar_foto(h: HWND, px: &[u8], w: u32, a: u32, png: &[u8]) -> bool {
    if !abrir_area(h) { return false; }
    let mut d = Vec::with_capacity(40 + px.len());
    d.extend(40u32.to_le_bytes()); d.extend((w as i32).to_le_bytes()); d.extend((a as i32).to_le_bytes()); d.extend(1u16.to_le_bytes()); d.extend(32u16.to_le_bytes()); d.extend([0; 24]);
    for l in px.chunks_exact(w as usize * 4).rev() { d.extend_from_slice(l); }
    unsafe { por_area(8, &d); por_area(RegisterClipboardFormatW(w!("PNG")), png); let _ = CloseClipboard(); }
    true
}
/// O proprio arquivo, como o Ctrl+C do Explorador: cola no Discord, numa pasta, num e-mail.
pub fn copiar_arquivo(h: HWND, p: &Path) -> bool { if !abrir_area(h) { return false; } let mut b = vec![]; for v in [20u32, 0, 0, 0, 1] { b.extend(v.to_le_bytes()); } b.extend(p.to_string_lossy().encode_utf16().chain([0, 0]).flat_map(|c| c.to_le_bytes())); unsafe { por_area(15, &b); let _ = CloseClipboard(); } true }
pub fn copiar_texto(h: HWND, s: &str) -> bool { if !abrir_area(h) { return false; } let b: Vec<u8> = s.encode_utf16().chain([0]).flat_map(|c| c.to_le_bytes()).collect(); unsafe { por_area(13, &b); let _ = CloseClipboard(); } true }

// janelas da tela, de cima para baixo -------------------------------
pub fn borda_de(h: HWND) -> RECT { let mut q = RECT::default(); unsafe { if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut q as *mut _ as *mut _, 16).is_err() || q.right <= q.left { let _ = GetWindowRect(h, &mut q); } } q }
fn janelas() -> Vec<RECT> {
    extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            let mut o = 0u32;
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut o as *mut _ as *mut _, 4);
            if IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() && o == 0 && GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT.0 == 0 && regras::classe(h) != "Progman" { let q = borda_de(h); if q.right - q.left > 40 && q.bottom - q.top > 24 { (*(l.0 as *mut Vec<RECT>)).push(q); } }
        }
        TRUE
    }
    let mut v: Vec<RECT> = vec![];
    unsafe { let _ = EnumWindows(Some(cb), LPARAM(&mut v as *mut _ as isize)); }
    v
}
pub fn monitor_do_rato() -> RECT { unsafe { let mut p = POINT::default(); let _ = GetCursorPos(&mut p); let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() }; let _ = GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut m); m.rcMonitor } }

// notas em cima do print --------------------------------------------
#[derive(Clone)]
enum Nota { Lapis(Vec<(f32, f32)>, u32), Seta((f32, f32), (f32, f32), u32), Caixa(R, u32), Borrao(R) }
fn entre(a: (f32, f32), b: (f32, f32)) -> R { r(a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs()) }
/// `d` e o deslocamento: na tela 0; na foto final, o canto da selecao.
fn desenhar_nota(u: &mut Ui, n: &Nota, f: &Foto, d: (f32, f32), g: f32) {
    let m = |p: (f32, f32)| (p.0 - d.0, p.1 - d.1);
    match n {
        Nota::Lapis(p, c) => u.trilha(&p.iter().map(|p| m(*p)).collect::<Vec<_>>(), Cor(*c, 1.0), g),
        Nota::Seta(a, b, c) => {
            let (a, b) = (m(*a), m(*b));
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let l = (dx * dx + dy * dy).sqrt().max(1.0);
            let (ux, uy, t) = (dx / l, dy / l, (g * 4.5).min(l * 0.6));
            u.trilha(&[a, b], Cor(*c, 1.0), g);
            u.trilha(&[(b.0 - t * (ux * 0.8 - uy * 0.62), b.1 - t * (uy * 0.8 + ux * 0.62)), b, (b.0 - t * (ux * 0.8 + uy * 0.62), b.1 - t * (uy * 0.8 - ux * 0.62))], Cor(*c, 1.0), g);
        }
        Nota::Caixa(q, c) => { let p = m((q.x, q.y)); u.borda(r(p.0, p.1, q.w, q.h), g * 1.6, Cor(*c, 1.0), g); }
        Nota::Borrao(q) => {
            const B: i32 = 14; // blocos com a cor media: nao da para voltar atras
            let (x0, y0, x1, y1) = (q.x.max(0.0) as i32, q.y.max(0.0) as i32, ((q.x + q.w) as i32).min(f.w), ((q.y + q.h) as i32).min(f.h));
            let mut y = y0;
            while y < y1 {
                let mut x = x0;
                while x < x1 {
                    let (bx, by) = ((x + B).min(x1), (y + B).min(y1));
                    let (mut s, mut n) = ([0u32; 3], 0u32);
                    for j in (y..by).step_by(2) { for i in (x..bx).step_by(2) { let k = ((j * f.w + i) * 4) as usize; for c in 0..3 { s[c] += f.px[k + c] as u32; } n += 1; } }
                    let n = n.max(1);
                    u.ret(r(x as f32 - d.0, y as f32 - d.1, (bx - x) as f32, (by - y) as f32), 0.0, Cor((s[2] / n) << 16 | (s[1] / n) << 8 | s[0] / n, 1.0));
                    x += B;
                }
                y += B;
            }
        }
    }
}

// a tela congelada ---------------------------------------------------
#[derive(PartialEq, Clone, Copy)]
enum Modo { Area, Cor, Gravar }
struct Cap { ui: Ui, f: Foto, b: Option<ID2D1Bitmap>, modo: Modo, js: Vec<RECT>, sel: Option<R>, ini: Option<(f32, f32)>, andou: bool, pronta: bool, ferr: Option<usize>, cor: u32, notas: Vec<Nota>, nota: Option<Nota>, e: f32, fim: Option<Fim>, direto: bool, mexe: Option<(f32, f32)>, mon: Vec<RECT> }
#[derive(Clone)]
enum Fim { Copiar, Salvar, Cor(String), Gravar([i32; 4]) }
static mut C: Option<Cap> = None;
#[allow(static_mut_refs)]
fn c() -> Option<&'static mut Cap> { unsafe { C.as_mut() } }
const CORES: [u32; 6] = [0xff3b30, 0xffcc00, 0x34c759, 0x0a84ff, 0xfffffe, 0x000001];

pub fn abrir(modo: &str) {
    unsafe {
        let trava = CreateMutexW(None, false, w!("VisualClean_captura"));
        if GetLastError() == ERROR_ALREADY_EXISTS { return; }
        let soltar = || { if let Ok(t) = trava { let _ = CloseHandle(t); } }; // a miniatura no canto nao impede outro print
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let cf = regras::ler();
        let espera = regras::n(&cf, "print_espera", 0).clamp(0, 10);
        if espera > 0 && modo != "cor" && modo != "gravar" { std::thread::sleep(std::time::Duration::from_secs(espera as u64)); }
        if modo == "tela" || modo == "janela" {
            let f = GetForegroundWindow();
            let q = if modo == "janela" && !f.is_invalid() { borda_de(f) } else { monitor_do_rato() };
            let v = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
            let (x, y) = (q.left.max(v.0), q.top.max(v.1));
            let f = fotografar(x, y, (q.right - x).max(1).min(v.0 + GetSystemMetrics(SM_CXVIRTUALSCREEN) - x), (q.bottom - y).max(1).min(v.1 + GetSystemMetrics(SM_CYVIRTUALSCREEN) - y));
            let s = entregar(HWND::default(), &f.px, f.w as u32, f.h as u32, &cf, true);
            soltar();
            return avisar(s, Some(f));
        }
        let modo = match modo { "cor" => Modo::Cor, "gravar" => Modo::Gravar, _ => Modo::Area };
        let (vx, vy, vw, vh) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
        let js = janelas();
        let f = fotografar(vx, vy, vw, vh);
        let inst = GetModuleHandleW(None).unwrap();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: w!("VisualCleanPrint"), hCursor: LoadCursorW(None, IDC_CROSS).unwrap_or_default(), ..Default::default() });
        let Ok(h) = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, w!("VisualCleanPrint"), w!("Print"), WS_POPUP, vx, vy, vw, vh, None, None, Some(inst.into()), None) else { return };
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let e = { let (mut a, mut b) = (96, 96); let _ = GetDpiForMonitor(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), MDT_EFFECTIVE_DPI, &mut a, &mut b); a as f32 / 96.0 };
        let Ok(mut ui) = Ui::novo() else { return };
        ui.mouse = ((p.x - vx) as f32, (p.y - vy) as f32);
        let mon = regras::telas().into_iter().map(|q| RECT { left: q.left - vx, top: q.top - vy, right: q.right - vx, bottom: q.bottom - vy }).collect();
        C = Some(Cap { ui, f, b: None, modo, js, sel: None, ini: None, andou: false, pronta: false, ferr: None, cor: CORES[0], notas: vec![], nota: None, e, fim: None, direto: cf["print_direto"] == true, mexe: None, mon });
        c().unwrap().pintar(h);
        let _ = ShowWindow(h, SW_SHOW);
        let _ = SetForegroundWindow(h);
        let _ = SetFocus(Some(h));
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
        let Some(fim) = c().unwrap().fim.clone() else { return };
        soltar();
        match fim {
            Fim::Cor(t) => { copiar_texto(HWND::default(), &t); avisar(t, None); }
            Fim::Gravar(q) => { C = None; gravador::gravar(q); }
            f => { let k = c().unwrap(); if let Some((px, w, h)) = k.pronto() { let s = entregar(HWND::default(), &px, w, h, &cf, matches!(f, Fim::Copiar)); avisar(s, Some(Foto { x: 0, y: 0, w: w as i32, h: h as i32, px })); } }
        }
    }
}
/// Copia e/ou salva. Devolve o caminho salvo (ou vazio).
fn entregar(h: HWND, px: &[u8], w: u32, a: u32, cf: &Value, copia: bool) -> String {
    let jpg = cf["print_jpg"] == true;
    let png = codificar(px, w, a, false).unwrap_or_default();
    if copia { copiar_foto(h, px, w, a, &png); }
    if !copia || cf["print_salvar"] != false {
        let p = nome_novo(&pasta(cf, false), "Print", if jpg { "jpg" } else { "png" });
        let b = if jpg { codificar(px, w, a, true).unwrap_or_default() } else { png };
        if !b.is_empty() && std::fs::write(&p, b).is_ok() { return p.to_string_lossy().into(); }
    }
    String::new()
}
impl Cap {
    fn pronto(&mut self) -> Option<(Vec<u8>, u32, u32)> {
        let q = self.sel?;
        let (x, y, w, h) = (q.x.round().max(0.0) as i32, q.y.round().max(0.0) as i32, q.w.round() as i32, q.h.round() as i32);
        let (w, h) = (w.min(self.f.w - x), h.min(self.f.h - y));
        if w < 1 || h < 1 { return None; }
        let mut o = Vec::with_capacity((w * h * 4) as usize);
        for l in y..y + h { let i = ((l * self.f.w + x) * 4) as usize; o.extend_from_slice(&self.f.px[i..i + (w * 4) as usize]); }
        if self.notas.is_empty() { return Some((o, w as u32, h as u32)); }
        let (f, n, g) = (&self.f, self.notas.clone(), 4.0 * self.e);
        let p = self.ui.em_foto(w as u32, h as u32, |u| { if let Some(b) = u.bitmap(&o, w as u32, h as u32) { u.bmp(&b, r(0.0, 0.0, w as f32, h as f32), None, true); } for n in &n { desenhar_nota(u, n, f, (x as f32, y as f32), g); } });
        Some((p.unwrap_or(o), w as u32, h as u32))
    }
    fn ponto(&self) -> u32 { let (x, y) = ((self.ui.mouse.0 as i32).clamp(0, self.f.w - 1), (self.ui.mouse.1 as i32).clamp(0, self.f.h - 1)); let k = ((y * self.f.w + x) * 4) as usize; (self.f.px[k + 2] as u32) << 16 | (self.f.px[k + 1] as u32) << 8 | self.f.px[k] as u32 }
    fn em_baixo(&self) -> Option<R> { let (x, y) = (self.ui.mouse.0 as i32 + self.f.x, self.ui.mouse.1 as i32 + self.f.y); self.js.iter().find(|q| x >= q.left && x < q.right && y >= q.top && y < q.bottom).map(|q| { let (a, b, c, d) = ((q.left - self.f.x).max(0), (q.top - self.f.y).max(0), (q.right - self.f.x).min(self.f.w), (q.bottom - self.f.y).min(self.f.h)); r(a as f32, b as f32, (c - a) as f32, (d - b) as f32) }) }
    fn monitor(&self, p: (f32, f32)) -> R { let (x, y) = (p.0 as i32, p.1 as i32); self.mon.iter().find(|q| x >= q.left && x < q.right && y >= q.top && y < q.bottom).or(self.mon.first()).map_or(r(0.0, 0.0, self.f.w as f32, self.f.h as f32), |q| r(q.left as f32, q.top as f32, (q.right - q.left) as f32, (q.bottom - q.top) as f32)) }
    fn acabar(&mut self, h: HWND, f: Option<Fim>) { self.fim = f; unsafe { let _ = ShowWindow(h, SW_HIDE); let _ = DestroyWindow(h); } }
    fn pintar(&mut self, h: HWND) {
        let (w, a, e) = (self.f.w as f32, self.f.h as f32, self.e);
        if self.ui.comecar(h, self.f.w as u32, self.f.h as u32, 96.0).is_err() { return; }
        if self.b.is_none() { self.b = self.ui.bitmap(&self.f.px, self.f.w as u32, self.f.h as u32); }
        let baixo = if self.ini.is_none() && !self.pronta && self.modo != Modo::Cor { self.em_baixo() } else { None };
        let mon = self.monitor(self.ui.mouse);
        let cor_ponto = self.ponto();
        let u = &mut self.ui;
        if let Some(b) = &self.b { u.bmp(b, r(0.0, 0.0, w, a), None, true); }
        for n in self.notas.iter().chain(self.nota.iter()) { desenhar_nota(u, n, &self.f, (0.0, 0.0), 4.0 * e); }
        let ac = acento();
        if self.modo != Modo::Cor {
            match self.sel.or(baixo) {
                Some(q) => {
                    let s = Cor(1, 0.5);
                    u.ret(r(0.0, 0.0, w, q.y), 0.0, s); u.ret(r(0.0, q.y + q.h, w, a - q.y - q.h), 0.0, s); u.ret(r(0.0, q.y, q.x, q.h), 0.0, s); u.ret(r(q.x + q.w, q.y, w - q.x - q.w, q.h), 0.0, s);
                    u.borda(q.dentro(-1.5 * e), 0.0, Cor(if self.sel.is_some() { 0xfffffe } else { ac }, 0.95), 1.5 * e);
                    if self.sel.is_some() {
                        for (x, y) in [(q.x, q.y), (q.x + q.w, q.y), (q.x, q.y + q.h), (q.x + q.w, q.y + q.h)] { u.bola(x, y, 4.5 * e, Cor(0xfffffe, 1.0)); u.bola(x, y, 3.0 * e, Cor(ac, 1.0)); }
                        let t = format!("{:.0} × {:.0}", q.w, q.h);
                        let l = u.larg(&t, 12.0 * e, 600) + 18.0 * e;
                        let y = if q.y > 34.0 * e { q.y - 30.0 * e } else { q.y + 8.0 * e };
                        u.ret(r(q.x, y, l, 23.0 * e), 7.0 * e, Cor(0x141416, 0.92));
                        u.txt(r(q.x, y, l, 23.0 * e), &t, 12.0 * e, 600, Cor(0xfffffe, 0.95), Al::C);
                    }
                }
                None => u.ret(r(0.0, 0.0, w, a), 0.0, Cor(1, 0.35)),
            }
        }
        if !self.pronta { // lupa
            let (m, t) = (u.mouse, 126.0 * e);
            let alt = t + 34.0 * e;
            let x = if m.0 + 24.0 * e + t > mon.x + mon.w { m.0 - 24.0 * e - t } else { m.0 + 24.0 * e };
            let y = if m.1 + 24.0 * e + alt > mon.y + mon.h { m.1 - 24.0 * e - alt } else { m.1 + 24.0 * e };
            u.ret(r(x, y, t, alt), 14.0 * e, Cor(0x141416, 0.96));
            let (n, i) = (21.0, 6.0 * e);
            let d = r(x + i, y + i, t - 2.0 * i, t - 2.0 * i);
            if let Some(b) = &self.b { u.bmp(b, d, Some(r(m.0.floor() - (n - 1.0) / 2.0, m.1.floor() - (n - 1.0) / 2.0, n, n)), true); }
            let p = d.w / n;
            u.borda(r(d.x + p * (n - 1.0) / 2.0 - 1.0, d.y + p * (n - 1.0) / 2.0 - 1.0, p + 2.0, p + 2.0), 0.0, Cor(0xfffffe, 1.0), 1.5 * e);
            u.borda(r(x, y, t, alt), 14.0 * e, Cor(0xfffffe, 0.16), 1.0);
            u.ret(r(x + 12.0 * e, y + t + 7.0 * e, 14.0 * e, 14.0 * e), 4.0 * e, Cor(if cor_ponto == 0xffffff { 0xfffffe } else { cor_ponto }, 1.0));
            u.txt(r(x + 32.0 * e, y + t, t - 38.0 * e, 28.0 * e), &format!("#{cor_ponto:06X}"), 12.5 * e, 600, Cor(0xfffffe, 0.95), Al::E);
        }
        let mut agir: Option<usize> = None;
        if self.pronta { if let Some(q) = self.sel { // barra de ferramentas
            let bt = 34.0 * e;
            let ics = [ic::LAPIS, ic::SETA, ic::RETANGULO, ic::BORRAR];
            let l = 12.0 * e + bt * 4.0 + 10.0 * e + 22.0 * e * CORES.len() as f32 + 14.0 * e + bt + 10.0 * e + 92.0 * e + 88.0 * e + bt + 8.0 * e;
            let x = (q.x + q.w - l).clamp(mon.x + 8.0, (mon.x + mon.w - l - 8.0).max(mon.x + 8.0));
            let y = if q.y + q.h + 56.0 * e < mon.y + mon.h { q.y + q.h + 12.0 * e } else if q.y > mon.y + 56.0 * e { q.y - 54.0 * e } else { q.y + q.h - 54.0 * e };
            let cx = r(x, y, l, 44.0 * e);
            u.ret(cx, 14.0 * e, Cor(0x1b1c1f, 0.98));
            u.borda(cx, 14.0 * e, Cor(0xfffffe, 0.12), 1.0);
            let mut o = x + 6.0 * e;
            for (k, i) in ics.iter().enumerate() {
                let q = r(o, y + 5.0 * e, bt, bt);
                let (s, cl) = u.area(q);
                if self.ferr == Some(k) { u.ret(q, 9.0 * e, Cor(ac, 1.0)); } else if s { u.ret(q, 9.0 * e, Cor(0xfffffe, 0.12)); }
                u.ico(o + bt / 2.0, y + 22.0 * e, 17.0 * e, *i, Cor(0xfffffe, 0.95));
                if cl { agir = Some(k); }
                o += bt;
            }
            o += 10.0 * e;
            for (k, c) in CORES.iter().enumerate() {
                let q = r(o, y + 11.0 * e, 22.0 * e, 22.0 * e);
                let cl = u.area(q).1;
                if self.cor == *c { u.bola(o + 11.0 * e, y + 22.0 * e, 9.5 * e, Cor(0xfffffe, 0.9)); u.bola(o + 11.0 * e, y + 22.0 * e, 8.0 * e, Cor(0x1b1c1f, 1.0)); }
                u.bola(o + 11.0 * e, y + 22.0 * e, 6.3 * e, Cor(*c, 1.0));
                if *c == 1 { u.borda(r(o + 4.7 * e, y + 15.7 * e, 12.6 * e, 12.6 * e), 6.3 * e, Cor(0xfffffe, 0.35), 1.0); }
                if cl { agir = Some(10 + k); }
                o += 22.0 * e;
            }
            o += 14.0 * e;
            let mut icone = |u: &mut Ui, o: f32, i: char, k: usize, on: bool| { let q = r(o, y + 5.0 * e, bt, bt); let (s, cl) = u.area(q); if s && on { u.ret(q, 9.0 * e, Cor(0xfffffe, 0.12)); } u.ico(o + bt / 2.0, y + 22.0 * e, 17.0 * e, i, Cor(0xfffffe, if on { 0.95 } else { 0.3 })); if cl && on { agir = Some(k); } };
            icone(u, o, ic::UNDO, 20, !self.notas.is_empty());
            icone(u, x + l - bt - 6.0 * e, ic::FECHAR, 23, true);
            o += bt + 10.0 * e;
            for (k, (t, l, c)) in [("Salvar", 84.0, Cor(0xfffffe, 0.13)), ("Copiar", 80.0, Cor(ac, 1.0))].into_iter().enumerate() {
                let q = r(o, y + 6.0 * e, l * e, 32.0 * e);
                let (s, cl) = u.area(q);
                u.ret(q, 9.0 * e, c);
                if s { u.ret(q, 9.0 * e, Cor(0xfffffe, 0.1)); }
                u.txt(q, t, 13.0 * e, 600, Cor(0xfffffe, 1.0), Al::C);
                if cl { agir = Some(21 + k); }
                o += (l + 8.0) * e;
            }
        } }
        self.ui.acabar();
        match agir {
            Some(k @ 0..=3) => { self.ferr = if self.ferr == Some(k) { None } else { Some(k) }; self.ui.animando = true; }
            Some(k @ 10..=16) => { self.cor = CORES[k - 10]; self.ui.animando = true; }
            Some(20) => { self.notas.pop(); self.ui.animando = true; }
            Some(21) => self.acabar(h, Some(Fim::Salvar)),
            Some(22) => self.acabar(h, Some(Fim::Copiar)),
            Some(23) => self.acabar(h, None),
            _ => {}
        }
    }
    fn na_barra(&self) -> bool { self.pronta && self.ui.mao }
    fn escolheu(&mut self, h: HWND) {
        if self.modo == Modo::Gravar { if let Some(q) = self.sel { let v = [q.x as i32 + self.f.x, q.y as i32 + self.f.y, q.w as i32, q.h as i32]; self.acabar(h, Some(Fim::Gravar(v))); } }
        else if self.direto { self.acabar(h, Some(Fim::Copiar)); } else { self.pronta = true; }
    }
}
extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let Some(j) = c() else { return DefWindowProcW(h, m, wp, lp) };
        let pt = ((lp.0 & 0xffff) as i16 as f32, (lp.0 >> 16 & 0xffff) as i16 as f32);
        let sujo = || { let _ = InvalidateRect(Some(h), None, false); };
        match m {
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => { let mut p = PAINTSTRUCT::default(); BeginPaint(h, &mut p); j.pintar(h); let _ = EndPaint(h, &p); if j.ui.animando && j.fim.is_none() { sujo(); } }
            WM_MOUSEMOVE => {
                j.ui.mouse = pt;
                if let Some(a) = j.ini {
                    match &mut j.nota {
                        Some(Nota::Lapis(p, _)) => p.push(pt),
                        Some(Nota::Seta(_, b, _)) => *b = pt,
                        Some(Nota::Caixa(q, _) | Nota::Borrao(q)) => *q = entre(a, pt),
                        None => if let (Some(d), Some(q)) = (j.mexe, j.sel.as_mut()) { q.x = (pt.0 - d.0).clamp(0.0, j.f.w as f32 - q.w); q.y = (pt.1 - d.1).clamp(0.0, j.f.h as f32 - q.h); } else {
                            if (pt.0 - a.0).abs() + (pt.1 - a.1).abs() > 5.0 { j.andou = true; }
                            if j.andou { let mut q = entre(a, pt); if GetKeyState(VK_SHIFT.0 as i32) < 0 { let l = q.w.max(q.h); q = r(if pt.0 < a.0 { a.0 - l } else { a.0 }, if pt.1 < a.1 { a.1 - l } else { a.1 }, l, l); } j.sel = Some(q); }
                        }
                    }
                }
                sujo();
            }
            WM_LBUTTONDOWN => {
                j.ui.mouse = pt;
                if j.modo == Modo::Cor {
                    let c = j.ponto();
                    let t = if regras::ler()["cor_rgb"] == true { format!("rgb({}, {}, {})", c >> 16, c >> 8 & 255, c & 255) } else { format!("#{c:06X}") };
                    j.acabar(h, Some(Fim::Cor(t)));
                    return LRESULT(0);
                }
                j.ui.baixo = true;
                if j.na_barra() { return LRESULT(0); }
                SetCapture(h);
                j.ini = Some(pt);
                j.andou = false;
                j.mexe = None;
                if j.pronta {
                    let dentro = j.sel.is_some_and(|q| q.tem(pt));
                    j.nota = match j.ferr { Some(0) => Some(Nota::Lapis(vec![pt], j.cor)), Some(1) => Some(Nota::Seta(pt, pt, j.cor)), Some(2) => Some(Nota::Caixa(entre(pt, pt), j.cor)), Some(3) => Some(Nota::Borrao(entre(pt, pt))), _ => None };
                    if j.nota.is_none() { if dentro { j.mexe = j.sel.map(|q| (pt.0 - q.x, pt.1 - q.y)); } else { j.pronta = false; j.sel = None; j.notas.clear(); } }
                }
                sujo();
            }
            WM_LBUTTONUP => {
                j.ui.mouse = pt;
                j.ui.baixo = false;
                let _ = ReleaseCapture();
                if j.ini.take().is_some() {
                    if let Some(n) = j.nota.take() { let vale = match &n { Nota::Lapis(p, _) => p.len() > 1, Nota::Seta(a, b, _) => (a.0 - b.0).abs() + (a.1 - b.1).abs() > 6.0, Nota::Caixa(q, _) | Nota::Borrao(q) => q.w > 4.0 && q.h > 4.0 }; if vale { j.notas.push(n); } }
                    else if j.mexe.take().is_none() && !j.pronta {
                        if !j.andou { j.sel = j.em_baixo().or(Some(j.monitor(pt))); } // um clique so: a janela embaixo do mouse
                        if j.sel.is_some_and(|q| q.w >= 3.0 && q.h >= 3.0) { j.escolheu(h); if j.fim.is_some() { return LRESULT(0); } } else { j.sel = None; }
                    }
                } else { j.ui.clique = true; }
                sujo();
            }
            WM_LBUTTONDBLCLK => {}
            WM_RBUTTONUP => if j.pronta && j.sel.is_some() { j.pronta = false; j.sel = None; j.notas.clear(); sujo(); } else { j.acabar(h, None); },
            WM_KEYDOWN => {
                let ctrl = GetKeyState(VK_CONTROL.0 as i32) < 0;
                match (VIRTUAL_KEY(wp.0 as u16), ctrl) {
                    (VK_ESCAPE, _) => j.acabar(h, None),
                    (VK_RETURN, _) | (VK_C, true) if j.sel.is_some() && j.modo == Modo::Area => j.acabar(h, Some(Fim::Copiar)),
                    (VK_RETURN, _) if j.modo == Modo::Gravar => { j.sel = Some(j.monitor(j.ui.mouse)); j.escolheu(h); }
                    (VK_S, true) if j.sel.is_some() && j.modo == Modo::Area => j.acabar(h, Some(Fim::Salvar)),
                    (VK_Z, true) => { j.notas.pop(); sujo(); }
                    (VK_A, true) => { j.sel = Some(j.monitor(j.ui.mouse)); if j.modo == Modo::Area { j.pronta = true; } sujo(); }
                    _ => {}
                }
            }
            WM_SETCURSOR => { SetCursor(LoadCursorW(None, if j.na_barra() { IDC_HAND } else if j.pronta && j.ferr.is_none() && j.sel.is_some_and(|q| q.tem(j.ui.mouse)) { IDC_SIZEALL } else { IDC_CROSS }).ok()); return LRESULT(1); }
            WM_DESTROY => PostQuitMessage(0),
            _ => return DefWindowProcW(h, m, wp, lp),
        }
        LRESULT(0)
    }
}

// aviso no canto -----------------------------------------------------
struct Av { ui: Ui, im: Imagem, foto: Option<Foto>, b: Option<ID2D1Bitmap>, t: String, sub: String, arq: String, ini: std::time::Instant, x: i32, y: i32, sai: Option<std::time::Instant> }
static mut A: Option<Av> = None;
#[allow(static_mut_refs)]
fn av() -> Option<&'static mut Av> { unsafe { A.as_mut() } }
/// Miniatura do que acabou de ser feito. Clique abre o arquivo.
pub fn avisar(s: String, foto: Option<Foto>) {
    if regras::ler()["print_aviso"] == false { return; }
    let video = s.ends_with(".mp4");
    let (t, sub) = if s.starts_with("erro:") { ("Não gravou".to_string(), s[5..].to_string()) } else if video { ("Vídeo salvo".into(), "Clique para abrir".into()) } else if foto.is_some() { (if s.is_empty() { "Copiado" } else { "Copiado e salvo" }.into(), if s.is_empty() { "Cole com Ctrl+V" } else { "Clique para abrir" }.into()) } else { (s.clone(), "Cor copiada".into()) };
    unsafe {
        if let Ok(v) = FindWindowW(w!("VisualCleanAviso"), None) { let _ = PostMessageW(Some(v), WM_CLOSE, WPARAM(0), LPARAM(0)); }
        let inst = GetModuleHandleW(None).unwrap();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc_av), hInstance: inst.into(), lpszClassName: w!("VisualCleanAviso"), hCursor: LoadCursorW(None, IDC_HAND).unwrap_or_default(), ..Default::default() });
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let _ = GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut mi);
        let Ok(h) = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("VisualCleanAviso"), w!(""), WS_POPUP, mi.rcWork.left, mi.rcWork.top, 10, 10, None, None, Some(inst.into()), None) else { return };
        let e = GetDpiForWindow(h).max(96) as f32 / 96.0;
        let Ok(ui) = Ui::novo() else { return };
        let mut im = Imagem::nova();
        im.medir((330.0 * e) as i32, (92.0 * e) as i32);
        let (x, y) = (mi.rcWork.right - im.w - (8.0 * e) as i32, mi.rcWork.bottom - im.h - (80.0 * e) as i32);
        A = Some(Av { ui, im, foto, b: None, t, sub, arq: if video || std::path::Path::new(&s).is_file() { s } else { String::new() }, ini: std::time::Instant::now(), x, y, sai: None });
        SetTimer(Some(h), 1, 15, None);
        av().unwrap().pintar(h);
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { DispatchMessageW(&m); }
    }
}
impl Av {
    fn pintar(&mut self, h: HWND) {
        let e = unsafe { GetDpiForWindow(h) }.max(96) as f32 / 96.0;
        let u = &mut self.ui;
        if u.comecar_em(self.im.dc, self.im.w, self.im.h, e * 96.0).is_err() { return; }
        let v = match self.sai { Some(t) => 1.0 - t.elapsed().as_secs_f32() / 0.22, None => (self.ini.elapsed().as_secs_f32() / 0.28).min(1.0) }.clamp(0.0, 1.0);
        let v = 1.0 - (1.0 - v).powi(3);
        let (w, a) = (self.im.w as f32 / e, self.im.h as f32 / e);
        let q = r(6.0, 6.0, w - 12.0, a - 12.0);
        for k in 0..5 { u.ret(q.dentro(-(k as f32)), 17.0 + k as f32, Cor(1, 0.06)); }
        u.ret(q, 17.0, Cor(0x1b1c1f, 0.98));
        u.borda(q, 17.0, Cor(0xfffffe, 0.11), 1.0);
        let m = r(q.x + 10.0, q.y + 10.0, 96.0, 60.0);
        match &self.foto {
            Some(f) => { if self.b.is_none() { self.b = u.bitmap(&f.px, f.w as u32, f.h as u32); } if let Some(b) = &self.b { let (fw, fh) = (f.w as f32, f.h as f32); let s = (m.w / fw).max(m.h / fh); let (sw, sh) = (m.w / s, m.h / s); u.bmp(b, m, Some(r((fw - sw) / 2.0, (fh - sh) / 2.0, sw, sh)), false); u.borda(m, 3.0, Cor(0xfffffe, 0.14), 1.0); } }
            None => if let Some(c) = u32::from_str_radix(self.t.trim_start_matches('#'), 16).ok().filter(|_| self.t.starts_with('#')) { u.ret(m, 9.0, Cor(if c == 0xffffff { 0xfffffe } else { c }, 1.0)); } else { u.ret(m, 9.0, Cor(acento(), 1.0)); u.ico(m.x + 48.0, m.y + 30.0, 26.0, if self.arq.ends_with(".mp4") { ic::FILMADORA } else if self.t.starts_with("Não") { ic::WARNING } else { ic::PALETA }, Cor(0xfffffe, 1.0)); }
        }
        u.txt(r(m.x + 110.0, q.y + 17.0, q.w - 130.0, 22.0), &self.t, 14.0, 600, Cor(0xfffffe, 1.0), Al::E);
        u.txt(r(m.x + 110.0, q.y + 40.0, q.w - 130.0, 20.0), &self.sub, 12.0, 400, Cor(0xfffffe, 0.6), Al::E);
        u.acabar();
        unsafe {
            let _ = GdiFlush();
            let _ = UpdateLayeredWindow(h, None, Some(&POINT { x: self.x + ((1.0 - v) * 40.0 * e) as i32, y: self.y }), Some(&SIZE { cx: self.im.w, cy: self.im.h }), Some(self.im.dc), Some(&POINT::default()), COLORREF(0), Some(&BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: (v * 255.0) as u8, AlphaFormat: 1 }), ULW_ALPHA);
        }
    }
}
extern "system" fn proc_av(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let Some(j) = av() else { return DefWindowProcW(h, m, wp, lp) };
        match m {
            WM_TIMER => {
                if let Some(t) = j.sai { j.pintar(h); if t.elapsed().as_millis() > 230 { let _ = DestroyWindow(h); } }
                else if j.ini.elapsed().as_millis() < 400 { j.pintar(h); } else if j.ini.elapsed().as_secs() >= 4 { j.sai = Some(std::time::Instant::now()); }
            }
            WM_LBUTTONUP => { if !j.arq.is_empty() { ShellExecuteW(None, w!("open"), &HSTRING::from(j.arq.as_str()), None, None, SW_SHOWNORMAL); } j.sai = Some(std::time::Instant::now()); }
            WM_RBUTTONUP => { if !j.arq.is_empty() { ShellExecuteW(None, w!("open"), w!("explorer.exe"), &HSTRING::from(format!("/select,\"{}\"", j.arq)), None, SW_SHOWNORMAL); } j.sai = Some(std::time::Instant::now()); }
            WM_DESTROY => PostQuitMessage(0),
            _ => return DefWindowProcW(h, m, wp, lp),
        }
        LRESULT(0)
    }
}
