//! Fica quieto em segundo plano: teclas de atalho, troca automatica e as regras para os papeis do Wallpaper Engine.
use crate::regras::{self, Ac, Vigia};
use crate::{acoes, papel, reg};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering::Relaxed};
use std::time::Instant;
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::System::{Com::*, LibraryLoader::GetModuleHandleW, Threading::*};
use windows::Win32::UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*};

/// chave, nome, explicacao, modificadores e tecla de fabrica (1 Alt, 2 Ctrl, 4 Shift, 8 Windows; 0 sem tecla)
pub type Tecla = (&'static str, &'static str, &'static str, u32, u32);
pub const TECLAS: &[Tecla] = &[
    // papel de parede (0 a 5)
    ("leque", "Escolher no leque", "Mostra os papéis no meio da tela", 3, 0x57),
    ("prox", "Próximo papel de parede", "Troca na hora, sem abrir nada", 3, 0x27),
    ("ant", "Papel de parede anterior", "", 3, 0x25),
    ("sorte", "Um papel qualquer", "Sorteia entre os da lista", 3, 0x52),
    ("pausa", "Pausar ou continuar o papel", "Congela o papel de parede animado", 3, 0x50),
    ("mudo", "Som do papel de parede", "Só para papéis de parede com som", 3, 0x4d),
    // captura (6 a 12)
    ("print", "Print de uma área", "Escolhe um pedaço ou uma janela, com lápis e borrão", 0, 0x2c),
    ("print_tela", "Print da tela toda", "Copia e salva na hora", 2, 0x2c),
    ("print_janela", "Print da janela atual", "Só a janela da frente", 4, 0x2c),
    ("gravar", "Gravar a tela", "Aperte de novo para parar", 3, 0x47),
    ("gravar_area", "Gravar uma área", "Aperte de novo para parar", 7, 0x47),
    ("cor", "Conta-gotas", "Copia a cor de qualquer ponto da tela", 3, 0x43),
    ("clipe", "Salvar um clipe", "Guarda os últimos segundos do jogo ou da tela", 1, 0x79),
    // terminal (13 a 15)
    ("terminal", "Terminal suspenso", "Desce do topo da tela e some com a mesma tecla", 3, 0x54),
    ("terminal_novo", "Abrir o terminal", "", 0, 0),
    ("terminal_adm", "Terminal como administrador", "", 0, 0),
    // janelas (16 a 20)
    ("topo", "Fixar janela por cima", "A janela da frente fica acima das outras", 3, 0x46),
    ("centro", "Centralizar a janela", "", 0, 0),
    ("esquerda", "Janela na metade esquerda", "", 0, 0),
    ("direita", "Janela na metade direita", "", 0, 0),
    ("vidro", "Deixar a janela transparente", "Aperte de novo para voltar", 0, 0),
    // o app (21 a 27)
    ("app", "Abrir o Gustavo Customizer", "", 3, 0x56),
    ("dock", "Mostrar ou esconder o dock", "", 0, 0),
    ("barra", "Mostrar ou esconder a barra", "", 0, 0),
    ("ilha", "Mostrar ou esconder a ilha", "", 0, 0),
    ("icones", "Ícones da área de trabalho", "Mostra ou esconde", 0, 0),
    ("modo", "Trocar entre claro e escuro", "Barra, dock, ilha e este app", 0, 0),
    ("tarefas", "Gerenciador de tarefas", "", 0, 0),
    // sistema (28 a 34)
    ("tocar", "Tocar ou pausar a música", "", 0, 0),
    ("musica_prox", "Próxima música", "", 0, 0),
    ("musica_ant", "Música anterior", "", 0, 0),
    ("mic", "Microfone ligado ou mudo", "Vale para todos os programas", 0, 0),
    ("memoria", "Liberar memória", "", 0, 0),
    ("bloquear", "Bloquear o PC", "", 0, 0),
    ("apagar_tela", "Apagar o monitor", "Volta ao mexer o mouse", 0, 0),
    // abrir (35 a 53)
    ("abre:programas", "Programas", "A tela com todos os programas", 0, 0), ("abre:central", "Central de controle", "", 0, 0), ("abre:som", "Painel de som", "", 0, 0), ("abre:apps_fundo", "Apps em segundo plano", "A setinha da barra", 0, 0), ("abre:avisos", "Central de avisos do Windows", "", 0, 0),
    ("pg:geral", "Configurações do app", "Página Geral", 0, 0), ("pg:aparencia", "Aparência", "", 0, 0), ("pg:estilo", "Estilo", "Cores e formas de tudo", 0, 0), ("pg:animacoes", "Animações", "", 0, 0), ("pg:plugins", "Plugins", "", 0, 0), ("pg:visuais", "Visuais", "", 0, 0), ("pg:papel", "Biblioteca de papéis", "", 0, 0), ("pg:descobrir", "Descobrir papéis", "", 0, 0), ("pg:letras", "Letras", "", 0, 0), ("pg:galeria", "Galeria de clipes", "", 0, 0), ("pg:loja", "Loja", "", 0, 0), ("pg:atalhos", "Esta tela de atalhos", "", 0, 0), ("pg:otimizar", "Otimizar", "", 0, 0), ("abre:energia", "Menu de energia", "Reiniciar e desligar", 0, 0),
    // personalizar (54 a 63)
    ("faz:jeito_prox", "Próxima versão", "Mac, Cristal, Líquida e as outras", 0, 0), ("faz:prog_forma", "Trocar o formato dos Programas", "Passa pelos seis formatos", 0, 0), ("faz:dock_lado", "Trocar o lado do dock", "Embaixo, em cima, esquerda, direita", 0, 0), ("faz:visual_prox", "Próximo visual", "", 0, 0), ("faz:acento_prox", "Próxima cor de destaque", "", 0, 0), ("faz:icones_prox", "Próximo estilo de ícones", "", 0, 0), ("faz:anim_prox", "Próxima animação de minimizar", "", 0, 0), ("faz:solido", "Tirar a transparência", "De tudo. Aperte de novo para voltar", 0, 0), ("faz:vidro_geral", "Vidro fosco", "Liga ou desliga", 0, 0), ("faz:alttab", "Alt+Tab novo", "Liga ou desliga", 0, 0), ("faz:dock_nomes", "Nomes no dock", "Mostra ou esconde", 0, 0), ("faz:reiniciar", "Reiniciar a barra", "Se algo travar", 0, 0),
    // musica e som (64 a 72)
    ("faz:letra", "Letra da música", "Mostra ou esconde", 0, 0), ("faz:letra_mais", "Adiantar a letra", "0,25 s por aperto, só nesta música", 0, 0), ("faz:letra_menos", "Atrasar a letra", "0,25 s por aperto, só nesta música", 0, 0), ("faz:letra_procurar", "Procurar a letra de novo", "", 0, 0), ("faz:clipes", "Videoclipe da música", "Liga ou desliga", 0, 0), ("faz:vol_mais", "Aumentar o volume", "", 0, 0), ("faz:vol_menos", "Diminuir o volume", "", 0, 0), ("faz:mudo", "Som do PC mudo", "", 0, 0), ("faz:musica_mais", "Aumentar só a música", "", 0, 0), ("faz:musica_menos", "Diminuir só a música", "", 0, 0), ("faz:eq", "Próximo estilo do equalizador", "Normal, Grave, Voz, Agudo, Festa, Noite", 0, 0), ("faz:boost", "Boost da música", "Passa de 100%: +50, +100 e +200%", 0, 0), ("faz:perturbe", "Não perturbe", "", 0, 0),
    ("faz:painel", "Painel de captura", "Replay, gravação, clipe e print por cima do jogo", 3, 0x5a),
    // tela e janela (74 a 81)
    ("faz:brilho_mais", "Aumentar o brilho", "", 0, 0), ("faz:brilho_menos", "Diminuir o brilho", "", 0, 0), ("faz:bt", "Bluetooth", "Liga ou desliga", 0, 0), ("faz:aviao", "Modo avião", "Liga ou desliga", 0, 0), ("faz:fechar_janela", "Fechar a janela", "A que está na frente", 0, 0), ("faz:minimizar_janela", "Minimizar a janela", "Com a animação escolhida", 0, 0), ("faz:maximizar_janela", "Maximizar ou restaurar", "", 0, 0), ("faz:mostrar_mesa", "Mostrar a área de trabalho", "", 0, 0),
];
pub const GRUPOS: &[(&str, usize, usize)] = &[("Papel de parede", 0, 6), ("Print, gravação e clipes", 6, 13), ("Terminal", 13, 16), ("Janelas", 16, 21), ("Gustavo Customizer", 21, 28), ("Sistema", 28, 35), ("Abrir", 35, 54), ("Trocar o visual", 54, 66), ("Música e som", 66, 79), ("Captura no jogo", 79, 80), ("Tela e janelas", 80, 88)];
/// Atalhos criados pela pessoa: abrem um programa, pasta ou site.
pub fn meus(c: &Value) -> Vec<Value> { c["meus_atalhos"].as_array().cloned().unwrap_or_default() }
const MEUS: i32 = 200;
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const SOLTAR: u32 = WM_APP + 1;
const RELER: u32 = WM_APP + 2;
static FALTA: AtomicI32 = AtomicI32::new(0);
static OCUPADO: AtomicBool = AtomicBool::new(false);

pub fn tecla(c: &Value, k: &str) -> (u32, u32) {
    let p = TECLAS.iter().find(|t| t.0 == k).map_or((0, 0), |t| (t.3, t.4));
    if c["teclas"][k].is_array() { par(&c["teclas"][k]) } else { p }
}
pub fn par(v: &Value) -> (u32, u32) { (v[0].as_u64().unwrap_or(0) as u32, v[1].as_u64().unwrap_or(0) as u32) }
pub fn nome((m, v): (u32, u32)) -> String {
    if v == 0 { return "Nenhuma".into(); }
    let mut s = String::new();
    for (b, n) in [(8, "Win + "), (2, "Ctrl + "), (1, "Alt + "), (4, "Shift + ")] { if m & b != 0 { s += n; } }
    s + &match v { 0x25 => "Seta esquerda".into(), 0x26 => "Seta cima".into(), 0x27 => "Seta direita".into(), 0x28 => "Seta baixo".into(), 0x20 => "Espaço".into(), 0x21 => "Page Up".into(), 0x22 => "Page Down".into(), 0x23 => "End".into(), 0x24 => "Home".into(), 0x2c => "Print Screen".into(), 0x13 => "Pause".into(), 0x1b => "Esc".into(), 0x2d => "Insert".into(), 0x2e => "Delete".into(),
        0x30..=0x39 | 0x41..=0x5a => (v as u8 as char).to_string(), 0x60..=0x69 => format!("Num {}", v - 0x60), 0x70..=0x87 => format!("F{}", v - 0x6f),
        _ => unsafe { let mut b = [0u16; 40]; let n = GetKeyNameTextW((MapVirtualKeyW(v, MAPVK_VK_TO_VSC) << 16) as i32, &mut b); if n > 0 { String::from_utf16_lossy(&b[..n as usize]) } else { format!("Tecla {v}") } } }
}
fn janela() -> Option<HWND> { unsafe { FindWindowW(w!("VisualCleanFundo"), None).ok().filter(|h| !h.is_invalid()) } }
/// Enquanto a pessoa escolhe uma tecla nova, solta as atuais.
pub fn soltar() { if let Some(h) = janela() { unsafe { let _ = PostMessageW(Some(h), SOLTAR, WPARAM(0), LPARAM(0)); } } }
pub fn reler() { if let Some(h) = janela() { unsafe { let _ = PostMessageW(Some(h), RELER, WPARAM(0), LPARAM(0)); } } }
/// `GustavoCustomizer.exe --acao prox`: o mesmo que apertar o atalho.
pub fn pedir(a: &str) { let Some(i) = TECLAS.iter().position(|t| t.0 == a) else { return }; if janela().is_none() { ligar(); for _ in 0..30 { std::thread::sleep(std::time::Duration::from_millis(100)); if janela().is_some() { break; } } } if let Some(h) = janela() { unsafe { let mut p = 0; GetWindowThreadProcessId(h, Some(&mut p)); let _ = AllowSetForegroundWindow(p); let _ = PostMessageW(Some(h), WM_HOTKEY, WPARAM(i + 1), LPARAM(0)); } } }
pub fn aberto() -> bool { janela().is_some() }
pub fn ligar() { if janela().is_none() { if let Ok(e) = std::env::current_exe() { let _ = std::process::Command::new(e).arg("--fundo").spawn(); } } }

fn registrar(h: HWND, c: &Value) {
    let mut falhas = vec![];
    for (i, t) in TECLAS.iter().enumerate() {
        let (m, v) = tecla(c, t.0);
        unsafe {
            let _ = UnregisterHotKey(Some(h), i as i32 + 1);
            if v != 0 && c["atalhos"] != false && RegisterHotKey(Some(h), i as i32 + 1, HOT_KEY_MODIFIERS(m) | MOD_NOREPEAT, v).is_err() { falhas.push(t.0); }
        }
    }
    let mut falhas: Vec<String> = falhas.iter().map(|s| s.to_string()).collect();
    let l = meus(c);
    for i in 0..40 {
        unsafe {
            let _ = UnregisterHotKey(Some(h), MEUS + i);
            let Some(x) = l.get(i as usize) else { continue };
            let (m, v) = par(&x["tecla"]);
            if v != 0 && c["atalhos"] != false && RegisterHotKey(Some(h), MEUS + i, HOT_KEY_MODIFIERS(m) | MOD_NOREPEAT, v).is_err() { falhas.push(format!("meu{i}")); }
        }
    }
    let _ = std::fs::write(crate::ajustes::dados().join("teclas_ocupadas.json"), json!(falhas).to_string());
}
/// Os papeis que entram na troca automatica e nos atalhos.
fn lista(c: &Value) -> Vec<papel::Papel> {
    let de = regras::s(c, "lista_de");
    let l = papel::acervo();
    let f: Vec<papel::Papel> = l.iter().filter(|p| match de.as_str() { "meus" => !p.we, "we" => p.we, "videos" => p.tipo == papel::Tipo::Video, _ => true }).cloned().collect();
    if f.is_empty() { l } else { f }
}
/// d: 1 proximo, -1 anterior, 0 sorteio.
fn passo(d: i32) {
    let c = regras::ler();
    let l = lista(&c);
    if l.len() < 2 { return; }
    let at = papel::atual();
    let n = l.len() as i32;
    let mut i = l.iter().position(|p| p.arq.to_string_lossy() == at).map_or(if d < 0 { n } else { -1 }, |i| i as i32);
    for k in 0..n.min(6) {
        i = if d == 0 { let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |t| t.subsec_nanos() / 97 + k as u32 * 7919); let x = (t % n as u32) as i32; if x == i { (x + 1) % n } else { x } } else if k == 0 { (i + d).rem_euclid(n) } else { (i + d.signum()).rem_euclid(n) };
        if papel::aplicar(&l[i as usize]).is_ok() { return; }
    }
}
/// Troca numa linha separada; apertos seguidos se somam numa troca so.
fn trocar(d: i32) {
    if d != 0 { FALTA.fetch_add(d, Relaxed); }
    if OCUPADO.swap(true, Relaxed) { return; }
    std::thread::spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        if d == 0 { passo(0); }
        loop { let f = FALTA.swap(0, Relaxed); if f == 0 { break; } passo(f); }
        OCUPADO.store(false, Relaxed);
    });
}

struct Est { c: Value, hora: Option<std::time::SystemTime>, v: Vigia, ac: Ac, novo: (Ac, u32), troca: Instant, volta: u32, exe: Option<std::time::SystemTime>, discord: bool }
static mut S: Option<Est> = None;
#[allow(static_mut_refs)]
fn st() -> Option<&'static mut Est> { unsafe { S.as_mut() } }
pub fn hora_exe() -> Option<std::time::SystemTime> { std::env::current_exe().and_then(std::fs::metadata).and_then(|m| m.modified()).ok() }

pub fn abrir() {
    unsafe {
        let troca = std::env::args().any(|a| a == "--troca");
        if troca { std::thread::sleep(std::time::Duration::from_millis(800)); }
        let _m = CreateMutexW(None, false, w!("VisualClean_fundo"));
        if GetLastError() == ERROR_ALREADY_EXISTS { return; }
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let mut c = regras::ler();
        if c["clipe_no_papel"].is_null() { crate::barra::Cfg::ler().por(&[("clipe_onde", json!("papel"))]); regras::por("clipe_no_papel", json!(true)); c = regras::ler(); }
        let inst = GetModuleHandleW(None).unwrap();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: w!("VisualCleanFundo"), ..Default::default() });
        let h = CreateWindowExW(WS_EX_TOOLWINDOW, w!("VisualCleanFundo"), w!(""), WS_POPUP, 0, 0, 0, 0, None, None, Some(inst.into()), None).unwrap();
        inicio(&c);
        registrar(h, &c);
        if troca { crate::espera::dispensar(); } // a copia de antes e da versao antiga
        regras::ouvir_tela(h);
        let feito = c["discord_visto"] == true;
        S = Some(Est { c, hora: regras::hora(), v: Vigia::novo(), ac: Ac::Nada, novo: (Ac::Nada, 0), troca: Instant::now(), volta: 0, exe: hora_exe(), discord: feito });
        SetTimer(Some(h), 1, 500, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { DispatchMessageW(&m); }
    }
}
fn inicio(c: &Value) {
    let v = std::env::current_exe().ok().filter(|_| c["inicio"] != false).map(|e| reg::Val::Sz(format!("\"{}\" --fundo", e.display())));
    let _ = reg::por(reg::Raiz::U, RUN, "GustavoCustomizerPapel", v.as_ref());
}
fn apertou(i: usize) {
    let Some(t) = TECLAS.get(i) else { return };
    match t.0 {
        "leque" => eu(&["--seletor"]),
        "prox" => trocar(1), "ant" => trocar(-1), "sorte" => trocar(0),
        "pausa" => { let p = papel::estado()["pausado"] != true; papel::gravar("pausado", json!(p)); }
        "mudo" => { let c = regras::ler(); regras::por("mudo", json!(c["mudo"] == false)); }
        "print" => eu(&["--print", "area"]), "print_tela" => eu(&["--print", "tela"]), "print_janela" => eu(&["--print", "janela"]), "cor" => eu(&["--print", "cor"]),
        "gravar" => eu(&["--gravar"]), "gravar_area" => eu(&["--gravar", "area"]), "app" => eu(&[]), "clipe" => crate::clipador::clipar(),
        "faz:painel" => eu(&["--painel"]),
        k if k.starts_with("pg:") => eu(&["--pagina", &k[3..]]),
        k if k.starts_with("abre:") || k.starts_with("faz:") => a_barra(k.split_once(':').unwrap().1),
        k => acoes::fazer(k),
    }
}
/// Pede algo para a barra, que e outro processo. Varios pedidos seguidos entram em fila.
pub fn a_barra(p: &str) { use std::io::Write; if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(crate::ajustes::dados().join("pedido.txt")) { let _ = writeln!(f, "{p}"); } unsafe { if let Ok(h) = FindWindowW(w!("VisualCleanCasca"), w!("Barra")) { if !h.is_invalid() { let mut p = 0; GetWindowThreadProcessId(h, Some(&mut p)); let _ = AllowSetForegroundWindow(p); let _ = PostMessageW(Some(h), crate::casca::PEDIDO, WPARAM(0), LPARAM(0)); } } } }
/// Outro processo deste mesmo programa, podendo vir para a frente.
pub fn eu(a: &[&str]) {
    // o que ja esta aberto resolve na hora, sem abrir outro processo so para dar o recado
    if a.len() == 2 && a[0] == "--acao" && janela().is_some() { return pedir(a[1]); }
    if a == ["--painel"] { unsafe { if let Ok(h) = FindWindowW(w!("VisualCleanCasca"), w!("PainelCaptura")) { if !h.is_invalid() { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); return; } } } }
    if crate::espera::entregar(a) { return; }
    if let Ok(e) = std::env::current_exe() { if let Ok(p) = std::process::Command::new(e).args(a).env("GC_T0", crate::espera::agora()).spawn() { unsafe { let _ = AllowSetForegroundWindow(p.id()); } } } }
impl Est {
    fn tique(&mut self, h: HWND) {
        self.volta += 1;
        let q = regras::hora();
        if q != self.hora { self.hora = q; self.c = regras::ler(); inicio(&self.c); registrar(h, &self.c); }
        if self.volta % 10 == 4 { crate::espera::repor(); }
        if self.volta % 10 == 0 {
            if self.exe.is_some() && hora_exe().is_some_and(|x| Some(x) != self.exe) { // chegou versao nova
                if let Ok(e) = std::env::current_exe() { let _ = std::process::Command::new(e).args(["--fundo", "--troca"]).spawn(); }
                unsafe { let _ = DestroyWindow(h); }
                return;
            }
            papel::ligar_motor();
            if self.c["gr_on"] == true && !crate::clipador::rodando() { eu(&["--clipes"]); }
            if self.volta == 90 { std::thread::spawn(|| { // uma vez por versao: quantos papeis o nosso motor ainda nao abre
                let m = crate::ajustes::dados().join("papel_contado");
                if std::fs::read_to_string(&m).is_ok_and(|s| s == env!("CARGO_PKG_VERSION")) { return; }
                let l = papel::acervo();
                let n = |t| l.iter().filter(|p| p.tipo == t).count();
                let f: Vec<&str> = l.iter().filter(|p| p.tipo == papel::Tipo::Cena && !p.arq.parent().is_some_and(crate::cena::serve)).map(|p| p.id.as_str()).collect();
                papel::anotar(&format!("acervo: {} cenas, {} videos, {} paginas; cenas que nao abrem: {} {:?}", n(papel::Tipo::Cena), n(papel::Tipo::Video), n(papel::Tipo::Pagina), f.len(), f));
                let _ = std::fs::write(m, env!("CARGO_PKG_VERSION"));
            }); }
            if self.volta % 60 == 0 && !crate::win::tela_cheia() && crate::clipador::falta_prova() { eu(&["--clipes", "prova"]); }
        }
        if !self.discord && self.volta % 20 == 4 && crate::sons::discord_aberto() { self.discord = true; regras::por("discord_visto", json!(true)); std::thread::spawn(|| { crate::sons::arrumar(); }); }
        let e = papel::estado();
        if self.volta == 6 { papel::assumir(); std::thread::spawn(crate::ajustes::soltar_spotify); }
        if self.volta == 40 && e["tipo"] == "we" && papel::usa_we() { papel::acordar_we(); }
        // ele abre sozinho com o Windows e cobriria o nosso
        if (self.volta == 40 || self.volta == 160) && matches!(e["tipo"].as_str(), Some("cena" | "video" | "pagina")) && (papel::aberto("wallpaper64") || papel::aberto("wallpaper32")) { papel::deles(&["-control", "closeWallpaper"]); }
        // papel do Wallpaper Engine: quem desenha e ele, entao a regra vira um comando para ele
        if e["tipo"] == "we" {
            let mut a = self.v.ver(&regras::telas(), &self.c).into_iter().min().unwrap_or(Ac::Nada);
            if e["pausado"] == true || papel::camada().is_some_and(regras::clipe_na_mesa) { a = a.max(Ac::Pausar); }
            if a != self.novo.0 { self.novo = (a, 0); } else { self.novo.1 += 1; }
            if a != self.ac && self.novo.1 >= 1 {
                let o = std::mem::replace(&mut self.ac, a);
                std::thread::spawn(move || {
                    if o >= Ac::Pausar && a < Ac::Pausar { papel::mandar("play"); }
                    if o == Ac::Mudo { papel::mandar("unmute"); }
                    match a { Ac::Mudo => papel::mandar("mute"), Ac::Pausar => papel::mandar("pause"), Ac::Parar => papel::mandar("stop"), Ac::Nada => {} }
                });
            }
        } else { self.ac = Ac::Nada; }
        let min = regras::s(&self.c, "lista").parse::<u64>().unwrap_or(0);
        if min == 0 { self.troca = Instant::now(); } else if self.troca.elapsed().as_secs() >= min * 60 && e["pausado"] != true { self.troca = Instant::now(); trocar(if regras::s(&self.c, "ordem") == "sorteio" { 0 } else { 1 }); }
    }
}
extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_TIMER => { if let Some(s) = st() { s.tique(h); } }
            WM_HOTKEY => { if let Some(s) = st() { s.troca = Instant::now(); } if wp.0 as i32 >= MEUS { if let Some(x) = meus(&regras::ler()).get(wp.0 - MEUS as usize) { let a = x["alvo"].as_str().unwrap_or("").to_string(); if a.starts_with("plugin:") { a_barra(&a); } else { acoes::abrir(&a, ""); } } } else { apertou((wp.0 as usize).wrapping_sub(1)); } }
            SOLTAR => { for i in 0..TECLAS.len() { let _ = UnregisterHotKey(Some(h), i as i32 + 1); } for i in 0..40 { let _ = UnregisterHotKey(Some(h), MEUS + i); } }
            RELER => registrar(h, &regras::ler()),
            WM_POWERBROADCAST => { regras::energia_msg(wp, lp); return LRESULT(1); }
            WM_DESTROY => PostQuitMessage(0),
            _ => return DefWindowProcW(h, m, wp, lp),
        }
        LRESULT(0)
    }
}
