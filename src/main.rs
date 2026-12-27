#![windows_subsystem = "windows"]
mod acoes; mod atualiza; mod janelinha; mod oficina; mod alttab; mod ajustes; mod apps; mod barra; mod basicos; mod bandeja; mod camada; mod clipador; mod mp4;
mod visual; mod lente; mod onda; mod jeitos; mod cartoes; mod pacotes; mod vivo; mod mini; mod letras; mod anima; mod plugins; mod painel;
mod yt;
mod loja; mod reforco; mod espera; mod arrasta; mod limitador;
mod tocador; mod captura; mod casca; mod cena; mod aparelhos; mod avisos_db; mod busca;
mod clipe; mod dock; mod energia; mod fundo; mod gravador; mod hub; mod ic; mod ilha; mod instala; mod janelas; mod memoria; mod mesa; mod midia; mod musicas; mod monitores; mod msi; mod paginas; mod paineis; mod appinfo; mod central; mod pagina; mod palco; mod papel; mod particulas; mod pc; mod programas; mod quedas; mod raycast; mod reg; mod regras; mod script; mod seletor; mod shader; mod som; mod sons; mod tarefas; mod terminal; mod texto; mod tiles; mod topo; mod video; mod we; mod win; mod ui;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Instant;
use ui::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Dwm::*, Gdi::*};
use windows::Win32::System::{Com::*, LibraryLoader::GetModuleHandleW, Threading::CreateMutexW};
use windows::Win32::UI::{Controls::{MARGINS, WM_MOUSELEAVE}, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*};
use windows::core::w;

#[global_allocator] static MEM: quedas::Contado = quedas::Contado;
pub const NOME: &str = "Gustavo Customizer";
pub enum Msg { Pc(Box<pc::Pc>), Apps(Result<Vec<apps::App>, String>), Aviso(String, bool), Nova(atualiza::Nova), Temp(u64, u32), Removido(String, Result<(), String>), Fim, Papeis(Vec<papel::Papel>), Pacote(String), Baixando(String), Teclas, Dock, Acorda, Clipes(paginas::clipes_pg::CMsg), Vis(paginas::visuais_pg::VMsg), Est(paginas::estilo_pg::EMsg), Mus(paginas::musicas_pg::MMsg), Hub(paginas::papel_pg::HubMsg) }
#[derive(Clone)]
pub struct Correio { tx: Sender<Msg>, h: isize }
impl Correio {
    pub fn manda(&self, m: Msg) { let _ = self.tx.send(m); unsafe { let _ = PostMessageW(Some(HWND(self.h as *mut _)), WM_APP, WPARAM(0), LPARAM(0)); } }
    pub fn fundo(&self, f: impl FnOnce(&Correio) + Send + 'static) { let c = self.clone(); std::thread::spawn(move || f(&c)); }
}

pub struct Janela { pub ui: Ui, pub app: paginas::App, rx: Receiver<Msg>, ult: Instant, seguindo: bool }

static mut J: Option<Janela> = None;
#[allow(static_mut_refs)]
fn j() -> Option<&'static mut Janela> { unsafe { J.as_mut() } }

pub fn hwnd() -> HWND { unsafe { FindWindowW(w!("VisualCleanApp"), None).unwrap_or_default() } }

fn main() {
    let mut arg: Vec<String> = std::env::args().skip(1).collect();
    let pronta = arg.first().is_some_and(|a| a == "--espera"); // copia carregada antes, para o atalho abrir na hora
    if pronta { match espera::esperar() { Some(a) => arg = a, None => return } }
    // "--pagina barra": "--barra" sozinho ja e a barra em si
    let pagina = arg.first().is_some_and(|a| a == "--pagina") && arg.len() > 1;
    if pagina { let p = arg.remove(1); arg[0] = format!("--{p}"); }
    let arg = arg;
    if !pagina && arg.first().is_some_and(|a| a == "--teste") { return teste(&arg); }
    if !pagina && arg.first().is_some_and(|a| a == "--foto") && arg.len() >= 5 {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); let _ = windows::Win32::Media::MediaFoundation::MFStartup(windows::Win32::Media::MediaFoundation::MF_VERSION, 0); }
        let ts: Vec<f64> = arg[4].split(',').filter_map(|x| x.parse().ok()).collect();
        let (w, h) = (arg.get(5).and_then(|x| x.parse().ok()).unwrap_or(960), arg.get(6).and_then(|x| x.parse().ok()).unwrap_or(540));
        match cena::foto(std::path::Path::new(&arg[1]), Some(std::path::Path::new(&arg[2])), w, h, &ts) {
            Ok((v, e, t)) => { for (k, b) in v.iter().enumerate() { let mut o = w.to_le_bytes().to_vec(); o.extend(h.to_le_bytes()); o.extend(b); let _ = std::fs::write(format!("{}{k}.bgra", arg[3]), o); } let _ = std::fs::write(format!("{}.txt", arg[3]), format!("{t:.2}s\n{}", e.join("\n"))); }
            Err(e) => { let _ = std::fs::write(format!("{}.txt", arg[3]), format!("ERRO {e}")); }
        }
        return;
    }
    #[cfg(feature = "teste")] if !pagina && arg.first().is_some_and(|a| a == "--som-teste") { let t = som::agora(); let p = std::path::Path::new(&arg[1]); let v = som::do_video(p); eprintln!("som: {:?} quadros em {:.2} s", v.as_ref().map(|v| v.len()), som::agora() - t); if let (Some(v), Some(b)) = (v, arg.get(2).and_then(|p| std::fs::read(p).ok())) { let r = som::abrir(&b); for i in [500usize, 4000, 9000] { eprintln!("som: trecho em {} casa em {:?}", i as f32 / 100.0, som::casar(&v, &r[i..i + 500], 0.0, 1e6)); } } return; }
    #[cfg(feature = "teste")] if !pagina && arg.first().is_some_and(|a| a == "--loja-teste") { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } for a in loja::lista().iter().filter(|a| arg.contains(&a.nome)) { eprintln!("{} -> {:?} | {:?}", a.nome, loja::instalar(a, &|_, _| ()), loja::estado(a)); if arg.iter().any(|x| x == "tirar") { eprintln!("tirou {:?} {:?}", loja::tirar(a), loja::estado(a)); } } return; }
    #[cfg(feature = "teste")] if !pagina && arg.first().is_some_and(|a| a == "--importar") { let r = papel::do_link(&arg[1], &|_, _| {}).map(|p| match p { papel::Pedido::Pronto(p) => format!("{p:?} {:?}", papel::aplicar(&p)), _ => "steam".into() }); let _ = std::fs::write("Z:\\tmp\\imp.txt", format!("{r:?}")); return; }
    #[cfg(feature = "teste")] if !pagina && arg.first().is_some_and(|a| a == "--medir") { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); let _ = windows::Win32::Media::MediaFoundation::MFStartup(windows::Win32::Media::MediaFoundation::MF_VERSION, 0); } let r = cena::medir(std::path::Path::new(&arg[1]), Some(std::path::Path::new(&arg[2])), 1920, 1080, 24); let _ = std::fs::write(&arg[3], r.unwrap_or_else(|e| e)); std::process::exit(0); }
    if !pagina && arg.first().is_some_and(|a| a == "--apagar") { return instala::apagar(arg.get(1).and_then(|p| p.parse().ok()).unwrap_or(0)); }
    if !pagina && arg.first().is_some_and(|a| a == "--desinstalar") { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } return instala::remover(); }
    if arg.is_empty() && instala::sou_setup() { return janelinha::instalar(); }
    if !pagina && arg.first().is_some_and(|a| a == "--atualizar") { return janelinha::atualizar(); }
    if !pagina && arg.first().is_some_and(|a| a == "--oficina") { return oficina::processo(arg.get(1).map_or("", |s| s)); }
    if !pagina && arg.first().is_some_and(|a| a == "--vidro") { if let (Some(n), Some(p)) = (arg.get(1), arg.get(2).and_then(|p| p.parse().ok())) { vivo::ajudante(n, p); } return; }
    if !pagina && arg.first().is_some_and(|a| a == "--avisos") { return monitores::leitor(); }
    if !pronta { instala::preparar(pagina || !arg.iter().any(|a| a == "--barra" || a == "--vigia" || a == "--desfazer")); }
    if !pagina && arg.first().is_some_and(|a| a == "--desfazer") { std::process::exit(paginas::desfazer_tudo() as i32); }
    if !pagina && arg.first().is_some_and(|a| a == "--barra") { return casca::abrir(arg.iter().any(|a| a == "--esperar")); }
    if !pagina && arg.first().is_some_and(|a| a == "--vigia") { return casca::vigia(arg.get(1).and_then(|p| p.parse().ok()).unwrap_or(0)); }
    if !pagina && arg.first().is_some_and(|a| a == "--clipe") { return clipe::abrir(arg.get(1).cloned().unwrap_or_default(), arg.iter().any(|a| a == "papel")); }
    if !pagina && arg.first().is_some_and(|a| a == "--motor") { return papel::motor(); }
    if !pagina && arg.first().is_some_and(|a| a == "--fundo") { return fundo::abrir(); }
    if !pagina && arg.first().is_some_and(|a| a == "--acao") { return fundo::pedir(arg.get(1).map_or("", |s| s)); }
    if !pagina && arg.first().is_some_and(|a| a == "--painel") { return painel::abrir(); }
    if !pagina && arg.first().is_some_and(|a| a == "--clipe-aviso") { return painel::aviso(arg.get(1).map_or("", |s| s), arg.get(2).map_or("", |s| s), arg.get(3).map(|s| s.as_str())); }
    if !pagina && arg.first().is_some_and(|a| a == "--clipes") { return if arg.get(1).is_some_and(|a| a == "prova") { clipador::fazer_prova() } else { clipador::abrir() }; }
    if !pagina && arg.first().is_some_and(|a| a == "--print") { return captura::abrir(arg.get(1).map_or("area", |s| s)); }
    if !pagina && arg.first().is_some_and(|a| a == "--gravar") { return if arg.get(1).is_some_and(|a| a == "area") { if !gravador::parar_aberta() { captura::abrir("gravar"); } } else { gravador::tela() }; }
    if !pagina && arg.first().is_some_and(|a| a == "--sons") { sons::arrumar(); return; }
    if !pagina && arg.first().is_some_and(|a| a == "--seletor") { return seletor::abrir(); }
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let _m = CreateMutexW(None, false, w!("VisualClean_app"));
        let mut dupla = GetLastError() == ERROR_ALREADY_EXISTS;
        if dupla && arg.iter().any(|a| a == "--troca") { std::thread::sleep(std::time::Duration::from_millis(700)); dupla = false; } // reaberto como administrador
        if dupla {
            if let Ok(h) = FindWindowW(w!("VisualCleanApp"), None) { let _ = ShowWindow(h, SW_RESTORE); let _ = SetForegroundWindow(h); if let Some(p) = arg.first().filter(|a| a.starts_with("--") && *a != "--opcoes") { let _ = std::fs::write(ajustes::dados().join("ir_pagina"), &p[2..]); let _ = PostMessageW(Some(h), WM_APP, WPARAM(2), LPARAM(0)); } if arg.iter().any(|a| a == "--opcoes") { let _ = PostMessageW(Some(h), WM_APP, WPARAM(1), LPARAM(0)); } }
            return;
        }
        fundo::ligar();
        let inst = GetModuleHandleW(None).unwrap();
        let c = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: w!("VisualCleanApp"), hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), hIcon: LoadIconW(Some(inst.into()), windows::core::PCWSTR(1 as *const u16)).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&c);
        let e = GetDpiForSystem() as f32 / 96.0;
        let mut area = RECT::default();
        let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut area as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        let (l, a) = (((1080.0 * e) as i32).min(area.right - area.left), ((740.0 * e) as i32).min(area.bottom - area.top));
        let (x, y) = (area.left + (area.right - area.left - l) / 2, area.top + (area.bottom - area.top - a) / 2);
        let h = CreateWindowExW(WINDOW_EX_STYLE(0), w!("VisualCleanApp"), w!("Gustavo Customizer"), WS_OVERLAPPEDWINDOW, x, y, l, a, None, None, Some(inst.into()), None).unwrap();
        let (tx, rx) = channel();
        let cor = Correio { tx, h: h.0 as isize };
        let ui = match Ui::novo() { Ok(u) => u, Err(e) => { MessageBoxW(Some(h), &windows::core::HSTRING::from(format!("Não consegui iniciar o desenho da janela: {e}")), w!("Gustavo Customizer"), MB_ICONERROR); return; } };
        J = Some(Janela { ui, app: paginas::App::novo(cor.clone(), arg.first().map(|s| s.trim_start_matches("--").to_string())), rx, ult: Instant::now(), seguindo: false });
        if arg.iter().any(|a| a == "--opcoes") { let _ = PostMessageW(Some(h), WM_APP, WPARAM(1), LPARAM(0)); }
        let escuro = 1i32;
        let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &escuro as *const _ as *const _, 4);
        // arrastar arquivos para dentro da janela, mesmo com o app como administrador
        windows::Win32::UI::Shell::DragAcceptFiles(h, true);
        for m in [WM_DROPFILES, 0x0049, WM_COPYDATA] { let _ = ChangeWindowMessageFilterEx(h, m, MSGFLT_ALLOW, None); }
        let _ = DwmExtendFrameIntoClientArea(h, &MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 1, cyBottomHeight: 0 });
        let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER);
        cor.fundo(|c| c.manda(Msg::Pc(Box::new(pc::Pc::ler()))));
        SetTimer(Some(h), 1, 1000, None);
        let _ = ShowWindow(h, SW_SHOW);
        if pronta { let _ = SetForegroundWindow(h); }
        let _ = windows::Win32::Graphics::Gdi::UpdateWindow(h);
        espera::mostrou("ajustes");
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
    }
}

extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let e = GetDpiForWindow(h).max(96) as f32 / 96.0;
        let pt = |lp: LPARAM| ((lp.0 & 0xffff) as i16 as f32 / e, (lp.0 >> 16 & 0xffff) as i16 as f32 / e);
        let sujo = || { let _ = InvalidateRect(Some(h), None, false); };
        match m {
            WM_NCCALCSIZE if wp.0 != 0 => {
                if IsZoomed(h).as_bool() { // sem isto a janela maximizada passa da borda da tela
                    let p = &mut *(lp.0 as *mut NCCALCSIZE_PARAMS);
                    let b = GetSystemMetricsForDpi(SM_CXFRAME, (e * 96.0) as u32) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, (e * 96.0) as u32);
                    p.rgrc[0].left += b; p.rgrc[0].right -= b; p.rgrc[0].top += b; p.rgrc[0].bottom -= b;
                }
                return LRESULT(0);
            }
            WM_NCHITTEST => {
                let mut q = RECT::default();
                let _ = GetWindowRect(h, &mut q);
                let (x, y) = ((lp.0 & 0xffff) as i16 as i32, (lp.0 >> 16 & 0xffff) as i16 as i32);
                let b = (6.0 * e) as i32;
                let (l, d, c, f) = (x < q.left + b, x >= q.right - b, y < q.top + b, y >= q.bottom - b);
                if !IsZoomed(h).as_bool() {
                    let t = match (l, d, c, f) { (true, _, true, _) => HTTOPLEFT, (_, true, true, _) => HTTOPRIGHT, (true, _, _, true) => HTBOTTOMLEFT, (_, true, _, true) => HTBOTTOMRIGHT, (true, ..) => HTLEFT, (_, true, ..) => HTRIGHT, (_, _, true, _) => HTTOP, (_, _, _, true) => HTBOTTOM, _ => HTCLIENT };
                    if t != HTCLIENT { return LRESULT(t as isize); }
                }
                let liga = x >= q.left + (196.0 * e) as i32 && x < q.left + (234.0 * e) as i32 && y > q.top + (16.0 * e) as i32; // o botao de ligar fica nessa faixa
                return LRESULT(if !liga && y < q.top + (38.0 * e) as i32 && x < q.right - (138.0 * e) as i32 { HTCAPTION } else { HTCLIENT } as isize);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_DROPFILES => {
                use windows::Win32::UI::Shell::*;
                let d = HDROP(wp.0 as *mut _);
                let l: Vec<String> = (0..DragQueryFileW(d, u32::MAX, None).min(400)).map(|k| { let mut b = vec![0u16; DragQueryFileW(d, k, None) as usize + 1]; let n = DragQueryFileW(d, k, Some(&mut b)) as usize; String::from_utf16_lossy(&b[..n]) }).filter(|s| !s.is_empty()).collect();
                DragFinish(d);
                if let Some(j) = j() { j.app.soltaram(l); sujo(); }
                return LRESULT(0);
            }
            WM_GETMINMAXINFO => { let p = &mut *(lp.0 as *mut MINMAXINFO); p.ptMinTrackSize = POINT { x: (900.0 * e) as i32, y: (560.0 * e) as i32 }; return LRESULT(0); }
            WM_DPICHANGED => { let q = &*(lp.0 as *const RECT); let _ = SetWindowPos(h, None, q.left, q.top, q.right - q.left, q.bottom - q.top, SWP_NOZORDER | SWP_NOACTIVATE); return LRESULT(0); }
            WM_SIZE => { sujo(); return LRESULT(0); }
            WM_MOUSEMOVE => if let Some(j) = j() {
                j.ui.mouse = pt(lp);
                if !j.seguindo { let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }; let _ = TrackMouseEvent(&mut t); j.seguindo = true; }
                sujo();
            },
            WM_MOUSELEAVE => if let Some(j) = j() { j.seguindo = false; j.ui.mouse = (-1.0, -1.0); sujo(); },
            WM_LBUTTONDOWN => if let Some(j) = j() { j.ui.mouse = pt(lp); j.ui.baixo = true; SetCapture(h); sujo(); },
            WM_LBUTTONUP => if let Some(j) = j() { j.ui.mouse = pt(lp); if j.ui.baixo && j.ui.preso.is_none() { j.ui.clique = true; } j.ui.baixo = false; let _ = ReleaseCapture(); sujo(); },
            WM_MOUSEWHEEL => if let Some(j) = j() { j.ui.roda += (wp.0 >> 16) as i16 as f32 / 120.0; sujo(); },
            WM_KEYDOWN | WM_SYSKEYDOWN => if let Some(j) = j() { let pego = j.app.tecla(wp.0 as u16); sujo(); if pego { return LRESULT(0); } },
            WM_KEYUP | WM_SYSKEYUP => if let Some(j) = j() { if j.app.tecla_sobe(wp.0 as u16) { sujo(); return LRESULT(0); } },
            WM_CHAR => if let Some(j) = j() { if let Some(c) = char::from_u32(wp.0 as u32) { if j.ui.foco.is_some() { j.ui.teclas.push(c); sujo(); } } return LRESULT(0); },
            WM_SETCURSOR => if (lp.0 & 0xffff) as u32 == HTCLIENT { let mao = j().is_some_and(|j| j.ui.mao); SetCursor(LoadCursorW(None, if mao { IDC_HAND } else { IDC_ARROW }).ok()); return LRESULT(1); },
            // o programa foi atualizado com esta janela aberta: ela reabre ja na versao nova, na mesma pagina
            WM_TIMER if j().is_some_and(|j| j.app.trocado()) => { if !IsIconic(h).as_bool() { fundo::eu(&["--pagina", j().unwrap().app.nome_pg(), "--troca"]); } let _ = DestroyWindow(h); return LRESULT(0); }
            WM_TIMER => if let Some(j) = j() { if j.app.tique() && !IsIconic(h).as_bool() { sujo(); } return LRESULT(0); },
            WM_APP => if let Some(j) = j() { if wp.0 == 1 { j.app.ir_opcoes(); } if wp.0 == 2 { let p = ajustes::dados().join("ir_pagina"); if let Ok(t) = std::fs::read_to_string(&p) { let _ = std::fs::remove_file(p); j.app.ir(t.trim()); } } while let Ok(m) = j.rx.try_recv() { j.app.chegou(m); } sujo(); return LRESULT(0); },
            WM_PAINT => {
                let mut p = PAINTSTRUCT::default();
                BeginPaint(h, &mut p);
                if let Some(j) = j() {
                    let mut q = RECT::default();
                    let _ = GetClientRect(h, &mut q);
                    if q.right > 0 {
                        j.ui.dt = j.ult.elapsed().as_secs_f32();
                        if j.ui.dt > 0.1 { j.ui.dt = 0.016; }
                        j.ult = Instant::now();
                        if j.ui.comecar(h, q.right as u32, q.bottom as u32, e * 96.0).is_ok() {
                            j.app.desenhar(&mut j.ui, q.right as f32 / e, q.bottom as f32 / e, h);
                            j.ui.acabar();
                        }
                        if j.app.outra { j.app.outra = false; j.ui.animando = true; }
                    }
                }
                let _ = EndPaint(h, &p);
                if j().is_some_and(|j| j.ui.animando) { sujo(); }
                return LRESULT(0);
            }
            WM_DESTROY => { PostQuitMessage(0); return LRESULT(0); }
            _ => {}
        }
        DefWindowProcW(h, m, wp, lp)
    }
}

/// Sem janela: confere leitura, aplicar e desfazer. Usado nos testes.
fn teste(a: &[String]) {
    #[cfg(feature = "teste")] if a.get(1).is_some_and(|s| s == "letra") { return letras::prova(&a[2]); }
    #[cfg(feature = "teste")] if a.get(1).is_some_and(|s| s == "apps") { return appinfo::prova(&a[2]); }
    if a.get(1).is_some_and(|s| s == "link") { // --teste link saida link...
        let mut o = String::new();
        for l in &a[3..] { o += &format!("{l}\n   {}\n", match papel::do_link(l, &|_, _| ()) { Ok(papel::Pedido::Pronto(p)) => format!("{p:?} usar {:?}", papel::aplicar(&p)), Ok(papel::Pedido::Steam(i)) => format!("steam {i}"), Err(e) => format!("erro: {e}") }); }
        let _ = std::fs::write(&a[2], o);
        return;
    }
    let mut o = String::new();
    let p = pc::Pc::ler();
    o += &format!("{p:#?}\nadmin {}\nplanos {:?}\n", memoria::admin(), energia::planos());
    if a.get(1).is_some_and(|s| s == "aplicar") {
        let foto = || ajustes::LISTA.iter().map(|x| x.ligado()).collect::<Vec<_>>();
        let f0 = foto();
        for x in ajustes::LISTA { let r = x.por(true); o += &format!("{:12} {:?} ligado {} {:?}\n", x.id, r, x.ligado(), (x.rec)(&p)); }
        o += &format!("guardados {}\n", ajustes::guardados().len());
        for x in ajustes::LISTA { if let Err(e) = x.por(false) { o += &format!("desfazer {} {e}\n", x.id); } }
        o += &format!("voltou igual {}, sobra {:?}\n", f0 == foto(), ajustes::guardados());
    }
    o += &format!("msi {:?}\ninicio {:?}\nmaiores {:?}\ntemp {:?}\napps {:?}\n", msi::listar(), apps::inicio(), memoria::maiores(5), apps::temporarios(false), apps::listar().map(|v| v.len()));
    o += &format!("limpar {:?}\n", memoria::limpar());
    let _ = std::fs::write(a.get(2).cloned().unwrap_or("teste.txt".into()), o);
}
