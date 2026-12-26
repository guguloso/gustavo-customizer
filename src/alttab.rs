//! Alt+Tab em vidro fosco no meio da tela: com a previa de cada janela, como o do Windows, ou so os icones, como o do macOS.
//! Em jogo de tela cheia o Alt+Tab do Windows continua valendo, porque e o unico que sai dele com seguranca.
use crate::casca::*;
use crate::{ic, ui::*, win::{self, Foto}};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*};

/// O que a tecla pediu.
#[derive(Clone, Copy, PartialEq, Debug)] pub enum Q { Anda(i32), Janela(i32), Vai, Nada, Sair, Fechar, Guardar, Win, Print }
pub static LIGADO: AtomicBool = AtomicBool::new(false);
/// O que a tecla Windows sozinha abre: 0 e o menu Iniciar de sempre, 1 a busca, 2 os programas.
pub static WIN: AtomicU32 = AtomicU32::new(0);
/// Win+Shift+S abre o nosso print no lugar do recorte do Windows.
pub static PRINT: AtomicBool = AtomicBool::new(false);
static SOZINHA: AtomicBool = AtomicBool::new(false);
static ABERTO: AtomicBool = AtomicBool::new(false);
static CEDE: AtomicBool = AtomicBool::new(false); // o do Windows abriu primeiro: ate soltar o Alt, a vez e dele
static SEGURA: AtomicU32 = AtomicU32::new(0); // quando a Tab andou por ultimo, enquanto fica apertada

extern "system" fn gancho(n: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let passa = || CallNextHookEx(None, n, w, l);
        if n != 0 { return passa(); }
        let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
        let desce = k.flags.0 & 0x80 == 0;
        let on = ABERTO.load(Relaxed);
        let baixa = |v: u16| GetAsyncKeyState(v as i32) < 0;
        if k.flags.0 & 0x10 == 0 { // teclas de verdade; as que nos mesmos mandamos passam direto
            if k.vkCode == 0x53 && desce && PRINT.load(Relaxed) && baixa(0x10) && (baixa(0x5b) || baixa(0x5c)) && !baixa(0x11) && !baixa(0x12) {
                SOZINHA.store(false, Relaxed);
                static ULT: AtomicU32 = AtomicU32::new(0); // segurar a tecla repete
                if k.time.wrapping_sub(ULT.swap(k.time, Relaxed)) > 700 { avisar(Ev::Troca(Q::Print)); }
                return LRESULT(1);
            }
            let w = matches!(k.vkCode, 0x5b | 0x5c);
            if w && desce { if !SOZINHA.load(Relaxed) && !baixa(k.vkCode as u16) { SOZINHA.store(WIN.load(Relaxed) > 0 && !baixa(0x11) && !baixa(0x12) && !baixa(0x10), Relaxed); } }
            else if desce { SOZINHA.store(false, Relaxed); }
            else if w && SOZINHA.swap(false, Relaxed) && WIN.load(Relaxed) > 0 && !baixa(0x01) {
                // uma tecla sem uso no meio faz o Windows desistir do menu Iniciar
                let t = |v: u16, f: u32| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(v), wScan: 0, dwFlags: KEYBD_EVENT_FLAGS(f), time: 0, dwExtraInfo: 0 } } };
                SendInput(&[t(0xe8, 0), t(0xe8, 2), t(k.vkCode as u16, 3)], size_of::<INPUT>() as i32);
                if WIN.load(Relaxed) != 3 { avisar(Ev::Troca(Q::Win)); } // em tela cheia a tecla sozinha nao faz nada
                return LRESULT(1);
            }
        }
        match k.vkCode as u16 {
            0x12 | 0xa4 | 0xa5 => { if !desce { CEDE.store(false, Relaxed); } if !desce && on { ABERTO.store(false, Relaxed); avisar(Ev::Troca(Q::Vai)); } passa() } // soltou o Alt: vai
            0x09 => {
                if !desce { SEGURA.store(0, Relaxed); return if on { LRESULT(1) } else { passa() }; }
                if k.flags.0 & 0x20 == 0 && !baixa(0x12) || !LIGADO.load(Relaxed) || CEDE.load(Relaxed) || baixa(0x11) || baixa(0x5b) || baixa(0x5c) { return passa(); }
                let u = SEGURA.load(Relaxed);
                if u != 0 && k.time.wrapping_sub(u) < 120 { return LRESULT(1); } // segurar a Tab passeia sem disparar
                SEGURA.store(k.time.max(1), Relaxed);
                ABERTO.store(true, Relaxed);
                avisar(Ev::Troca(Q::Anda(if baixa(0x10) { -1 } else { 1 })));
                LRESULT(1)
            }
            v if on => {
                let q = match v { 0x25 => Q::Anda(-1), 0x27 => Q::Anda(1), 0x26 => Q::Janela(-1), 0x28 => Q::Janela(1), 0x0d => Q::Vai, 0x1b => Q::Nada, 0x51 => Q::Sair, 0x57 | 0x2e => Q::Fechar, 0x48 | 0x4d => Q::Guardar, _ => return passa() };
                if desce { if matches!(q, Q::Vai | Q::Nada) { ABERTO.store(false, Relaxed); } avisar(Ev::Troca(q)); }
                LRESULT(1)
            }
            _ => passa(),
        }
    }
}
/// Liga ou desliga. O gancho so nasce se a opcao for usada.
pub fn ligar(on: bool, tecla: u32) {
    static JA: AtomicBool = AtomicBool::new(false);
    LIGADO.store(on, Relaxed);
    WIN.store(tecla, Relaxed);
    if !on && tecla == 0 && !PRINT.load(Relaxed) || JA.swap(true, Relaxed) { return; }
    std::thread::spawn(|| unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        let i = windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap();
        let Ok(mut g) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(gancho), Some(i.into()), 0) else { log("alt+tab: o Windows nao deixou"); return };
        // com o PC muito ocupado o Windows desiste do gancho calado: de tempos em tempos entra um novo no lugar
        SetTimer(None, 0, 15000, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            if m.message != WM_TIMER || ABERTO.load(Relaxed) || [0x12, 0x09, 0x5b, 0x5c, 0x10].iter().any(|k| GetAsyncKeyState(*k) < 0) { continue; }
            if let Ok(n) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(gancho), Some(i.into()), 0) { let _ = UnhookWindowsHookEx(g); g = n; }
        }
    });
}

/// Divide em linhas que cabem em `max`, com o menor numero delas e larguras parecidas.
fn repartir(c: &[f32], max: f32) -> Vec<Vec<f32>> {
    let faz = |lim: f32| { let mut l: Vec<Vec<f32>> = vec![vec![]]; for c in c { let u = l.last_mut().unwrap(); if !u.is_empty() && u.iter().sum::<f32>() + c + VAO * u.len() as f32 > lim { l.push(vec![*c]); } else { u.push(*c); } } l };
    let n = faz(max).len();
    let (mut i, mut f) = (0.0, max);
    for _ in 0..16 { let m = (i + f) / 2.0; if faz(m).len() <= n { f = m; } else { i = m; } }
    faz(f)
}
struct App { nome: String, exe: String, png: PathBuf, hs: Vec<isize>, ts: Vec<String>, j: usize, z: Fis, prop: f32, foto: Option<Foto>, bm: Option<ID2D1Bitmap>, vi: Fis }
pub struct Alternar { pub f: Folha, l: Vec<App>, sel: usize, on: bool, desde: Instant, op: Fis, re: [Fis; 4], cels: Vec<R>, alt: f32, quer: f32, previa: bool, minis: HashMap<isize, Foto>, vez: u32, fundo: Option<Foto>, bf: Option<ID2D1Bitmap>, placa: (i32, i32), tela: RECT, rato: (i32, i32), ap: Option<usize>, xis: bool }
const PAD: f32 = 20.0; // dentro do vidro
const SOM: f32 = 26.0; // sombra em volta
const PE: f32 = 34.0; // linha do nome
impl Alternar {
    pub fn novo() -> Alternar { Alternar { f: Folha::nova("Alternar", false), l: vec![], sel: 0, on: false, desde: Instant::now(), op: Fis::nova(0.0, 900.0, 58.0), re: [Fis::nova(0.0, 700.0, 46.0); 4], cels: vec![], alt: 150.0, quer: 168.0, previa: true, minis: HashMap::new(), vez: 0, fundo: None, bf: None, placa: (0, 0), tela: RECT::default(), rato: (0, 0), ap: None, xis: false } }
    /// Tamanho do icone: 96, menos quando nao cabe.
    fn lado(&self) -> f32 { let w = (self.tela.right - self.tela.left) as f32 / self.f.esc() * 0.92 - 2.0 * PAD; (w / self.l.len().max(1) as f32 / 1.14).clamp(34.0, 96.0) }
    fn passo(&self) -> f32 { (self.lado() * 1.14).round() }
    fn cel(&self, k: usize) -> R { self.cels.get(k).copied().unwrap_or(r(0.0, 0.0, 0.0, 0.0)) }
    fn realcar(&mut self, ja: bool) { let q = self.cel(self.sel); for (f, v) in self.re.iter_mut().zip([q.x, q.y, q.w, q.h]) { f.alvo = v; if ja { f.para(v); } } }
    /// Arruma as celulas e poe a janela no meio da tela.
    fn lugar(&mut self) {
        let e = self.f.esc();
        let t = self.tela;
        let (tw, th) = ((t.right - t.left) as f32 / e, (t.bottom - t.top) as f32 / e);
        let b = SOM + PAD;
        let (w, h);
        if self.previa {
            let mut a = self.quer;
            let mut linhas = loop { // diminui ate caber
                let c: Vec<f32> = self.l.iter().map(|x| (a * x.prop).clamp(a * 0.8, a * 1.9).round() + 2.0 * MAR).collect();
                let l = repartir(&c, tw * 0.84);
                if a < 60.0 || l.len() as f32 * (a + CAB + MAR + VAO) < th * 0.78 { break l; }
                a *= 0.88;
            };
            // as linhas terminam juntas: o vidro fica do tamanho exato do que tem dentro
            let larg = |l: &Vec<f32>| l.iter().sum::<f32>() + VAO * (l.len() - 1) as f32;
            let m = linhas.iter().map(larg).fold(0.0, f32::max);
            for l in &mut linhas { let v = VAO * (l.len() - 1) as f32; let k = ((m - v) / (larg(l) - v)).min(1.6); for c in l.iter_mut() { *c *= k; } }
            self.alt = a;
            let maior = linhas.iter().map(|l| l.iter().sum::<f32>() + VAO * (l.len() - 1) as f32).fold(0.0, f32::max);
            let ch = a + CAB + MAR;
            self.cels.clear();
            for (n, l) in linhas.iter().enumerate() {
                let mut x = b - 6.0 + (maior - l.iter().sum::<f32>() - VAO * (l.len() - 1) as f32) / 2.0;
                for c in l { self.cels.push(r(x, b - 6.0 + n as f32 * (ch + VAO), *c, ch)); x += c + VAO; }
            }
            (w, h) = (maior + 2.0 * b - 12.0, linhas.len() as f32 * (ch + VAO) - VAO + 2.0 * b - 12.0);
        } else {
            let p = self.passo();
            let n = self.l.len() as f32;
            let s = ((200.0 - n * p) / 2.0).max(0.0); // com um ou dois programas os icones ficam no meio
            self.cels = (0..self.l.len()).map(|k| r(b + s + k as f32 * p, b - 6.0, p, p)).collect();
            (w, h) = ((n * p).max(200.0) + 2.0 * b, p + PE + 2.0 * b - 10.0);
        }
        self.f.por(t.left + ((t.right - t.left) as f32 - w * e) as i32 / 2, t.top + ((t.bottom - t.top) as f32 - h * e) as i32 / 2, (w * e).ceil() as i32, (h * e).ceil() as i32);
    }
    /// O X de fechar: na previa fica na linha do titulo; nos icones, no canto de cima.
    fn x(&self, k: usize) -> R { let c = self.cel(k); if self.previa { r(c.x + c.w - MAR - 21.0, c.y + 6.0, 21.0, 21.0) } else { r(c.x + 1.0, c.y + 1.0, 20.0, 20.0) } }
    fn no_x(&self, p: (f32, f32)) -> Option<usize> { (0..self.cels.len()).find(|k| *k == self.sel && self.x(*k).dentro(-3.0).tem(p)) }
    fn sob(&self, p: (f32, f32)) -> Option<usize> { self.cels.iter().position(|q| q.tem(p)) }
    /// A celula mais perto na linha de cima ou de baixo.
    fn linha(&self, d: i32) -> usize {
        let q = self.cel(self.sel);
        let m = q.x + q.w / 2.0;
        let mut ys: Vec<f32> = self.cels.iter().map(|c| c.y).collect(); ys.dedup();
        let n = ys.len() as i32;
        let y = ys[(ys.iter().position(|y| *y == q.y).unwrap_or(0) as i32 + d).rem_euclid(n) as usize];
        (0..self.cels.len()).filter(|k| self.cels[*k].y == y).min_by(|a, b| { let g = |k: &usize| (self.cels[*k].x + self.cels[*k].w / 2.0 - m).abs(); g(a).total_cmp(&g(b)) }).unwrap_or(self.sel)
    }
    /// Pede as previas, a escolhida primeiro. Vao chegando e aparecendo.
    fn fotografar(&mut self) {
        self.vez += 1;
        let (vez, a) = (self.vez, (self.alt * self.f.esc()) as i32);
        VEZ.store(vez, Relaxed);
        let mut l: Vec<(isize, i32)> = self.l.iter().enumerate().map(|(k, x)| (x.hs[0], ((self.cels[k].w - 2.0 * MAR) * self.f.esc()) as i32)).collect();
        l.swap(0, self.sel);
        let fila = std::sync::Arc::new(std::sync::Mutex::new(l.into_iter()));
        for _ in 0..3 { // um programa travado nao segura os outros
            let fila = fila.clone();
            std::thread::spawn(move || loop {
                let Some((h, l)) = fila.lock().unwrap().next() else { break };
                if VEZ.load(Relaxed) != vez { break; }
                if let Some(f) = crate::janelas::retrato(h, l, a) { avisar(Ev::Retrato(h, f)); }
            });
        }
    }
}
static VEZ: AtomicU32 = AtomicU32::new(0);
/// Chegou a previa de uma janela.
pub fn retrato(c: &mut Casca, h: isize, f: Foto) {
    let a = &mut c.alt;
    if let Some(x) = a.l.iter_mut().find(|x| x.hs[0] == h) { x.foto = Some(f.clone()); x.bm = None; x.vi.alvo = 1.0; a.f.suja = true; }
    a.minis.insert(h, f);
}
const MAR: f32 = 8.0; // borda da previa dentro da celula
const CAB: f32 = 32.0; // linha do icone e do titulo
const VAO: f32 = 6.0;

/// Janelas na ordem em que foram usadas. A ordem da tela engana: uma fixada por cima vem antes e uma minimizada vai para o fim.
static USADAS: std::sync::Mutex<Vec<isize>> = std::sync::Mutex::new(vec![]);
pub fn usada(h: HWND) { let h = h.0 as isize; let mut v = USADAS.lock().unwrap(); if h == 0 || v.first() == Some(&h) { return; } v.retain(|x| *x != h); v.insert(0, h); v.truncate(60); }
fn listar(c: &mut Casca) {
    usada(win::frente());
    c.alt.quer = c.cfg.n("alttab_tam", 168).clamp(90, 320) as f32;
    c.alt.previa = c.cfg.s("alttab_modo", "previa") == "previa";
    let uma = c.alt.previa || c.cfg.b("alttab_janelas", false);
    let mut l: Vec<App> = vec![];
    let mut js = win::janelas();
    { let u = USADAS.lock().unwrap(); js.sort_by_key(|w| u.iter().position(|h| *h == w.h).unwrap_or(99)); }
    for w in js {
        let loja = win::base(&w.exe) == "applicationframehost"; // apps da Store dividem o mesmo programa
        if let Some(a) = l.iter_mut().find(|a| !uma && a.exe == w.exe && (!loja || a.nome == w.t)) { a.hs.push(w.h); a.ts.push(w.t); continue; }
        let (nome, png) = match c.dock.dono(w.h) {
            Some(x) => x,
            None => { let n = if loja { w.t.clone() } else { let n = win::nome_app(&w.exe); if n.is_empty() { w.t.clone() } else { n } }; let p = c.tiles.icone(&mut c.ui, &c.cfg, &w.exe, &n, "", None); (n, p) }
        };
        let foto = if c.alt.previa { c.alt.minis.get(&w.h).cloned() } else { None }; // a de antes aparece na hora, a nova troca em seguida
        let vi = Fis::nova(foto.is_some() as u8 as f32, 260.0, 32.0);
        l.push(App { prop: crate::janelas::proporcao(w.h), foto, bm: None, vi, nome: if loja { w.t.clone() } else { nome }, exe: w.exe, png, hs: vec![w.h], ts: vec![w.t], j: 0, z: Fis::nova(0.0, 700.0, 40.0) });
    }
    c.alt.minis.retain(|h, _| l.iter().any(|x| x.hs.contains(h)));
    c.alt.l = l;
}
pub fn tecla(c: &mut Casca, q: Q) {
    if c.alt.on && c.alt.l.is_empty() { c.alt.on = false; }
    if !c.alt.on {
        let Q::Anda(d) = q else { return };
        c.alt.tela = win::principal();
        listar(c);
        let a = &mut c.alt;
        if a.l.is_empty() { ABERTO.store(false, Relaxed); return; }
        // uma tecla qualquer no meio, para o programa da frente nao achar que o Alt foi para abrir o menu dele
        unsafe { keybd_event(0xe8, 0, KEYEVENTF_KEYUP, 0); }
        // sem nada na frente (area de trabalho), o primeiro ja e o destino
        let f = win::frente().0 as isize;
        let base = if a.l[0].hs.contains(&f) { 0 } else { -1 };
        a.sel = (base + if d < 0 && base < 0 { 0 } else { d }).rem_euclid(a.l.len() as i32) as usize;
        a.on = true;
        a.f.mostrar(false); // o anterior ainda podia estar sumindo: abrir por cima dele esvaziava a lista e derrubava a barra
        a.desde = Instant::now();
        a.rato = cursor();
        a.ap = None;
        a.fundo = None; a.bf = None;
        a.op.para(0.0);
        a.lugar();
        a.realcar(true);
        c.em_breve(95); // toque rapido troca direto, sem piscar nada na tela
        return;
    }
    let a = &mut c.alt;
    let n = a.l.len() as i32;
    match q {
        Q::Anda(d) => { a.sel = (a.sel as i32 + d).rem_euclid(n) as usize; a.realcar(false); }
        Q::Janela(d) if a.previa => { a.sel = a.linha(d); a.realcar(false); }
        Q::Janela(d) => { let x = &mut a.l[a.sel]; x.j = (x.j as i32 + d).rem_euclid(x.hs.len() as i32) as usize; }
        Q::Vai => { let x = &a.l[a.sel]; let h = x.hs[x.j]; fechar(a); ir(h); }
        Q::Win | Q::Print => {}
        Q::Nada => fechar(a),
        Q::Sair | Q::Fechar | Q::Guardar => {
            let x = &a.l[a.sel];
            let hs: Vec<isize> = if q == Q::Fechar { vec![x.hs[x.j]] } else { x.hs.clone() };
            for h in hs { let h = HWND(h as *mut _); if q == Q::Guardar { win::minimizar(h); } else { win::fechar(h); } }
            if q != Q::Guardar { for t in [260, 900] { c.em(t, reler); } }
        }
    }
    c.alt.f.suja = true;
}
/// Depois de fechar algo por aqui, tira da fileira o que sumiu.
fn reler(c: &mut Casca) {
    if !c.alt.on { return; }
    let a = &mut c.alt;
    for x in &mut a.l { let v: Vec<bool> = x.hs.iter().map(|h| !win::sumida(HWND(*h as *mut _))).collect(); let mut k = v.iter(); x.hs.retain(|_| *k.next().unwrap()); let mut k = v.iter(); x.ts.retain(|_| *k.next().unwrap()); x.j = x.j.min(x.hs.len().saturating_sub(1)); }
    let n = a.l.len();
    a.l.retain(|x| !x.hs.is_empty());
    if a.l.is_empty() { ABERTO.store(false, Relaxed); fechar(a); return; }
    if a.l.len() != n { a.sel = a.sel.min(a.l.len() - 1); a.lugar(); a.realcar(true); }
    a.f.suja = true;
}
fn fechar(a: &mut Alternar) { a.on = false; VEZ.store(0, Relaxed); a.op.alvo = 0.0; a.f.suja = true; }
fn ir(h: isize) {
    unsafe {
        let h = HWND(h as *mut _);
        if !win::existe(h) { return; }
        keybd_event(0xe8, 0, KEYEVENTF_KEYUP, 0); // o Windows so deixa trocar a frente quem mexeu no teclado por ultimo
        win::trazer(h);
        usada(h);
        if win::frente() != h { // ainda negou: pega carona em quem esta na frente
            let (eu, dele) = (GetCurrentThreadId(), GetWindowThreadProcessId(win::frente(), None));
            if dele != 0 && dele != eu && AttachThreadInput(eu, dele, true).as_bool() { let _ = BringWindowToTop(h); let _ = SetForegroundWindow(h); let _ = AttachThreadInput(eu, dele, false); }
        }
    }
}
/// O Alt+Tab do Windows esta na tela?
fn do_windows() -> bool { unsafe { ["MultitaskingViewFrame", "TaskSwitcherWnd", "XamlExplorerHostIslandWindow"].iter().any(|n| { let n = windows::core::HSTRING::from(*n); FindWindowW(&n, None).is_ok_and(|h| !h.is_invalid() && win::visivel(h) && win::frente() == h) }) } }
pub fn quadro(c: &mut Casca) -> bool {
    let vidro = c.cfg.b("vidro", true) && !solido();
    let a = &mut c.alt;
    if a.on && unsafe { GetAsyncKeyState(0x12) } >= 0 && a.desde.elapsed() > Duration::from_millis(60) { // o Alt subiu sem avisar (tela de bloqueio, outro programa)
        if !ABERTO.swap(false, Relaxed) { return false; } // o aviso ja esta a caminho
        tecla(c, Q::Vai);
        return true;
    }
    if !a.on && !a.f.vis { return false; }
    if a.l.is_empty() || a.sel >= a.l.len() { a.on = false; ABERTO.store(false, Relaxed); a.f.mostrar(false); crate::janelas::COBERTA.store(false, Relaxed); return false; }
    if a.on && do_windows() { CEDE.store(true, Relaxed); ABERTO.store(false, Relaxed); a.on = false; a.l.clear(); a.cels.clear(); a.f.mostrar(false); crate::janelas::COBERTA.store(false, Relaxed); return false; } // nunca os dois juntos
    if a.on && !a.f.vis {
        if a.desde.elapsed() < Duration::from_millis(90) { return false; }
        // a tela toda, para o vidro continuar certo se o painel mudar de tamanho
        a.fundo = if vidro { win::foto(a.tela).map(|f| f.embacar(14)) } else { None };
        if a.previa { a.fotografar(); }
        a.f.op = 0.0; a.op.alvo = 1.0; a.f.mouse = (-1.0, -1.0); a.f.suja = true;
        a.f.mostrar(true);
        crate::janelas::COBERTA.store(true, Relaxed);
        win::no_topo(a.f.h);
    }
    if !a.f.suja { return false; }
    let dt = a.f.dt();
    let mut vivo = a.op.passo(dt, 0.004);
    for f in &mut a.re { vivo |= f.passo(dt, 0.2); }
    for (k, x) in a.l.iter_mut().enumerate() { x.z.alvo = (k == a.sel) as u8 as f32; vivo |= x.z.passo(dt, 0.004) | x.vi.passo(dt, 0.004); }
    if !a.on && a.op.alvo < 0.5 && a.op.v < 0.03 { a.f.mostrar(false); crate::janelas::COBERTA.store(false, Relaxed); a.fundo = None; a.bf = None; a.l.clear(); a.cels.clear(); a.f.suja = false; return false; }
    a.f.op = a.op.v.clamp(0.0, 1.0);
    if a.placa != (a.f.w, a.f.a) { a.bf = None; a.placa = (a.f.w, a.f.a); }
    let mut bf = a.bf.take();
    let mut placa = None;
    let mut bms: Vec<Option<ID2D1Bitmap>> = a.l.iter_mut().map(|x| x.bm.take()).collect();
    let fl: *mut Folha = &mut a.f;
    let g = &*a;
    // sombra e vidro nao mudam entre um quadro e outro: ficam prontos numa imagem so
    if bf.is_none() {
        let e = g.f.esc();
        let (pw, ph) = (g.f.w, g.f.a);
        let px = c.ui.em_foto(pw as u32, ph as u32, |u| {
        let bf = g.fundo.as_ref().and_then(|f| u.de_pontos(&f.px, f.w, f.h));
        let fx = std::mem::replace(&mut u.fixo, true);
        u.escala(0.0, 0.0, e);
        let (w, h) = (pw as f32 / e, ph as f32 / e);
        let q = r(SOM, SOM, w - 2.0 * SOM, h - 2.0 * SOM);
        let es0 = estilo();
        let z0 = (26.0 * es0.canto).min(q.h / 2.0);
        for k in 0..20 { let k = k as f32; u.ret(r(q.x - k, q.y - k + 5.0, q.w + 2.0 * k, q.h + 2.0 * k - 2.0), z0 + k, Cor(0, 0.017)); }
        let es = estilo();
        let vid = Cor(es.painel.unwrap_or(if claro() { 0xf4f4f7 } else { 0x1d1d21 }), es.opac.unwrap_or(if bf.is_some() { 0.62 } else { 0.95 }));
        if let Some(b) = &bf { let t = u.tinta_foto(b, r((g.tela.left - g.f.x) as f32 / e, (g.tela.top - g.f.y) as f32 / e, (g.tela.right - g.tela.left) as f32 / e, (g.tela.bottom - g.tela.top) as f32 / e), 1.0); u.ret_com(q, z0, t.as_ref()); }
        u.ret(q, z0, vid);
        let l = u.tinta((0.0, q.y), (0.0, q.y + q.h), &[(0.0, Cor(0xffffff, if claro() { 0.7 } else { 0.3 })), (1.0, Cor(0xffffff, if claro() { 0.3 } else { 0.09 }))], 1.0);
        u.borda_com(q, z0, l.as_ref(), 1.0);
        u.escala(0.0, 0.0, 1.0);
        u.fixo = fx;
        });
        placa = px;
    }
    unsafe { &mut *fl }.pintar(&mut c.ui, dt, |u, w, h| {
        if let Some(p) = &placa { bf = u.pronto(p, g.f.w as u32, g.f.a as u32); }
        if let Some(b) = &bf { u.bmp2(b, r(0.0, 0.0, w, h), None, 1.0); }
        u.mao = g.sob(g.f.mouse).is_some();
        // o realce desliza de um para o outro
        let xis = |u: &mut Ui, k: usize, x: &App| {
            let o = x.z.v.clamp(0.0, 1.0);
            if o < 0.02 { return; }
            let q = g.x(k);
            let s = g.no_x(g.f.mouse) == Some(k);
            let (cx, cy, d) = (q.x + q.w / 2.0, q.y + q.h / 2.0, q.w / 2.0 * if s && g.xis { 0.88 } else { 1.0 });
            u.bola(cx, cy, d, if s { Cor(0xff453a, o) } else if g.previa { Cor(BR, 0.16 * o) } else { Cor(if claro() { 0xffffff } else { 0x3a3a3e }, 0.96 * o) });
            u.ico(cx, cy, 11.0, ic::XIS, if s { Cor(0xfffffe, o) } else { Cor(BR, 0.85 * o) });
        };
        let m = r(g.re[0].v, g.re[1].v, g.re[2].v, g.re[3].v);
        if g.previa {
            u.ret(m, 14.0, Cor(BR, if claro() { 0.12 } else { 0.15 }));
            u.borda(m, 14.0, Cor(if claro() { acento() } else { 0xffffff }, 0.85), 2.0);
            for (k, x) in g.l.iter().enumerate() {
                let c = g.cel(k);
                let f = if g.ap == Some(k) { 0.97 } else { 1.0 };
                if f < 1.0 { u.escala(c.x + c.w / 2.0, c.y + c.h / 2.0, f); }
                u.foto(&x.png.to_string_lossy(), r(c.x + MAR, c.y + 6.0, 21.0, 21.0), 0.0);
                u.txt(r(c.x + MAR + 27.0, c.y + 6.0, c.w - 2.0 * MAR - 28.0 - 25.0 * x.z.v.clamp(0.0, 1.0), 21.0), if x.ts[0].is_empty() { &x.nome } else { &x.ts[0] }, 12.0, 500, Cor(BR, 0.72 + 0.24 * x.z.v), Al::E);
                let q = r(c.x + MAR, c.y + CAB, c.w - 2.0 * MAR, g.alt);
                if x.vi.v < 1.0 { // ainda sem previa: o icone grande no lugar
                    u.ret(q, 8.0, Cor(BR, 0.07));
                    let d = (g.alt * 0.42).min(72.0);
                    u.foto2(&x.png.to_string_lossy(), r(q.x + (q.w - d) / 2.0, q.y + (q.h - d) / 2.0, d, d), 0.0, 1.0 - x.vi.v.clamp(0.0, 1.0));
                }
                if bms[k].is_none() { bms[k] = x.foto.as_ref().and_then(|f| u.de_pontos(&f.px, f.w, f.h)); }
                if let (Some(b), Some(f)) = (&bms[k], &x.foto) {
                    // preenche a moldura; o que sobra sai embaixo e dos lados
                    let z = (q.w / f.w as f32).max(q.h / f.h as f32);
                    let t = u.tinta_foto(b, r(q.x + (q.w - f.w as f32 * z) / 2.0, q.y, f.w as f32 * z, f.h as f32 * z), x.vi.v.clamp(0.0, 1.0));
                    u.ret_com(q, 8.0, t.as_ref());
                }
                u.borda(q, 8.0, Cor(BR, 0.13), 1.0);
                xis(u, k, x);
                if f < 1.0 { u.escala(0.0, 0.0, 1.0); }
            }
            return;
        }
        let (p, t, y) = (g.passo(), g.lado(), SOM + PAD - 6.0);
        let q = r(SOM, SOM, w - 2.0 * SOM, h - 2.0 * SOM);
        if let Some(f) = u.esquilo(m) { u.encher(&f, Cor(BR, if claro() { 0.13 } else { 0.17 })); u.tracar(&f, Cor(BR, 0.10), 1.0); }
        for (k, x) in g.l.iter().enumerate() {
            let d = t * (0.90 + 0.05 * x.z.v) * if g.ap == Some(k) { 0.94 } else { 1.0 };
            let c = g.cel(k);
            u.foto(&x.png.to_string_lossy(), r(c.x + (p - d) / 2.0, y + (p - d) / 2.0, d, d), 0.0);
            xis(u, k, x);
        }
        // nome embaixo do escolhido, sem sair do vidro
        let x = &g.l[g.sel];
        let tit = &x.ts[x.j];
        let sub = if tit.is_empty() || *tit == x.nome { String::new() } else if x.hs.len() > 1 { format!("{} de {}  ·  {tit}", x.j + 1, x.hs.len()) } else if c_janelas(g) { tit.clone() } else { String::new() };
        let ln = u.larg(&x.nome, 13.0, 600);
        let max = q.w - 2.0 * PAD;
        let ls = if sub.is_empty() { 0.0 } else { u.larg(&sub, 12.0, 500).min((max - ln - 9.0).clamp(0.0, 420.0)) };
        let ls = if ls < 40.0 { 0.0 } else { ls };
        let tot = (ln + if ls > 0.0 { ls + 9.0 } else { 0.0 }).min(max);
        let x0 = (m.x + p / 2.0 - tot / 2.0).clamp(q.x + PAD, (q.x + q.w - PAD - tot).max(q.x + PAD));
        let yn = y + p + 9.0;
        u.txt(r(x0, yn, ln.min(max) + 2.0, 20.0), &x.nome, 13.0, 600, Cor(BR, 0.96), Al::E);
        if ls > 0.0 { u.txt(r(x0 + ln + 9.0, yn, ls + 2.0, 20.0), &sub, 12.0, 500, Cor(BR, 0.6), Al::E); }
    });
    a.bf = bf;
    for (x, b) in a.l.iter_mut().zip(bms) { x.bm = b; }
    a.f.suja = vivo;
    vivo
}
/// Um icone por janela: ha programas repetidos, entao o titulo ajuda.
fn c_janelas(g: &Alternar) -> bool { let e = &g.l[g.sel].exe; g.l.iter().filter(|x| x.exe == *e).count() > 1 }
pub fn entrada(c: &mut Casca, e: Ent, p: (f32, f32)) {
    let a = &mut c.alt;
    if !a.on { return; }
    let k = a.sob(p);
    match e {
        // o mouse parado embaixo da fileira nao escolhe nada; so quando ele anda
        Ent::Move if cursor() != a.rato => { a.rato = cursor(); if let Some(k) = k { if k != a.sel { a.sel = k; a.realcar(false); a.f.suja = true; } } }
        Ent::Baixa(Bt::E) if a.no_x(p).is_some() => { a.xis = true; a.f.suja = true; }
        Ent::Sobe(Bt::E) if a.xis => { a.xis = false; a.f.suja = true; if a.no_x(p).is_some() { tecla(c, Q::Fechar); } }
        Ent::Baixa(Bt::E) => a.ap = k,
        Ent::Sobe(Bt::E) => { let x = a.ap.take(); if x.is_some() && x == k { a.sel = k.unwrap(); ABERTO.store(false, Relaxed); tecla(c, Q::Vai); } }
        Ent::Sobe(Bt::M) => if let Some(k) = k { a.sel = k; a.realcar(false); tecla(c, Q::Sair); },
        Ent::Roda(d) => tecla(c, Q::Anda(if d > 0.0 { -1 } else { 1 })),
        _ => {}
    }
}
