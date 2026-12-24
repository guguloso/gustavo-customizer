//! A casca: barra de cima, dock, ilha e paineis num processo so, desenhados sob demanda.
use crate::ajustes::dados;
use crate::barra::Cfg;
use crate::monitores::{self as mon, Som, Uso};
use crate::{acoes, clipe::Imagem, janelas, midia, reg, tiles::Tiles, ui::*, win};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};
use std::sync::{mpsc::{channel, Receiver, Sender}, Mutex};
use std::time::{Duration, Instant};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Dwm::DwmFlush, Gdi::*};
use windows::Win32::System::{Com::*, LibraryLoader::GetModuleHandleW, Threading::*};
use windows::Win32::UI::{Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*};

pub enum Ev { Midia, Letra, Andou, Clipe(u32, String), Clima(Box<mon::Tempo>), Aviso(mon::Aviso), Uso(Uso), Volume(i32), Apps(Vec<(String, i32)>), Janelas(Vec<win::Jan>), Procs(Box<crate::tarefas::Lido>), Cidade(Result<(String, f64, f64), String>), Ray(bool), Icones, Troca(crate::alttab::Q), Retrato(isize, win::Foto), Bandeja }
static CORREIO: Mutex<Option<Sender<Ev>>> = Mutex::new(None);
static ALVO: AtomicIsize = AtomicIsize::new(0);
pub fn avisar(e: Ev) { if let Some(t) = &*CORREIO.lock().unwrap() { let _ = t.send(e); } unsafe { let _ = PostMessageW(Some(HWND(ALVO.load(Relaxed) as *mut _)), WM_APP, WPARAM(0), LPARAM(0)); } }
pub fn log(s: &str) { use std::io::Write; let p = dados().join("barra.log"); if std::fs::metadata(&p).is_ok_and(|m| m.len() > 200_000) { let _ = std::fs::remove_file(&p); } if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(p) { let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }; let _ = writeln!(f, "{:02}/{:02} {:02}:{:02}:{:02} {s}", t.wDay, t.wMonth, t.wHour, t.wMinute, t.wSecond); } }

// movimento -------------------------------------------------------------------
/// Mola amortecida de verdade: aceita mudar de alvo no meio do caminho.
#[derive(Clone, Copy, Debug)] pub struct Fis { pub v: f32, pub alvo: f32, pub vel: f32, pub k: f32, pub c: f32 }
impl Fis {
    pub const fn nova(v: f32, k: f32, c: f32) -> Fis { Fis { v, alvo: v, vel: 0.0, k, c } }
    /// Anda `dt`; devolve se ainda esta se mexendo. `e` e a folga para parar.
    pub fn passo(&mut self, dt: f32, e: f32) -> bool {
        if self.v == self.alvo && self.vel == 0.0 { return false; }
        let n = ((dt / 0.004) as i32).max(1);
        for _ in 0..n { self.vel += ((self.alvo - self.v) * self.k - self.vel * self.c) * dt / n as f32; self.v += self.vel * dt / n as f32; }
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
pub struct Folha { nome: String, pub h: HWND, im: Imagem, pub x: i32, pub y: i32, pub w: i32, pub a: i32, pub vis: bool, pub op: f32, pub suja: bool, ult: Instant, pub mouse: (f32, f32) }
impl Folha {
    pub fn nova(nome: &str, foco: bool) -> Folha {
        unsafe {
            let i = GetModuleHandleW(None).unwrap();
            let mut e = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW;
            if !foco { e |= WS_EX_NOACTIVATE; }
            let h = CreateWindowExW(e, w!("VisualCleanCasca"), &HSTRING::from(nome), WS_POPUP, 0, 0, 8, 8, None, None, Some(i.into()), None).unwrap();
            Folha { nome: nome.into(), h, im: Imagem::nova(), x: 0, y: 0, w: 0, a: 0, vis: false, op: 1.0, suja: true, ult: Instant::now(), mouse: (-1.0, -1.0) }
        }
    }
    pub fn esc(&self) -> f32 { unsafe { GetDpiForWindow(self.h) }.max(96) as f32 / 96.0 }
    /// Lugar em pontos da tela.
    pub fn por(&mut self, x: i32, y: i32, w: i32, a: i32) { if (x, y, w, a) != (self.x, self.y, self.w, self.a) { (self.x, self.y, self.w, self.a) = (x, y, w.max(1), a.max(1)); self.im.medir(self.w, self.a); self.suja = true; } }
    pub fn mostrar(&mut self, v: bool) { if v != self.vis { self.vis = v; self.suja = true; if !v { unsafe { let _ = ShowWindow(self.h, SW_HIDE); } } } }
    /// Tempo desde o ultimo quadro, sem saltos.
    pub fn dt(&mut self) -> f32 { let d = self.ult.elapsed().as_secs_f32(); self.ult = Instant::now(); if d > 0.1 { 0.016 } else { d.min(0.04) } }
    pub fn pintar(&mut self, u: &mut Ui, dt: f32, f: impl FnOnce(&mut Ui, f32, f32)) -> bool {
        if self.w < 2 { return false; }
        let t0 = Instant::now();
        let e = self.esc();
        u.dt = dt;
        u.carga = 99;
        u.mouse = self.mouse;
        if u.comecar_em(self.im.dc, self.im.w, self.im.h, e * 96.0).is_err() { return true; }
        f(u, self.im.w as f32 / e, self.im.h as f32 / e);
        let (mao, an) = (u.mao, u.animando);
        u.acabar();
        unsafe { let _ = GdiFlush(); }
        self.subir();
        med(&self.nome, t0.elapsed().as_secs_f64() * 1000.0);
        if self.mouse.0 >= 0.0 && self.vis { unsafe { SetCursor(LoadCursorW(None, if mao { IDC_HAND } else { IDC_ARROW }).ok()); } }
        an
    }
    pub fn subir(&mut self) {
        unsafe {
            let _ = UpdateLayeredWindow(self.h, None, Some(&POINT { x: self.x, y: self.y }), Some(&SIZE { cx: self.im.w, cy: self.im.h }), Some(self.im.dc), Some(&POINT::default()), COLORREF(0), Some(&BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: (self.op.clamp(0.0, 1.0) * 255.0) as u8, AlphaFormat: 1 }), ULW_ALPHA);
            if self.vis && !IsWindowVisible(self.h).as_bool() { let _ = ShowWindow(self.h, SW_SHOWNOACTIVATE); }
        }
    }
    /// Cursor dentro dela, em pontos dela.
    pub fn cursor(&self) -> (f32, f32) { let p = cursor(); let e = self.esc(); ((p.0 - self.x) as f32 / e, (p.1 - self.y) as f32 / e) }
}
impl Drop for Folha { fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.h); } } }
pub fn cursor() -> (i32, i32) { let mut p = POINT::default(); unsafe { let _ = GetCursorPos(&mut p); } (p.x, p.y) }

#[derive(Clone, Copy, PartialEq, Debug)] pub enum Bt { E, D, M }
#[derive(Clone, Debug)] pub enum Ent { Move, Sai, Baixa(Bt), Sobe(Bt), Roda(f32), Letra(char), Tecla(u16), Perdeu, Fecha }
static mut FILA: Vec<(isize, Ent, (f32, f32))> = vec![];
#[allow(static_mut_refs)] fn fila() -> &'static mut Vec<(isize, Ent, (f32, f32))> { unsafe { &mut FILA } }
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
    pub topo: crate::topo::Topo, pub dock: crate::dock::Dock, pub ilha: crate::ilha::Ilha, pub painel: Option<crate::paineis::Painel>, pub menu: Option<crate::paineis::Menu>, pub progs: crate::programas::Programas, pub alt: crate::alttab::Alternar, pub tar: Option<crate::tarefas::Tarefas>,
    pub vis: crate::visual::Visual, pub uso: Uso, pub apps: Vec<(String, i32)>, clipe: midia::Clipe, jogo: bool, cheia: bool, bandeja: bool, volta: u32, ray: bool, meu_atalho: bool, pub sair: bool, depois: Vec<(Instant, Acao)>, fechou: (u8, Instant), rodou: Instant, exe: Option<std::time::SystemTime>,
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
        Ok(Casca { ui, hora: hora_cfg(), tiles: Tiles::default(), rx, topo, dock: crate::dock::Dock::novo(), ilha: crate::ilha::Ilha::nova(), painel: None, menu: None, progs: crate::programas::Programas::novo(), alt: crate::alttab::Alternar::novo(), tar: None, vis: Default::default(), uso: Uso::default(), apps: vec![], clipe: Default::default(), jogo: false, cheia: false, bandeja: false, volta: 0, ray: false, meu_atalho: false, sair: false, depois: vec![], fechou: (0, Instant::now()), rodou: Instant::now(), exe: crate::fundo::hora_exe(), cfg })
    }
    fn vestir(&self) { let a = self.cfg.s("acento", "Azul"); aparencia(crate::paginas::cor_de(&a), self.cfg.s("modo", "escuro") == "claro"); }
    fn comecar(&mut self) {
        if let Some(o) = self.vis.ver(&self.cfg.s("visual", "")) { self.cfg.em = o; }
        self.vestir();
        if let Ok(e) = std::env::current_exe() { use std::os::windows::process::CommandExt; let _ = std::process::Command::new(&e).args(["--vigia", &std::process::id().to_string()]).creation_flags(0x08000000).spawn(); }
        if self.cfg.b("mostra_dock", true) { win::esconder_barra(); }
        self.medir();
        self.dock.recarregar(&self.cfg);
        self.aplicar_janelas();
        janelas::ligar();
        midia::ligar();
        std::thread::spawn(midia::original);
        mon::lugar(&self.cfg.s("cidade", "São Paulo, Brasil"), self.cfg.f("lat", -23.5475), self.cfg.f("lon", -46.6361));
        mon::clima(); mon::avisos(); mon::uso(); mon::olheiro(); crate::atualiza::vigiar();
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
    pub fn medir(&mut self) { let t = win::principal(); let e = self.topo.f.esc(); self.topo.f.por(t.left, t.top, t.right - t.left, (crate::topo::ALT * e).round() as i32); self.dock.posicionar(&self.cfg); self.ilha.posicionar(); }
    fn reservar(&self) { win::reservar_topo(self.topo.f.h, win::principal(), (crate::topo::ALT * self.topo.f.esc()).round() as i32); }
    /// Aplica o que esta ligado: barra, ilha e dock.
    fn mostrar(&mut self) {
        let j = self.jogo || self.cheia;
        self.topo.f.mostrar(self.cfg.b("mostra_barra", true) && !j);
        win::vidro(self.topo.f.h, self.cfg.b("vidro", true));
        self.ilha.f.mostrar(self.cfg.b("mostra_ilha", true) && !j);
        self.dock.permitido = self.cfg.b("mostra_dock", true) && !j;
        if !self.dock.permitido { self.dock.sumir(); } // em jogo ninguem mais chama conferir: some ja
        crate::alttab::ligar(self.cfg.b("alttab", true) && !j);
        crate::bandeja::ligar(self.cfg.b("mostra_barra", true) && self.cfg.b("ver_bandeja", true));
    }
    fn aplicar_janelas(&self) {
        let c = &self.cfg;
        *janelas::AJ.lock().unwrap() = janelas::Aj { anim: c.b("anim_janelas", true), genio: c.s("anim_estilo", "genio") == "genio", transp: c.b("transp", true), forca: c.n("transp_forca", 88) };
        win::efeitos(c.b("anim_janelas", true));
        win::explorador_limpo(c.b("explorador_limpo", true));
        if !c.b("anim_janelas", true) { janelas::esquecer(); }
        if !c.b("transp", true) { win::opacas(false); } else { let l: Vec<isize> = win::NOSSAS.lock().unwrap().iter().copied().collect(); for h in l { win::transparente(HWND(h as *mut _), c.n("transp_forca", 88)); } }
    }
    fn area(&self, mostrar: bool) {
        let f = dados().join("icones_ocultos");
        if !mostrar && win::icones_visiveis() { let _ = std::fs::write(&f, ""); win::icones(false); } else if mostrar && f.exists() { win::icones(true); let _ = std::fs::remove_file(&f); }
    }
    fn ver_ray(&self) { std::thread::spawn(|| avisar(Ev::Ray(crate::raycast::instalado()))); }
    /// Com outra busca instalada, Alt+Espaco e dela.
    fn atalho(&mut self, on: bool) {
        let q = on && !self.ray;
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
            if tique.elapsed().as_millis() >= 200 { tique = Instant::now(); self.tique(); }
            if !self.jogo && !self.cheia && self.dock.f.vis && !self.dock.oculto && self.vis.quer() { let l = self.dock.para_script(); if self.vis.passo(&l) { self.dock.f.suja = true; } }
            let anda = self.quadro();
            unsafe {
                if anda { let q = Instant::now(); let _ = DwmFlush(); if q.elapsed().as_millis() < 2 { std::thread::sleep(Duration::from_millis(6)); } }
                else {
                    let mut t = 200u64.saturating_sub(tique.elapsed().as_millis() as u64);
                    if self.dock.f.vis && !self.dock.oculto && self.vis.anima() { t = t.min(30); }
                    if self.painel.is_some() || self.menu.is_some() || self.progs.f.vis { t = t.min(30); }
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
        a |= crate::tarefas::quadro(self);
        a |= crate::alttab::quadro(self);
        a
    }
    fn entrada(&mut self, h: isize, e: Ent, p: (f32, f32)) {
        if h == 0 { if let Ent::Tecla(n) = e { if n == 999 { self.em(400, |c| { c.medir(); if c.cfg.b("mostra_barra", true) { c.reservar(); } }); } else { crate::programas::alternar(self); } } return; }
        let eh = |f: &Folha| f.h.0 as isize == h;
        let marca = |f: &mut Folha| { match e { Ent::Move | Ent::Baixa(_) | Ent::Sobe(_) => f.mouse = p, Ent::Sai => f.mouse = (-1.0, -1.0), _ => {} } f.suja = true; };
        if eh(&self.topo.f) { marca(&mut self.topo.f); crate::topo::entrada(self, e, p); }
        else if eh(&self.ilha.f) { marca(&mut self.ilha.f); crate::ilha::entrada(self, e, p); }
        else if eh(&self.dock.f) { marca(&mut self.dock.f); crate::dock::entrada(self, e, p); }
        else if self.menu.as_ref().is_some_and(|m| eh(&m.f)) { marca(&mut self.menu.as_mut().unwrap().f); crate::paineis::entrada_menu(self, e, p); }
        else if self.painel.as_ref().is_some_and(|m| eh(&m.f)) { marca(&mut self.painel.as_mut().unwrap().f); crate::paineis::entrada(self, e, p); }
        else if eh(&self.alt.f) { marca(&mut self.alt.f); crate::alttab::entrada(self, e, p); }
        else if eh(&self.progs.f) { marca(&mut self.progs.f); crate::programas::entrada(self, e, p); }
        else if self.tar.as_ref().is_some_and(|m| eh(&m.f)) { marca(&mut self.tar.as_mut().unwrap().f); crate::tarefas::entrada(self, e, p); }
    }
    fn chegou(&mut self, e: Ev) {
        match e {
            Ev::Midia => { crate::ilha::midia(self); self.dock.f.suja = true; }
            Ev::Troca(q) => crate::alttab::tecla(self, q),
            Ev::Retrato(h, f) => crate::alttab::retrato(self, h, f),
            Ev::Bandeja => { self.topo.f.suja = true; if let Some(p) = &mut self.painel { if p.tipo == 3 { p.f.suja = true; } } }
            Ev::Icones => crate::mesa::aplicar(self),
            Ev::Letra => { crate::ilha::letra(self); self.dock.f.suja = true; }
            Ev::Andou => { self.clipe.oculto = self.jogo; let (on, onde, pausa) = (self.cfg.b("clipes", true), self.cfg.s("clipe_onde", "papel"), self.cfg.s("musica_pausa", "20")); self.clipe.tempo(on, &onde, pausa.parse().unwrap_or(f64::MAX)); }
            Ev::Clipe(v, s) => if let Some(c) = self.clipe.disse(v, &s) { if c != self.cheia { self.cheia = c; self.mostrar(); } },
            Ev::Clima(t) => { self.ilha.tempo = Some(*t); crate::ilha::mudar(self); }
            Ev::Aviso(a) => if !a.app.to_lowercase().contains("discord") && !self.cfg.b("perturbe", false) { let ms = self.cfg.n("aviso_tempo", 5) * 1000; crate::ilha::avisar(self, crate::ilha::Tipo::App { app: a.app, titulo: a.titulo, texto: a.texto }, ms as u64); },
            Ev::Uso(d) => { let io = self.uso.io; self.uso = Uso { io, ..d }; self.topo.f.suja |= self.cfg.b("ver_uso", true) || self.cfg.b("ver_rede", false); self.ilha.f.suja |= self.ilha.aberta; if let Some(p) = &mut self.painel { p.f.suja = true; } if let Some(t) = &mut self.tar { t.uso(&d); } }
            Ev::Volume(v) => { self.topo.f.suja = true; if let Some(p) = &mut self.painel { p.f.suja = true; } if self.painel.is_none() { crate::ilha::avisar(self, crate::ilha::Tipo::Volume(v), 1400); } }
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
        let j = if win::frente().is_invalid() { self.jogo } else { !self.cheia && win::tela_cheia() }; // entre uma janela e outra nao ha frente: espera
        if j != self.jogo { // em jogo ou video em tela cheia, some e para de desenhar
            self.jogo = j;
            mon::PAUSA.store(j, Relaxed);
            janelas::PAUSA.store(j, Relaxed);
            self.atalho(!j);
            self.mostrar();
        }
        if j { return; }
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
        if !self.bandeja && self.cfg.b("mostra_dock", true) && (win::barra_apareceu() || self.volta % 50 == 0) { win::esconder_barra(); }
        if self.volta % 3 == 0 {
            let f = win::frente();
            if !f.is_invalid() && win::pid(f) != std::process::id() {
                let mesa = win::da_mesa(f);
                let e = win::exe(f);
                let loja = win::base(&e) == "applicationframehost"; // apps da Store dividem o mesmo programa
                let n = if mesa { "Área de trabalho".to_string() } else if loja { win::titulo(f) } else { let n = win::nome_app(&e); if n.is_empty() { "Windows".into() } else { n } };
                let t = if mesa || loja { String::new() } else { win::titulo(f) };
                self.topo.janela(&n, &t);
            }
        }
        if [15, 40].contains(&self.volta) || self.volta % 300 == 0 { self.ver_ray(); }
        if (self.volta % 300 == 5 || self.volta == 55) && mon::LENDO.load(Relaxed) && (self.cfg.b("avisos", true) || self.cfg.b("perturbe", false)) { let a = mon::APPS.lock().unwrap().clone().unwrap_or_default(); std::thread::spawn(move || win::faixas(true, &a)); }
        if self.volta % 25 == 0 {
            if self.cfg.b("esconder_icones", false) { self.area(false); } // o Windows as vezes mostra os icones de novo
            if self.cfg.b("mostra_barra", true) && win::area_util().top <= win::principal().top { win::liberar_topo(b); self.reservar(); } // o Explorer reiniciou
            for h in [d, b, i] { if win::visivel(h) { win::no_topo(h); } }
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
            if n == "pedido.txt" { let t = t.trim().to_string(); self.fazer(&t); } else if !t.is_empty() { crate::ilha::avisar(self, crate::ilha::Tipo::App { app: crate::NOME.into(), titulo: t, texto: String::new() }, 1800); }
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
        let mudou: Vec<String> = self.cfg.v.iter().filter(|(k, x)| v.v.get(*k) != Some(x)).map(|(k, _)| k.clone()).collect();
        for k in mudou { self.mudou(&k); }
    }
    /// O visual em uso mudou (outro escolhido ou o arquivo foi salvo)?
    fn olhar_visual(&mut self) {
        let a = self.cfg.v.get("visual").and_then(|v| v.as_str()).unwrap_or("").to_string();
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
        match k {
            "mostra_barra" => if v { self.reservar(); } else { win::liberar_topo(self.topo.f.h); },
            "mostra_dock" => if v { win::esconder_barra(); } else { win::mostrar_barra(); }, // sem o dock, a barra de tarefas volta
            "esconder_icones" => self.area(!v), "autostart" => autostart(v),
            "clipes" | "clipe_onde" => self.clipe.fim(), // abre de novo do jeito escolhido
            "avisos" | "perturbe" => { let l = (self.cfg.b("avisos", true) && mon::LENDO.load(Relaxed)) || self.cfg.b("perturbe", false); let a = mon::APPS.lock().unwrap().clone().unwrap_or_default(); win::faixas(l, &a); }
            "cidade" | "lat" | "lon" => mon::lugar(&self.cfg.s("cidade", ""), self.cfg.f("lat", 0.0), self.cfg.f("lon", 0.0)),
            _ => {}
        }
        if k.starts_with("mostra_") || k == "vidro" || k == "alttab" || k == "ver_bandeja" { self.mostrar(); }
        if ["modo", "acento"].contains(&k) { self.vestir(); }
        if ["transp", "transp_forca", "explorador_limpo", "anim_janelas", "anim_estilo"].contains(&k) { self.aplicar_janelas(); }
        if ["icones", "tema_icones", "dock_programas", "dock_lixeira"].contains(&k) { self.dock.recarregar(&self.cfg); }
        if ["icones_mesa", "icones", "tema_icones"].contains(&k) { crate::mesa::aplicar(self); }
        if k.starts_with("dock") { self.dock.posicionar(&self.cfg); }
        crate::ilha::pintar_barra(self);
        crate::ilha::mudar(self);
        self.topo.medir();
        for f in [&mut self.topo.f, &mut self.dock.f, &mut self.ilha.f] { f.suja = true; }
    }

    // acoes -----------------------------------------------------------------
    pub fn buscar(&mut self) { if self.ray { crate::raycast::abrir(); } else { crate::programas::alternar(self); } }
    /// 1 = central, 2 = som. Clicar no mesmo icone fecha.
    pub fn abrir_painel(&mut self, t: u8, cx: f32) {
        if let Some(p) = &mut self.painel { let mesmo = p.tipo == t; p.fechar(); if mesmo { return; } self.painel = None; } else if self.fechou.0 == t && self.fechou.1.elapsed().as_millis() < 350 { return; }
        mon::MIXER.store(t == 2, Relaxed);
        self.painel = Some(crate::paineis::Painel::novo(t, self.topo.f.x + (cx * self.topo.f.esc()) as i32, self.topo.f.y + self.topo.f.a, win::principal()));
    }
    pub fn painel_fechou(&mut self, t: u8) { self.fechou = (t, Instant::now()); mon::MIXER.store(false, Relaxed); }
    pub fn app(&self, pg: &str) { crate::fundo::eu(&if pg.is_empty() { vec![] } else { vec![pg] }); }
    pub fn fazer(&mut self, n: &str) {
        use windows::Win32::System::Shutdown::LockWorkStation;
        let win_a = || win::teclas(&[VK_LWIN, VIRTUAL_KEY(0x41)]);
        match n {
            "rede" => { acoes::abrir("ms-availablenetworks:", ""); } "avisos" => win_a(), "ajustes" => self.app(""), "papel" => self.app("--seletor"),
            "bandeja" => { self.bandeja = !self.bandeja; if self.bandeja { win::mostrar_barra(); } else { win::esconder_barra(); } }
            "bloquear" => unsafe { let _ = LockWorkStation(); },
            "energia" => { let (x, y) = (self.topo.centro(crate::topo::CTRL), self.topo.f.y + self.topo.f.a); let x = self.topo.f.x + (x * self.topo.f.esc()) as i32; self.abrir_menu(x, y, false, vec![("Reiniciar...".into(), Some(Box::new(|c: &mut Casca| c.confirmar(true)))), ("Desligar...".into(), Some(Box::new(|c: &mut Casca| c.confirmar(false))))]); }
            "mudo" => mon::som(Som::Mudo), "som_windows" => { acoes::abrir("ms-settings:sound", ""); } "tarefas" => crate::tarefas::abrir(self), "raycast" => crate::raycast::tema(),
            "dock_padrao" => { self.gravar(&[("dock_ordem", json!([])), ("dock_fixos", json!([])), ("dock_fora", json!([]))]); self.dock.recarregar(&self.cfg); }
            "reiniciar" => self.reiniciar(), "sair" => self.sair = true,
            n if n.starts_with("cidade:") => { let c = n[7..].to_string(); std::thread::spawn(move || avisar(Ev::Cidade(mon::cidade(&c)))); }
            _ => {}
        }
    }
    fn reiniciar(&mut self) { if let Ok(e) = std::env::current_exe() { let _ = std::process::Command::new(e).args(["--barra", "--esperar"]).spawn(); } self.sair = true; }
    pub fn confirmar(&mut self, reiniciar: bool) {
        std::thread::spawn(move || unsafe {
            use std::os::windows::process::CommandExt;
            let t = if reiniciar { w!("Reiniciar o computador agora?") } else { w!("Desligar o computador agora?") };
            if MessageBoxW(None, t, w!("Energia"), MB_YESNO | MB_ICONQUESTION | MB_TOPMOST | MB_SETFOREGROUND | MB_DEFBUTTON2) == IDYES { let _ = std::process::Command::new("shutdown").args([if reiniciar { "/r" } else { "/s" }, "/t", "0"]).creation_flags(0x08000000).spawn(); }
        });
    }
    pub fn abrir_menu(&mut self, x: i32, y: i32, cima: bool, l: Vec<(String, Option<Acao>)>) { self.menu = Some(crate::paineis::Menu::novo(&mut self.ui, x, y, cima, l)); }
    pub fn menu_principal(&mut self, x: i32, y: i32, cima: bool) {
        fn f(n: &'static str) -> Option<Acao> { Some(Box::new(move |c| c.fazer(n))) }
        fn a(p: &'static str) -> Option<Acao> { Some(Box::new(move |_| { acoes::abrir(p, ""); })) }
        let s = || (String::new(), None);
        self.abrir_menu(x, y, cima, vec![("Ajustes...".into(), f("ajustes")), ("Papel de parede".into(), f("papel")), ("Personalizar papel".into(), Some(Box::new(|c: &mut Casca| c.app("--opcoes")))), ("Programas".into(), Some(Box::new(crate::programas::alternar))), ("Menu Iniciar".into(), Some(Box::new(|_| win::teclas(&[VK_LWIN])))), s(),
            ("Explorador de Arquivos".into(), a("explorer.exe")), ("Configurações do Windows".into(), a("ms-settings:")), ("Gerenciador de Tarefas".into(), f("tarefas")), s(),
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
