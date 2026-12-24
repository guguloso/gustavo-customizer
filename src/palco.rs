//! Poe as cenas atras dos icones: uma janela por monitor, quadros por segundo, som do PC, mouse e regras de pausa.
use crate::cena::{self, Cena};
use crate::papel::{anotar, atras_dos_icones, estado, gravar};
use crate::regras::{self, telas, Ac};
use crate::{ajustes::dados, papel, som::agora};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use windows::core::{w, Interface, HSTRING};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Direct3D11::*, Dxgi::{Common::*, *}, Gdi::*};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::{Input::KeyboardAndMouse::GetAsyncKeyState, WindowsAndMessaging::*};

struct Tela { h: HWND, q: RECT, s: IDXGISwapChain1, r: ID3D11RenderTargetView, vista: bool }
struct Som { p: Option<IMFPMediaPlayer>, v: f32, id: i64 }

fn props_arq() -> PathBuf { dados().join("papel_props.json") }
/// O que a pessoa mudou em cada papel.
pub fn props(id: &str) -> Value { std::fs::read_to_string(props_arq()).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).map(|v| v[id].clone()).filter(|v| v.is_object()).unwrap_or(json!({})) }
pub fn por_prop(id: &str, k: &str, v: Value) {
    let mut t = std::fs::read_to_string(props_arq()).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).filter(|v| v.is_object()).unwrap_or(json!({}));
    if k.is_empty() { if let Some(o) = t.as_object_mut() { o.remove(id); } } else { if !t[id].is_object() { t[id] = json!({}); } t[id][k] = v; }
    let n = dados().join("papel_props.novo");
    if std::fs::write(&n, serde_json::to_string_pretty(&t).unwrap()).is_ok() { let _ = std::fs::rename(n, props_arq()); }
}
pub fn comuns() -> Option<PathBuf> { papel::motor_deles().and_then(|e| e.parent().map(|p| p.join("assets"))) }

// som do PC em 64 faixas por lado ------------------------------------------
static FAIXAS: Mutex<[f32; 128]> = Mutex::new([0.0; 128]);
static OUVINDO: AtomicBool = AtomicBool::new(false);
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n { let mut b = n >> 1; while j & b != 0 { j ^= b; b >>= 1; } j |= b; if i < j { re.swap(i, j); im.swap(i, j); } }
    let mut l = 2;
    while l <= n {
        let a = -std::f32::consts::TAU / l as f32;
        for i in (0..n).step_by(l) { for k in 0..l / 2 { let (s, c) = (a * k as f32).sin_cos(); let (p, q) = (i + k, i + k + l / 2); let (x, y) = (re[q] * c - im[q] * s, re[q] * s + im[q] * c); re[q] = re[p] - x; im[q] = im[p] - y; re[p] += x; im[p] += y; } }
        l <<= 1;
    }
}
pub fn espectro(l: &[f32], taxa: f32) -> [f32; 64] {
    let n = l.len();
    let mut re: Vec<f32> = l.iter().enumerate().map(|(i, v)| v * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos())).collect();
    let mut im = vec![0f32; n];
    fft(&mut re, &mut im);
    std::array::from_fn(|k| {
        let f = |k: f32| 30.0 * (16000.0f32 / 30.0).powf(k / 64.0); // de 30 Hz a 16 kHz
        let (a, b) = ((f(k as f32) * n as f32 / taxa) as usize, (f(k as f32 + 1.0) * n as f32 / taxa) as usize);
        let m = (a.max(1)..b.max(a.max(1) + 1)).filter(|i| *i < n / 2).map(|i| re[i].hypot(im[i])).fold(0.0, f32::max) / n as f32 * 4.0;
        ((20.0 * m.max(1e-6).log10() + 66.0) / 60.0).clamp(0.0, 1.0).powf(1.6) * (0.7 + 0.6 * k as f32 / 64.0)
    })
}
pub fn ouvir() {
    if OUVINDO.swap(true, Relaxed) { return; }
    std::thread::spawn(|| {
        use windows::Win32::Media::Audio::*;
        use windows::Win32::System::Com::*;
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        while OUVINDO.load(Relaxed) {
            let f = || -> windows::core::Result<()> { unsafe {
                let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                let c: IAudioClient = en.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
                let pf = c.GetMixFormat()?;
                let fm = std::ptr::read_unaligned(pf);
                let (can, taxa, bits) = (fm.nChannels as usize, fm.nSamplesPerSec as f32, fm.wBitsPerSample);
                c.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 2_000_000, 0, pf, None)?;
                CoTaskMemFree(Some(pf as *const _));
                let g: IAudioCaptureClient = c.GetService()?;
                c.Start()?;
                let mut b = [vec![0f32; 2048], vec![0f32; 2048]];
                let t0 = agora();
                let mut ult = t0;
                while OUVINDO.load(Relaxed) && agora() - t0 < 120.0 { // de tempos em tempos confere se o aparelho de som mudou
                    std::thread::sleep(std::time::Duration::from_millis(16));
                    let mut veio = false;
                    while g.GetNextPacketSize()? > 0 {
                        let (mut p, mut n, mut fl) = (std::ptr::null_mut(), 0u32, 0u32);
                        g.GetBuffer(&mut p, &mut n, &mut fl, None, None)?;
                        for k in 0..n as usize { for ch in 0..2 { let q = ch.min(can - 1); b[ch].push(if fl & 2 != 0 { 0.0 } else { match bits { 32 => *(p as *const f32).add(k * can + q), 16 => *(p as *const i16).add(k * can + q) as f32 / 32768.0, _ => 0.0 } }); } }
                        g.ReleaseBuffer(n)?;
                        veio = true;
                    }
                    if veio { ult = agora(); } else if agora() - ult > 0.1 { for x in &mut b { x.extend([0.0; 800]); } }
                    let mut o = [0f32; 128];
                    for ch in 0..2 { let n = b[ch].len(); if n > 8192 { b[ch].drain(..n - 2048); } let n = b[ch].len(); o[ch * 64..ch * 64 + 64].copy_from_slice(&espectro(&b[ch][n - 2048..], taxa)); }
                    let mut f = FAIXAS.lock().unwrap();
                    for i in 0..128 { f[i] += (o[i] - f[i]) * if o[i] > f[i] { 0.6 } else { 0.18 }; }
                }
                let _ = c.Stop();
                Ok(())
            } };
            if f().is_err() { std::thread::sleep(std::time::Duration::from_secs(3)); }
        }
    });
}

pub fn calar() { OUVINDO.store(false, Relaxed); }
pub fn faixas() -> [f32; 128] { *FAIXAS.lock().unwrap() }

extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe { match m { WM_ERASEBKGND => LRESULT(1), WM_PAINT => { let mut p = PAINTSTRUCT::default(); BeginPaint(h, &mut p); let _ = EndPaint(h, &p); LRESULT(0) } WM_POWERBROADCAST => { regras::energia_msg(wp, lp); LRESULT(1) } _ => DefWindowProcW(h, m, wp, lp) } }
}
unsafe fn janela(g: &cena::Gpu, pai: HWND, q: RECT) -> Result<Tela, String> {
    let er = |e: windows::core::Error| e.message();
    let inst = GetModuleHandleW(None).unwrap();
    let mut c = [POINT { x: q.left, y: q.top }];
    MapWindowPoints(None, Some(pai), &mut c);
    let (lw, lh) = (q.right - q.left, q.bottom - q.top);
    let h = CreateWindowExW(WS_EX_NOACTIVATE | crate::camada::estilo(), w!("VisualCleanCena"), w!(""), WS_CHILD, c[0].x, c[0].y, lw, lh, Some(pai), None, Some(inst.into()), None).map_err(er)?;
    crate::camada::preparar(h);
    let _ = g.d.cast::<IDXGIDevice1>().and_then(|d| d.SetMaximumFrameLatency(1)); // um quadro na fila: menos atraso e ritmo certo
    let f: IDXGIFactory2 = g.d.cast::<IDXGIDevice>().and_then(|d| d.GetAdapter()).and_then(|a| a.GetParent()).map_err(er)?;
    let mut d = DXGI_SWAP_CHAIN_DESC1 { Width: lw as u32, Height: lh as u32, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, Scaling: DXGI_SCALING_STRETCH, SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD, AlphaMode: DXGI_ALPHA_MODE_IGNORE, ..Default::default() };
    // na janela transparente so vale o jeito antigo de entregar o quadro
    let s = if crate::camada::modo() { Err(windows::core::Error::from(E_FAIL)) } else { f.CreateSwapChainForHwnd(&g.d, h, &d, None, None) }.or_else(|_| { d.SwapEffect = DXGI_SWAP_EFFECT_DISCARD; d.BufferCount = 1; d.AlphaMode = DXGI_ALPHA_MODE_UNSPECIFIED; f.CreateSwapChainForHwnd(&g.d, h, &d, None, None) }).map_err(er)?;
    let _ = f.MakeWindowAssociation(h, DXGI_MWA_NO_ALT_ENTER);
    let t: ID3D11Texture2D = s.GetBuffer(0).map_err(er)?;
    let r = g.vista(&t).map_err(er)?;
    Ok(Tela { h, q, s, r, vista: false })
}
fn tamanho(ts: &[RECT], c: &Value) -> (u32, u32) {
    let q = ts.iter().max_by_key(|q| (q.right - q.left) as i64 * (q.bottom - q.top) as i64).copied().unwrap_or(RECT { left: 0, top: 0, right: 1920, bottom: 1080 });
    let e = match regras::s(c, "cena_res").as_str() { "media" => 0.75, "baixa" => 0.5, _ => 1.0 };
    (((q.right - q.left) as f32 * e) as u32, ((q.bottom - q.top) as f32 * e) as u32)
}
/// Roda enquanto o papel escolhido for uma cena. Devolve `true` quando o programa deve fechar.
pub fn rodar() -> bool {
    unsafe {
        let inst = GetModuleHandleW(None).unwrap();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: w!("VisualCleanCena"), ..Default::default() });
        if let Ok(o) = CreateWindowExW(WS_EX_TOOLWINDOW, w!("VisualCleanCena"), w!(""), WS_POPUP, 0, 0, 0, 0, None, None, Some(inst.into()), None) { regras::ouvir_tela(o); }
        let _ = MFStartup(MF_VERSION, 0);
        let _ = windows::Win32::Media::timeBeginPeriod(1); // sem isto as esperas erram por ate 15 ms e o movimento engasga
        let (mut hz, mut hz_v, mut sobra, mut folga, mut gasto, mut lento) = (0f64, -99f64, 0f64, 0f64, 0f64, 0f64);
        let mut auto = 1.0f32;
        let exe = crate::fundo::hora_exe();
        let (mut arq, mut ts, mut cn): (String, Vec<Tela>, Option<Cena>) = (String::new(), vec![], None);
        let (mut sons, mut pai): (Vec<Som>, HWND) = (vec![], HWND::default());
        let (mut vg, mut cfg, mut cfg_h) = (regras::Vigia::novo(), regras::ler(), regras::hora());
        let hora = |p: PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).ok();
        let (mut lido, mut ph) = (None, None);
        let (mut pausado, mut solta, mut ac) = (false, false, Ac::Nada);
        let (mut t, mut ult, mut olhou, mut foto, mut falhas) = (0f64, agora(), 0f64, f64::MAX, 0);
        let (mut conta, mut desde) = (0u32, agora());
        let mut m = MSG::default();
        let fechar = |ts: &mut Vec<Tela>, sons: &mut Vec<Som>| { for s in sons.drain(..) { if let Some(p) = s.p { let _ = p.Shutdown(); } } for t in ts.drain(..) { let h = t.h; drop(t); let _ = DestroyWindow(h); } };
        let mut sair = false;
        let (mut musica, mut tocando): (Option<std::sync::Arc<Mutex<Value>>>, Value) = (None, Value::Null);
        loop {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); }
            let ag = agora();
            if ag - olhou > 0.25 {
                olhou = ag;
                if exe.is_some() && crate::fundo::hora_exe().is_some_and(|x| Some(x) != exe) { sair = true; break; }
                if regras::hora() != cfg_h { cfg_h = regras::hora(); cfg = regras::ler(); for s in &sons { afinar(s, &cfg, ac); } }
                let q = hora(dados().join("papel.json"));
                let tl = telas();
                let mudou = !ts.is_empty() && (tl.len() != ts.len() || tl.iter().zip(&ts).any(|(a, b)| *a != b.q) || !IsWindow(Some(ts[0].h)).as_bool());
                if q != lido || mudou || (cn.is_none() && !solta) {
                    lido = q;
                    let e = estado();
                    if e["tipo"] != "cena" { if matches!(e["tipo"].as_str(), Some("video" | "pagina")) { for s in sons.drain(..) { if let Some(p) = s.p { let _ = p.Shutdown(); } } for t in ts.drain(..) { papel::guardar_para_depois(move || { let h = t.h; drop(t); let _ = DestroyWindow(h); }); } } break; }
                    pausado = e["pausado"] == true;
                    let novo = e["arq"].as_str().unwrap_or("").to_string();
                    if (novo != arq || mudou || cn.is_none()) && !solta {
                        // a cena antiga fica na tela ate a nova estar pronta
                        let mut velhas = std::mem::take(&mut ts);
                        let mut antes = std::mem::take(&mut sons);
                        let trocou = novo != arq;
                        arq = novo;
                        let dir = Path::new(&arq).parent().map(|p| p.to_path_buf()).unwrap_or_default();
                        let id = dir.file_name().unwrap_or_default().to_string_lossy().to_string();
                        if trocou || cn.is_none() {
                            cn = None;
                            let t0 = agora();
                            match cena::placa().and_then(|g| Cena::abrir(g, &dir, comuns().as_deref(), &props(&id))) {
                                Ok(c) => { anotar(&format!("cena {id} pronta em {:.1}s", agora() - t0)); for e in c.erros.iter().take(8) { anotar(&format!("  sem: {e}")); } if c.quer_som() { ouvir(); } else { OUVINDO.store(false, Relaxed); } cn = Some(c); auto = 1.0; lento = 0.0; tocando = Value::Null; t = 0.0; foto = 2.0; ph = hora(props_arq()); }
                                Err(e) => { anotar(&format!("cena {id}: {e}")); fechar(&mut velhas, &mut antes); papel::limpar_velhas(); papel::reserva(&arq); break; }
                            }
                        }
                        let Some(p) = atras_dos_icones() else { anotar("nao achei a camada dos icones"); fechar(&mut velhas, &mut antes); std::thread::sleep(std::time::Duration::from_secs(3)); lido = None; cn = None; continue };
                        pai = p;
                        let g = cn.as_ref().unwrap().g.clone();
                        for q in telas() { match janela(&g, pai, q) { Ok(j) => ts.push(j), Err(e) => anotar(&format!("janela: {e}")) } }
                        if ts.is_empty() { papel::reserva(&arq); break; }
                        let (c, md) = (cn.as_mut().unwrap(), regras::s(&cfg, "encaixe"));
                        let (w, h) = tamanho(&telas(), &cfg);
                        let _ = c.quadro(w, h, 0.0, &md);
                        for x in &mut ts { c.mostrar(&x.r, (x.q.right - x.q.left) as u32, (x.q.bottom - x.q.top) as u32); if x.s.Present(0, DXGI_PRESENT(0)).is_ok() { crate::camada::mostrar(x.h, pai); x.vista = true; } }
                        fechar(&mut velhas, &mut antes);
                        papel::limpar_velhas();
                        for (p, v, id) in &cn.as_ref().unwrap().som { let mut o = None; if cfg["mudo"] == false && MFPCreateMediaPlayer(&HSTRING::from(p.as_os_str()), false, MFP_OPTION_NONE, None, None, Some(&mut o)).is_ok() { let s = Som { p: o, v: *v, id: *id }; if let Some(p) = &s.p { let _ = p.Play(); } afinar(&s, &cfg, ac); sons.push(s); } }
                    }
                }
                if hora(props_arq()) != ph { ph = hora(props_arq()); if let Some(c) = &mut cn { let d = Path::new(&arq).parent().unwrap_or(Path::new("")).to_path_buf(); let id = d.file_name().unwrap_or_default().to_string_lossy().to_string(); c.trocar_props(&d, &props(&id)); foto = t + 2.0; } }
                for s in &sons { if let Some(p) = &s.p { if ac < Ac::Pausar && p.GetState().is_ok_and(|e| e == MFP_MEDIAPLAYER_STATE_STOPPED) { let _ = p.SetPosition(&windows::core::GUID::zeroed(), &windows::Win32::System::Com::StructuredStorage::PROPVARIANT::from(0i64)); let _ = p.Play(); } } }
                // o motor desenha uma cena so: ela para quando nenhum monitor precisa dela
                let mut n = vg.ver(&tl, &cfg).into_iter().min().unwrap_or(Ac::Nada);
                if pausado || regras::clipe_na_mesa(pai) { n = n.max(Ac::Pausar); }
                if n != ac {
                    anotar(&format!("cena agora: {n:?}"));
                    for s in &sons { if let Some(p) = &s.p { let _ = if n >= Ac::Pausar { p.Pause() } else { p.Play() }; } afinar(s, &cfg, n); }
                    ac = n;
                    if ac == Ac::Parar && !solta { solta = true; fechar(&mut ts, &mut sons); cn = None; OUVINDO.store(false, Relaxed); let _ = InvalidateRect(Some(pai), None, true); }
                    if ac != Ac::Parar && solta { solta = false; }
                    ult = agora();
                }
            }
            let fps = regras::n(&cfg, "cena_fps", 60).clamp(10, 240) as f64;
            if ac >= Ac::Pausar || cn.is_none() { ult = agora(); let _ = MsgWaitForMultipleObjects(None, false, 125, QS_ALLINPUT); continue; }
            if agora() - hz_v > 5.0 { hz_v = agora(); hz = regras::hertz(); }
            // um quadro a cada tantas atualizacoes da tela: 60 numa tela de 75 ou 144 nao encaixa e treme
            let cada = (hz / fps - 0.3).round().clamp(1.0, 4.0);
            let quadro = cada / hz;
            // quem marca o tempo e a propria tela, no Present; aqui so segura se ela nao segurou
            let falta = ult + quadro * 0.6 - agora();
            if falta > 0.001 { let _ = MsgWaitForMultipleObjects(None, false, (falta * 1000.0).ceil() as u32, QS_ALLINPUT); if ult + quadro * 0.6 - agora() > 0.001 { continue; } }
            let ag = agora();
            // passos iguais: o tempo anda em atualizacoes inteiras da tela, e o que sobra volta quando passa de uma
            let real = (ag - ult).min(0.25);
            let mut passo = ((real * hz).round().max(1.0) / hz).min(0.25);
            sobra += real - passo;
            if sobra.abs() > 1.0 / hz { passo += sobra; sobra = 0.0; }
            t += passo.max(0.0) * regras::n(&cfg, "velocidade", 100).clamp(25, 200) as f64 / 100.0;
            ult = ag;
            let c = cn.as_mut().unwrap();
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            if let Some(q) = ts.iter().map(|t| t.q).find(|q| p.x >= q.left && p.x < q.right && p.y >= q.top && p.y < q.bottom) { c.rato = [(p.x - q.left) as f32 / (q.right - q.left) as f32, (p.y - q.top) as f32 / (q.bottom - q.top) as f32]; }
            c.botao = GetAsyncKeyState(1) < 0 && { let mut n = [0u16; 64]; let k = GetClassNameW(WindowFromPoint(p), &mut n); ["Progman", "WorkerW", "SysListView32", "SHELLDLL_DefView"].contains(&String::from_utf16_lossy(&n[..k as usize]).as_str()) };
            if c.quer_midia { let n = musica.get_or_insert_with(crate::midia::espiar).lock().unwrap().clone(); if n != tocando { c.midia(&n); tocando = n; } } else { musica = None; }
            for s in &mut sons { if let Some(v) = c.volume(s.id) { if (v - s.v).abs() > 0.004 { s.v = v; afinar(s, &cfg, ac); } } }
            if c.quer_som() { c.espectro.copy_from_slice(&*FAIXAS.lock().unwrap()); }
            let (w, h) = tamanho(&ts.iter().map(|t| t.q).collect::<Vec<_>>(), &cfg);
            let (w, h) = ((w as f32 * auto) as u32, (h as f32 * auto) as u32);
            let mut ruim = c.quadro(w, h, t, &regras::s(&cfg, "encaixe")).is_err();
            let fim = agora();
            gasto += fim - ag;
            for (i, x) in ts.iter_mut().enumerate() {
                c.mostrar(&x.r, (x.q.right - x.q.left) as u32, (x.q.bottom - x.q.top) as u32);
                let r = x.s.Present(if i == 0 { cada as u32 } else { 0 }, DXGI_PRESENT(0));
                ruim |= r.is_err();
                if !x.vista && r.is_ok() { x.vista = true; crate::camada::mostrar(x.h, pai); }
            }
            folga += agora() - fim;
            if ruim { // a placa de video reiniciou: monta tudo de novo
                falhas += 1;
                anotar("a placa de video parou; abrindo de novo");
                fechar(&mut ts, &mut sons); cn = None; lido = None;
                if falhas > 4 { papel::reserva(&arq); break; }
                std::thread::sleep(std::time::Duration::from_secs(1));
                continue;
            }
            conta += 1;
            // a placa nao acompanha ha 6 segundos seguidos (e nao e o processador): desenha um pouco menor. So na qualidade automatica
            if real > quadro * 1.4 && agora() - fim > (fim - ag) * 1.5 { lento += real; } else { lento = (lento - real * 1.5).max(0.0); }
            if lento > 6.0 && auto > 0.7 && regras::s(&cfg, "cena_res") == "auto" { auto = if auto > 0.9 { 0.85 } else { 0.7 }; lento = -4.0; anotar(&format!("placa ocupada: desenhando a {:.0}%", auto * 100.0)); }
            if ag - desde > 60.0 { let n = conta.max(1) as f64; anotar(&format!("{:.0} quadros por segundo (tela de {hz:.0}, um a cada {cada:.0}; processador {:.1} ms, placa e tela {:.1} ms)", n / (ag - desde), gasto / n * 1000.0, folga / n * 1000.0)); conta = 0; gasto = 0.0; folga = 0.0; desde = ag; falhas = 0; }
            if t > foto { foto = f64::MAX; if let Some((w, h, px)) = c.copia_da_tela() { papel::parado_da_cena(w as usize, h as usize, px); } }
        }
        fechar(&mut ts, &mut sons);
        drop(cn);
        OUVINDO.store(false, Relaxed);
        if !pai.is_invalid() { let _ = InvalidateRect(Some(pai), None, true); }
        let _ = gravar;
        sair
    }
}
unsafe fn afinar(s: &Som, c: &Value, a: Ac) { if let Some(p) = &s.p { let _ = p.SetVolume(regras::n(c, "volume", 50).clamp(0, 100) as f32 / 100.0 * s.v.clamp(0.0, 1.0)); let _ = p.SetMute(c["mudo"] != false || a >= Ac::Mudo); } }
