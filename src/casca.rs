//! A casca: barra de cima, dock, ilha e paineis num processo so, desenhados sob demanda.
use crate::ajustes::dados;
use crate::barra::Cfg;
use crate::monitores::{self as mon, Som, Uso};
use crate::{acoes, clipe::Imagem, janelas, midia, reg, tiles::Tiles, ui::*, win};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering::Relaxed};
use std::sync::{mpsc::{channel, Receiver, Sender}, Mutex};
use std::time::{Duration, Instant};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Dwm::DwmFlush, Gdi::*};
use windows::Win32::System::{Com::*, LibraryLoader::GetModuleHandleW, Threading::*};
use windows::Win32::UI::{Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*};

pub enum Ev { Midia, Musica(String), Letra, Andou, Clipe(u32, String), Clima(Box<mon::Tempo>), Aviso(mon::Aviso), Uso(Uso), Volume(i32), Apps(Vec<(String, i32)>), Janelas(Vec<win::Jan>), Procs(Box<crate::tarefas::Lido>), Cidade(Result<(String, f64, f64), String>), Ray(bool), Icones, Troca(crate::alttab::Q), Retrato(isize, win::Foto), Bandeja, CorPapel(Option<u32>), Fundo, Explorador }
/// Chegou um pedido em pedido.txt: a barra le na hora, ate em tela cheia.
pub const PEDIDO: u32 = WM_APP + 9;
static CORREIO: Mutex<Option<Sender<Ev>>> = Mutex::new(None);
static ALVO: AtomicIsize = AtomicIsize::new(0);
pub fn avisar(e: Ev) { if let Some(t) = &*CORREIO.lock().unwrap() { let _ = t.send(e); } unsafe { let _ = PostMessageW(Some(HWND(ALVO.load(Relaxed) as *mut _)), WM_APP, WPARAM(0), LPARAM(0)); } }
pub fn log(s: &str) { use std::io::Write; let p = dados().join("barra.log"); if std::fs::metadata(&p).is_ok_and(|m| m.len() > 200_000) { let _ = std::fs::remove_file(&p); } if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(p) { let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }; let _ = writeln!(f, "{:02}/{:02} {:02}:{:02}:{:02} {s}", t.wDay, t.wMonth, t.wHour, t.wMinute, t.wSecond); } }

// movimento -------------------------------------------------------------------
/// Ritmo geral das animacoes: velocidade (1 = normal) e quanto balancam (1 = normal, menos = mais elastico).
pub static RITMO: AtomicU32 = AtomicU32::new(100);
pub static BALANCO: AtomicU32 = AtomicU32::new(100);
/// Mola amortecida de verdade: aceita mudar de alvo no meio do caminho.
#[derive(Clone, Copy, Debug)] pub struct Fis { pub v: f32, pub alvo: f32, pub vel: f32, pub k: f32, pub c: f32 }
impl Fis {
    pub const fn nova(v: f32, k: f32, c: f32) -> Fis { Fis { v, alvo: v, vel: 0.0, k, c } }
    /// Anda `dt`; devolve se ainda esta se mexendo. `e` e a folga para parar.
    pub fn passo(&mut self, dt: f32, e: f32) -> bool {
        if self.v == self.alvo && self.vel == 0.0 { return false; }
        let dt = dt * RITMO.load(Relaxed) as f32 / 100.0;
        if dt > 0.35 { self.para(self.alvo); return false; }
        let c = self.c * BALANCO.load(Relaxed) as f32 / 100.0;
        let n = ((dt / 0.004) as i32).max(1);
        for _ in 0..n { self.vel += ((self.alvo - self.v) * self.k - self.vel * c) * dt / n as f32; self.v += self.vel * dt / n as f32; }
        if (self.alvo - self.v).abs() < e && self.vel.abs() < e * 14.0 { self.v = self.alvo; self.vel = 0.0; return false; }
        true
    }
    pub fn para(&mut self, v: f32) { self.v = v; self.alvo = v; self.vel = 0.0; }
}
/// Afunda ao apertar e volta com um pulinho.
#[derive(Clone, Copy)] pub struct Toque { pub f: Fis, fundo: f32 }
impl Toque {
    pub const fn novo(fundo: f32) -> Toque { Toque { f: Fis::nova(1.0, 900.0, 30.0), fundo } }
    pub fn apertar(&mut self) { self.f.alvo = self.fundo; self.f.c = 50.0; }
    pub fn soltar(&mut self) { if self.f.alvo == 1.0 { return; } if self.f.v > self.fundo + 0.04 { self.f.v = self.fundo + 0.02; } self.f.alvo = 1.0; self.f.c = 24.0; }
}

// janela transparente -----------------------------------------------------------
pub struct Folha { nome: String, pub h: HWND, im: Imagem, pub x: i32, pub y: i32, pub w: i32, pub a: i32, pub vis: bool, pub op: f32, pub suja: bool, dx: i32, dy: i32, ult: Instant, pub mouse: (f32, f32) }
impl Folha {
    pub fn nova(nome: &str, foco: bool) -> Folha {
        unsafe {
            let i = GetModuleHandleW(None).unwrap();
            let mut e = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW;
            if !foco { e |= WS_EX_NOACTIVATE; }
            let h = CreateWindowExW(e, w!("VisualCleanCasca"), &HSTRING::from(nome), WS_POPUP, 0, 0, 8, 8, None, None, Some(i.into()), None).unwrap();
            Folha { nome: nome.into(), h, im: Imagem::nova(), x: 0, y: 0, w: 0, a: 0, vis: false, op: 1.0, suja: true, dx: 0, dy: 0, ult: Instant::now(), mouse: (-1.0, -1.0) }
        }
    }
    pub fn esc(&self) -> f32 { unsafe { GetDpiForWindow(self.h) }.max(96) as f32 / 96.0 }
    /// Lugar em pontos da tela.
    pub fn por(&mut self, x: i32, y: i32, w: i32, a: i32) { if (x, y, w, a) != (self.x, self.y, self.w, self.a) { (self.x, self.y, self.w, self.a) = (x, y, w.max(1), a.max(1)); self.im.medir(self.w, self.a); self.suja = true; } }
    pub fn mostrar(&mut self, v: bool) { if v != self.vis { self.vis = v; self.suja = true; if !v { unsafe { let _ = ShowWindow(self.h, SW_HIDE); } } } }
    /// Milesimos desde o ultimo quadro, sem mexer no relogio.
    pub fn parada_ms(&self) -> u128 { self.ult.elapsed().as_millis() }
    /// Tempo desde o ultimo quadro, sem saltos.
    pub fn dt(&mut self) -> f32 { let d = self.ult.elapsed().as_secs_f32(); self.ult = Instant::now(); if d > 0.1 { 0.016 } else { d.min(0.04) } }
    pub fn pintar(&mut self, u: &mut Ui, dt: f32, f: impl FnOnce(&mut Ui, f32, f32)) -> bool { self.pintar_parte(u, dt, None, f) }
    /// So o pedaco `q` mudou: o resto da imagem fica como estava.
    pub fn pintar_parte(&mut self, u: &mut Ui, dt: f32, q: Option<R>, f: impl FnOnce(&mut Ui, f32, f32)) -> bool {
        if self.w < 2 { return false; }
        let t0 = Instant::now();
        let e = self.esc();
        u.dt = dt;
        u.carga = 99;
        u.mouse = self.mouse;
        let q = q.map(|q| { let v = |x: f32, s: i32, t: i32| (((x * e) as i32 + s) / 32 * 32).clamp(0, t); RECT { left: v(q.x - 2.0, 0, self.im.w), top: v(q.y - 2.0, 0, self.im.h), right: v(q.x + q.w + 2.0, 32, self.im.w), bottom: v(q.y + q.h + 2.0, 32, self.im.h) } }).filter(|q| q.right > q.left && q.bottom > q.top);
        if u.comecar_parte(self.im.dc, q.unwrap_or(RECT { left: 0, top: 0, right: self.im.w, bottom: self.im.h }), e * 96.0).is_err() { return true; }
        f(u, self.im.w as f32 / e, self.im.h as f32 / e);
        let (mao, an) = (u.mao, u.animando);
        u.acabar();
        unsafe { let _ = GdiFlush(); }
        self.subir_parte(q);
        med(&self.nome, t0.elapsed().as_secs_f64() * 1000.0);
        if self.mouse.0 >= 0.0 && self.vis { unsafe { SetCursor(LoadCursorW(None, if mao { IDC_HAND } else { IDC_ARROW }).ok()); } }
        an
    }
    pub fn subir(&mut self) { self.subir_parte(None) }
    fn subir_parte(&mut self, q: Option<RECT>) {
        unsafe {
            let (p, s, o, b) = (POINT { x: self.x + self.dx, y: self.y + self.dy }, SIZE { cx: self.im.w, cy: self.im.h }, POINT::default(), BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: (self.op.clamp(0.0, 1.0) * 255.0) as u8, AlphaFormat: 1 });
            let i = UPDATELAYEREDWINDOWINFO { cbSize: size_of::<UPDATELAYEREDWINDOWINFO>() as u32, hdcDst: HDC::default(), pptDst: &p, psize: &s, hdcSrc: self.im.dc, pptSrc: &o, crKey: COLORREF(0), pblend: &b, dwFlags: ULW_ALPHA, prcDirty: q.as_ref().map_or(std::ptr::null(), |q| q as *const _) };
            let _ = UpdateLayeredWindowIndirect(self.h, &i);
            if self.vis && !IsWindowVisible(self.h).as_bool() { let _ = ShowWindow(self.h, SW_SHOWNOACTIVATE); }
        }
    }
    /// So muda a opacidade e o lugar: a imagem que ja esta la continua, sem copiar nada.
    pub fn andar(&mut self, dx: i32, dy: i32) {
        (self.dx, self.dy) = (dx, dy);
        if self.op >= 1.0 && (dx, dy) == (0, 0) { return self.subir(); } // chegou: manda a imagem inteira uma vez
        unsafe {
            let p = POINT { x: self.x + dx, y: self.y + dy };
            let _ = UpdateLayeredWindow(self.h, None, Some(&p), None, None, None, COLORREF(0), Some(&BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: (self.op.clamp(0.0, 1.0) * 255.0) as u8, AlphaFormat: 1 }), ULW_ALPHA);
            if self.vis && !IsWindowVisible(self.h).as_bool() { let _ = ShowWindow(self.h, SW_SHOWNOACTIVATE); }
        }
    }
    /// Cursor dentro dela, em pontos dela.
    pub fn cursor(&self) -> (f32, f32) { let p = cursor(); let e = self.esc(); ((p.0 - self.x) as f32 / e, (p.1 - self.y) as f32 / e) }
}
impl Drop for Folha { fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.h); } } }
pub fn cursor() -> (i32, i32) { let mut p = POINT::default(); unsafe { let _ = GetCursorPos(&mut p); } (p.x, p.y) }

#[derive(Clone, Copy, PartialEq, Debug)] pub enum Bt { E, D, M }
#[derive(Clone, Debug)] pub enum Ent { Move, Sai, Baixa(Bt), Sobe(Bt), Roda(f32), Letra(char), Tecla(u16), Perdeu, Fecha, Arrasta, Solta(Vec<String>) }
static mut FILA: Vec<(isize, Ent, (f32, f32))> = vec![];
#[allow(static_mut_refs)] fn fila() -> &'static mut Vec<(isize, Ent, (f32, f32))> { unsafe { &mut FILA } }
/// Evento que nao veio do mouse comum (arquivo arrastado).
pub fn empurra(h: HWND, e: Ent, p: (f32, f32)) { let f = fila(); if matches!(e, Ent::Arrasta) { f.retain(|x| x.0 != h.0 as isize || !matches!(x.1, Ent::Arrasta)); } f.push((h.0 as isize, e, p)); unsafe { let _ = PostMessageW(Some(h), WM_APP, WPARAM(0), LPARAM(0)); } }
extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let e = GetDpiForWindow(h).max(96) as f32 / 96.0;
        let p = || ((lp.0 & 0xffff) as i16 as f32 / e, (lp.0 >> 16 & 0xffff) as i16 as f32 / e);
        let por = |x: Ent, p: (f32, f32)| fila().push((h.0 as isize, x, p));
        match m {
            WM_MOUSEMOVE => { let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }; let _ = TrackMouseEvent(&mut t); por(Ent::Move, p()); }
            WM_MOUSELEAVE => por(Ent::Sai, (-1.0, -1.0)),
            WM_LBUTTONDOWN => { SetCapture(h); por(Ent::Baixa(Bt::E), p()); }
            WM_LBUTTONUP => { let _ = ReleaseCapture(); por(Ent::Sobe(Bt::E), p()); }
            WM_RBUTTONUP => por(Ent::Sobe(Bt::D), p()),
            WM_MBUTTONUP => por(Ent::Sobe(Bt::M), p()),
            WM_MOUSEWHEEL => por(Ent::Roda((wp.0 >> 16) as i16 as f32 / 120.0), (0.0, 0.0)),
            WM_CHAR => if let Some(c) = char::from_u32(wp.0 as u32) { por(Ent::Letra(c), (0.0, 0.0)) },
            WM_KEYDOWN | WM_SYSKEYDOWN => { por(Ent::Tecla(wp.0 as u16), (0.0, 0.0)); if m == WM_SYSKEYDOWN { return DefWindowProcW(h, m, wp, lp); } }
            WM_ACTIVATE if wp.0 & 0xffff == 0 => por(Ent::Perdeu, (0.0, 0.0)),
            WM_CLOSE => por(Ent::Fecha, (0.0, 0.0)),
            PEDIDO => fila().push((0, Ent::Tecla(998), (0.0, 0.0))),
            WM_HOTKEY => fila().push((0, Ent::Tecla(wp.0 as u16), (0.0, 0.0))),
            WM_DISPLAYCHANGE | WM_DPICHANGED => fila().push((0, Ent::Tecla(999), (0.0, 0.0))),
            WM_SETCURSOR => return LRESULT(1),
            WM_ERASEBKGND => return LRESULT(1),
            WM_QUERYENDSESSION => { std::fs::write(dados().join("sair"), "").ok(); return LRESULT(1); }
            _ => return DefWindowProcW(h, m, wp, lp),
        }
        LRESULT(0)
    }
}

/// Para outro processo nosso usar as mesmas folhas: registra o tipo de janela e entrega o que aconteceu nelas.
pub fn registrar() { unsafe { let i = GetModuleHandleW(None).unwrap(); RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: i.into(), lpszClassName: w!("VisualCleanCasca"), ..Default::default() }); } }
pub fn recolher() -> Vec<(isize, Ent, (f32, f32))> { std::mem::take(fila()) }
/// Quanto tempo o desenho de cada parte leva: anota media e pior caso de vez em quando, para achar engasgo no PC de verdade.
pub fn med(n: &str, ms: f64) {
    type Q = (std::collections::BTreeMap<String, (u32, f64, f64)>, Instant);
    static M: Mutex<Option<Q>> = Mutex::new(None);
    let mut m = M.lock().unwrap();
    let m = m.get_or_insert_with(|| (Default::default(), Instant::now()));
    if !m.0.contains_key(n) { m.0.insert(n.into(), Default::default()); }
    let e = m.0.get_mut(n).unwrap();
    e.0 += 1; e.1 += ms; e.2 = e.2.max(ms);
    if m.1.elapsed().as_secs() >= if cfg!(feature = "teste") { 5 } else { 600 } { let s: Vec<String> = m.0.iter().map(|(k, v)| format!("{k} {}x {:.1} ms (pior {:.0})", v.0, v.1 / v.0 as f64, v.2)).collect(); log(&format!("ritmo: {}", s.join(", "))); m.0.clear(); m.1 = Instant::now(); }
}
pub type Acao = Box<dyn FnOnce(&mut Casca)>;
pub struct Casca {
    pub ui: Ui, pub cfg: Cfg, hora: Option<std::time::SystemTime>, pub tiles: Tiles, rx: Receiver<Ev>,
    pub topo: crate::topo::Topo, pub dock: crate::dock::Dock, pub ilha: crate::ilha::Ilha, pub painel: Option<crate::paineis::Painel>, pub menu: Option<crate::paineis::Menu>, pub progs: crate::programas::Programas, pub bus: crate::busca::Busca, pub alt: crate::alttab::Alternar, pub tar: Option<crate::tarefas::Tarefas>,
    pub plug: crate::plugins::Plugins, semfrente: Option<Instant>, acertou: u32, cede: bool, papel_cor: Option<u32>, mesa_vez: u32, segue: Option<u32>, segue_alvo: Option<u32>, papel_visto: String, visual_meu: Value, pub vis: crate::visual::Visual, pub uso: Uso, pub apps: Vec<(String, i32)>, clipe: midia::Clipe, jogo: bool, cheia: bool, bandeja: bool, volta: u32, ray: bool, meu_atalho: bool, pub sair: bool, depois: Vec<(Instant, Acao)>, fechou: (u8, Instant), rodou: Instant, exe: Option<std::time::SystemTime>,
}
fn trava() -> Option<HANDLE> { unsafe { let m = CreateMutexW(None, false, w!("VisualClean_unica")).ok()?; if GetLastError() == ERROR_ALREADY_EXISTS { let _ = CloseHandle(m); return None; } Some(m) } }
pub fn hora_cfg() -> Option<std::time::SystemTime> { std::fs::metadata(dados().join("config.json")).and_then(|m| m.modified()).ok() }
pub fn autostart(on: bool) {
    let v = std::env::current_exe().ok().filter(|_| on).map(|e| reg::Val::Sz(format!("\"{}\" --barra", e.display())));
    let _ = reg::por(reg::Raiz::U, r"Software\Microsoft\Windows\CurrentVersion\Run", "GustavoCustomizer", v.as_ref());
}
pub fn abrir(esperar: bool) {
    let mut t = trava();
    for _ in 0..if esperar { 60 } else { 0 } { if t.is_some() { break; } std::thread::sleep(Duration::from_millis(200)); t = trava(); }
    if t.is_none() { return; }
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let _ = SetPriorityClass(GetCurrentProcess(), ABOVE_NORMAL_PRIORITY_CLASS);
        let _ = windows::Win32::Media::timeBeginPeriod(1);
        let i = GetModuleHandleW(None).unwrap();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: i.into(), lpszClassName: w!("VisualCleanCasca"), hIcon: LoadIconW(Some(i.into()), PCWSTR(1 as *const u16)).unwrap_or_default(), ..Default::default() });
    }
    crate::quedas::ligar();
    std::panic::set_hook(Box::new(|i| log(&format!("erro: {i}"))));
    let _ = std::fs::remove_file(dados().join("sair"));
    let _ = std::fs::write(dados().join("aberta"), "");
    crate::jeitos::arrumar();
    let mut c = match Casca::nova() { Ok(c) => c, Err(e) => { log(&format!("nao abriu: {e}")); return; } };
    c.comecar();
    c.rodar();
    c.limpar();
    std::process::exit(0); // os monitores rodam em linhas que nao seguram dados
}
impl Casca {
    fn nova() -> Result<Casca, String> {
        let ui = Ui::novo().map_err(|e| e.message())?;
        let (tx, rx) = channel();
        *CORREIO.lock().unwrap() = Some(tx);
        let cfg = Cfg::ler();
        let topo = crate::topo::Topo::novo();
        ALVO.store(topo.f.h.0 as isize, Relaxed);
        Ok(Casca { ui, hora: hora_cfg(), tiles: Tiles::default(), rx, topo, dock: crate::dock::Dock::novo(), ilha: crate::ilha::Ilha::nova(), painel: None, menu: None, progs: crate::programas::Programas::novo(), bus: crate::busca::Busca::nova(), alt: crate::alttab::Alternar::novo(), tar: None, plug: Default::default(), semfrente: None, acertou: 0, cede: false, papel_cor: None, mesa_vez: 0, segue: None, segue_alvo: None, papel_visto: "?".into(), visual_meu: Value::Null, vis: Default::default(), uso: Uso::default(), apps: vec![], clipe: Default::default(), jogo: false, cheia: false, bandeja: false, volta: 0, ray: false, meu_atalho: false, sair: false, depois: vec![], fechou: (0, Instant::now()), rodou: Instant::now(), exe: crate::fundo::hora_exe(), cfg })
    }
    fn vestir(&self) { let a = self.cfg.s("acento", "Azul"); aparencia(self.segue.unwrap_or(crate::paginas::cor_de(&a)), self.cfg.s("modo", "escuro") == "claro"); }
    /// Cor que o tema esta seguindo (da capa ou do papel de parede). Vai chegando aos poucos.
    pub fn seguir(&mut self, c: Option<u32>) {
        if c == self.segue_alvo { return; }
        self.segue_alvo = c;
        let _ = std::fs::write(dados().join("tema_cor.txt"), c.map_or(String::new(), |c| format!("#{c:06x}")));
        self.passo_cor(0);
    }
    fn passo_cor(&mut self, k: u32) {
        let fim = self.segue_alvo.unwrap_or_else(|| crate::paginas::cor_de(&self.cfg.s("acento", "Azul")));
        let ini = acento();
        self.segue = if k >= 8 { self.segue_alvo } else { Some(mistura(ini, fim, 0.34)) };
        self.vestir(); self.estilo();
        for f in [&mut self.topo.f, &mut self.dock.f, &mut self.ilha.f] { f.suja = true; }
        if k == 1 || k >= 8 { crate::ilha::pintar_barra(self); }
        if k >= 8 && crate::tiles::seguir(self.segue_alvo) && self.cfg.b("tema_segue_icones", true) { self.icones_tema(); }
        if k < 8 { let alvo = self.segue_alvo; self.em(55, move |c| if c.segue_alvo == alvo { c.passo_cor(k + 1) }); }
    }
    /// Fundo do dock quando o tema segue uma cor.
    pub fn tinge(&self) -> Option<u32> { self.segue.filter(|_| self.cfg.b("tema_segue_fundo", true) && !claro()).map(|x| mistura(x, 0x0c0c10, 0.6)) }
    /// Cor do papel de parede em uso, pela previa dele ou pela foto que fica na area de trabalho. Numa linha separada: a lista de papeis pode ser enorme.
    fn cor_do_papel(&mut self) {
        let a = format!("{}|{:?}", crate::papel::atual(), std::fs::metadata(dados().join("papel.json")).and_then(|m| m.modified()).ok());
        if a == self.papel_visto { return; }
        self.papel_visto = a;
        std::thread::spawn(|| {
            unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
            let Ok(u) = Ui::novo() else { return };
            let a = crate::papel::atual();
            let mut l: Vec<String> = crate::papel::acervo().into_iter().find(|p| !a.is_empty() && p.arq.to_string_lossy().eq_ignore_ascii_case(&a)).map(|p| p.previa.to_string_lossy().into_owned()).into_iter().collect();
            if let Some(d) = std::path::Path::new(&a).parent() { for n in ["preview.jpg", "preview.png", "preview.gif"] { l.push(d.join(n).to_string_lossy().into_owned()); } }
            if [".jpg", ".jpeg", ".png", ".bmp"].iter().any(|e| a.to_lowercase().ends_with(e)) { l.push(a); }
            l.push(dados().join("papel-parado.bmp").to_string_lossy().into_owned());
            l.extend(reg::sz(reg::Raiz::U, r"Control Panel\Desktop", "WallPaper"));
            // o primeiro que tiver cor vale; se todos forem em preto e branco, o tema fica grafite
            let f: Vec<_> = l.iter().filter(|p| std::path::Path::new(p).is_file()).filter_map(|p| u.abrir_pontos(Some(p), &[])).collect();
            let c = f.iter().find_map(crate::ilha::viva).or_else(|| (!f.is_empty()).then_some(0x9c9ca4));
            avisar(Ev::CorPapel(c));
        });
    }
    fn icones_tema(&mut self) { self.dock.recarregar(&self.cfg); self.progs.refazer(); self.mesa_vez += 1; let v = self.mesa_vez; self.em(4000, move |c| if c.mesa_vez == v { crate::mesa::aplicar(c); }); } // a area de trabalho espera a cor firmar
    /// Escolhe de onde vem a cor agora. Seguindo a musica, com nada tocando vale a do papel.
    pub fn tema(&mut self) {
        let c = match self.cfg.s("tema_segue", "nada").as_str() { "musica" => self.ilha.cor().or(self.papel_cor), "papel" => self.papel_cor, _ => None };
        self.seguir(c);
    }
    /// Cor inteira do tema, para a barra e a ilha.
    pub fn tema_cor(&self) -> Option<u32> { self.segue.filter(|_| self.cfg.b("tema_segue_fundo", true) && !claro() && self.cfg.s("tema_segue", "nada") != "nada") }
    pub fn tema_alvo(&self) -> Option<u32> { self.segue_alvo.filter(|_| self.tema_cor().is_some()) }
    /// Cores, fonte, tamanhos e ritmo que valem para tudo.
    fn estilo(&self) {
        let c = &self.cfg;
        let cor = |k: &str| crate::visual::hex(&c.s(k, ""));
        SOLIDO.store(c.b("solido", false), Relaxed);
        por_estilo(Estilo { painel: cor("painel_cor").or_else(|| self.segue.filter(|_| c.b("tema_segue_fundo", true) && c.s("modo", "escuro") != "claro").map(|x| mistura(x, 0x0c0c10, 0.74))), borda: cor("painel_borda"), opac: if solido() { Some(1.0) } else { c.g("painel_opac").and_then(|v| v.as_f64()).map(|v| v as f32) }, canto: c.n("painel_canto", 100) as f32 / 100.0, barra_txt: cor("barra_texto"), ilha_txt: cor("ilha_texto"), fonte: c.s("fonte", ""), letra: c.n("fonte_tam", 100).clamp(80, 125) as f32 / 100.0 });
        RITMO.store(c.n("anim_ritmo", 100).clamp(40, 250) as u32, Relaxed);
        BALANCO.store((150 - c.n("anim_mola", 50)).clamp(45, 150) as u32, Relaxed);
        crate::topo::medidas(c.n("barra_alt", 32) as u32, if c.s("barra_forma", "inteira") == "flutuante" { c.n("barra_folga", 8) as u32 } else { 0 });
        midia::ADIANTA.store(c.n("letra_tempo", 0) as i32, Relaxed);
        crate::anima::carregar(c);
    }
    fn comecar(&mut self) {
        if let Some(o) = self.vis.ver(&self.cfg.s("visual", "")) { self.cfg.em = o; }
        self.vestir(); self.estilo();
        if let Ok(e) = std::env::current_exe() { use std::os::windows::process::CommandExt; let _ = std::process::Command::new(&e).args(["--vigia", &std::process::id().to_string()]).creation_flags(0x08000000).spawn(); }
        if self.cfg.b("mostra_dock", true) { win::esconder_barra(); }
        self.medir();
        self.dock.recarregar(&self.cfg);
        crate::arrasta::ligar(self.dock.f.h);
        self.aplicar_janelas();
        janelas::ligar();
        midia::ligar();
        std::thread::spawn(midia::original);
        mon::lugar(&self.cfg.s("cidade", "São Paulo, Brasil"), self.cfg.f("lat", -23.5475), self.cfg.f("lon", -46.6361));
        mon::clima(); mon::avisos(); mon::uso(); mon::olheiro(); crate::reforco::ligar(); crate::reforco::por_eq(&crate::reforco::eq_de(&self.cfg)); crate::atualiza::vigiar();
        self.mostrar();
        if self.cfg.b("mostra_barra", true) { self.reservar(); }
        crate::fundo::ligar();
        if self.cfg.b("esconder_icones", false) { self.area(false); }
        autostart(self.cfg.b("autostart", true));
        self.ver_ray();
        self.em(4000, |c| crate::mesa::aplicar(c));
    }
    /// Acorda o desenho daqui a pouco.
    pub fn em_breve(&mut self, ms: u64) { let t = Instant::now() + Duration::from_millis(ms); if !self.depois.iter().any(|d| d.0 <= t) { self.depois.push((t, Box::new(|_| {}))); } }
    /// Faz algo daqui a pouco, sem travar.
    pub fn em(&mut self, ms: u64, f: impl FnOnce(&mut Casca) + 'static) { self.depois.push((Instant::now() + Duration::from_millis(ms), Box::new(f))); }
    pub fn medir(&mut self) { let t = win::principal(); let e = self.topo.f.esc(); let m = (crate::topo::folga() * e).round() as i32; self.topo.f.por(t.left + m, t.top + m, t.right - t.left - 2 * m, (crate::topo::alt() * e).round() as i32); self.dock.posicionar(&self.cfg); // a ilha acompanha a barra de baixo, e sai da frente quando o dock esta no alto sem a barra
        let na = self.cfg.s("ilha_lugar", "topo") == "dock" && ["baixo", "cima"].contains(&self.cfg.s("dock_lado", "baixo").as_str()) || self.dock.no_alto() && !self.cfg.b("mostra_barra", true);
        let b = (na && self.cfg.b("mostra_dock", true)).then(|| { let a = self.dock.ancora(&self.cfg); (a.1, a.2) });
        let alto = (self.dock.no_alto() && self.cfg.b("mostra_dock", true)).then(|| self.dock.ancora(&self.cfg).1);
        // com a barra em pe nao ha "junto": ela fica no alto e so aparece com aviso
        let lateral = b.is_none() && self.cfg.s("ilha_lugar", "topo") == "dock";
        self.ilha.posicionar(b, &if lateral { "avisos".into() } else { self.cfg.s("ilha_mostra", "musica") }, alto); }
    /// De onde um painel nasce: da barra de cima, se o mouse esta nela, ou da barra liquida.
    fn nasce(&mut self, cx: f32) -> (i32, i32, bool) {
        if self.dock.tem_origem() { return self.dock.ancora(&self.cfg); } // clicaram em algo dela
        let f = &self.topo.f;
        let cur = cursor();
        let na_barra = self.cfg.b("mostra_barra", true) && (!crate::jeitos::liquida(&self.cfg) || !self.cfg.b("mostra_dock", true) || cur.1 < f.y + f.a && cur.1 >= f.y - 4 && !self.dock.em_cima());
        if na_barra || !crate::jeitos::liquida(&self.cfg) { (f.x + (cx * f.esc()) as i32, f.y + f.a, false) } else { self.dock.ancora(&self.cfg) }
    }
    fn alt_topo(&self) -> i32 { ((crate::topo::alt() + crate::topo::folga() * 1.5) * self.topo.f.esc()).round() as i32 }
    fn reservar(&self) { win::reservar_topo(self.topo.f.h, win::principal(), self.alt_topo()); }
    /// Aplica o que esta ligado: barra, ilha e dock.
    fn mostrar(&mut self) {
        let j = self.jogo || self.cheia;
        self.topo.f.mostrar(self.cfg.b("mostra_barra", true) && !j && !self.cede);
        win::vidro(self.topo.f.h, !solido() && self.cfg.b("vidro", true) && crate::topo::folga() == 0.0 && self.cfg.f("barra_opac", 1.0) > 0.02);
        self.ilha.poder(self.cfg.b("mostra_ilha", true) && !j && !self.cede);
        self.dock.permitido = self.cfg.b("mostra_dock", true) && !j && !(self.cede && win::captura_aberta());
        if !self.dock.permitido { self.dock.sumir(); } // em jogo ninguem mais chama conferir: some ja
        crate::alttab::PRINT.store(self.cfg.b("print_win", true), Relaxed);
        // em jogo tambem: desligar aqui fazia o do Windows abrir, e o nosso entrar por cima quando o jogo saia da frente
        crate::alttab::ligar(self.cfg.b("alttab", true), if j { if self.cfg.b("win_jogo", true) { 3 } else { 0 } } else { match self.cfg.s("tecla_win", "busca").as_str() { "busca" => 1, "programas" => 2, _ => 0 } });
        crate::bandeja::ligar(self.cfg.b("mostra_barra", true) && self.cfg.b("ver_bandeja", true) || crate::jeitos::liquida(&self.cfg) && self.cfg.b("mostra_dock", true) && self.cfg.b("dock_bandeja", true));
    }
    fn aplicar_janelas(&self) {
        let c = &self.cfg;
        *janelas::AJ.lock().unwrap() = janelas::Aj { anim: c.b("anim_janelas", true), transp: c.b("transp", true) && !c.b("solido", false), forca: c.n("transp_forca", 88) };
        win::efeitos(c.b("anim_janelas", true));
        win::explorador_limpo(c.b("explorador_limpo", true));
        if !c.b("anim_janelas", true) { janelas::esquecer(); }
        *win::FORA.lock().unwrap() = win::GRUPOS.iter().filter(|g| !c.b(g.0, true)).flat_map(|g| g.1.iter().copied()).collect();
        if !c.b("transp", true) || c.b("solido", false) { win::opacas(false); } else {
            let f = c.n("transp_forca", 88);
            for j in win::janelas() { let h = HWND(j.h as *mut _); if win::pode_transparente(h, &j.exe) { win::transparente(h, f); } else if win::nossa(h) { win::transparente(h, 100); } }
        }
    }
    fn area(&self, mostrar: bool) {
        let f = dados().join("icones_ocultos");
        if !mostrar && win::icones_visiveis() { let _ = std::fs::write(&f, ""); win::icones(false); } else if mostrar && f.exists() { win::icones(true); let _ = std::fs::remove_file(&f); }
    }
    fn ver_ray(&self) { std::thread::spawn(|| avisar(Ev::Ray(crate::raycast::instalado()))); }
    /// Com outra busca instalada, Alt+Espaco e dela.
    fn atalho(&mut self, on: bool) {
        let q = on && !self.usa_ray();
        if q != self.meu_atalho { unsafe { if q { self.meu_atalho = RegisterHotKey(Some(self.topo.f.h), 1, MOD_ALT | MOD_NOREPEAT, 0x20).is_ok(); } else { let _ = UnregisterHotKey(Some(self.topo.f.h), 1); self.meu_atalho = false; } } }
    }

    fn rodar(&mut self) {
        let mut tique = Instant::now();
        let mut m = MSG::default();
        while !self.sair {
            unsafe { while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); } }
            while let Ok(e) = self.rx.try_recv() { self.chegou(e); }
            for (h, e, p) in std::mem::take(fila()) { self.entrada(h, e, p); }
            let ag = Instant::now();
            while let Some(i) = self.depois.iter().position(|d| d.0 <= ag) { let f = self.depois.remove(i).1; f(self); }
            if self.painel.is_none() { crate::vivo::querer(2, None); }
            if tique.elapsed().as_millis() >= 200 { if let Some(p) = win::print_aberto() { for h in [self.dock.f.h, self.ilha.f.h, self.topo.f.h] { unsafe { let _ = SetWindowPos(h, Some(p), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } } } }
            if tique.elapsed().as_millis() >= 200 { tique = Instant::now(); self.tique(); }
            if !self.jogo && !self.cheia && self.dock.f.vis && !self.dock.oculto && self.vis.quer() { let l = self.dock.para_script(); if self.vis.passo(&l) { self.dock.f.suja = true; } }
            let anda = self.quadro();
            unsafe {
                if anda { let q = Instant::now(); let _ = DwmFlush(); if q.elapsed().as_millis() < 2 { std::thread::sleep(Duration::from_millis(6)); } }
                else {
                    let mut t = 200u64.saturating_sub(tique.elapsed().as_millis() as u64);
                    if self.dock.f.vis && !self.dock.oculto && self.vis.anima() { t = t.min(30); }
                    if self.painel.is_some() || self.menu.is_some() || self.progs.f.vis || self.bus.f.vis { t = t.min(30); }
                    if let Some(d) = self.depois.iter().map(|d| d.0).min() { t = t.min(d.saturating_duration_since(Instant::now()).as_millis() as u64 + 1); }
                    if fila().is_empty() && t > 0 { let _ = MsgWaitForMultipleObjects(None, false, t as u32, QS_ALLINPUT); }
                }
            }
        }
    }
    /// Desenha so o que mudou. Devolve se algo ainda se mexe.
    fn quadro(&mut self) -> bool {
        let mut a = false;
        a |= crate::topo::quadro(self);
        a |= crate::ilha::quadro(self);
        a |= crate::dock::quadro(self);
        a |= crate::paineis::quadro(self);
        a |= crate::programas::quadro(self);
        a |= crate::busca::quadro(self);
        a |= crate::tarefas::quadro(self);
        a |= crate::alttab::quadro(self);
        a
    }
    fn entrada(&mut self, h: isize, e: Ent, p: (f32, f32)) {
        if h == 0 { if let Ent::Tecla(n) = e { if n == 998 { self.recados(); } else if n == 999 { self.em(400, |c| { c.medir(); if c.cfg.b("mostra_barra", true) { c.reservar(); } }); } else { crate::busca::alternar(self); } } return; }
        let eh = |f: &Folha| f.h.0 as isize == h;
        let marca = |f: &mut Folha| { match e { Ent::Move | Ent::Baixa(_) | Ent::Sobe(_) | Ent::Arrasta => f.mouse = p, Ent::Sai => f.mouse = (-1.0, -1.0), _ => {} } f.suja = true; };
        if eh(&self.topo.f) { marca(&mut self.topo.f); crate::topo::entrada(self, e, p); }
        else if eh(&self.ilha.f) { marca(&mut self.ilha.f); crate::ilha::entrada(self, e, p); }
        else if eh(&self.dock.f) { marca(&mut self.dock.f); crate::dock::entrada(self, e, p); }
        else if self.menu.as_ref().is_some_and(|m| eh(&m.f)) { marca(&mut self.menu.as_mut().unwrap().f); crate::paineis::entrada_menu(self, e, p); }
        else if self.painel.as_ref().is_some_and(|m| eh(&m.f)) { marca(&mut self.painel.as_mut().unwrap().f); crate::paineis::entrada(self, e, p); }
        else if let Some(k) = self.plug.dono(h) { crate::plugins::entrada(self, k, e, p); }
        else if eh(&self.alt.f) { marca(&mut self.alt.f); crate::alttab::entrada(self, e, p); }
        else if eh(&self.progs.f) { marca(&mut self.progs.f); crate::programas::entrada(self, e, p); }
        else if eh(&self.progs.fd) { crate::programas::no_fundo(self, e); }
        else if eh(&self.bus.f) { marca(&mut self.bus.f); crate::busca::entrada(self, e, p); }
        else if self.tar.as_ref().is_some_and(|m| eh(&m.f)) { marca(&mut self.tar.as_mut().unwrap().f); crate::tarefas::entrada(self, e, p); }
    }
    fn chegou(&mut self, e: Ev) {
        match e {
            Ev::Midia => { crate::ilha::midia(self); self.dock.f.suja = true; }
            Ev::Troca(crate::alttab::Q::Print) => crate::fundo::eu(&["--acao", "print"]),
            Ev::Troca(crate::alttab::Q::Win) => if self.cfg.s("tecla_win", "busca") == "programas" { crate::programas::alternar(self) } else { crate::busca::alternar(self) },
            Ev::Troca(q) => crate::alttab::tecla(self, q),
            Ev::Retrato(h, f) => crate::alttab::retrato(self, h, f),
            Ev::Bandeja => { self.topo.f.suja = true; if let Some(p) = &mut self.painel { if p.tipo == 3 { p.f.suja = true; } } }
            Ev::Icones => crate::mesa::aplicar(self),
            Ev::CorPapel(v) => { log(&format!("cor do papel: {}", v.map_or("nenhuma".into(), |c| format!("#{c:06x}")))); self.papel_cor = v; self.tema(); }
            Ev::Letra => { crate::ilha::letra(self); self.dock.f.suja = true; }
            Ev::Andou => { self.clipe.oculto = self.jogo; let (on, onde, pausa) = (self.cfg.b("clipes", true), self.cfg.s("clipe_onde", "papel"), self.cfg.s("musica_pausa", "20")); self.clipe.tempo(on, &onde, pausa.parse().unwrap_or(f64::MAX)); }
            Ev::Clipe(v, s) => if let Some(c) = self.clipe.disse(v, &s) { if c != self.cheia { self.cheia = c; self.mostrar(); } },
            Ev::Clima(t) => { self.ilha.tempo = Some(*t); crate::ilha::mudar(self); }
            Ev::Aviso(a) => if !a.app.to_lowercase().contains("discord") && !self.cfg.b("perturbe", false) { let ms = self.cfg.n("aviso_tempo", 5) * 1000; crate::ilha::avisar(self, crate::ilha::Tipo::App { app: a.app, titulo: a.titulo, texto: a.texto }, ms as u64); },
            Ev::Uso(d) => { let io = self.uso.io; self.uso = Uso { io, ..d }; self.topo.f.suja |= self.cfg.b("ver_uso", true) || self.cfg.b("ver_rede", false); self.ilha.f.suja |= self.ilha.aberta; if let Some(p) = &mut self.painel { p.f.suja = true; } if let Some(t) = &mut self.tar { t.uso(&d); } }
            Ev::Explorador => { let t = win::principal(); let f = &self.dock.f; let (x, y) = if self.dock.f.vis { (f.x + f.w / 2, f.y) } else { ((t.left + t.right) / 2, t.bottom - 120) }; self.abrir_menu(x, y, true, vec![("\u{1}O Explorador do Windows não abriu".into(), None), (String::new(), None), ("Reiniciar o Explorador (fecha as pastas abertas)".into(), Some(Box::new(|_: &mut Casca| acoes::reiniciar_explorador()))), ("Agora não".into(), Some(Box::new(|_: &mut Casca| {})))]); }
            Ev::Fundo => {} // o desenho seguinte ja pega
            Ev::Volume(v) => { self.topo.f.suja = true; self.dock.f.suja = true; if let Some(p) = &mut self.painel { p.f.suja = true; } if self.painel.is_none() { crate::ilha::avisar(self, crate::ilha::Tipo::Volume(v), 1400); } }
            Ev::Musica(t) => { self.ilha.f.suja = true; if !t.is_empty() { self.dizer(&t); } }
            Ev::Apps(l) => { self.apps = l; if let Some(p) = &mut self.painel { p.f.suja = true; } }
            Ev::Janelas(l) => { janelas::lista(&l); crate::dock::janelas(self, l); }
            Ev::Procs(l) => if let Some(t) = &mut self.tar { t.chegou(*l); },
            Ev::Cidade(r) => match r { Ok((n, a, o)) => { mon::lugar(&n, a, o); self.cfg.por(&[("cidade", json!(n)), ("lat", json!(a)), ("lon", json!(o))]); self.hora = hora_cfg(); } Err(e) => crate::ilha::avisar(self, crate::ilha::Tipo::App { app: "Clima".into(), titulo: e, texto: String::new() }, 3000) },
            Ev::Ray(v) => { self.ray = v; let j = self.jogo; self.atalho(!j); }
        }
    }
    fn tique(&mut self) { let q = Instant::now(); self.tique2(); med("tique", q.elapsed().as_secs_f64() * 1000.0); }
    fn tique2(&mut self) {
        self.volta += 1;
        if dados().join("sair").exists() { let _ = std::fs::remove_file(dados().join("sair")); self.sair = true; return; }
        if self.volta % 40 == 0 { crate::instala::trocar(); }
        if self.volta == 150 || self.volta % 9000 == 0 { log(&crate::quedas::peso()); }
        if self.volta == 300 { std::thread::spawn(crate::instala::faxina); }
        if self.volta == 100 { let l = crate::bandeja::lista(); log(&format!("bandeja: {} icones", l.len())); }
        if self.volta % 40 == 0 && self.exe.is_some() && crate::fundo::hora_exe().is_some_and(|x| Some(x) != self.exe) { return self.reiniciar(); } // chegou versao nova
        // entre uma janela e outra nao ha frente: espera um pouco, mas nao para sempre
        let j = if win::frente().is_invalid() { self.semfrente.get_or_insert_with(Instant::now).elapsed().as_millis() < 1500 && self.jogo } else { self.semfrente = None; !self.cheia && win::tela_cheia() };
        if j != self.jogo { // em jogo ou video em tela cheia, some e para de desenhar
            self.jogo = j;
            log(&if j { format!("tela cheia: {}", win::base(&win::exe(win::frente()))) } else { "voltou da tela cheia".into() });
            if j { self.plug.sumir(); if self.progs.f.vis { self.progs.sumir(); } if self.bus.f.vis { self.bus.sumir(); } }
            mon::PAUSA.store(j, Relaxed);
            janelas::PAUSA.store(j, Relaxed);
            self.atalho(!j);
            self.mostrar();
        }
        let some = !self.bandeja && self.cfg.b("mostra_dock", true);
        if some && self.volta % 3 == 0 { win::esconder_botao(); }
        if j { if some && win::barra_apareceu() { win::esconder_barra(); } return; } // o Explorador mostra a barra dele quando quer, ate por cima do jogo
        let a = win::painel_no_alto();
        if a != self.cede { self.cede = a; log(&if a { format!("painel no alto: {}", win::base(&win::exe(win::frente()))) } else { "painel do alto saiu".into() }); self.mostrar(); if !a { self.topo.f.suja = true; self.ilha.f.suja = true; } }
        crate::plugins::quadro(self);
        #[cfg(feature = "teste")] if dados().join("cair").exists() { let _ = std::fs::remove_file(dados().join("cair")); unsafe { std::ptr::null_mut::<u32>().write_volatile(7); } }
        crate::alttab::usada(win::frente());
        self.recados();
        self.de_fora();
        self.olhar_visual();
        if self.volta % 5 == 0 { self.dar_dados(); let t = self.vis.texto(); self.topo.roteiro(&t); }
        let (b, i, d) = (self.topo.f.h, self.ilha.f.h, self.dock.f.h);
        for h in [d, b, i] { if win::minimizada(h) { unsafe { let _ = ShowWindow(h, SW_SHOWNOACTIVATE); } win::no_topo(h); } } // Win+D e afins minimizam: volta sozinho
        win::abaixo_de(b, i);
        crate::dock::conferir(self);
        crate::ilha::conferir(self);
        self.topo.relogio(&self.cfg);
        if some && (win::barra_apareceu() || self.volta % 50 == 0) { win::esconder_barra(); }
        if self.volta % 3 == 0 {
            let f = win::frente();
            if !f.is_invalid() && win::pid(f) != std::process::id() && !crate::regras::classe(f).starts_with("VisualCleanCasca") {
                let mesa = win::da_mesa(f);
                let e = win::exe(f);
                let loja = win::base(&e) == "applicationframehost"; // apps da Store dividem o mesmo programa
                let n = if mesa { "Área de trabalho".to_string() } else if loja { win::titulo(f) } else { let n = win::nome_app(&e); if n.is_empty() { "Windows".into() } else { n } };
                let t = if mesa || loja { String::new() } else { win::titulo(f) };
                self.topo.janela(&n, &t);
            }
        }
        if self.volta % 6 == 2 { janelas::resgatar(); self.dock.nao_abriu(); }
        if self.volta % 8 == 0 && self.cfg.s("tema_segue", "nada") != "nada" { self.cor_do_papel(); }
        if [15, 40].contains(&self.volta) || self.volta % 300 == 0 { self.ver_ray(); }
        if (self.volta % 300 == 5 || self.volta == 55) && mon::LENDO.load(Relaxed) && (self.cfg.b("avisos", true) || self.cfg.b("perturbe", false)) { let a = mon::APPS.lock().unwrap().clone().unwrap_or_default(); std::thread::spawn(move || win::faixas(true, &a)); }
        if self.volta % 10 == 5 && self.cfg.b("mostra_barra", true) && !self.cede {
            if win::area_util().top <= win::principal().top && self.volta % 1500 == 55 { win::liberar_topo(b); self.reservar(); } // o Explorer reiniciou
            if let Some(q) = win::segurar_topo(win::principal(), self.alt_topo(), false) { self.acertou += 1; if self.acertou <= 12 { log(&format!("espaço da barra: {q}; arrumei")); } if self.acertou <= 2 { self.em(1500, |_| crate::mesa::descer()); } }
            if self.volta == 35 { crate::mesa::descer(); }
        }
        if self.volta % 25 == 0 {
            if self.cfg.b("esconder_icones", false) { self.area(false); } // o Windows as vezes mostra os icones de novo
            if !self.cede && win::print_aberto().is_none() { for h in [d, b, i] { if win::visivel(h) { win::no_topo(h); } } }
            for f in [&mut self.topo.f, &mut self.ilha.f, &mut self.dock.f] { if f.vis && !win::visivel(f.h) { f.suja = true; } } // devia estar na tela e nao esta: desenha e mostra de novo
        }
        if self.volta > 30 && self.volta % 2 == 0 { crate::programas::preparar(self); }
        let _ = self.rodou;
    }
    /// O app deixa um pedido ou um aviso curto para mostrar na ilha.
    fn recados(&mut self) {
        for n in ["recado.txt", "pedido.txt"] {
            let p = dados().join(n);
            let Ok(t) = std::fs::read_to_string(&p) else { continue };
            let _ = std::fs::remove_file(&p);
            if n == "pedido.txt" { for t in t.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).take(20) { self.fazer(&t); } } else if !t.is_empty() { crate::ilha::avisar(self, crate::ilha::Tipo::App { app: crate::NOME.into(), titulo: t, texto: String::new() }, 1800); }
        }
    }
    /// O app gravou opcoes novas?
    fn de_fora(&mut self) {
        if hora_cfg() == self.hora { return; }
        let n = Cfg::ler();
        if n.v.is_empty() { return; } // pego no meio da gravacao
        self.hora = hora_cfg();
        let mut v = std::mem::replace(&mut self.cfg, n);
        self.cfg.em = std::mem::take(&mut v.em);
        let mudou: Vec<String> = self.cfg.v.iter().filter(|(k, x)| v.v.get(*k) != Some(x)).map(|(k, _)| k.clone()).chain(v.v.keys().filter(|k| !self.cfg.v.contains_key(*k)).cloned()).collect();
        for k in mudou { self.mudou(&k); }
    }
    /// O visual em uso mudou (outro escolhido ou o arquivo foi salvo)?
    fn olhar_visual(&mut self) {
        let a = self.cfg.v.get("visual").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let meu = self.cfg.v.get("visual_meu").cloned().unwrap_or(Value::Null);
        if meu != self.visual_meu { self.visual_meu = meu; for k in self.cfg.em.keys().cloned().collect::<Vec<_>>() { self.mudou(&k); } }
        let Some(o) = self.vis.ver(&a) else { return };
        let v = std::mem::replace(&mut self.cfg.em, o);
        let mut k: Vec<String> = v.keys().chain(self.cfg.em.keys()).filter(|k| v.get(*k) != self.cfg.em.get(*k)).cloned().collect();
        k.sort(); k.dedup();
        for k in &k { self.mudou(k); }
        self.dar_dados();
        self.topo.roteiro("");
        self.dock.f.suja = true; self.topo.f.suja = true;
    }
    /// O que os scripts podem saber: uso do PC, musica e hora.
    fn dar_dados(&mut self) {
        let u = self.uso;
        let (t, a, b) = self.ilha.tocando().map_or((String::new(), String::new(), false), |(f, _, _)| (f.titulo.clone(), f.artista.clone(), f.est == midia::Est::Toca));
        let n = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        self.vis.dados(&json!({"cpu": u.cpu.round(), "memoria": u.ram.round(), "baixando": (u.desce / 1024.0).round(), "enviando": (u.sobe / 1024.0).round()}), &json!({"titulo": t, "artista": a, "tocando": b}), &json!({"h": n.wHour, "m": n.wMinute, "s": n.wSecond, "dia": n.wDay, "mes": n.wMonth, "ano": n.wYear, "semana": n.wDayOfWeek}));
    }
    /// Grava uma opcao mudada aqui mesmo.
    pub fn gravar(&mut self, m: &[(&str, Value)]) { self.cfg.por(m); self.hora = hora_cfg(); }
    pub fn mudou(&mut self, k: &str) {
        let v = self.cfg.b(k, k != "esconder_icones");
        self.estilo();
        if k == "tema_segue" { self.papel_visto = "?".into(); self.tema(); }
        if ["tema_segue_icones", "tema_segue_mesa", "tema_segue"].contains(&k) { self.icones_tema(); }
        if k == "tema_segue_fundo" { crate::ilha::pintar_barra(self); for f in [&mut self.topo.f, &mut self.dock.f, &mut self.ilha.f] { f.suja = true; } }
        if ["barra_alt", "barra_forma", "barra_folga"].contains(&k) { self.medir(); if self.cfg.b("mostra_barra", true) { self.reservar(); } self.mostrar(); }
        match k {
            "mostra_barra" => if v { self.reservar(); } else { win::liberar_topo(self.topo.f.h); },
            "mostra_dock" => if v { win::esconder_barra(); } else { win::mostrar_barra(); }, // sem o dock, a barra de tarefas volta
            "esconder_icones" => self.area(!v), "autostart" => autostart(v),
            "clipes" | "clipe_onde" => self.clipe.fim(), // abre de novo do jeito escolhido
            "avisos" | "perturbe" => { let l = (self.cfg.b("avisos", true) && mon::LENDO.load(Relaxed)) || self.cfg.b("perturbe", false); let a = mon::APPS.lock().unwrap().clone().unwrap_or_default(); win::faixas(l, &a); }
            "cidade" | "lat" | "lon" => mon::lugar(&self.cfg.s("cidade", ""), self.cfg.f("lat", 0.0), self.cfg.f("lon", 0.0)),
            _ => {}
        }
        if k.starts_with("mostra_") || k == "vidro" || k == "solido" || k == "barra_opac" || k == "alttab" || k == "tecla_win" || k == "print_win" || k == "ver_bandeja" || k == "dock_bandeja" { self.mostrar(); }
        if ["modo", "acento"].contains(&k) { self.vestir(); }
        if ["dock_forma", "dock_hora", "dock_som", "dock_rede", "dock_bandeja", "dock_sino", "dock_busca", "dock_ctrl", "dock_lado"].contains(&k) { self.dock.recarregar(&self.cfg); }
        if ["dock_forma", "ilha_lugar", "ilha_mostra", "dock_tam", "dock_baixo", "dock_lado", "dock_onda", "mostra_barra", "mostra_dock", "barra_alt", "barra_folga"].contains(&k) { self.medir(); self.mostrar(); }
        if ["dock_forma", "vidro_tipo", "vidro_borrao", "vidro", "solido"].contains(&k) { self.dock.sumir(); } // volta sozinho, com uma foto nova do que esta atras
        if k.starts_with("eq") { crate::reforco::por_eq(&crate::reforco::eq_de(&self.cfg)); }
        if k == "solido" { crate::instala::windows_solido(self.cfg.b("solido", false)); for f in [&mut self.topo.f, &mut self.dock.f, &mut self.ilha.f] { f.suja = true; } }
        if k.starts_with("transp") || ["solido", "explorador_limpo", "anim_janelas"].contains(&k) { self.aplicar_janelas(); }
        if ["icones", "tema_icones", "pacote_icones", "icones_cru", "dock_programas", "dock_lixeira"].contains(&k) { self.dock.recarregar(&self.cfg); }
        if ["icones_mesa", "icones", "tema_icones", "pacote_icones", "icones_cru"].contains(&k) { crate::mesa::aplicar(self); }
        if k.starts_with("dock") { self.dock.posicionar(&self.cfg); if k == "dock_lado" { self.dock.sumir(); } }
        if ["tema_icones", "prog_segue", "icones", "pacote_icones", "icones_cru"].contains(&k) { self.progs.refazer(); }
        if k == "win_jogo" { self.mostrar(); }
        if k == "busca_com" { let j = self.jogo; self.atalho(!j); }
        if k == "letra_sem" { midia::reler_letra(); }
        crate::ilha::pintar_barra(self);
        crate::ilha::mudar(self);
        self.topo.medir();
        for f in [&mut self.topo.f, &mut self.dock.f, &mut self.ilha.f] { f.suja = true; }
    }

    // acoes -----------------------------------------------------------------
    fn usa_ray(&self) -> bool { self.ray && self.cfg.s("busca_com", "nossa") == "raycast" }
    pub fn buscar(&mut self) { if self.usa_ray() { crate::raycast::abrir(); } else { crate::busca::alternar(self); } }
    /// 1 = central, 2 = som. Clicar no mesmo icone fecha.
    pub fn abrir_painel(&mut self, t: u8, cx: f32) {
        if let Some(p) = &mut self.painel { let mesmo = p.tipo == t; p.fechar(); if mesmo { return; } self.painel = None; } else if self.fechou.0 == t && self.fechou.1.elapsed().as_millis() < 350 { return; }
        mon::MIXER.store(t == 2, Relaxed);
        let (x, y, cima) = self.nasce(cx);
        self.painel = Some(crate::paineis::Painel::novo(t, x, y, cima, win::principal()));
    }
    pub fn painel_fechou(&mut self, t: u8) { self.fechou = (t, Instant::now()); mon::MIXER.store(false, Relaxed); }
    pub fn pagina(&self, p: &str) { crate::fundo::eu(&["--pagina", p]); }
    pub fn app(&self, pg: &str) { crate::fundo::eu(&if pg.is_empty() { vec![] } else { vec![pg] }); }
    pub fn fazer(&mut self, n: &str) {
        use windows::Win32::System::Shutdown::LockWorkStation;
        let win_a = || win::teclas(&[VK_LWIN, VIRTUAL_KEY(0x41)]);
        match n {
            "rede" => { acoes::abrir("ms-availablenetworks:", ""); } "avisos" => win_a(), "ajustes" => self.pagina("geral"), "aj_programas" => self.pagina("programas"), "papel" => self.app("--seletor"),
            "bandeja" => { self.bandeja = !self.bandeja; if self.bandeja { win::mostrar_barra(); } else { win::esconder_barra(); } }
            "bloquear" => unsafe { let _ = LockWorkStation(); },
            "energia" => { let (x, y, cima) = self.nasce(self.topo.centro(crate::topo::CTRL)); self.abrir_menu(x, y, cima, vec![("Reiniciar...".into(), Some(Box::new(|c: &mut Casca| c.confirmar(true)))), ("Desligar...".into(), Some(Box::new(|c: &mut Casca| c.confirmar(false))))]); }
            "mudo" => mon::som(Som::Mudo), "som_windows" => { acoes::abrir("ms-settings:sound", ""); } "tarefas" => crate::tarefas::abrir(self), "raycast" => crate::raycast::tema(),
            "dock_padrao" => { self.gravar(&[("dock_ordem", json!([])), ("dock_fixos", json!([])), ("dock_fora", json!([]))]); self.dock.recarregar(&self.cfg); }
            "reiniciar" => self.reiniciar(), "sair" => self.sair = true,
            "programas" => crate::programas::alternar(self), "prog_forma" => crate::programas::outra_forma(self), "busca" => self.buscar(),
            "central" => { let x = self.topo.centro(crate::topo::CTRL); self.abrir_painel(1, x); }
            "som" => { let x = self.topo.centro(7); self.abrir_painel(2, x); }
            "apps_fundo" => { let x = self.topo.centro(11); self.abrir_painel(3, x); }
            "perturbe" | "bt" | "aviao" => { let m = match n { "bt" => "bt", "aviao" => "aviao", _ => "perturbe" }; crate::central::tocar(self, m); let t = match n { "perturbe" => if self.cfg.b("perturbe", false) { "Não perturbe ligado" } else { "Não perturbe desligado" }, "bt" => "Bluetooth trocado", _ => "Modo avião trocado" }; self.dizer(t); }
            "vol_mais" | "vol_menos" => { let v = (mon::VOL.load(Relaxed) + if n == "vol_mais" { 5 } else { -5 }).clamp(0, 100); mon::VOL.store(v, Relaxed); mon::som(Som::Por(v)); crate::ilha::avisar(self, crate::ilha::Tipo::Volume(v), 1400); }
            "brilho_mais" => crate::central::mudar_brilho(10), "brilho_menos" => crate::central::mudar_brilho(-10),
            "musica_mais" | "musica_menos" => crate::reforco::mais(if n == "musica_mais" { 5 } else { -5 }),
            "boost" => { crate::reforco::proximo(); let g = crate::reforco::GANHO.load(Relaxed); self.dizer(&if g > 100 { format!("Boost +{}%", g - 100) } else { "Boost desligado".into() }); }
            "eq" => { let at = self.cfg.s("eq_nome", "normal"); let l = &crate::reforco::ESTILOS; let e = &l[(l.iter().position(|e| e.0 == at).unwrap_or(l.len() - 1) + 1) % l.len()]; self.gravar(&[("eq_nome", json!(e.0))]); self.mudou("eq_nome"); self.dizer(&format!("Equalizador: {}", e.1)); }
            "solido" => { let v = !self.cfg.b("solido", false); self.gravar(&[("solido", json!(v))]); self.mudou("solido"); self.dizer(if v { "Transparência desligada em tudo" } else { "Transparência de volta" }); }
            "letra" | "clipes" | "vidro_geral" | "alttab" | "dock_nomes" => { let k = if n == "vidro_geral" { "vidro" } else { n }; let v = !self.cfg.b(k, true); self.gravar(&[(k, json!(v))]); self.mudou(k); self.dizer(&format!("{} {}", match n { "letra" => "Letra da música", "clipes" => "Videoclipe", "vidro_geral" => "Vidro", "alttab" => "Alt+Tab novo", _ => "Nomes no dock" }, if v { "ligado" } else { "desligado" })); }
            "letra_mais" | "letra_menos" => { let q = midia::faixa(); if !q.titulo.is_empty() { let v = crate::letras::ajuste(&q.artista, &q.titulo) + if n == "letra_mais" { 0.25 } else { -0.25 }; crate::letras::ajustar(&q.artista, &q.titulo, v); self.dizer(&format!("Letra {}{v:.2} s", if v > 0.0 { "+" } else { "" }).replace('.', ",")); } }
            "letra_procurar" => { let q = midia::faixa(); if !q.titulo.is_empty() { crate::letras::esquecer(&q.artista, &q.titulo); self.dizer("Procurando a letra de novo"); } }
            "visual_prox" | "acento_prox" | "icones_prox" | "dock_lado" | "anim_prox" => {
                let (k, l): (&str, Vec<String>) = match n {
                    "visual_prox" => ("visual", { let mut l: Vec<String> = std::fs::read_dir(crate::visual::pasta()).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == crate::visual::EXT)).filter_map(|p| Some(p.file_stem()?.to_string_lossy().into_owned())).collect(); l.sort(); l.insert(0, String::new()); l }),
                    "acento_prox" => ("acento", ["Azul", "Roxo", "Rosa", "Laranja", "Verde", "Gelo", "Grafite"].map(|s| s.to_string()).to_vec()),
                    "icones_prox" => ("tema_icones", crate::visual::ICONES.iter().map(|s| s.to_string()).collect()),
                    "dock_lado" => ("dock_lado", ["baixo", "cima", "esquerda", "direita"].map(|s| s.to_string()).to_vec()),
                    _ => ("anim_estilo", crate::anima::IDS.iter().map(|s| s.to_string()).chain(crate::anima::minhas(&self.cfg).into_iter().map(|a| a.id)).collect()),
                };
                let at = self.cfg.s(k, l.first().map_or("", |s| s));
                let v = l[(l.iter().position(|x| *x == at).unwrap_or(l.len() - 1) + 1) % l.len()].clone();
                self.gravar(&[(k, json!(v))]); self.mudou(k);
                self.dizer(&match n { "visual_prox" => if v.is_empty() { "Sem visual".into() } else { format!("Visual: {v}") }, "acento_prox" => format!("Cor: {v}"), "icones_prox" => format!("Ícones: {v}"), "dock_lado" => format!("Dock: {v}"), _ => format!("Animação: {}", crate::anima::achar(&self.cfg, 0).nome) });
            }
            "fechar_janela" => { let f = win::frente(); if win::comum(f) { win::fechar(f); } }
            "minimizar_janela" => { let f = win::frente(); if win::comum(f) { janelas::alternar(&[f.0 as isize]); } }
            "maximizar_janela" => { let f = win::frente(); if win::comum(f) { unsafe { let _ = ShowWindowAsync(f, if IsZoomed(f).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }); } } }
            "mostrar_mesa" => { win::teclas(&[VK_LWIN, VIRTUAL_KEY(0x44)]); }
            "jeito_prox" => { let l = crate::jeitos::LISTA; let at = crate::jeitos::atual(&self.cfg).id; let n = &l[(l.iter().position(|j| j.id == at).unwrap_or(0) + 1) % l.len()]; self.fazer(n.acao); }
            n if n.starts_with("jeito:") => { let j = crate::jeitos::achar(&n[6..]); if crate::jeitos::usar(j.id) { self.painel = None; self.menu = None; self.ilha.aberta = false; log(&format!("versao: {}", j.id)); self.de_fora(); self.plug.ja(); self.em(700, move |c| c.dizer(&format!("Versão {}", j.nome))); } }
            n if n.starts_with("plugin:") => { let p = &n[7..]; if crate::plugins::arquivo(p).exists() { let v = !crate::plugins::ligado(p); crate::plugins::por(p, "on", json!(v)); self.dizer(&format!("{p} {}", if v { "ligado" } else { "desligado" })); } }
            n if n.starts_with("cidade:") => { let c = n[7..].to_string(); std::thread::spawn(move || avisar(Ev::Cidade(mon::cidade(&c)))); }
            _ => {}
        }
    }
    pub fn dizer(&mut self, t: &str) { crate::ilha::avisar(self, crate::ilha::Tipo::App { app: crate::NOME.into(), titulo: t.into(), texto: String::new() }, 1800); }
    fn reiniciar(&mut self) { if let Ok(e) = std::env::current_exe() { let _ = std::process::Command::new(e).args(["--barra", "--esperar"]).spawn(); } self.sair = true; }
    pub fn confirmar(&mut self, reiniciar: bool) {
        std::thread::spawn(move || unsafe {
            use std::os::windows::process::CommandExt;
            let t = if reiniciar { w!("Reiniciar o computador agora?") } else { w!("Desligar o computador agora?") };
            if MessageBoxW(None, t, w!("Energia"), MB_YESNO | MB_ICONQUESTION | MB_TOPMOST | MB_SETFOREGROUND | MB_DEFBUTTON2) == IDYES { let _ = std::process::Command::new("shutdown").args([if reiniciar { "/r" } else { "/s" }, "/t", "0"]).creation_flags(0x08000000).spawn(); }
        });
    }
    pub fn abrir_menu(&mut self, x: i32, y: i32, cima: bool, l: Vec<(String, Option<Acao>)>) { self.menu = Some(crate::paineis::Menu::novo(&mut self.ui, x, y, cima, l)); }
    pub fn menu_principal(&mut self, x: i32, y: i32, cima: bool, de: &'static str) {
        fn f(n: &'static str) -> Option<Acao> { Some(Box::new(move |c| c.fazer(n))) }
        fn a(p: &'static str) -> Option<Acao> { Some(Box::new(move |_| { acoes::abrir(p, ""); })) }
        let s = || (String::new(), None);
        self.abrir_menu(x, y, cima, vec![(match de { "dock" => "Ajustar o dock", _ => "Ajustar a barra" }.into(), Some(Box::new(move |c: &mut Casca| c.pagina(de)))), ("Estilo e cores".into(), Some(Box::new(|c: &mut Casca| c.pagina("estilo")))), ("Todos os ajustes".into(), Some(Box::new(|c: &mut Casca| c.pagina("inicio")))), s(), ("Papel de parede".into(), f("papel")), ("Personalizar papel".into(), Some(Box::new(|c: &mut Casca| c.app("--opcoes")))), ("Programas".into(), Some(Box::new(crate::programas::alternar))), ("Menu Iniciar".into(), Some(Box::new(|_| win::teclas(&[VK_LWIN])))), s(),
            ("Explorador de Arquivos".into(), Some(Box::new(|_: &mut Casca| acoes::explorador()) as Acao)), ("Configurações do Windows".into(), a("ms-settings:")), ("Gerenciador de Tarefas".into(), f("tarefas")), s(),
            ("Bloquear".into(), f("bloquear")), ("Reiniciar...".into(), Some(Box::new(|c| c.confirmar(true)))), ("Desligar...".into(), Some(Box::new(|c| c.confirmar(false)))), s(), ("Reiniciar a barra".into(), f("reiniciar")), ("Sair e voltar ao Windows normal".into(), f("sair"))]);
    }
    /// Clique na notificacao: traz o programa dela para a frente.
    pub fn ativar(&self, app: &str) {
        let a = app.to_lowercase();
        if let Some(j) = win::janelas().into_iter().find(|j| !a.is_empty() && (win::nome_app(&j.exe).to_lowercase().contains(&a) || j.t.to_lowercase().contains(&a))) { return win::trazer(HWND(j.h as *mut _)); }
        win::teclas(&[VK_LWIN, VIRTUAL_KEY(0x41)]);
    }
    fn limpar(&mut self) {
        let _ = std::fs::remove_file(dados().join("aberta"));
        log("fechou normalmente");
        self.atalho(false);
        crate::reforco::parar();
        self.clipe.fim();
        janelas::parar();
        win::faixas(false, &Default::default());
        win::liberar_topo(self.topo.f.h);
        win::mostrar_barra();
        self.area(true);
    }
}
/// Se a barra fechar de qualquer jeito, devolve a barra do Windows e os icones, e abre de novo se foi queda.
pub fn vigia(pid: u32) {
    let ini = Instant::now();
    let mut cod = 0;
    unsafe { if let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) { WaitForSingleObject(p, INFINITE); cod = crate::quedas::codigo(p); let _ = CloseHandle(p); } }
    std::thread::sleep(Duration::from_secs(4)); // num reinicio, a barra nova ja assumiu: nao mexe em nada
    let Some(t) = trava() else { return };
    win::efeitos(false); win::explorador_limpo(false); win::opacas(true); win::desesconder(); win::faixas(false, &Default::default());
    if dados().join("barra_original.json").exists() { win::mostrar_barra(); }
    if dados().join("icones_ocultos").exists() { win::icones(true); let _ = std::fs::remove_file(dados().join("icones_ocultos")); }
    let a = dados().join("aberta");
    if a.exists() { // nao foi fechada de proposito: caiu
        let _ = std::fs::remove_file(&a);
        log(&format!("caiu com {cod:#x} depois de {} s", ini.elapsed().as_secs()));
        let q = dados().join("quedas_seguidas");
        let n = if ini.elapsed().as_secs() > 60 { 0 } else { std::fs::read_to_string(&q).ok().and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0) };
        let _ = std::fs::write(&q, (n + 1).to_string());
        if n < 2 { unsafe { let _ = CloseHandle(t); } if let Ok(e) = std::env::current_exe() { let _ = std::process::Command::new(e).args(["--barra", "--esperar"]).spawn(); } } // caiu cedo tres vezes seguidas: nao insiste
    }
}
