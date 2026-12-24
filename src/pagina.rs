//! Papeis que sao pagina da internet: quem desenha e o WebView2, da Microsoft, que ja vem no Windows. O Wallpaper Engine nao entra.
//! A pagina so enxerga a pasta dela: cada papel ganha um endereco proprio e nao le o resto do PC.
use crate::papel::{self, anotar, atras_dos_icones, estado};
use crate::regras::{self, telas, Ac};
use crate::{ajustes::dados, palco, som::agora};
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, AddScriptToExecuteOnDocumentCreatedCompletedHandler, CapturePreviewCompletedHandler, CoreWebView2EnvironmentOptions, CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler, DownloadStartingEventHandler, NavigationCompletedEventHandler, NavigationStartingEventHandler, NewWindowRequestedEventHandler, PermissionRequestedEventHandler, ProcessFailedEventHandler, WebMessageReceivedEventHandler};
use windows::core::{s, w, Interface, HRESULT, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows::Win32::UI::{Input::KeyboardAndMouse::GetAsyncKeyState, WindowsAndMessaging::*};

const PONTE: &str = include_str!("../res/pagina/ponte.js");

/// Onde o WebView2 esta instalado.
fn componente() -> Option<PathBuf> {
    let serve = |d: PathBuf| Some(d.join(r"EBWebView\x64\EmbeddedBrowserWebView.dll")).filter(|p| p.is_file());
    const ID: &str = r"Microsoft\EdgeUpdate\ClientState\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    use crate::reg::{sz, Raiz};
    [(Raiz::M, format!(r"SOFTWARE\WOW6432Node\{ID}")), (Raiz::M, format!(r"SOFTWARE\{ID}")), (Raiz::U, format!(r"Software\{ID}"))].into_iter().find_map(|(r, p)| sz(r, &p, "EBWebView").and_then(|d| serve(d.into()))).or_else(|| {
        // Windows enxuto: o registro some, a pasta fica
        let mut v: Vec<(Vec<u32>, PathBuf)> = ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"].iter().filter_map(std::env::var_os).filter_map(|d| std::fs::read_dir(Path::new(&d).join(r"Microsoft\EdgeWebView\Application")).ok()).flatten().flatten()
            .filter_map(|e| Some((e.file_name().to_string_lossy().split('.').map(|x| x.parse().ok()).collect::<Option<Vec<u32>>>()?, serve(e.path())?))).collect();
        v.sort();
        v.pop().map(|x| x.1)
    })
}
pub fn tem() -> bool { componente().is_some() }

#[derive(Default)]
struct Avisos { pronto: Cell<bool>, som: Cell<bool>, midia: Cell<bool>, navegou: Cell<f64>, erro: RefCell<String> }
struct Aba { h: HWND, q: RECT, c: Option<ICoreWebView2Controller>, v: Option<ICoreWebView2>, a: Rc<Avisos>, rato: (i32, i32), botao: bool, nasceu: f64 }
impl Aba {
    fn diz(&self, v: &Value) { if let Some(x) = &self.v { unsafe { let _ = x.PostWebMessageAsJson(&HSTRING::from(v.to_string())); } } }
    fn mudo(&self, m: bool) { if let Some(x) = self.v.as_ref().and_then(|v| v.cast::<ICoreWebView2_8>().ok()) { unsafe { let _ = x.SetIsMuted(m); } } }
    fn toque(&self, tipo: &str, b: bool) {
        let Some(v) = &self.v else { return };
        let p = json!({"type": tipo, "x": self.rato.0, "y": self.rato.1, "button": if tipo == "mouseMoved" && !b { "none" } else { "left" }, "buttons": b as u8, "clickCount": (tipo != "mouseMoved") as u8});
        unsafe { let _ = v.CallDevToolsProtocolMethod(w!("Input.dispatchMouseEvent"), &HSTRING::from(p.to_string()), None); }
    }
    fn fechar(self) { unsafe { if let Some(c) = &self.c { let _ = c.Close(); } let _ = DestroyWindow(self.h); } }
}
fn texto(f: impl FnOnce(*mut PWSTR) -> windows::core::Result<()>) -> String {
    unsafe { let mut p = PWSTR::null(); if f(&mut p).is_err() || p.is_null() { return String::new(); } let s = p.to_string().unwrap_or_default(); windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _)); s }
}
extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT { if m == WM_POWERBROADCAST { regras::energia_msg(wp, lp); return LRESULT(1); } unsafe { DefWindowProcW(h, m, wp, lp) } }
fn correio() { unsafe { let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); } } }

fn ambiente() -> Result<ICoreWebView2Environment, String> {
    let d = componente().ok_or("falta o WebView2 da Microsoft neste Windows")?;
    type Abrir = unsafe extern "system" fn(bool, i32, PCWSTR, *mut core::ffi::c_void, *mut core::ffi::c_void) -> HRESULT;
    let r: Rc<RefCell<Option<Result<ICoreWebView2Environment, String>>>> = Rc::default();
    unsafe {
        let m = LoadLibraryW(&HSTRING::from(d.as_os_str())).map_err(|e| e.message())?;
        let f: Abrir = std::mem::transmute(GetProcAddress(m, s!("CreateWebViewEnvironmentWithOptionsInternal")).ok_or("este WebView2 é diferente do esperado")?);
        let o = CoreWebView2EnvironmentOptions::default();
        // o papel fica sempre atras das janelas: sem isto ele acha que ninguem esta vendo e para
        o.set_additional_browser_arguments("--autoplay-policy=no-user-gesture-required --disable-features=CalculateNativeWinOcclusion --disable-backgrounding-occluded-windows --disable-renderer-backgrounding --disable-background-timer-throttling".into());
        let o: ICoreWebView2EnvironmentOptions = o.into();
        let q = r.clone();
        let h = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |e, v| { *q.borrow_mut() = Some(match (e, v) { (Ok(()), Some(v)) => Ok(v), (Err(e), _) => Err(e.message()), _ => Err("o WebView2 não respondeu".into()) }); Ok(()) }));
        let p = dados().join("paginas");
        let _ = std::fs::create_dir_all(&p);
        let p = HSTRING::from(p.as_os_str());
        f(true, 0, PCWSTR(p.as_ptr()), o.as_raw(), h.as_raw()).ok().map_err(|e| e.message())?;
    }
    let t = agora();
    while r.borrow().is_none() && agora() - t < 25.0 { correio(); std::thread::sleep(std::time::Duration::from_millis(5)); }
    let v = r.borrow_mut().take();
    v.unwrap_or(Err("o WebView2 demorou demais".into()))
}

/// O endereco proprio do papel: so letras e numeros, terminando em .example, que nunca existe na internet.
fn casa(id: &str) -> String { format!("p{}.gustavo.example", if !id.is_empty() && id.len() < 40 && id.bytes().all(|b| b.is_ascii_alphanumeric()) { id.to_lowercase() } else { let mut h = 0xcbf29ce484222325u64; for b in id.bytes() { h = (h ^ b as u64).wrapping_mul(0x100000001b3); } format!("{h:016x}") }) }
fn caminho(a: &str) -> String { a.replace('\\', "/").trim_start_matches("./").bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~/".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
fn projeto(dir: &Path) -> Value { std::fs::read_to_string(dir.join("project.json")).ok().and_then(|s| serde_json::from_str(s.trim_start_matches('\u{feff}')).ok()).unwrap_or(Value::Null) }
/// As opcoes do papel como o Wallpaper Engine entrega: tudo do projeto, com o que a pessoa mudou por cima.
fn opcoes(dir: &Path, id: &str) -> Value {
    let mut p = projeto(dir)["general"]["properties"].clone();
    if !p.is_object() { p = json!({}); }
    let minhas = palco::props(id);
    if let (Some(o), Some(m)) = (p.as_object_mut(), minhas.as_object()) { for (k, v) in m { if let Some(x) = o.get_mut(k).and_then(|x| x.as_object_mut()) { x.insert("value".into(), v.clone()); } } }
    p
}
fn volume(c: &Value) -> f64 { regras::n(c, "volume", 50).clamp(0, 100) as f64 / 100.0 }
fn quieta(c: &Value, i: usize, a: Ac) -> bool { i > 0 || c["mudo"] != false || a >= Ac::Mudo }
fn cada(c: &Value) -> i64 { (regras::hertz() / regras::n(c, "cena_fps", 60).clamp(10, 240) as f64 - 0.3).round().clamp(1.0, 6.0) as i64 }

/// Abre a pagina numa janela por baixo do papel que esta na tela. O resto acontece nos avisos.
unsafe fn abrir(env: &ICoreWebView2Environment, pai: HWND, q: RECT, dir: &Path, id: &str, ini: &Value) -> Result<Rc<RefCell<Aba>>, String> {
    let er = |e: windows::core::Error| e.message();
    let mut p = [POINT { x: q.left, y: q.top }];
    MapWindowPoints(None, Some(pai), &mut p);
    let (lw, lh) = (q.right - q.left, q.bottom - q.top);
    let h = CreateWindowExW(WS_EX_NOACTIVATE, w!("VisualCleanPagina"), w!(""), WS_CHILD | WS_CLIPCHILDREN, p[0].x, p[0].y, lw, lh, Some(pai), None, Some(GetModuleHandleW(None).map_err(er)?.into()), None).map_err(er)?;
    let _ = SetWindowPos(h, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
    let aba = Rc::new(RefCell::new(Aba { h, q, c: None, v: None, a: Rc::default(), rato: (-1, -1), botao: false, nasceu: agora() }));
    let (x, a) = (aba.clone(), aba.borrow().a.clone());
    let (dir, casa) = (dir.to_path_buf(), casa(id));
    let url = format!("https://{casa}/{}", caminho(projeto(&dir)["file"].as_str().filter(|f| !f.is_empty()).unwrap_or("index.html")));
    let (i, f) = (PONTE.find("/*INICIO*/").unwrap(), PONTE.find("/*FIM*/").unwrap());
    let js = format!("{}{ini}{}", &PONTE[..i], &PONTE[f..]);
    let r = env.CreateCoreWebView2Controller(h, &CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |e, c| {
        let falhou = |a: &Avisos, s: String| *a.erro.borrow_mut() = s;
        let Some(c) = c else { falhou(&a, e.err().map_or("sem resposta".into(), |e| e.message())); return Ok(()); };
        if !IsWindow(Some(h)).as_bool() { let _ = c.Close(); return Ok(()); }
        let r = (|| -> windows::core::Result<()> {
            if let Ok(c) = c.cast::<ICoreWebView2Controller3>() { let _ = c.SetShouldDetectMonitorScaleChanges(false); let _ = c.SetRasterizationScale(1.0); }
            if let Ok(c) = c.cast::<ICoreWebView2Controller2>() { let _ = c.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR { A: 255, R: 0, G: 0, B: 0 }); }
            c.SetBounds(RECT { left: 0, top: 0, right: lw, bottom: lh })?;
            c.SetIsVisible(true)?;
            let v = c.CoreWebView2()?;
            let s = v.Settings()?;
            s.SetIsWebMessageEnabled(true)?; s.SetAreDefaultScriptDialogsEnabled(false)?; s.SetIsStatusBarEnabled(false)?; s.SetAreDevToolsEnabled(false)?;
            s.SetAreDefaultContextMenusEnabled(false)?; s.SetAreHostObjectsAllowed(false)?; s.SetIsZoomControlEnabled(false)?; s.SetIsBuiltInErrorPageEnabled(false)?;
            v.cast::<ICoreWebView2_3>()?.SetVirtualHostNameToFolderMapping(&HSTRING::from(&casa), &HSTRING::from(dir.as_os_str()), COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_ALLOW)?;
            let mut t = 0i64;
            // a pagina nao sai do lugar, nao abre janela, nao baixa nada e nao usa camera nem microfone
            let raiz = format!("https://{casa}/");
            v.add_NavigationStarting(&NavigationStartingEventHandler::create(Box::new(move |_, e| { if let Some(e) = e { let u = texto(|p| e.Uri(p)); if !u.starts_with(&raiz) && !u.starts_with("about:") { e.SetCancel(true)?; } } Ok(()) })), &mut t)?;
            v.add_NewWindowRequested(&NewWindowRequestedEventHandler::create(Box::new(|_, e| { if let Some(e) = e { e.SetHandled(true)?; } Ok(()) })), &mut t)?;
            v.add_PermissionRequested(&PermissionRequestedEventHandler::create(Box::new(|_, e| { if let Some(e) = e { let mut k = COREWEBVIEW2_PERMISSION_KIND::default(); e.PermissionKind(&mut k)?; e.SetState(if k == COREWEBVIEW2_PERMISSION_KIND_AUTOPLAY { COREWEBVIEW2_PERMISSION_STATE_ALLOW } else { COREWEBVIEW2_PERMISSION_STATE_DENY })?; } Ok(()) })), &mut t)?;
            if let Ok(v) = v.cast::<ICoreWebView2_4>() { let _ = v.add_DownloadStarting(&DownloadStartingEventHandler::create(Box::new(|_, e| { if let Some(e) = e { e.SetCancel(true)?; } Ok(()) })), &mut t); }
            let b = a.clone();
            v.add_WebMessageReceived(&WebMessageReceivedEventHandler::create(Box::new(move |_, e| {
                if let Some(j) = e.and_then(|e| serde_json::from_str::<Value>(&texto(|p| e.WebMessageAsJson(p))).ok()) { if j["pronto"] == 1 { b.pronto.set(true); } if j["som"] == 1 { b.som.set(true); } if j["midia"] == 1 { b.midia.set(true); } }
                Ok(())
            })), &mut t)?;
            let b = a.clone();
            v.add_NavigationCompleted(&NavigationCompletedEventHandler::create(Box::new(move |_, e| {
                if let Some(e) = e { let mut ok = windows::core::BOOL(0); e.IsSuccess(&mut ok)?; if ok.as_bool() { b.navegou.set(agora()); } else { let mut k = COREWEBVIEW2_WEB_ERROR_STATUS::default(); e.WebErrorStatus(&mut k)?; if k != COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED { *b.erro.borrow_mut() = format!("a página não abriu ({})", k.0); } } }
                Ok(())
            })), &mut t)?;
            let b = a.clone();
            v.add_ProcessFailed(&ProcessFailedEventHandler::create(Box::new(move |_, e| {
                if let Some(e) = e { let mut k = COREWEBVIEW2_PROCESS_FAILED_KIND::default(); e.ProcessFailedKind(&mut k)?; anotar(&format!("pagina: um processo caiu ({})", k.0)); if [COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED, COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED].contains(&k) { *b.erro.borrow_mut() = "caiu".into(); } }
                Ok(())
            })), &mut t)?;
            // so navega depois que a ponte esta no lugar
            let (n, url) = (v.clone(), url.clone());
            v.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(&js), &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |e, _| { e?; n.Navigate(&HSTRING::from(&url)) })))?;
            let mut x = x.borrow_mut();
            x.c = Some(c.clone()); x.v = Some(v);
            Ok(())
        })();
        if let Err(e) = r { let _ = c.Close(); falhou(&a, e.message()); }
        Ok(())
    })));
    if let Err(e) = r { let _ = DestroyWindow(h); return Err(e.message()); }
    Ok(aba)
}

/// Guarda um quadro da pagina como papel parado do Windows.
fn fotografar(a: &Aba) {
    let Some(v) = &a.v else { return };
    let p = dados().join("papel-pagina.png");
    unsafe {
        let Ok(s) = windows::Win32::UI::Shell::SHCreateStreamOnFileEx(&HSTRING::from(p.as_os_str()), 0x1012, 0x80, true, None) else { return }; // cria, escreve, so para mim
        let mut s = Some(s);
        let st = s.clone();
        let _ = v.CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG, st.as_ref().unwrap(), &CapturePreviewCompletedHandler::create(Box::new(move |e| { if let Some(s) = s.take() { let _ = s.Commit(windows::Win32::System::Com::STGC_DEFAULT); drop(s); } if e.is_ok() { std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_millis(300)); papel::parado_do_arquivo(&p); }); } Ok(()) })));
    }
}

/// Roda enquanto o papel escolhido for uma pagina. Devolve `true` quando o programa deve fechar.
pub fn rodar() -> bool {
    unsafe {
        let inst = GetModuleHandleW(None).unwrap();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: w!("VisualCleanPagina"), hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0), ..Default::default() });
        if let Ok(o) = CreateWindowExW(WS_EX_TOOLWINDOW, w!("VisualCleanPagina"), w!(""), WS_POPUP, 0, 0, 0, 0, None, None, Some(inst.into()), None) { regras::ouvir_tela(o); }
        let desiste = |arq: &str, e: &str| { anotar(&format!("pagina: {e}")); papel::limpar_velhas(); papel::reserva(arq); };
        // se o programa cair abrindo a pagina, nao insiste para sempre
        let marca = dados().join("pagina_quedas");
        let n: u32 = std::fs::read_to_string(&marca).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
        if n >= 3 { let _ = std::fs::remove_file(&marca); desiste(&papel::atual(), "caiu tres vezes seguidas"); return false; }
        let _ = std::fs::write(&marca, (n + 1).to_string());
        let env = match ambiente() { Ok(e) => e, Err(e) => { let _ = std::fs::remove_file(&marca); desiste(&papel::atual(), &e); return false; } };
        anotar(&format!("WebView2 {}", texto(|p| env.BrowserVersionString(p))));
        let exe = crate::fundo::hora_exe();
        let hora = |p: PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).ok();
        let props_arq = || dados().join("papel_props.json");
        let (mut abas, mut novas): (Vec<Rc<RefCell<Aba>>>, Vec<Rc<RefCell<Aba>>>) = (vec![], vec![]);
        let (mut arq, mut pai, mut lido, mut ph) = (String::new(), HWND::default(), None, None);
        let (mut vg, mut cfg, mut cfg_h) = (regras::Vigia::novo(), regras::ler(), regras::hora());
        let (mut pausado, mut solta, mut ac) = (false, false, Ac::Nada);
        let (mut olhou, mut foto, mut falhas, mut t0, mut som_em, mut ouve) = (0f64, f64::MAX, 0, 0f64, 0f64, false);
        let (mut musica, mut tocando): (Option<Arc<Mutex<Value>>>, Value) = (None, Value::Null);
        let fecha = |v: &mut Vec<Rc<RefCell<Aba>>>| for a in v.drain(..) { if let Ok(mut a) = a.try_borrow_mut() { let v = Aba { h: a.h, q: a.q, c: a.c.take(), v: a.v.take(), a: a.a.clone(), rato: a.rato, botao: false, nasceu: 0.0 }; drop(a); v.fechar(); } };
        let mut sair = false;
        loop {
            correio();
            let ag = agora();
            if ag - olhou > 0.25 {
                olhou = ag;
                if exe.is_some() && crate::fundo::hora_exe().is_some_and(|x| Some(x) != exe) { sair = true; break; }
                let q = hora(dados().join("papel.json"));
                let tl = telas();
                let em = |v: &Vec<Rc<RefCell<Aba>>>| !v.is_empty() && (v.len() != tl.len() || tl.iter().zip(v).any(|(a, b)| *a != b.borrow().q || !IsWindow(Some(b.borrow().h)).as_bool()));
                let mudou = em(&abas) || em(&novas);
                if q != lido || mudou || (abas.is_empty() && novas.is_empty() && !solta) {
                    lido = q;
                    let e = estado();
                    if e["tipo"] != "pagina" {
                        fecha(&mut novas);
                        if matches!(e["tipo"].as_str(), Some("video" | "cena")) { let mut v = std::mem::take(&mut abas); for a in &v { a.borrow().mudo(true); } papel::guardar_para_depois(move || fecha(&mut v)); }
                        break;
                    }
                    pausado = e["pausado"] == true;
                    let novo = e["arq"].as_str().unwrap_or("").to_string();
                    if (novo != arq || mudou || (abas.is_empty() && novas.is_empty())) && !solta {
                        if novo != arq { falhas = 0; }
                        arq = novo;
                        fecha(&mut novas);
                        let Some(p) = atras_dos_icones() else { anotar("nao achei a camada dos icones"); lido = None; std::thread::sleep(std::time::Duration::from_secs(2)); continue };
                        pai = p;
                        cfg = regras::ler(); cfg_h = regras::hora(); ph = hora(props_arq());
                        let dir = Path::new(&arq).parent().map(|p| p.to_path_buf()).unwrap_or_default();
                        let id = dir.file_name().unwrap_or_default().to_string_lossy().to_string();
                        let ini = json!({"props": opcoes(&dir, &id), "fps": regras::n(&cfg, "cena_fps", 60), "cada": cada(&cfg), "vol": volume(&cfg), "pausado": false});
                        t0 = ag;
                        for q in tl.iter() { match abrir(&env, pai, *q, &dir, &id, &ini) { Ok(a) => novas.push(a), Err(e) => anotar(&format!("pagina: {e}")) } }
                        if novas.is_empty() { fecha(&mut abas); desiste(&arq, "nenhuma janela abriu"); break; }
                    }
                }
                if regras::hora() != cfg_h { cfg_h = regras::hora(); cfg = regras::ler(); for (i, a) in abas.iter().enumerate() { let a = a.borrow(); a.mudo(quieta(&cfg, i, ac)); a.diz(&json!({"gc": 1, "vol": volume(&cfg), "cada": cada(&cfg)})); } }
                if hora(props_arq()) != ph { ph = hora(props_arq()); let dir = Path::new(&arq).parent().unwrap_or(Path::new("")).to_path_buf(); let v = json!({"gc": 1, "props": opcoes(&dir, &dir.file_name().unwrap_or_default().to_string_lossy())}); for a in &abas { a.borrow().diz(&v); } foto = ag + 2.0; }
                let mut n = vg.ver(&tl, &cfg).into_iter().min().unwrap_or(Ac::Nada);
                if pausado || regras::clipe_na_mesa(pai) { n = n.max(Ac::Pausar); }
                if n != ac {
                    anotar(&format!("pagina agora: {n:?}"));
                    ac = n;
                    for (i, a) in abas.iter().enumerate() { let a = a.borrow(); a.mudo(quieta(&cfg, i, ac)); a.diz(&json!({"gc": 1, "pausado": ac >= Ac::Pausar})); }
                    if ac == Ac::Parar && !solta { solta = true; fecha(&mut abas); fecha(&mut novas); let _ = InvalidateRect(Some(pai), None, true); }
                    if ac != Ac::Parar { solta = false; }
                }
            }
            // a pagina nova so aparece desenhada: a antiga espera por ela
            let caiu = abas.iter().chain(&novas).find_map(|a| Some(a.borrow().a.erro.borrow().clone()).filter(|e| !e.is_empty())).or_else(|| novas.iter().any(|a| a.borrow().a.navegou.get() == 0.0 && ag - a.borrow().nasceu > 40.0).then(|| "a página não respondeu".to_string()));
            if let Some(e) = caiu {
                falhas += 1;
                fecha(&mut novas); fecha(&mut abas);
                if falhas > 2 || e != "caiu" { desiste(&arq, &e); break; }
                anotar("pagina: abrindo de novo");
                // se o programa todo caiu, o ambiente tambem precisa nascer de novo
                return { std::thread::sleep(std::time::Duration::from_secs(1)); if QUEDAS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) >= 3 { desiste(&arq, "caiu vezes demais"); } false };
            }
            if !novas.is_empty() && novas.iter().all(|a| { let a = a.borrow(); a.a.pronto.get() || a.a.navegou.get() > 0.0 && ag - a.a.navegou.get() > 5.0 }) {
                fecha(&mut abas);
                papel::limpar_velhas();
                abas = std::mem::take(&mut novas);
                for (i, a) in abas.iter().enumerate() { let a = a.borrow(); a.mudo(quieta(&cfg, i, ac)); a.diz(&json!({"gc": 1, "pausado": ac >= Ac::Pausar})); }
                anotar(&format!("pagina {} pronta em {:.1}s", Path::new(&arq).parent().and_then(|p| p.file_name()).unwrap_or_default().to_string_lossy(), ag - t0));
                tocando = Value::Null; foto = ag + 4.0;
                let _ = std::fs::remove_file(&marca);
            }
            let anda = ac < Ac::Pausar && !abas.is_empty();
            if anda {
                let mut p = POINT::default();
                let _ = GetCursorPos(&mut p);
                let mesa = { let mut n = [0u16; 64]; let k = GetClassNameW(WindowFromPoint(p), &mut n); ["Progman", "WorkerW", "SysListView32", "SHELLDLL_DefView"].contains(&String::from_utf16_lossy(&n[..k as usize]).as_str()) };
                for a in &abas {
                    let Ok(mut a) = a.try_borrow_mut() else { continue };
                    let dentro = p.x >= a.q.left && p.x < a.q.right && p.y >= a.q.top && p.y < a.q.bottom;
                    let n = (p.x - a.q.left, p.y - a.q.top);
                    if dentro && n != a.rato { a.rato = n; a.toque("mouseMoved", a.botao); }
                    let b = GetAsyncKeyState(1) < 0 && dentro && (mesa || a.botao);
                    if b != a.botao { a.botao = b; a.toque(if b { "mousePressed" } else { "mouseReleased" }, b); }
                }
                let quer = abas.iter().any(|a| a.borrow().a.som.get());
                if quer != ouve { ouve = quer; if quer { palco::ouvir(); } else { palco::calar(); } }
                if ouve && ag - som_em > 0.032 { som_em = ag; let f: Vec<f64> = palco::faixas().iter().map(|v| (*v as f64 * 1000.0).round() / 1000.0).collect(); let v = json!({"gc": 1, "som": f}); for a in &abas { let a = a.borrow(); if a.a.som.get() { a.diz(&v); } } }
                if abas.iter().any(|a| a.borrow().a.midia.get()) {
                    let n = musica.get_or_insert_with(crate::midia::espiar).lock().unwrap().clone();
                    if n != tocando && !n.is_null() { let v = json!({"gc": 1, "midia": {"Properties": n, "Playback": {"state": n["state"]}}}); for a in &abas { a.borrow().diz(&v); } tocando = n; }
                } else { musica = None; }
                if ag > foto { foto = f64::MAX; fotografar(&abas[0].borrow()); }
            }
            let _ = MsgWaitForMultipleObjects(None, false, if anda { 12 } else if novas.is_empty() { 125 } else { 20 }, QS_ALLINPUT);
        }
        let _ = std::fs::remove_file(&marca);
        fecha(&mut abas); fecha(&mut novas);
        palco::calar();
        sair
    }
}
static QUEDAS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
