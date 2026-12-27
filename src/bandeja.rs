//! Os programas que ficam abertos perto do relogio (a setinha do Windows), desenhados na nossa barra.
//! Eles avisam a janela "Shell_TrayWnd" do Windows; aqui ha uma com o mesmo nome, que anota tudo e repassa para a de verdade.
use crate::casca::*;
use crate::{ui::*, win::{self, Foto}};
use std::sync::{atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed}, Mutex};
use std::time::Instant;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::{DataExchange::COPYDATASTRUCT, LibraryLoader::GetModuleHandleW};
use windows::Win32::UI::{Input::KeyboardAndMouse::GetDoubleClickTime, WindowsAndMessaging::*};

/// O titulo da nossa, para o resto do app nunca confundir com a do Windows.
pub const NOME: PCWSTR = w!("GustavoBandeja");
#[derive(Clone)] pub struct Icone { pub h: isize, uid: u32, guid: [u8; 16], msg: u32, ver: u32, pub dica: String, pub exe: String, pub foto: Option<Foto>, oculto: bool, vez: u32 }
static L: Mutex<Vec<Icone>> = Mutex::new(vec![]);
static EU: AtomicIsize = AtomicIsize::new(0);
static ON: AtomicBool = AtomicBool::new(false);
static LUGAR: Mutex<(i32, i32)> = Mutex::new((0, 0)); // onde esta o icone clicado, para quem pergunta

/// So os que a pessoa veria no Windows; rede, som e bateria ja tem lugar na barra.
pub fn lista() -> Vec<Icone> { L.lock().unwrap().iter().filter(|i| !i.oculto && i.foto.is_some() && !do_sistema(&i.guid)).cloned().collect() }
fn do_sistema(g: &[u8; 16]) -> bool { u32::from_le_bytes([g[0], g[1], g[2], g[3]]) & 0xffff_fff0 == 0x7820_ae70 && g[4..8] == [0xe3, 0x23, 0x29, 0x42] }

fn n4(b: &[u8], i: usize) -> u32 { b.get(i..i + 4).map_or(0, |x| u32::from_le_bytes(x.try_into().unwrap())) }
fn txt(b: &[u8], i: usize, n: usize) -> String { let v: Vec<u16> = b.get(i..i + n * 2).unwrap_or(&[]).chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect(); String::from_utf16_lossy(&v) }
/// Um aviso de programa: cabecalho de 8 bytes e a ficha do icone, sempre no formato de 32 bits.
fn aviso(b: &[u8]) -> bool {
    if b.len() < 8 + 280 || n4(b, 0) != 0x3475_3423 { return false; }
    let (op, d) = (n4(b, 4), &b[8..]);
    let (h, uid, fl) = (n4(d, 4) as i32 as isize, n4(d, 8), n4(d, 12));
    let guid: [u8; 16] = if fl & 0x20 != 0 { d.get(936..952).and_then(|x| x.try_into().ok()).unwrap_or([0; 16]) } else { [0; 16] };
    let mut l = L.lock().unwrap();
    let k = l.iter().position(|i| if guid != [0; 16] { i.guid == guid } else { i.h == h && i.uid == uid });
    match op {
        0 | 1 => {
            let k = match k { Some(k) => k, None if op == 0 => { static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0); l.push(Icone { h, uid, guid, msg: 0, ver: 0, dica: String::new(), exe: win::exe(HWND(h as *mut _)), foto: None, oculto: false, vez: N.fetch_add(1, Relaxed) }); l.len() - 1 } None => return false };
            let i = &mut l[k];
            if h != 0 { i.h = h; }
            i.uid = uid;
            if fl & 1 != 0 { i.msg = n4(d, 16); }
            if fl & 2 != 0 { let f = unsafe { let c = CopyIcon(HICON(n4(d, 20) as i32 as isize as *mut _)); c.ok().and_then(|c| { let f = win::de_icone(c); let _ = DestroyIcon(c); f }) }; if f.is_some() { i.foto = f; } else if i.foto.is_none() { i.foto = win::icone(&i.exe, 32); } }
            if fl & 4 != 0 { i.dica = txt(d, 24, 128); }
            if fl & 8 != 0 && n4(d, 284) & 1 != 0 { i.oculto = n4(d, 280) & 1 != 0; }
        }
        2 => { let Some(k) = k else { return false }; l.remove(k); }
        4 => { let Some(k) = k else { return false }; l[k].ver = n4(d, 800); }
        _ => return false,
    }
    drop(l);
    avisar(Ev::Bandeja);
    true
}
/// A barra de tarefas de verdade.
pub fn real() -> Option<HWND> { unsafe { let mut a = None; loop { let h = FindWindowExW(None, a, w!("Shell_TrayWnd"), None).ok().filter(|h| !h.is_invalid())?; if win::titulo(h) != "GustavoBandeja" { return Some(h); } a = Some(h); } } }
/// Entrega ao Windows, em ordem e noutra linha, o que ja respondemos.
fn repassar(wp: WPARAM, b: &[u8]) {
    static FILA: Mutex<Option<std::sync::mpsc::Sender<(usize, Vec<u8>)>>> = Mutex::new(None);
    let mut f = FILA.lock().unwrap();
    let t = f.get_or_insert_with(|| {
        let (t, r) = std::sync::mpsc::channel::<(usize, Vec<u8>)>();
        std::thread::spawn(move || for (w, b) in r { unsafe {
            let c = COPYDATASTRUCT { dwData: 1, cbData: b.len() as u32, lpData: b.as_ptr() as *mut _ };
            if let Some(d) = real() { SendMessageTimeoutW(d, WM_COPYDATA, WPARAM(w), LPARAM(&c as *const _ as isize), SMTO_ABORTIFHUNG, 1500, None); }
        } });
        t
    });
    let _ = t.send((wp.0, b.to_vec()));
}
extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        // quem manda a mensagem fica parado ate a resposta: nunca mais que um instante, mesmo com o Explorador ocupado
        let passa = || { let mut r = 0; if let Some(d) = real() { SendMessageTimeoutW(d, m, wp, lp, SMTO_ABORTIFHUNG, 400, Some(&mut r)); } LRESULT(r as isize) };
        match m {
            WM_COPYDATA => {
                let c = &*(lp.0 as *const COPYDATASTRUCT);
                let b = if c.lpData.is_null() { &[][..] } else { std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize) };
                match c.dwData {
                    1 => { let meu = aviso(b); if meu { repassar(wp, b); LRESULT(1) } else { passa() } } // o icone ja esta anotado: o programa segue, o Windows recebe depois
                    3 if ON.load(Relaxed) => { let (x, y) = *LUGAR.lock().unwrap(); let p = |a: i32, b: i32| LRESULT(((b as u32 & 0xffff) << 16 | a as u32 & 0xffff) as isize); if n4(b, 4) == 2 { p(24, 24) } else { p(x, y) } } // onde abrir o menu
                    _ => passa(),
                }
            }
            WM_TIMER => {
                if FindWindowW(w!("Shell_TrayWnd"), None).is_ok_and(|x| x != h) { let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } // os avisos vao para a primeira da pilha
                let mut l = L.lock().unwrap();
                let n = l.len();
                l.retain(|i| IsWindow(Some(HWND(i.h as *mut _))).as_bool()); // o programa caiu sem tirar o icone
                if l.len() != n { drop(l); avisar(Ev::Bandeja); }
                LRESULT(0)
            }
            WM_ACTIVATEAPP | WM_COMMAND => passa(),
            _ if m >= WM_USER => passa(),
            _ => DefWindowProcW(h, m, wp, lp),
        }
    }
}
pub fn ligar(on: bool) {
    if !on { ON.store(false, Relaxed); let h = EU.swap(0, Relaxed); if h != 0 { unsafe { let _ = PostMessageW(Some(HWND(h as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0)); } } L.lock().unwrap().clear(); return; }
    if ON.swap(true, Relaxed) { return; }
    std::thread::spawn(|| unsafe {
        let i = GetModuleHandleW(None).unwrap();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: i.into(), lpszClassName: w!("Shell_TrayWnd"), ..Default::default() });
        let Ok(h) = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("Shell_TrayWnd"), NOME, WS_POPUP, 0, 0, 0, 0, None, None, Some(i.into()), None) else { log("bandeja: o Windows nao deixou"); ON.store(false, Relaxed); return };
        let _ = ChangeWindowMessageFilterEx(h, WM_COPYDATA, MSGFLT_ALLOW, None);
        EU.store(h.0 as isize, Relaxed);
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        SetTimer(Some(h), 1, 250, None);
        // pede para todos os programas se apresentarem de novo
        let _ = SendNotifyMessageW(HWND_BROADCAST, RegisterWindowMessageW(w!("TaskbarCreated")), WPARAM(0), LPARAM(0));
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { if m.message == WM_CLOSE && m.hwnd == h { let _ = DestroyWindow(h); break; } DispatchMessageW(&m); }
    });
}
/// Repassa o clique do jeito que o programa espera.
fn clicar(i: &Icone, b: Bt, duplo: bool) {
    unsafe {
        let h = HWND(i.h as *mut _);
        let _ = AllowSetForegroundWindow(win::pid(h));
        let (x, y) = cursor();
        *LUGAR.lock().unwrap() = (x - 12, y - 12);
        let vai = |m: u32| { let (a, b) = if i.ver >= 4 { (((y as u32 & 0xffff) << 16 | x as u32 & 0xffff) as usize, (i.uid << 16 | m & 0xffff) as isize) } else { (i.uid as usize, m as isize) }; let _ = SendNotifyMessageW(h, i.msg, WPARAM(a), LPARAM(b)); };
        vai(WM_MOUSEMOVE);
        match b {
            Bt::D => { vai(WM_RBUTTONDOWN); vai(WM_RBUTTONUP); if i.ver >= 3 { vai(WM_CONTEXTMENU); } }
            Bt::M => { vai(WM_MBUTTONDOWN); vai(WM_MBUTTONUP); }
            Bt::E => { vai(if duplo { WM_LBUTTONDBLCLK } else { WM_LBUTTONDOWN }); vai(WM_LBUTTONUP); if i.ver >= 3 && !duplo { vai(WM_USER); } }
        }
    }
}

// painel que desce da setinha ----------------------------------------------------
const C: f32 = 42.0;
fn colunas(n: usize) -> usize { (n as f32).sqrt().ceil().clamp(3.0, 6.0) as usize }
pub fn tamanho(n: usize) -> (f32, f32) { if n == 0 { return (236.0, 78.0); } let k = colunas(n); (k as f32 * C + 32.0, n.div_ceil(k) as f32 * C + 32.0 + 22.0) }
fn cel(k: usize, n: usize) -> R { let c = colunas(n); r(16.0 + (k % c) as f32 * C, 16.0 + (k / c) as f32 * C, C, C) }
pub fn sob(l: &[Icone], p: (f32, f32)) -> Option<usize> { (0..l.len()).find(|k| cel(*k, l.len()).tem(p)) }
pub fn desenhar(u: &mut Ui, l: &[Icone], ap: Option<usize>, w: f32, h: f32) {
    if l.is_empty() { u.txt(r(16.0, 0.0, w - 32.0, h), "Nenhum app em segundo plano", 12.0, 500, Cor(BR, 0.55), Al::C); return; }
    let s = sob(l, u.mouse);
    for (k, i) in l.iter().enumerate() {
        let q = cel(k, l.len()).dentro(3.0);
        if s == Some(k) { u.ret(q, 9.0, Cor(BR, if ap == Some(k) { 0.2 } else { 0.12 })); }
        if let Some(f) = &i.foto { if let Some(b) = u.de_pontos(&f.px, f.w, f.h) { let t = if ap == Some(k) { 18.0 } else { 20.0 }; u.bmp2(&b, r(q.x + (q.w - t) / 2.0, q.y + (q.h - t) / 2.0, t, t), None, 1.0); } }
    }
    let t = match s { Some(k) => { let t = l[k].dica.lines().next().unwrap_or("").trim().to_string(); if t.is_empty() { win::nome_app(&l[k].exe) } else { t } } None => format!("{} em segundo plano", l.len()) };
    u.txt(r(16.0, h - 36.0, w - 32.0, 20.0), &t, 11.5, 500, Cor(BR, if s.is_some() { 0.85 } else { 0.45 }), Al::C);
    u.mao = s.is_some();
}
/// Clicou num icone. Devolve se o painel deve fechar.
pub fn toque(l: &[Icone], k: usize, b: Bt) -> bool {
    static ULT: Mutex<Option<(u32, Instant)>> = Mutex::new(None);
    let mut u = ULT.lock().unwrap();
    let duplo = b == Bt::E && u.is_some_and(|(v, t)| v == l[k].vez && t.elapsed().as_millis() < unsafe { GetDoubleClickTime() } as u128);
    *u = if duplo { None } else { Some((l[k].vez, Instant::now())) };
    clicar(&l[k], b, duplo);
    b == Bt::D || duplo
}
#[cfg(test)]
mod prova {
    use super::*;
    #[test] fn le() {
        let mut b = vec![0u8; 8 + 956];
        let mut p = |i: usize, v: u32| b[i..i + 4].copy_from_slice(&v.to_le_bytes());
        p(0, 0x34753423); p(4, 0); p(8 + 4, 77); p(8 + 8, 5); p(8 + 12, 1 | 4); p(8 + 16, 0x8001);
        for (k, c) in "Discord".encode_utf16().enumerate() { b[8 + 24 + k * 2..8 + 26 + k * 2].copy_from_slice(&c.to_le_bytes()); }
        assert!(aviso(&b));
        { let l = L.lock().unwrap(); assert_eq!((l[0].h, l[0].uid, l[0].msg, l[0].dica.as_str()), (77, 5, 0x8001, "Discord")); }
        b[4] = 2; assert!(aviso(&b)); assert!(L.lock().unwrap().is_empty());
        assert!(!aviso(&b[..50]));
        let mut g = [0u8; 16]; g[..8].copy_from_slice(&[0x73, 0xae, 0x20, 0x78, 0xe3, 0x23, 0x29, 0x42]); assert!(do_sistema(&g)); assert!(!do_sistema(&[0; 16]));
    }
}
