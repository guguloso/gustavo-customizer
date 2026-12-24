//! O videoclipe da musica que esta tocando: mudo, no ponto certo, numa janelinha que obedece ao player.
//! A barra manda o estado pela entrada (uma linha JSON por vez) e recebe os cliques pela saida.
use crate::ajustes::dados;
use crate::{ic, som, ui::*, video::*};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::{atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed}, Mutex};
use std::time::Duration;
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Media::MediaFoundation::IMFSample;
use windows::Win32::System::{Com::*, LibraryLoader::GetModuleHandleW};
use windows::Win32::UI::{Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*};

/// O que o player diz, com o relogio que corre entre um aviso e outro.
struct Est { ancora: f64, parado: f64, tocando: bool, anuncio: bool, oculto: bool, off: f64, certo: bool, clipe: f64, dur: f64, ouvir: bool, desde: f64, nome: String, musica: String, solta: bool, chegou: bool }
static E: Mutex<Est> = Mutex::new(Est { ancora: 0.0, parado: 0.0, tocando: false, anuncio: false, oculto: false, off: 0.0, certo: false, clipe: 0.0, dur: 0.0, ouvir: false, desde: 0.0, nome: String::new(), musica: String::new(), solta: false, chegou: false });
static Q: Mutex<Quadro> = Mutex::new(Quadro { w: 0, h: 0, px: vec![] });
/// Tamanho em que a janela quer receber o video.
static TAM: Mutex<(usize, usize)> = Mutex::new((480, 270));
static REFAZ: AtomicBool = AtomicBool::new(false);
static H: AtomicIsize = AtomicIsize::new(0);
/// No papel de parede, com uma janela maximizada por cima: nem precisa decodificar.
static COBERTO: AtomicBool = AtomicBool::new(false);
static VIVO: AtomicBool = AtomicBool::new(true);

impl Est {
    fn musica(&self, t: f64) -> f64 { if self.anda() { self.ancora + t } else { self.parado } }
    fn anda(&self) -> bool { self.tocando && !self.anuncio }
    /// Ponto do video agora. Sem casar com o som, ele da voltas em vez de parar no ultimo quadro.
    fn video(&self) -> f64 { let v = self.musica(som::agora()) + self.off; if self.solta && !self.certo && self.clipe > 1.0 { v.max(0.0).rem_euclid(self.clipe) } else { v } }
    fn chave(&self, k: &str) -> String { format!("{k} {}|{}", self.nome, self.musica) }
    fn receber(&mut self, v: &Value) {
        let t = som::agora();
        let f = |k: &str| v.get(k).and_then(|x| x.as_f64()).unwrap_or(0.0);
        let b = |k: &str| v.get(k).and_then(|x| x.as_bool()).unwrap_or(false);
        let (pos, dur, antes) = (f("pos"), f("dur"), self.anda());
        // anuncio antes do video no navegador: o titulo e o mesmo, mas a duracao e bem menor
        let an = b("anuncio") || (dur > 0.0 && self.clipe > 0.0 && dur < self.clipe * 0.6);
        if !an && dur > 0.0 && (dur - self.dur).abs() > 0.5 {
            self.dur = dur;
            if !self.certo { let p = self.clipe - dur - 1.0; self.off = if (0.0..20.0).contains(&p) { p } else { 0.0 }; } // palpite ate escutar
        }
        let q = v.get("musica").and_then(|x| x.as_str()).unwrap_or("");
        if !self.chegou { // o que ja se sabe deste video com esta musica
            self.musica = q.into();
            let m = memoria();
            if let Some(o) = m.get(self.chave("off")).and_then(|v| v.as_f64()) { self.off = o; self.certo = true; }
            if m.get(self.chave("sem")) == Some(&json!(true)) { self.solta = true; }
        }
        self.oculto = b("oculto");
        self.tocando = b("tocando");
        self.anuncio = an;
        if self.anda() {
            let (nova, salto) = (pos - t, (pos - t - self.ancora).abs());
            if !antes || salto > 0.35 || !self.chegou { self.ancora = nova; self.ouvir = true; self.desde = t; } else { self.ancora += (nova - self.ancora) * 0.08; }
            self.parado = pos;
        } else {
            if antes { self.parado = self.ancora + t; } // congela onde estava
            if !an && (pos - self.parado).abs() > 0.6 { self.parado = pos; } // arrastou com a musica parada
        }
        self.chegou = true;
    }
}

fn avisa() { let h = H.load(Relaxed); if h != 0 { unsafe { let _ = PostMessageW(Some(HWND(h as *mut _)), WM_APP, WPARAM(0), LPARAM(0)); } } }
fn diz(s: &str) { let o = std::io::stdout(); let mut o = o.lock(); let _ = writeln!(o, "{s}"); let _ = o.flush(); }
fn sair() { VIVO.store(false, Relaxed); let h = H.load(Relaxed); if h != 0 { unsafe { let _ = PostMessageW(Some(HWND(h as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0)); } } }

fn memoria() -> Value { std::fs::read_to_string(dados().join("clipe.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({})) }
fn lembrar(k: &str, v: Value) { let mut m = memoria(); if !m.is_object() { m = json!({}); } m[k] = v; let _ = std::fs::write(dados().join("clipe.json"), m.to_string()); }

/// O video grande chega em partes; junta na primeira vez e confere o tamanho.
fn juntar(p: &Path) -> Result<(), String> {
    if p.exists() { return Ok(()); }
    let junto = |s: &str| PathBuf::from(format!("{}{s}", p.display()));
    let m = std::fs::read_to_string(junto(".partes")).map_err(|_| "vídeo não encontrado".to_string())?;
    let n: Vec<u64> = m.split_whitespace().filter_map(|x| x.parse().ok()).collect();
    let [q, tam] = n[..] else { return Err("lista de partes estragada".into()) };
    let t = junto(".montando");
    let e = |e: std::io::Error| e.to_string();
    { let mut o = std::fs::File::create(&t).map_err(e)?; for k in 0..q { let mut f = std::fs::File::open(junto(&format!(".parte{k}"))).map_err(e)?; std::io::copy(&mut f, &mut o).map_err(e)?; } }
    if std::fs::metadata(&t).map_err(e)?.len() != tam { let _ = std::fs::remove_file(&t); return Err("faltou um pedaço do vídeo".into()); }
    std::fs::rename(&t, p).map_err(e)?;
    for k in 0..q { let _ = std::fs::remove_file(junto(&format!(".parte{k}"))); }
    let _ = std::fs::remove_file(junto(".partes"));
    Ok(())
}

/// Manda o quadro para a janela.
fn entregar(l: &Leitor, s: &IMFSample) {
    let (w, h) = *TAM.lock().unwrap();
    if let Some(q) = l.quadro(s, w, h) { *Q.lock().unwrap() = q; avisa(); }
}

fn projetar(p: PathBuf) {
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
    let l = match juntar(&p).and_then(|_| Leitor::novo(&p).map_err(|e| e.message())) { Ok(l) => l, Err(e) => { diz(&format!("erro {e}")); return sair(); } };
    E.lock().unwrap().clipe = l.dur;
    diz(&format!("pronto {}x{} {:.1}s", l.w, l.h, l.dur));
    let (mut ts, mut ult): (f64, Option<IMFSample>) = (-9.0, None);
    let mut fim = false;
    while VIVO.load(Relaxed) {
        let (v, anda, some, ok) = { let e = E.lock().unwrap(); (e.video().clamp(0.0, l.dur), e.anda(), e.oculto, e.chegou && (e.certo || e.solta)) }; // so aparece quando sabe o ponto
        if !ok || some || COBERTO.load(Relaxed) { std::thread::sleep(Duration::from_millis(60)); continue; }
        if REFAZ.swap(false, Relaxed) { if let Some(s) = &ult { entregar(&l, s); } }
        if v < ts - 0.12 || v > ts + if fim { 1e9 } else { 1.5 } { // pulou: vai direto ao ponto
            l.ir(v);
            fim = false;
            let mut achou = None;
            while let Some((t, s)) = l.proximo() { ts = t; achou = Some(s); if t + 0.045 >= if anda { E.lock().unwrap().video() } else { v } || !VIVO.load(Relaxed) { break; } }
            if achou.is_none() { fim = true; ts = v; continue; }
            ult = achou;
            entregar(&l, ult.as_ref().unwrap());
            continue;
        }
        if !anda || fim || v < ts + 0.02 { std::thread::sleep(Duration::from_millis(if anda && !fim { 6 } else { 40 })); continue; }
        match l.proximo() {
            None if ts < l.dur - 1.0 => { std::thread::sleep(Duration::from_millis(150)); ts = -9.0; } // leitura falhou no meio: volta ao ponto
            None => fim = true,
            Some((t, s)) => {
                ts = t;
                loop { let falta = { let e = E.lock().unwrap(); if !e.anda() { break; } t - e.video() }; if falta <= 0.004 || falta > 0.5 { break; } std::thread::sleep(Duration::from_millis((falta * 1000.0).min(20.0) as u64)); }
                let atraso = E.lock().unwrap().video() - t;
                ult = Some(s);
                if atraso < 0.09 { entregar(&l, ult.as_ref().unwrap()); }
            }
        }
    }
}

/// Acerta o ponto pelo som, toda vez que a musica comeca, volta ou pula. Olha cedo (2,6 s) e insiste com trechos maiores.
fn acertar(p: PathBuf) {
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
    let Some(c) = som::do_video(&p) else { diz("sem som para comparar"); crate::papel::anotar("clipe sem som para comparar"); return soltar() };
    while VIVO.load(Relaxed) {
        std::thread::sleep(Duration::from_millis(80));
        { let mut e = E.lock().unwrap(); if !(e.ouvir && e.anda()) { continue; } e.ouvir = false; }
        let (achou, inteiro) = (std::cell::Cell::new(false), std::cell::Cell::new(false));
        let r = som::escutar(&[2.6, 4.0, 6.0, 9.0, 13.0, 18.0, 25.0], &|| VIVO.load(Relaxed) && { let e = E.lock().unwrap(); e.anda() && !e.ouvir }, &mut |s, t0| {
            { let mut e = E.lock().unwrap(); if t0 < e.desde - 0.02 { e.ouvir = true; return true; } } // ainda e som de antes do pulo: ouve de novo
            let seg = s.len() as f32 / 8000.0;
            let m = som::casar(&c, &som::impressao(s), 0.0, c.len() as f32 / som::FPS);
            let mut e = E.lock().unwrap();
            if !e.anda() || e.ouvir { return true; }
            let (sem, fol) = if seg < 5.0 { (0.66, 0.08) } else if seg < 12.0 { (0.5, 0.08) } else { (0.42, 0.06) };
            if let Some((t, n, f)) = m {
                let novo = t as f64 - e.musica(t0);
                // ja sabia o ponto e o novo e bem diferente: so com muita certeza
                let forte = !e.certo || (novo - e.off).abs() < 0.6 || n > 0.75 && f > 0.15;
                if n > sem && f > fol && forte && (-90.0..240.0).contains(&novo) {
                    diz(&format!("som casou {n:.2} em {seg:.0}s, ajuste {novo:.2}s"));
                    if (novo - e.off).abs() > 0.05 || !e.certo { crate::papel::anotar(&format!("clipe {}: som casou em {seg:.1} s ({n:.2}, folga {f:.2}), ajuste {novo:.2} s", e.nome)); }
                    (e.off, e.certo, e.solta) = (novo, true, false);
                    let k = e.chave("off");
                    drop(e);
                    lembrar(&k, json!(novo));
                    achou.set(true);
                    return true;
                }
            }
            if seg > 5.5 && !e.certo { e.solta = true; } // nao espera mais para mostrar; continua ouvindo
            inteiro.set(seg > 24.0);
            false
        });
        if r.is_err() { soltar(); std::thread::sleep(Duration::from_secs(2)); }
        if !achou.get() && inteiro.get() { let e = E.lock().unwrap(); if e.anda() && !e.ouvir && !e.certo { let k = e.chave("sem"); crate::papel::anotar(&format!("clipe {}: o som nao e o desta musica ({})", e.nome, e.musica)); drop(e); soltar(); lembrar(&k, json!(true)); } }
    }
}
/// O video nao e desta musica (ou nao da para ouvir): mostra assim mesmo, em volta continua.
fn soltar() { let mut e = E.lock().unwrap(); if !e.certo { e.solta = true; } }

/// Imagem na memoria em que da para desenhar e tambem mexer ponto a ponto.
pub struct Imagem { pub dc: HDC, bm: HBITMAP, pub px: *mut u8, pub w: i32, pub h: i32 }
impl Imagem {
    pub fn nova() -> Imagem { Imagem { dc: unsafe { CreateCompatibleDC(None) }, bm: HBITMAP::default(), px: std::ptr::null_mut(), w: 0, h: 0 } }
    pub fn medir(&mut self, w: i32, h: i32) {
        if (w, h) == (self.w, self.h) { return; }
        unsafe {
            let b = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut p = std::ptr::null_mut();
            let Ok(n) = CreateDIBSection(None, &b, DIB_RGB_COLORS, &mut p, None, 0) else { return };
            SelectObject(self.dc, n.into());
            if !self.bm.is_invalid() { let _ = DeleteObject(self.bm.into()); }
            (self.bm, self.px, self.w, self.h) = (n, p as *mut u8, w, h);
        }
    }
}
/// Poe a camada de cima (com transparencia) sobre o fundo.
pub fn misturar(d: &mut [u8], c: &[u8]) {
    for (d, c) in d.chunks_exact_mut(4).zip(c.chunks_exact(4)) {
        let a = 255 - c[3] as u32;
        if a == 255 { continue; }
        for k in 0..4 { d[k] = (c[k] as u32 + (d[k] as u32 * a + 127) / 255).min(255) as u8; }
    }
}

// janela --------------------------------------------------------
struct Jan { ui: Ui, a: Imagem, b: Imagem, w: i32, h: i32, x: i32, y: i32, cheia: bool, volta: (i32, i32, i32), baixo: Option<(i32, i32, i32, i32)>, andou: bool, op: f32, ult: f64, titulo: String, seguindo: bool, msg: Option<(String, f64)>, parou: f64, vis: bool, antes: (bool, bool), papel: bool }
static mut J: Option<Jan> = None;
#[allow(static_mut_refs)]
fn j() -> Option<&'static mut Jan> { unsafe { J.as_mut() } }
const TAMS: [i32; 4] = [384, 480, 640, 960]; // divisores de 1920: reduz sem borrar

pub fn abrir(arq: String, papel: bool) {
    let p = PathBuf::from(&arq);
    let nome = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
    let m = memoria();
    E.lock().unwrap().nome = nome.clone();
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let inst = GetModuleHandleW(None).unwrap();
        RegisterClassW(&WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: w!("VisualCleanClipe"), ..Default::default() });
        // atras dos icones, no lugar do papel de parede, ou numa janelinha por cima
        let pai = if papel { crate::papel::atras_dos_icones() } else { None };
        let papel = pai.is_some();
        crate::camada::MODO.store(papel, Relaxed);
        let (tw, th) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let h = if papel { let mut c = [POINT::default()]; MapWindowPoints(None, pai, &mut c); CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_LAYERED, w!("VisualCleanClipe"), w!(""), WS_CHILD, c[0].x, c[0].y, tw, th, pai, None, Some(inst.into()), None) }
            else { CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("VisualCleanClipe"), w!("Videoclipe"), WS_POPUP, 0, 0, 480, 270, None, None, Some(inst.into()), None) };
        let Ok(h) = h else { diz("erro janela"); return };
        crate::camada::preparar(h);
        let Ok(ui) = Ui::novo() else { diz("erro desenho"); return };
        let mut a = RECT::default();
        let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut a as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        let esc = GetDpiForWindow(h).max(96) as f32 / 96.0;
        let n = |k: &str| m.get(k).and_then(|v| v.as_i64()).map(|v| v as i32);
        let w = n("w").filter(|w| TAMS.contains(w)).unwrap_or(if esc > 1.3 { 640 } else { 480 });
        let hh = w * 9 / 16;
        let (x, y) = (n("x").unwrap_or(a.right - w - 18).clamp(a.left - w / 2, a.right - w / 2), n("y").unwrap_or(a.top + 18).clamp(a.top, a.bottom - 60));
        J = Some(Jan { ui, a: Imagem::nova(), b: Imagem::nova(), w: 0, h: 0, x, y, cheia: false, volta: (x, y, w), baixo: None, andou: false, op: 0.0, ult: som::agora(), titulo: nome, seguindo: false, msg: None, parou: som::agora(), vis: false, antes: (false, false), papel });
        if papel { j().unwrap().medir(tw, th); } else { j().unwrap().medir(w, hh); }
        H.store(h.0 as isize, Relaxed);
        let q = p.clone();
        std::thread::spawn(move || projetar(p));
        std::thread::spawn(move || acertar(q));
        std::thread::spawn(move || {
            for l in std::io::stdin().lock().lines() {
                let Ok(l) = l else { break };
                let Ok(v) = serde_json::from_str::<Value>(&l) else { continue };
                if v.get("troca").is_some() && papel { return crate::camada::sair(true); }
                if v.get("fim").is_some() { break; }
                E.lock().unwrap().receber(&v);
            }
            if papel { return crate::camada::sair(false); }
            sair(); // a barra fechou ou mudou de musica
        });
        SetTimer(Some(h), 1, if papel { 300 } else { 16 }, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { DispatchMessageW(&m); }
    }
}

impl Jan {
    fn medir(&mut self, w: i32, h: i32) {
        if w == self.w && h == self.h { return; }
        self.a.medir(w, h);
        self.b.medir(w, h);
        (self.w, self.h) = (w, h);
        let v = if self.papel { (w, h) } else { (w.min(h * 16 / 9), h.min(w * 9 / 16)) };
        *TAM.lock().unwrap() = (v.0 as usize, v.1 as usize);
        REFAZ.store(true, Relaxed);
    }
    fn tela(&self, h: HWND) -> RECT {
        unsafe { let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() }; let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m); m.rcMonitor }
    }
    fn encher(&mut self, h: HWND) {
        self.cheia = !self.cheia;
        if self.cheia { self.volta = (self.x, self.y, self.w); let t = self.tela(h); (self.x, self.y) = (t.left, t.top); self.medir(t.right - t.left, t.bottom - t.top); unsafe { let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } }
        else { let (x, y, w) = self.volta; (self.x, self.y) = (x, y); self.medir(w, w * 9 / 16); }
        diz(if self.cheia { "cheia 1" } else { "cheia 0" });
    }

    fn pintar(&mut self, h: HWND) {
        if self.papel { // sem controles: so o video, que congela junto com a musica
            let (ok, some) = { let e = E.lock().unwrap(); (e.chegou, e.oculto) };
            let q = Q.lock().unwrap();
            if !ok || some || q.w as i32 != self.w || q.h as i32 != self.h { return; }
            unsafe {
                let b = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: self.w, biHeight: -self.h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
                let dc = GetDC(Some(h));
                SetDIBitsToDevice(dc, 0, 0, self.w as u32, self.h as u32, 0, 0, 0, self.h as u32, q.px.as_ptr() as *const _, &b, DIB_RGB_COLORS);
                ReleaseDC(Some(h), dc);
                if !self.vis { self.vis = true; crate::camada::mostrar(h, HWND::default()); }
            }
            return;
        }
        let t = som::agora();
        let dt = (t - self.ult) as f32;
        self.ult = t;
        let (video, anda, an, some, clipe, ok) = { let e = E.lock().unwrap(); (e.video(), e.anda(), e.anuncio, e.oculto, e.clipe, e.chegou) };
        if anda || an { self.parou = t; }
        let q = Q.lock().unwrap();
        let ver = ok && !q.px.is_empty() && !some && t - self.parou < 180.0; // 3 minutos em pausa: sai da frente
        let alvo = ver as u8 as f32;
        self.op += (alvo - self.op) * (dt * 9.0).min(1.0);
        if (alvo - self.op).abs() < 0.01 { self.op = alvo; }
        if self.op <= 0.0 { if self.vis { self.vis = false; unsafe { let _ = ShowWindow(h, SW_HIDE); } } return; }
        // video no lugar, escurecendo quando para
        self.ui.dt = dt;
        self.ui.animando = false;
        let esc = unsafe { GetDpiForWindow(h) }.max(96) as f32 / 96.0;
        let (w, a) = (self.w as f32 / esc, self.h as f32 / esc);
        let so = self.ui.mouse.0 >= 0.0;
        let pa = self.ui.mola(id("pausa"), !anda as u8 as f32, 130.0, 20.0).clamp(0.0, 1.0);
        let vm = self.ui.mola(id("sobre"), so as u8 as f32, 170.0, 24.0).clamp(0.0, 1.0);
        let (sw, sh) = (self.w as usize, self.h as usize);
        let luz = ((1.0 - 0.45 * pa.max(vm * 0.35)) * 256.0) as u32;
        let d = unsafe { std::slice::from_raw_parts_mut(self.a.px, sw * sh * 4) };
        if q.w <= sw && q.h <= sh {
            let (ox, oy) = ((sw - q.w) / 2, (sh - q.h) / 2);
            if q.w < sw || q.h < sh { for c in d.chunks_exact_mut(4) { c.copy_from_slice(&[0, 0, 0, 255]); } }
            for y in 0..q.h {
                let (o, i) = (&mut d[((y + oy) * sw + ox) * 4..][..q.w * 4], &q.px[y * q.w * 4..][..q.w * 4]);
                if luz >= 255 { o.copy_from_slice(i); } else { for (o, i) in o.chunks_exact_mut(4).zip(i.chunks_exact(4)) { for k in 0..3 { o[k] = (i[k] as u32 * luz >> 8) as u8; } o[3] = 255; } }
            }
        } else { return; }
        drop(q);
        let camada = pa.max(vm) > 0.01 || an || self.msg.is_some();
        let an2 = self.ui.animando;
        let u = &mut self.ui;
        if camada && u.comecar_em(self.b.dc, self.w, self.h, esc * 96.0).is_ok() {
            let m = pa.max(vm);
            if m > 0.01 {
                u.degrade(r(0.0, a - 78.0, w, 79.0), 0.0, Cor(0, 0.0), Cor(0, 0.75 * vm), true);
                u.degrade(r(0.0, -1.0, w, 60.0), 0.0, Cor(0, 0.6 * vm), Cor(0, 0.0), true);
                let (cx, cy) = (w / 2.0, a / 2.0);
                let g = 25.0 + 4.0 * pa;
                if !an { u.bola(cx, cy, g, Cor(0, 0.45 * m)); u.ico(cx, cy, 24.0, if anda { ic::PAUSE } else { ic::PLAY }, Cor(BR, 0.95 * m)); }
                u.txt(r(16.0, 10.0, w - 110.0, 24.0), &self.titulo, 12.5, 600, Cor(BR, 0.95 * vm), Al::E);
                u.ico(w - 24.0, 22.0, 15.0, ic::CHECK, Cor(BR, 0.0));
                for (k, i) in [if self.cheia { ic::MENOR } else { ic::CHEIA }].into_iter().enumerate() { u.ico(w - 54.0 - 30.0 * k as f32, 22.0, 16.0, i, Cor(BR, 0.92 * vm)); }
                u.risco((w - 28.5, 17.5), (w - 19.5, 26.5), Cor(BR, 0.92 * vm), 1.6);
                u.risco((w - 19.5, 17.5), (w - 28.5, 26.5), Cor(BR, 0.92 * vm), 1.6);
                let f = (video / clipe.max(1.0)).clamp(0.0, 1.0) as f32;
                u.ret(r(16.0, a - 16.0, w - 32.0, 3.0), 1.5, Cor(BR, 0.25 * vm));
                u.ret(r(16.0, a - 16.0, (w - 32.0) * f, 3.0), 1.5, Cor(BR, 0.95 * vm));
            }
            let msg = if an { Some("Volta depois do anúncio".to_string()) } else { if self.msg.as_ref().is_some_and(|m| t > m.1) { self.msg = None; } self.msg.as_ref().map(|m| m.0.clone()) };
            if let Some(s) = msg { let l = u.larg(&s, 12.5, 600) + 32.0; let q = r((w - l) / 2.0, a / 2.0 - 16.0, l, 32.0); u.ret(q, 16.0, Cor(0, 0.7)); u.txt(q, &s, 12.5, 600, Cor(BR, 0.95), Al::C); }
            u.acabar();
            u.animando |= an2;
            unsafe { let _ = GdiFlush(); }
            misturar(d, unsafe { std::slice::from_raw_parts(self.b.px, sw * sh * 4) });
        }
        unsafe {
            if !self.cheia { arredondar(d, sw, sh, 14.0 * esc); }
            let y = self.y - ((1.0 - self.op) * 14.0) as i32;
            let _ = UpdateLayeredWindow(h, None, Some(&POINT { x: self.x, y }), Some(&SIZE { cx: self.w, cy: self.h }), Some(self.a.dc), Some(&POINT::default()), COLORREF(0), Some(&BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: (self.op * 255.0) as u8, AlphaFormat: 1 }), ULW_ALPHA);
            if !self.vis { self.vis = true; let _ = ShowWindow(h, SW_SHOWNOACTIVATE); }
        }
    }
}

/// Cantos redondos com borda suave, direto nos pontos da imagem.
fn arredondar(d: &mut [u8], w: usize, h: usize, raio: f32) {
    let n = raio.ceil() as usize;
    for y in 0..n { for x in 0..n {
        let (dx, dy) = (raio - x as f32 - 0.5, raio - y as f32 - 0.5);
        let a = (raio - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
        if a >= 1.0 { continue; }
        for (px, py) in [(x, y), (w - 1 - x, y), (x, h - 1 - y), (w - 1 - x, h - 1 - y)] { for c in &mut d[(py * w + px) * 4..][..4] { *c = (*c as f32 * a) as u8; } }
    } }
}

extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let e = GetDpiForWindow(h).max(96) as f32 / 96.0;
        let pt = |lp: LPARAM| ((lp.0 & 0xffff) as i16 as f32 / e, (lp.0 >> 16 & 0xffff) as i16 as f32 / e);
        if m == WM_ERASEBKGND { return LRESULT(1); }
        let Some(j) = j() else { return DefWindowProcW(h, m, wp, lp) };
        match m {
            WM_APP => { j.pintar(h); return LRESULT(0); }
            WM_TIMER if j.papel => { let q = j.tela(h); COBERTO.store(crate::papel::coberto(&q), Relaxed); if j.w != q.right - q.left || j.h != q.bottom - q.top { j.vis = false; j.medir(q.right - q.left, q.bottom - q.top); let _ = SetWindowPos(h, None, 0, 0, j.w, j.h, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE); } }
            WM_TIMER => {
                if j.cheia && GetAsyncKeyState(VK_ESCAPE.0 as i32) < 0 { j.encher(h); }
                let (anda, some, an) = { let e = E.lock().unwrap(); (e.anda(), e.oculto, e.anuncio) };
                let mudou = j.antes != (anda, an);
                j.antes = (anda, an);
                let quer = !some && som::agora() - j.parou < 180.0;
                if mudou || j.ui.animando || !anda && (j.op != quer as u8 as f32) || anda && j.op < 1.0 || some && j.vis || j.msg.is_some() { j.pintar(h); }
            }
            WM_MOUSEMOVE => {
                j.ui.mouse = pt(lp);
                if !j.seguindo { j.seguindo = true; let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }; let _ = TrackMouseEvent(&mut t); }
                if let Some((mx, my, x, y)) = j.baixo { let mut p = POINT::default(); let _ = GetCursorPos(&mut p); if (p.x - mx).abs() + (p.y - my).abs() > 5 { j.andou = true; } if j.andou && !j.cheia { j.x = x + p.x - mx; j.y = y + p.y - my; } }
                j.pintar(h);
            }
            WM_MOUSELEAVE => { j.seguindo = false; j.ui.mouse = (-1.0, -1.0); j.pintar(h); }
            WM_LBUTTONDOWN => { let mut p = POINT::default(); let _ = GetCursorPos(&mut p); j.baixo = Some((p.x, p.y, j.x, j.y)); j.andou = false; SetCapture(h); }
            WM_LBUTTONDBLCLK => { diz("alternar"); j.encher(h); } // o primeiro clique ja alternou: desfaz
            WM_LBUTTONUP => {
                let _ = ReleaseCapture();
                if j.baixo.take().is_none() { return LRESULT(0); }
                if j.andou { if !j.cheia { lembrar("x", json!(j.x)); lembrar("y", json!(j.y)); } return LRESULT(0); }
                let ((x, y), w) = (pt(lp), j.w as f32 / e);
                if y < 40.0 && x > w - 40.0 { diz("fechou"); if j.cheia { diz("cheia 0"); } let _ = DestroyWindow(h); } else if y < 40.0 && x > w - 72.0 { j.encher(h); } else if !E.lock().unwrap().anuncio { diz("alternar"); }
            }
            WM_MOUSEWHEEL => {
                let s = ((wp.0 >> 16) as i16).signum() as i32;
                if wp.0 & 8 != 0 { let mut e = E.lock().unwrap(); e.off += s as f64 * 0.05; let (o, n) = (e.off, e.chave("off")); e.certo = true; drop(e); lembrar(&n, json!(o)); j.msg = Some((format!("Ajuste {o:+.2} s").replace('.', ","), som::agora() + 1.2)); } // Ctrl + roda: acerto fino
                else if !j.cheia { let k = TAMS.iter().position(|t| *t == j.w).unwrap_or(1) as i32; let n = TAMS[(k + s).clamp(0, 3) as usize]; if n != j.w { let d = n - j.w; let t = j.tela(h); if j.x + j.w / 2 > (t.left + t.right) / 2 { j.x -= d; } if j.y + j.h / 2 > (t.top + t.bottom) / 2 { j.y -= d * 9 / 16; } j.medir(n, n * 9 / 16); lembrar("w", json!(n)); lembrar("x", json!(j.x)); lembrar("y", json!(j.y)); } }
                j.pintar(h);
            }
            WM_SETCURSOR => { SetCursor(LoadCursorW(None, IDC_HAND).ok()); return LRESULT(1); }
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_DESTROY => { VIVO.store(false, Relaxed); PostQuitMessage(0); }
            _ => return DefWindowProcW(h, m, wp, lp),
        }
        LRESULT(0)
    }
}
