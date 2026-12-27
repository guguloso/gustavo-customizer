//! Central de controle: musica, som, brilho, conexoes e atalhos num painel so.
use crate::casca::*;
use crate::monitores::{self as mon, Som};
use crate::{acoes, ic, midia::{self, Cmd, Est}, ui::*};
use serde_json::json;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering::Relaxed};
use std::sync::mpsc::{channel, Sender};
use std::sync::OnceLock;

const L: f32 = 56.0; // lado do botao
const V: f32 = 10.0; // vao
const M: f32 = 22.0; // margem
pub const TAM: (f32, f32) = (M * 2.0 + L * 4.0 + V * 3.0, M * 2.0 + L * 6.0 + V * 5.0);
fn c1(c: usize, l: usize, w: usize, h: usize) -> R { r(M + c as f32 * (L + V), M + l as f32 * (L + V), w as f32 * L + (w - 1) as f32 * V, h as f32 * L + (h - 1) as f32 * V) }
/// Botoes redondos: nome, coluna, linha, simbolo.
const BOTS: [(&str, usize, usize, char); 16] = [
    ("aviao", 0, 0, ic::L_AVIAO), ("projetar", 1, 0, ic::L_PROJETAR), ("rede", 0, 1, ic::L_REDE), ("bt", 1, 1, ic::L_BT),
    ("brilho", 2, 2, ic::L_SOL), ("sons", 0, 3, ic::L_SONS), ("tela", 1, 3, ic::L_TELA), ("print", 2, 3, ic::L_PRINT),
    ("gravar", 0, 4, ic::L_GRAVAR), ("calc", 1, 4, ic::L_CALC), ("baixados", 2, 4, ic::L_BAIXAR), ("tarefas", 3, 4, ic::L_TAREFAS),
    ("ajustes", 0, 5, ic::L_AJUSTES), ("aparencia", 1, 5, ic::L_PALETA), ("bloquear", 2, 5, ic::L_CADEADO), ("energia", 3, 5, ic::L_ENERGIA),
];
fn dica(n: &str) -> &'static str { match n { "aviao" => "Modo avião", "projetar" => "Transmitir a tela", "rede" => "Rede", "bt" => "Bluetooth", "brilho" => "Brilho", "sons" => "Som de cada app", "tela" => "Tela", "print" => "Print", "gravar" => "Gravar a tela", "calc" => "Calculadora", "baixados" => "Downloads", "tarefas" => "Tarefas", "ajustes" => "Ajustes", "aparencia" => "Aparência", "bloquear" => "Bloquear", "energia" => "Energia", "ant" => "Anterior", "tocar" => "Tocar ou pausar", "prox" => "Próxima", "perturbe" => "Segura os avisos na tela", "vol" => "Volume", _ => "" } }
fn musica() -> R { c1(2, 0, 2, 2) }
fn quieto() -> R { c1(0, 2, 2, 1) }
fn volume() -> R { c1(3, 2, 1, 2) }
fn toques() -> [(&'static str, R); 3] { let q = musica(); let y = q.y + q.h - 34.0; [("ant", r(q.x + 6.0, y, 34.0, 32.0)), ("tocar", r(q.x + q.w / 2.0 - 18.0, y, 36.0, 32.0)), ("prox", r(q.x + q.w - 40.0, y, 34.0, 32.0))] }
pub fn sob(p: (f32, f32)) -> Option<&'static str> {
    if let Some(t) = toques().iter().find(|t| t.1.tem(p)) { return Some(t.0); }
    if quieto().tem(p) { return Some("perturbe"); }
    if volume().tem(p) { return Some("vol"); }
    BOTS.iter().find(|b| c1(b.1, b.2, 1, 1).tem(p)).map(|b| b.0)
}

// o que o PC diz ------------------------------------------------------------
static BRILHO: AtomicI32 = AtomicI32::new(-1); // -1: o monitor nao deixa mexer
static BT: AtomicI32 = AtomicI32::new(-1); // -1 nao tem, 0 desligado, 1 ligado
static AVIAO: AtomicI32 = AtomicI32::new(-1);
static REDE: AtomicBool = AtomicBool::new(true);
enum Pede { Olhar, Brilho(i32), Bt(bool), Aviao(bool) }
static FILA: OnceLock<Sender<Pede>> = OnceLock::new();
fn pede(p: Pede) { let _ = FILA.get_or_init(ligar).send(p); }
pub fn olhar() { pede(Pede::Olhar); }
/// Conversa com o monitor e com os radios numa linha separada: os dois demoram.
fn ligar() -> Sender<Pede> {
    let (tx, rx) = channel::<Pede>();
    std::thread::spawn(move || {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        while let Ok(p) = rx.recv() {
            let mut p = p;
            // arrastando, so o ultimo valor interessa
            if matches!(p, Pede::Brilho(_)) { while let Ok(q) = rx.try_recv() { let b = matches!(q, Pede::Brilho(_)); p = q; if !b { break; } } }
            match p {
                Pede::Olhar => { REDE.store(conectado(), Relaxed); radios(None, None); avisar(Ev::Bandeja); BRILHO.store(brilho(None).unwrap_or(-1), Relaxed); }
                Pede::Brilho(v) => { brilho(Some(v)); }
                Pede::Bt(on) => radios(Some(on), None),
                Pede::Aviao(on) => radios(None, Some(on)),
            }
            avisar(Ev::Bandeja);
        }
    });
    tx
}
fn conectado() -> bool { use windows::Win32::Networking::WinInet::*; let mut f = INTERNET_CONNECTION::default(); unsafe { InternetGetConnectedState(&mut f, None).is_ok() } }
/// Le (ou muda) o brilho do monitor principal pelo cabo. Nem todo monitor aceita.
fn brilho(por: Option<i32>) -> Option<i32> {
    use windows::Win32::{Devices::Display::*, Foundation::POINT, Graphics::Gdi::*};
    unsafe {
        let m = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
        let mut n = 0;
        GetNumberOfPhysicalMonitorsFromHMONITOR(m, &mut n).ok()?;
        let mut v = vec![PHYSICAL_MONITOR::default(); n as usize];
        GetPhysicalMonitorsFromHMONITOR(m, &mut v).ok()?;
        let mut o = None;
        for k in 0..v.len() {
            let h = std::ptr::read_unaligned(std::ptr::addr_of!(v[k].hPhysicalMonitor));
            let (mut a, mut b, mut c) = (0u32, 0u32, 0u32);
            if GetMonitorBrightness(h, &mut a, &mut b, &mut c) == 0 || c <= a { continue; }
            if let Some(p) = por { let _ = SetMonitorBrightness(h, a + (c - a) * p.clamp(0, 100) as u32 / 100); o = Some(p); } else { o = Some(((b.saturating_sub(a)) * 100 / (c - a)) as i32); }
        }
        let _ = DestroyPhysicalMonitors(&v);
        o
    }
}
/// Bluetooth e modo aviao: liga ou desliga os radios do PC e anota como ficaram.
fn radios(bt: Option<bool>, aviao: Option<bool>) {
    use windows::Devices::Radios::*;
    let r = || -> windows::core::Result<()> {
        if bt.is_some() || aviao.is_some() { Radio::RequestAccessAsync()?.get()?; }
        let l = Radio::GetRadiosAsync()?.get()?;
        let (mut tem_bt, mut algum) = (-1, false);
        for k in 0..l.Size()? {
            let x = l.GetAt(k)?;
            let e_bt = x.Kind()? == RadioKind::Bluetooth;
            if let Some(on) = if e_bt { bt } else { None }.or(aviao.map(|a| !a)) { let _ = x.SetStateAsync(if on { RadioState::On } else { RadioState::Off })?.get(); }
            let on = x.State()? == RadioState::On;
            algum |= on;
            if e_bt { tem_bt = on as i32; }
        }
        BT.store(tem_bt, Relaxed);
        AVIAO.store(if l.Size()? == 0 { -1 } else { !algum as i32 }, Relaxed);
        Ok(())
    };
    if r().is_err() { BT.store(-1, Relaxed); AVIAO.store(-1, Relaxed); }
}
pub fn mudar_brilho(d: i32) { let v = BRILHO.load(Relaxed); if v < 0 { return; } let n = (v + d).clamp(0, 100); BRILHO.store(n, Relaxed); pede(Pede::Brilho(n)); }
pub fn por_brilho(n: i32) { if BRILHO.load(Relaxed) < 0 { return; } BRILHO.store(n, Relaxed); pede(Pede::Brilho(n)); }
pub fn brilho_agora() -> i32 { BRILHO.load(Relaxed) }
/// Rede e Bluetooth (-1 quando o PC nao tem).
pub fn conexoes() -> (bool, i32) { (REDE.load(Relaxed), BT.load(Relaxed)) }
pub fn por_volume(p: (f32, f32)) { let q = volume(); mon::som(Som::Por((((q.y + q.h - p.1) / q.h).clamp(0.0, 1.0) * 100.0).round() as i32)); }

/// O que cada botao faz. `true` fecha o painel.
pub fn tocar(c: &mut Casca, n: &'static str) -> bool {
    let set = |s: &str| { acoes::abrir(s, ""); };
    match n {
        "ant" => midia::manda(Cmd::Ant), "tocar" => midia::manda(Cmd::Tocar), "prox" => midia::manda(Cmd::Prox),
        "vol" => {}
        "bri" => if BRILHO.load(Relaxed) < 0 { set("ms-settings:display"); return true; },
        "perturbe" => { let v = !c.cfg.b("perturbe", false); c.gravar(&[("perturbe", json!(v))]); c.mudou("perturbe"); }
        "bt" => match BT.load(Relaxed) { -1 => { set("ms-settings:bluetooth"); return true; } v => { BT.store(1 - v, Relaxed); pede(Pede::Bt(v == 0)); } },
        "aviao" => match AVIAO.load(Relaxed) { -1 => { set("ms-settings:network"); return true; } v => { AVIAO.store(1 - v, Relaxed); pede(Pede::Aviao(v == 0)); } },
        "brilho" => match BRILHO.load(Relaxed) { -1 => { set("ms-settings:display"); return true; } v => { let n = if v > 80 { 75 } else if v > 60 { 50 } else if v > 35 { 25 } else { 100 }; BRILHO.store(n, Relaxed); pede(Pede::Brilho(n)); } },
        _ => return true,
    }
    false
}
/// Os que abrem outra coisa, depois que o painel sumiu.
pub fn depois(c: &mut Casca, n: &str) {
    let acao = |a: &str| crate::fundo::eu(&["--acao", a]);
    match n {
        "projetar" => { acoes::abrir("ms-settings-connectabledevices:devicediscovery", ""); }
        "sons" => { let x = c.topo.centro(crate::topo::CTRL); c.abrir_painel(2, x); }
        "tela" => { acoes::abrir("ms-settings:display", ""); }
        "print" => acao("print"), "gravar" => acao("gravar"),
        "calc" => { acoes::abrir("calc.exe", ""); }
        "baixados" => { acoes::abrir("explorer.exe", "shell:Downloads"); }
        "aparencia" => c.pagina("aparencia"), "versoes" => c.pagina("versoes"),
        _ => c.fazer(n), // rede, tarefas, ajustes, bloquear, energia
    }
}

pub struct Tela<'a> { pub mu: Option<(&'a midia::Faixa, &'a str, Option<&'a windows::Win32::Graphics::Direct2D::ID2D1Bitmap>)>, pub quieto: bool, pub ap: Option<&'static str>, pub k: f32, pub fundo: Option<&'a windows::Win32::Graphics::Direct2D::ID2D1Bitmap>, pub tinta: Option<u32>, pub pronto: bool }
/// Sombra, vidro e contorno, iguais para as duas formas da central.
pub fn fundo(u: &mut Ui, q: R, t: &Tela) {
    if let (true, Some(b)) = (t.pronto, t.fundo) { // a lente ja vem com cor, brilho e borda
        for k in 0..8 { let k = k as f32; u.borda(r(q.x - k, q.y - k * 0.6, q.w + 2.0 * k, q.h + 2.0 * k), 26.0 + k, Cor(1, 0.02 * (8.0 - k)), 1.4); }
        u.bmp2(b, q, None, 1.0);
        return;
    }
    for k in 0..8 { let k = k as f32; u.ret(r(q.x - k, q.y - k * 0.6, q.w + 2.0 * k, q.h + 2.0 * k), 26.0 + k, Cor(1, 0.027)); }
    if let Some(b) = t.fundo { let p = u.tinta_foto(b, q, 1.0); u.ret_com(q, 26.0 * estilo().canto, p.as_ref()); }
    let es = estilo();
    let op = es.opac.unwrap_or(if t.fundo.is_some() { 0.62 } else { 0.96 });
    u.ret(q, 26.0 * es.canto, Cor(es.painel.unwrap_or(if claro() { 0xf2f2f6 } else { 0x16161a }), if t.fundo.is_some() { op } else { op.max(0.95) })); // sem a foto embacada, o que esta atras atrapalharia a leitura
    if let (Some(c), false) = (t.tinta, claro()) { u.ret(q, 26.0, Cor(c, 0.12)); }
    u.borda(q, 26.0, Cor(BR, 0.16), 1.0);
}
pub fn pintar(u: &mut Ui, t: &Tela, w: f32, h: f32) {
    let q = r(8.0, 8.0, w - 16.0, h - 16.0);
    fundo(u, q, t);
    let ac = acento();
    let sobre = if luz(ac) > 0.7 { 1 } else { 0xfffffe };
    let mo = u.mouse;
    let vidro = |s: bool| Cor(BR, if s { 0.2 } else { 0.11 });
    // musica
    let m = musica();
    u.ret(m, 20.0, Cor(BR, 0.09));
    let g = r(m.x + 12.0, m.y + 11.0, 32.0, 32.0);
    match &t.mu {
        Some((f, _, b)) => {
            if let Some(b) = b { let p = u.tinta_foto(b, g, 1.0); u.ret_com(g, 8.0, p.as_ref()); } else { u.ret(g, 8.0, Cor(BR, 0.12)); u.ico_c(g.x + 16.0, g.y + 16.0, 18.0, ic::L_NOTA, Cor(BR, 0.7)); }
            u.txt(r(g.x, m.y + 47.0, m.w - 22.0, 17.0), &f.titulo, 12.5, 700, Cor(BR, 0.97), Al::E);
            u.txt(r(g.x, m.y + 63.0, m.w - 22.0, 15.0), &f.artista, 11.0, 500, Cor(BR, 0.6), Al::E);
            if f.dur > 1.0 { let b = r(m.x + 12.0, m.y + m.h - 39.0, m.w - 24.0, 2.5); u.ret(b, 1.5, Cor(BR, 0.16)); u.ret(r(b.x, b.y, (b.w * (f.pos() / f.dur) as f32).max(3.0), 3.0), 1.5, Cor(BR, 0.85)); }
        }
        None => { u.ret(g, 8.0, Cor(BR, 0.1)); u.ico_c(g.x + 16.0, g.y + 16.0, 18.0, ic::L_NOTA, Cor(BR, 0.5)); u.txt(r(g.x, m.y + 47.0, m.w - 22.0, 30.0), "Sem música", 12.5, 600, Cor(BR, 0.6), Al::E); }
    }
    let toca = t.mu.as_ref().is_some_and(|m| m.0.est == Est::Toca);
    for ((n, b), i) in toques().into_iter().zip([ic::VOLTA, if toca { ic::PAUSE } else { ic::PLAY }, ic::AVANCA]) {
        let (x, y) = (b.x + b.w / 2.0, b.y + b.h / 2.0);
        if t.ap == Some(n) { u.escala(x, y, t.k); }
        if b.tem(mo) && t.mu.is_some() { u.bola(x, y, 16.0, Cor(BR, 0.13)); }
        u.ico_c(x, y, if n == "tocar" { 20.0 } else { 17.0 }, i, Cor(BR, if t.mu.is_some() { 0.95 } else { 0.3 }));
        u.escala(0.0, 0.0, 1.0);
    }
    // nao perturbe
    let p = quieto();
    if t.ap == Some("perturbe") { u.escala(p.x + p.w / 2.0, p.y + p.h / 2.0, t.k); }
    u.ret(p, p.h / 2.0, vidro(p.tem(mo)));
    u.bola(p.x + 28.0, p.y + 28.0, 18.0, if t.quieto { Cor(ac, 1.0) } else { Cor(BR, 0.14) });
    u.ico_c(p.x + 28.0, p.y + 28.0, 20.0, ic::L_LUA, if t.quieto { Cor(sobre, 1.0) } else { Cor(BR, 0.95) });
    u.txt(r(p.x + 52.0, p.y + 12.0, 70.0, 17.0), "Silêncio", 12.0, 700, Cor(BR, 0.96), Al::E);
    u.txt(r(p.x + 52.0, p.y + 28.0, 70.0, 15.0), if t.quieto { "Ligado" } else { "Desligado" }, 10.5, 500, Cor(BR, 0.6), Al::E);
    u.escala(0.0, 0.0, 1.0);
    // volume na vertical
    let (v, q) = (mon::VOL.load(Relaxed), volume());
    u.ret(q, 20.0, vidro(q.tem(mo)));
    let a = q.h * v as f32 / 100.0;
    if a > 0.5 { u.recortar(r(q.x, q.y + q.h - a, q.w, a)); u.ret(q, 20.0, Cor(ac, 1.0)); u.soltar(); }
    u.ico_c(q.x + q.w / 2.0, q.y + q.h - 25.0, 23.0, if v == 0 { ic::L_SOM_M } else if v < 40 { ic::L_SOM_B } else { ic::L_SOM }, if a > 28.0 { Cor(sobre, 1.0) } else { Cor(BR, 0.95) });
    if q.tem(mo) || t.ap == Some("vol") { u.txt(r(q.x, q.y + 8.0, q.w, 18.0), &v.to_string(), 12.0, 700, if a > q.h - 14.0 { Cor(sobre, 1.0) } else { Cor(BR, 0.95) }, Al::C); }
    // botoes
    let b = BRILHO.load(Relaxed);
    for (n, c, l, i) in BOTS {
        let q = c1(c, l, 1, 1);
        let (x, y) = (q.x + L / 2.0, q.y + L / 2.0);
        let on = match n { "rede" => REDE.load(Relaxed), "bt" => BT.load(Relaxed) == 1, "aviao" => AVIAO.load(Relaxed) == 1, _ => false };
        if t.ap == Some(n) { u.escala(x, y, t.k); }
        u.bola(x, y, L / 2.0, if on { Cor(ac, if q.tem(mo) { 0.88 } else { 1.0 }) } else { vidro(q.tem(mo)) });
        if n == "brilho" && b >= 0 { u.anel(x, y, L / 2.0 - 3.0, 3.0, b as f32 / 100.0, Cor(ac, 1.0)); }
        u.ico_c(x, y, 24.0, i, if on { Cor(sobre, 1.0) } else { Cor(BR, 0.95) });
        u.escala(0.0, 0.0, 1.0);
    }
    // o nome do botao, embaixo do mouse
    if let Some(n) = sob(mo).filter(|n| !["perturbe", "vol"].contains(n)) {
        let s = if n == "brilho" && b >= 0 { format!("Brilho {b}%. Role para ajustar") } else { dica(n).to_string() };
        let l = u.larg(&s, 11.0, 600) + 20.0;
        let q = r((mo.0 - l / 2.0).clamp(12.0, w - 12.0 - l), if mo.1 > h - 60.0 { mo.1 - 42.0 } else { mo.1 + 22.0 }, l, 24.0);
        u.ret(q, 8.0, Cor(0x0b0b0d, 0.92)); u.borda(q, 8.0, Cor(0xffffff, 0.14), 1.0); u.txt(q, &s, 11.0, 600, Cor(0xfffffe, 0.96), Al::C);
    }
    u.mao = sob(mo).is_some();
}
