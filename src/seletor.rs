//! Troca rapida de papel de parede: um leque no meio da tela, sem abrir o app.
use crate::clipe::Imagem;
use crate::papel::{self, Papel, Tipo};
use crate::{ic, ui::*};
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::{Com::*, LibraryLoader::GetModuleHandleW, Threading::CreateMutexW};
use windows::Win32::UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*};

struct Sel { ui: Ui, im: Imagem, l: Vec<Papel>, i: usize, pos: Vec<(usize, R)>, tela: RECT, saindo: Option<bool>, ult: std::time::Instant, msg: String, apaga: Option<usize>, bot: Vec<(u8, R)>, ativo: bool, abriu: std::time::Instant, troca: Option<std::thread::JoinHandle<()>> }
static mut S: Option<Sel> = None;
#[allow(static_mut_refs)]
fn s() -> Option<&'static mut Sel> { unsafe { S.as_mut() } }
const ALT: f32 = 430.0;

pub fn abrir() {
    unsafe {
        let _m = CreateMutexW(None, false, w!("VisualClean_seletor"));
        if GetLastError() == ERROR_ALREADY_EXISTS { // o mesmo atalho fecha
            if let Ok(h) = FindWindowW(w!("VisualCleanSeletor"), None) { let _ = PostMessageW(Some(h), WM_KEYDOWN, WPARAM(27), LPARAM(0)); }
            return;
        }
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let mut l = papel::acervo();
        l.insert(0, papel::papel_livre());
        let at = papel::atual();
        let i = l.iter().position(|p| p.arq.to_string_lossy() == at).unwrap_or(0);
        let inst = GetModuleHandleW(None).unwrap();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: w!("VisualCleanSeletor"), hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() });
        let mut c = POINT::default();
        let _ = GetCursorPos(&mut c);
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromPoint(c, MONITOR_DEFAULTTONEAREST), &mut mi);
        let t = mi.rcMonitor;
        let h = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW, w!("VisualCleanSeletor"), w!("Papel de parede"), WS_POPUP, t.left, t.top, 10, 10, None, None, Some(inst.into()), None).unwrap();
        let e = GetDpiForWindow(h).max(96) as f32 / 96.0;
        let Ok(mut ui) = Ui::novo() else { return };
        ui.lim = 560.0;
        ui.pular(id("centro"), i as f32);
        ui.pular(id("abre"), 0.0);
        let mut im = Imagem::nova();
        im.medir(t.right - t.left, (ALT * e) as i32);
        S = Some(Sel { ui, im, l, i, pos: vec![], tela: t, saindo: None, ult: std::time::Instant::now(), msg: String::new(), apaga: None, bot: vec![], ativo: false, abriu: std::time::Instant::now(), troca: None });
        s().unwrap().pintar(h);
        let _ = ShowWindow(h, SW_SHOW);
        let _ = SetForegroundWindow(h);
        crate::espera::mostrou("leque");
        SetTimer(Some(h), 1, 10, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { DispatchMessageW(&m); }
        if let Ok(m) = _m { let _ = CloseHandle(m); } // o atalho ja pode abrir de novo
        if let Some(t) = s().and_then(|s| s.troca.take()) { let _ = t.join(); } // ja sumiu da tela; so espera a troca terminar
    }
}

impl Sel {
    /// Delete duas vezes: tira da lista o papel do meio.
    fn tirar(&mut self) {
        let Some(p) = self.l.get(self.i).filter(|p| papel::apagavel(p).is_some()) else { return };
        self.ui.animando = true;
        if self.apaga != Some(self.i) { self.apaga = Some(self.i); self.msg = "De novo para confirmar. Vai para a Lixeira".into(); return; }
        self.apaga = None;
        match papel::tirar(p) { Ok(()) => { self.l.remove(self.i); self.i = self.i.min(self.l.len() - 1); self.msg = "Apagado".into(); } Err(e) => self.msg = format!("Não saiu: {e}") }
    }
    fn mover(&mut self, d: i32) { self.apaga = None; if !self.l.is_empty() { self.i = (self.i as i32 + d).clamp(0, self.l.len() as i32 - 1) as usize; self.msg.clear(); self.ui.animando = true; } }
    fn usar(&mut self) {
        let Some(p) = self.l.get(self.i) else { return };
        if self.saindo.is_some() { return; }
        // a troca (abrir a cena, converter imagem, avisar o Windows) corre numa linha separada, e o leque sai na hora
        let p = p.clone();
        self.troca = Some(std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } if let Err(e) = papel::aplicar(&p) { let _ = std::fs::write(crate::ajustes::dados().join("recado.txt"), format!("Não deu: {e}")); } }));
        self.saindo = Some(true);
        self.ui.animando = true;
    }
    fn pintar(&mut self, h: HWND) {
        let dt = self.ult.elapsed().as_secs_f32();
        self.ult = std::time::Instant::now();
        let u = &mut self.ui;
        u.dt = if dt > 0.1 { 0.016 } else { dt };
        u.carga = self.saindo.is_none() as _; // abre uma previa por quadro, para nunca travar
        let e = unsafe { GetDpiForWindow(h) }.max(96) as f32 / 96.0;
        let (w, a) = (self.im.w as f32 / e, self.im.h as f32 / e);
        if u.comecar_em(self.im.dc, self.im.w, self.im.h, e * 96.0).is_err() { return; }
        let ab = u.mola(id("abre"), self.saindo.is_none() as u8 as f32, if self.saindo.is_none() { 190.0 } else { 620.0 }, if self.saindo.is_none() { 25.0 } else { 48.0 }).clamp(0.0, 1.1);
        u.degrade(r(0.0, 0.0, w, (a / 2.0).floor()), 0.0, Cor(0, 0.0), Cor(0, 0.55 * ab.min(1.0)), true);
        u.degrade(r(0.0, (a / 2.0).floor(), w, a / 2.0 + 1.0), 0.0, Cor(0, 0.55 * ab.min(1.0)), Cor(0, 0.0), true);
        let c = u.mola(id("centro"), self.i as f32, 150.0, 22.0);
        self.pos.clear();
        // posicao de cada fatia: a do meio e a maior, as outras vao diminuindo
        let alt = |d: f32| (96.0 + 204.0 * (-d * d / 34.0).exp()) * (0.7 + 0.3 * ab);
        let larg = |d: f32| alt(d) * 0.36;
        const V: f32 = 7.0;
        let cy = a / 2.0 - 14.0;
        let base = c.floor();
        let f = c - base;
        let x0 = w / 2.0 - (larg(-f) / 2.0 + V / 2.0) * (1.0 - f) * 0.0 - f * (larg(-f) + larg(1.0 - f) + 2.0 * V) / 2.0;
        let mut ord: Vec<(usize, R, f32)> = vec![];
        let mut x = x0 + larg(-f) / 2.0 + V;
        for k in (base as usize + 1)..self.l.len() { let d = k as f32 - c; let l = larg(d); if x > w { break; } ord.push((k, r(x, cy - alt(d) / 2.0, l, alt(d)), d)); x += l + V; }
        let mut x = x0 + larg(-f) / 2.0;
        for k in (0..=(base.max(0.0) as usize).min(self.l.len().saturating_sub(1))).rev() { if self.l.is_empty() { break; } let d = k as f32 - c; let l = larg(d); if x < 0.0 { break; } ord.push((k, r(x - l, cy - alt(d) / 2.0, l, alt(d)), d)); x -= l + V; }
        ord.sort_by(|a, b| a.2.abs().total_cmp(&b.2.abs())); // as do meio carregam primeiro
        for (k, q, d) in ord {
            let p = &self.l[k];
            let so = q.tem(u.mouse);
            let v = u.mola(id("fatia") ^ (k as u64) << 8, (so || k == self.i) as u8 as f32, 300.0, 26.0).clamp(0.0, 1.0);
            let q2 = r(q.x - 1.5 * v, q.y - 5.0 * v, q.w + 3.0 * v, q.h + 10.0 * v);
            let op = (ab * (1.25 - d.abs() * 0.06)).clamp(0.0, 1.0);
            if !p.previa.as_os_str().is_empty() && u.foto(&p.previa.to_string_lossy(), q2, 5.0) { u.ret(q2, 5.0, Cor(0, (1.0 - op) + 0.28 * (1.0 - v) * op)); } else { u.ret(q2, 5.0, Cor(0x2a2b2f, 0.9 * op)); u.ico(q2.x + q2.w / 2.0, cy, 20.0, ic::IMAGEM, Cor(BR, 0.4 * op)); }
            if p.id == papel::LIVRE { u.ret(q2, 5.0, Cor(0, 0.35 * op)); u.ico(q2.x + q2.w / 2.0, cy, 24.0, ic::FECHAR, Cor(0xfffffe, 0.9 * op)); }
            if k == self.i { u.borda(q2.dentro(-1.0), 6.0, Cor(BR, 0.85 * op), 1.5); }
            if p.tipo != Tipo::Imagem && q2.w > 44.0 { u.bola(q2.x + q2.w - 14.0, q2.y + 14.0, 8.5, Cor(0, 0.55 * op)); u.ico(q2.x + q2.w - 13.5, q2.y + 14.0, 8.5, ic::PLAY, Cor(BR, 0.95 * op)); }
            self.pos.push((k, q));
        }
        let (t, s) = match self.l.get(self.i) {
            None => ("Nenhum papel de parede ainda".to_string(), "Adicione em Gustavo Customizer > Papel de parede".to_string()),
            Some(p) => (p.nome.clone(), if !self.msg.is_empty() { self.msg.clone() } else if p.id == papel::LIVRE { "Sem papel animado, só o fundo do Windows".into() } else { match p.tipo { Tipo::Cena => if p.arq.to_string_lossy() == papel::atual() { "Aperte O para personalizar".into() } else { "Cena animada".into() }, Tipo::Pagina => if p.arq.to_string_lossy() == papel::atual() { "Aperte O para personalizar".into() } else { "Página animada".into() }, _ if p.we => "Wallpaper Engine".into(), Tipo::Video => "Vídeo".into(), _ => "Imagem".to_string() } }),
        };
        u.txt(r(w / 2.0 - 320.0, a - 62.0, 640.0, 24.0), &t, 15.0, 600, Cor(BR, 0.97 * ab.min(1.0)), Al::C);
        u.txt(r(w / 2.0 - 320.0, a - 39.0, 640.0, 18.0), &s, 12.0, 500, Cor(if self.msg.is_empty() { BR } else { AMARELO }, 0.65 * ab.min(1.0)), Al::C);
        // atalhos: tirar o papel animado e apagar o que esta no meio
        self.bot.clear();
        let mut bx = w / 2.0 + 200.0;
        let da = self.l.get(self.i).is_some_and(|p| papel::apagavel(p).is_some());
        for (k, i, t, on) in [(1u8, ic::FECHAR, "Livre", true), (2, ic::TRASH, "Apagar", da)] {
            if !on { continue; }
            let q = r(bx, a - 58.0, u.larg(t, 12.0, 600) + 46.0, 32.0);
            let s = q.tem(u.mouse);
            u.ret(q, 16.0, Cor(if s && k == 2 { VERMELHO } else { BR }, if s && k == 2 { 0.95 } else if s { 0.28 } else { 0.15 } * ab.min(1.0)));
            u.ico(q.x + 18.0, q.y + 16.0, 13.0, i, Cor(0xfffffe, 0.95 * ab.min(1.0)));
            u.txt(r(q.x + 30.0, q.y, q.w - 30.0, 32.0), t, 12.0, 600, Cor(0xfffffe, 0.95 * ab.min(1.0)), Al::E);
            self.bot.push((k, q));
            bx += q.w + 8.0;
        }
        u.acabar();
        unsafe {
            let _ = GdiFlush();
            let y = self.tela.top + (self.tela.bottom - self.tela.top - self.im.h) / 2;
            let _ = UpdateLayeredWindow(h, None, Some(&POINT { x: self.tela.left, y }), Some(&SIZE { cx: self.im.w, cy: self.im.h }), Some(self.im.dc), Some(&POINT::default()), COLORREF(0), Some(&BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 1 }), ULW_ALPHA);
            if self.saindo.is_some() && ab < 0.03 { let _ = DestroyWindow(h); }
        }
    }
}

extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let Some(j) = s() else { return DefWindowProcW(h, m, wp, lp) };
        let e = GetDpiForWindow(h).max(96) as f32 / 96.0;
        let pt = ((lp.0 & 0xffff) as i16 as f32 / e, (lp.0 >> 16 & 0xffff) as i16 as f32 / e);
        match m {
            WM_TIMER => { if j.ui.animando || j.saindo.is_some() { j.pintar(h); } }
            WM_MOUSEMOVE => { j.ui.mouse = pt; j.ui.animando = true; }
            WM_MOUSEWHEEL => j.mover(if (wp.0 >> 16) as i16 > 0 { -1 } else { 1 }),
            WM_LBUTTONUP if j.bot.iter().any(|b| b.1.tem(pt)) => { if j.bot.iter().any(|b| b.1.tem(pt) && b.0 == 1) { j.i = 0; j.usar(); } else { j.tirar(); } }
            WM_LBUTTONUP => match j.pos.iter().find(|p| p.1.tem(pt)).map(|p| p.0) { Some(k) if k == j.i => j.usar(), Some(k) => { j.i = k; j.usar(); } None => { j.saindo = Some(false); j.ui.animando = true; } },
            WM_KEYDOWN => match VIRTUAL_KEY(wp.0 as u16) {
                VK_LEFT | VK_UP => j.mover(-1), VK_RIGHT | VK_DOWN => j.mover(1), VK_HOME => j.mover(-9999), VK_END => j.mover(9999), VK_PRIOR => j.mover(-6), VK_NEXT => j.mover(6),
                VK_RETURN | VK_SPACE => j.usar(), VK_DELETE => j.tirar(), VIRTUAL_KEY(0x4c) => { j.i = 0; j.usar(); } VIRTUAL_KEY(0x4f) => { crate::fundo::eu(&["--opcoes"]); j.saindo = Some(false); j.ui.animando = true; } VK_ESCAPE => { j.saindo = Some(false); j.ui.animando = true; } _ => {}
            },
            WM_ACTIVATE => { if wp.0 & 0xffff == 0 { if j.ativo && j.abriu.elapsed().as_millis() > 300 && j.saindo.is_none() { j.saindo = Some(false); j.ui.animando = true; } } else { j.ativo = true; } }
            WM_DESTROY => PostQuitMessage(0),
            _ => return DefWindowProcW(h, m, wp, lp),
        }
        LRESULT(0)
    }
}
