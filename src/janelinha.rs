//! A janela pequena: instala o programa (quando o arquivo se chama Setup) e pergunta das atualizacoes.
use crate::{atualiza::{self, Nova}, instala, ui::*, ic};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Dwm::*, Gdi::*};
use windows::Win32::System::{Com::*, LibraryLoader::GetModuleHandleW, Threading::CreateMutexW};
use windows::Win32::UI::{Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*};

#[derive(Clone)] enum Fase { Pronta, Andando(String, f32), Fim, Erro(String) }
struct Jan { ui: Ui, nova: Option<Nova>, tinha: bool, op: [bool; 4], fase: Arc<Mutex<Fase>>, ult: Instant, seguindo: bool }
static mut J: Option<Jan> = None;
#[allow(static_mut_refs)] fn j() -> Option<&'static mut Jan> { unsafe { J.as_mut() } }
const L: f32 = 460.0;
const OPS: [(&str, &str); 4] = [("Barra, dock e Dynamic Island", "Ficam no lugar da barra de tarefas"), ("Tema escuro no Windows", "Com transparência"), ("Abrir junto com o Windows", ""), ("Atalho na área de trabalho", "")];

pub fn instalar() { abrir(None); }
pub fn atualizar() { if let Ok(Some(n)) = atualiza::ver() { abrir(Some(n)); } }
fn abrir(nova: Option<Nova>) {
    unsafe {
        let _m = CreateMutexW(None, false, if nova.is_some() { w!("GustavoCustomizer_atualiza") } else { w!("GustavoCustomizer_instala") });
        if GetLastError() == ERROR_ALREADY_EXISTS { return; }
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let inst = GetModuleHandleW(None).unwrap();
        RegisterClassW(&WNDCLASSW { style: CS_DROPSHADOW, lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: w!("GustavoCustomizerPeq"), hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), hIcon: LoadIconW(Some(inst.into()), windows::core::PCWSTR(1 as *const u16)).unwrap_or_default(), ..Default::default() });
        let e = GetDpiForSystem() as f32 / 96.0;
        let mut q = RECT::default();
        let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut q as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        let tinha = nova.is_none() && instala::tem();
        let alt = if let Some(n) = &nova { 236.0 + 22.0 * n.novidades.len() as f32 } else if tinha { 300.0 } else { 520.0 };
        let (l, a) = ((L * e) as i32, (alt * e) as i32);
        // o aviso de versao nova fica no canto e nao tira o foco de ninguem
        let (x, y, ex) = if nova.is_some() { (q.right - l - (18.0 * e) as i32, q.bottom - a - (90.0 * e) as i32, WS_EX_TOPMOST | WS_EX_TOOLWINDOW) } else { ((q.left + q.right - l) / 2, (q.top + q.bottom - a) / 2, WS_EX_APPWINDOW) };
        let Ok(h) = CreateWindowExW(ex, w!("GustavoCustomizerPeq"), w!("Gustavo Customizer"), WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX, x, y, l, a, None, None, Some(inst.into()), None) else { return };
        let redondo = 2i32; let _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &redondo as *const _ as *const _, 4);
        let Ok(ui) = Ui::novo() else { return };
        let leve = nova.is_some();
        J = Some(Jan { ui, nova, tinha, op: [true, true, true, true], fase: Arc::new(Mutex::new(Fase::Pronta)), ult: Instant::now(), seguindo: false });
        let _ = ShowWindow(h, if leve { SW_SHOWNOACTIVATE } else { SW_SHOW });
        if !leve { let _ = SetForegroundWindow(h); }
        SetTimer(Some(h), 1, 60, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
    }
}
impl Jan {
    fn comecar(&mut self) {
        let (f, op, nova, tinha) = (self.fase.clone(), self.op, self.nova.clone(), self.tinha);
        *f.lock().unwrap() = Fase::Andando(if nova.is_some() { "Baixando" } else { "Instalando" }.into(), 0.0);
        std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
            let diz = |t: &str, v: f32| *f.lock().unwrap() = Fase::Andando(t.into(), v);
            let r = match &nova { Some(n) => atualiza::baixar(n, &|a, t| diz(&format!("Baixando {}%", if t > 0 { a * 100 / t } else { 0 }), if t > 0 { a as f32 / t as f32 } else { 0.0 })), None => instala::instalar(op, tinha, &diz) };
            *f.lock().unwrap() = match r { Ok(()) => Fase::Fim, Err(e) => Fase::Erro(e) };
        });
        self.ui.animando = true;
    }
    fn desenhar(&mut self, w: f32, h: f32, jan: HWND) {
        let fase = self.fase.lock().unwrap().clone();
        let u = &mut self.ui;
        let ac = acento();
        let fechar = || unsafe { let _ = PostMessageW(Some(jan), WM_CLOSE, WPARAM(0), LPARAM(0)); };
        u.fixo = true;
        u.degrade(r(0.0, 0.0, w, 190.0), 0.0, Cor(mistura(FUNDO, ac, 0.16), 1.0), Cor(FUNDO, 1.0), true);
        u.fixo = false;
        u.borda(r(0.0, 0.0, w, h), 0.0, Cor(BR, 0.09), 1.0);
        let ocupada = matches!(fase, Fase::Andando(..));
        let x = r(w - 40.0, 10.0, 30.0, 30.0);
        if !ocupada { let (s, c) = u.area(x); if s { u.ret(x, 8.0, Cor(BR, 0.09)); } let (a, b) = (x.x + 10.5, x.y + 10.5); u.risco((a, b), (a + 9.0, b + 9.0), Cor(BR, 0.7), 1.3); u.risco((a + 9.0, b), (a, b + 9.0), Cor(BR, 0.7), 1.3); if c { fechar(); } }
        let logo = |u: &mut Ui, x: f32, y: f32, t: f32| { u.degrade(r(x, y, t, t), t * 0.28, Cor(mistura(ac, 0xffffff, 0.25), 1.0), Cor(mistura(ac, 1, 0.2), 1.0), false); u.ico(x + t / 2.0, y + t / 2.0, t * 0.56, ic::SPARKLE, Cor(0xfffffe, 1.0)); };
        let m = 26.0;
        if let Some(n) = self.nova.clone() {
            logo(u, m, 26.0, 44.0);
            u.txt(r(m + 58.0, 25.0, w - 150.0, 24.0), &if matches!(fase, Fase::Fim) { "Atualizado".to_string() } else { format!("Versão {} disponível", atualiza::curta(&n.versao)) }, 17.0, 700, Cor(BR, 1.0), Al::E);
            u.txt(r(m + 58.0, 49.0, w - 100.0, 20.0), &if matches!(fase, Fase::Fim) { "A barra reabre sozinha em alguns segundos".to_string() } else { format!("Você está na {}", atualiza::curta(atualiza::ATUAL)) }, 12.5, 400, Cor(BR, 0.55), Al::E);
            for (k, t) in n.novidades.iter().enumerate() { let y = 92.0 + 22.0 * k as f32; u.bola(m + 5.0, y + 10.0, 2.0, Cor(ac, 1.0)); u.txt(r(m + 16.0, y, w - 2.0 * m - 16.0, 20.0), t, 12.5, 400, Cor(BR, 0.8), Al::E); }
        } else {
            logo(u, w / 2.0 - 32.0, 40.0, 64.0);
            u.txt(r(0.0, 116.0, w, 30.0), if matches!(fase, Fase::Fim) { "Tudo pronto" } else { "Gustavo Customizer" }, 22.0, 700, Cor(BR, 1.0), Al::C);
            u.txt(r(m, 146.0, w - 2.0 * m, 20.0), &if matches!(fase, Fase::Fim) { "A barra e o dock aparecem em alguns segundos".to_string() } else if self.tinha { format!("Já está instalado. Trocar pela versão {}, sem mexer nos ajustes", atualiza::curta(atualiza::ATUAL)) } else { "O Windows com cara de Mac: barra, dock e papel animado".to_string() }, 13.0, 400, Cor(BR, 0.6), Al::C);
            if !self.tinha && matches!(fase, Fase::Fim) {
                const D: [(&str, &str); 4] = [("Ctrl + Alt + V", "Abre as configurações"), ("Ctrl + Alt + W", "Troca o papel de parede"), ("Print Screen", "Print de uma área"), ("Ctrl + Alt + G", "Grava a tela")];
                let c = r(m, 184.0, w - 2.0 * m, 220.0);
                u.ret(c, 14.0, Cor(CARTAO, 1.0));
                for (k, (t, d)) in D.iter().enumerate() {
                    let y = c.y + 55.0 * k as f32;
                    if k > 0 { u.risco((c.x + 16.0, y), (c.x + c.w, y), Cor(BR, 0.06), 1.0); }
                    u.txt(r(c.x + 16.0, y, 220.0, 55.0), d, 13.5, 500, Cor(BR, 0.95), Al::E);
                    let l = u.larg(t, 12.0, 600) + 20.0;
                    let q = r(c.x + c.w - 16.0 - l, y + 15.0, l, 25.0);
                    u.ret(q, 7.0, Cor(BR, 0.1)); u.txt(q, t, 12.0, 600, Cor(BR, 0.85), Al::C);
                }
            }
            if !self.tinha && !matches!(fase, Fase::Fim) {
                let c = r(m, 184.0, w - 2.0 * m, 220.0);
                u.ret(c, 14.0, Cor(CARTAO, 1.0));
                for (k, (t, d)) in OPS.iter().enumerate() {
                    let y = c.y + 55.0 * k as f32;
                    if k > 0 { u.risco((c.x + 16.0, y), (c.x + c.w, y), Cor(BR, 0.06), 1.0); }
                    if d.is_empty() { u.txt(r(c.x + 16.0, y, 300.0, 55.0), t, 13.5, 500, Cor(BR, 0.95), Al::E); } else { u.txt(r(c.x + 16.0, y + 9.0, 320.0, 20.0), t, 13.5, 500, Cor(BR, 0.95), Al::E); u.txt(r(c.x + 16.0, y + 28.0, 320.0, 18.0), d, 11.5, 400, Cor(BR, 0.5), Al::E); }
                    if u.chave(id("op") ^ k as u64, c.x + c.w - 58.0, y + 15.0, self.op[k], !ocupada) { self.op[k] = !self.op[k]; }
                }
                u.txt(r(m, 412.0, w - 2.0 * m, 18.0), "Dá para mudar tudo depois. Remover devolve o Windows como estava.", 11.5, 400, Cor(BR, 0.45), Al::C);
            }
        }
        let y = h - 62.0;
        let b = |x: f32, l: f32| r(x, y, l, 38.0);
        let nova = self.nova.clone();
        let mut ir = false;
        match &fase {
            Fase::Andando(t, v) => {
                u.txt(r(m, y - 6.0, w - 2.0 * m, 18.0), t, 12.5, 500, Cor(BR, 0.75), Al::C);
                let v = u.mola(id("anda"), *v, 90.0, 19.0).clamp(0.0, 1.0);
                u.ret(r(m, y + 20.0, w - 2.0 * m, 5.0), 2.5, Cor(BR, 0.12)); if v > 0.02 { u.ret(r(m, y + 20.0, (w - 2.0 * m) * v, 5.0), 2.5, Cor(ac, 1.0)); }
            }
            Fase::Fim => if u.botao(b(m, w - 2.0 * m), if nova.is_some() { "Fechar" } else { "Abrir o Gustavo Customizer" }, 1, true) { if nova.is_none() { instala::abrir_instalado(&[]); } fechar(); },
            f => {
                if let Fase::Erro(e) = f { u.txt(r(m, y - 28.0, w - 2.0 * m, 20.0), &format!("Não deu: {e}"), 12.0, 500, Cor(AMARELO, 1.0), Al::C); }
                let de = matches!(f, Fase::Erro(_));
                if let Some(n) = &nova {
                    if u.botao(b(m, 160.0), if de { "Tentar de novo" } else { "Atualizar agora" }, 1, true) { ir = true; }
                    if u.botao(b(m + 170.0, 90.0), "Depois", 0, true) { atualiza::depois(&n.versao, false); fechar(); }
                    if u.botao(b(m + 270.0, w - 2.0 * m - 270.0), "Pular esta", 0, true) { atualiza::depois(&n.versao, true); fechar(); }
                } else if u.botao(b(m, w - 2.0 * m), if de { "Tentar de novo" } else if self.tinha { "Atualizar" } else { "Instalar" }, 1, true) { ir = true; }
            }
        }
        if ir { self.comecar(); }
        if ocupada { self.ui.animando = true; }
    }
}
extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let e = GetDpiForWindow(h).max(96) as f32 / 96.0;
        let pt = ((lp.0 & 0xffff) as i16 as f32 / e, (lp.0 >> 16 & 0xffff) as i16 as f32 / e);
        let sujo = || { let _ = InvalidateRect(Some(h), None, false); };
        let Some(j) = j() else { return DefWindowProcW(h, m, wp, lp) };
        match m {
            WM_NCHITTEST => { let mut q = RECT::default(); let _ = GetWindowRect(h, &mut q); let (x, y) = ((lp.0 & 0xffff) as i16 as i32, (lp.0 >> 16 & 0xffff) as i16 as i32); LRESULT(if y < q.top + (44.0 * e) as i32 && x < q.right - (46.0 * e) as i32 { HTCAPTION } else { HTCLIENT } as isize) }
            WM_ERASEBKGND => LRESULT(1),
            WM_MOUSEMOVE => { j.ui.mouse = pt; if !j.seguindo { let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }; let _ = TrackMouseEvent(&mut t); j.seguindo = true; } sujo(); LRESULT(0) }
            WM_MOUSELEAVE => { j.seguindo = false; j.ui.mouse = (-1.0, -1.0); sujo(); LRESULT(0) }
            WM_LBUTTONDOWN => { j.ui.mouse = pt; j.ui.baixo = true; SetCapture(h); sujo(); LRESULT(0) }
            WM_LBUTTONUP => { j.ui.mouse = pt; if j.ui.baixo { j.ui.clique = true; } j.ui.baixo = false; let _ = ReleaseCapture(); sujo(); LRESULT(0) }
            WM_SETCURSOR if (lp.0 & 0xffff) as u32 == HTCLIENT => { SetCursor(LoadCursorW(None, if j.ui.mao { IDC_HAND } else { IDC_ARROW }).ok()); LRESULT(1) }
            WM_TIMER => { if matches!(&*j.fase.lock().unwrap(), Fase::Andando(..)) || j.ui.animando { sujo(); } LRESULT(0) }
            WM_CLOSE => { if !matches!(&*j.fase.lock().unwrap(), Fase::Andando(..)) { let _ = DestroyWindow(h); } LRESULT(0) }
            WM_PAINT => {
                let mut p = PAINTSTRUCT::default();
                BeginPaint(h, &mut p);
                let mut q = RECT::default();
                let _ = GetClientRect(h, &mut q);
                j.ui.dt = j.ult.elapsed().as_secs_f32(); if j.ui.dt > 0.1 { j.ui.dt = 0.016; }
                j.ult = Instant::now();
                if j.ui.comecar(h, q.right as u32, q.bottom as u32, e * 96.0).is_ok() { j.desenhar(q.right as f32 / e, q.bottom as f32 / e, h); j.ui.acabar(); }
                let _ = EndPaint(h, &p);
                if j.ui.animando { sujo(); }
                LRESULT(0)
            }
            WM_DESTROY => { PostQuitMessage(0); LRESULT(0) }
            _ => DefWindowProcW(h, m, wp, lp),
        }
    }
}
