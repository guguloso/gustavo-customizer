//! Busca rapida no meio da tela: programas, comandos, contas e internet. Abre pela tecla Windows, Alt+Espaco ou a lupa.
use crate::{acoes, ajustes::dados, casca::*, hub, ic, midia::sem_acento, ui::*, win::{self, Foto}};
use serde_json::{json, Value};
use std::time::Instant;
use windows::Win32::{Foundation::RECT, Graphics::Direct2D::ID2D1Bitmap};

const W: f32 = 750.0;
const H: f32 = 476.0;
const M: f32 = 18.0; // sombra em volta
const TOPO: f32 = 64.0;
const PE: f32 = 42.0;
const LIN: f32 = 40.0;
const SEC: f32 = 30.0;
/// nome, outras palavras, icone, cor, o que faz
const CMDS: &[(&str, &str, char, u32, &str)] = &[
    ("Configurações do Gustavo Customizer", "ajustes opcoes painel", ic::GEAR, 0x8e8e93, "pg:geral"), ("Estilo", "cores tema dock barra ilha fonte", ic::FORMAS, 0xbf5af2, "pg:estilo"), ("Papel de parede", "wallpaper trocar leque", ic::IMAGEM, 0x30d158, "papel"),
    ("Painel de captura", "gravar clipe replay tela", ic::FILMADORA, 0xff375f, "painel"), ("Print de uma área", "screenshot captura", ic::CAMERA, 0x64d2ff, "acao:print"), ("Conta-gotas", "cor hex", ic::CONTA_GOTAS, 0xff9f0a, "acao:cor"),
    ("Todos os programas", "apps launchpad", ic::GRADE, 0x0a84ff, "programas"), ("Gerenciador de tarefas", "processos fechar cpu", ic::CPU, 0x30d158, "tarefas"), ("Central de controle", "wifi brilho bluetooth", ic::CENTRAL, 0x8e8e93, "central"),
    ("Animações", "janelas genio", ic::ONDA, 0xff4f8b, "pg:animacoes"), ("Plugins", "widgets relogio", ic::MAIS, 0x5e5ce6, "pg:plugins"), ("Letras", "lyrics musica", ic::MUSIC, 0xff375f, "pg:letras"), ("Atalhos de teclado", "bind tecla", ic::TECLADO, 0x8e8e93, "pg:atalhos"), ("Meus clipes", "galeria videos", ic::FILME, 0xff9f0a, "pg:galeria"), ("Otimizar o PC", "fps desempenho", ic::LIGHTNING, 0xffb340, "pg:otimizar"),
    ("Tocar ou pausar a música", "play pause spotify", ic::PLAY, 0x30d158, "tocar"), ("Próxima música", "pular skip", ic::AVANCA, 0x30d158, "proxima"), ("Som do PC mudo", "volume", ic::SOM_M, 0x8e8e93, "mudo"), ("Não perturbe", "silencio notificacoes", ic::LUA, 0x5e5ce6, "perturbe"), ("Liberar memória", "ram limpar", ic::MEMORY, 0x0a84ff, "acao:memoria"),
    ("Área de trabalho", "mostrar minimizar tudo", ic::DESKTOP, 0x0a84ff, "mostrar_mesa"), ("Configurações do Windows", "sistema", ic::WINDOWS, 0x0a84ff, "url:ms-settings:"), ("Explorador de Arquivos", "pastas", ic::PASTA, 0x64d2ff, "url:explorer.exe"), ("Lixeira", "apagados", ic::TRASH, 0x8e8e93, "lixeira"), ("Menu Iniciar do Windows", "start", ic::WINDOWS, 0x0a84ff, "iniciar"),
    ("Bloquear o PC", "travar sair", ic::CADEADO, 0x8e8e93, "bloquear"), ("Reiniciar o PC", "restart", ic::UNDO, 0xff9f0a, "pc_reiniciar"), ("Desligar o PC", "shutdown", ic::POWER, 0xff453a, "pc_desligar"), ("Reiniciar a barra", "travou", ic::UNDO, 0x8e8e93, "reiniciar"),
];
#[derive(Clone)] enum It { Sec(&'static str), App(usize), Cmd(usize), Conta(String, String), Web(String), Site(String) }
pub struct Busca { pub f: Folha, t: String, l: Vec<It>, sel: usize, rol: Fis, max: f32, op: Fis, fundo: Option<Foto>, bf: Option<ID2D1Bitmap>, abriu: Instant, lugar: (i32, i32), rato: (f32, f32), mexeu: bool, perdeu: Option<Instant> }
fn usos() -> Value { std::fs::read_to_string(dados().join("usos.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({})) }
/// Conta o uso, para o que a pessoa abre mais vir primeiro.
pub fn usar(k: &str) { let mut j = usos(); let n = j[k][0].as_u64().unwrap_or(0) + 1; j[k] = json!([n, std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())]); let _ = std::fs::write(dados().join("usos.json"), j.to_string()); }
fn peso(j: &Value, k: &str) -> f64 { let (n, q) = (j[k][0].as_f64().unwrap_or(0.0), j[k][1].as_f64().unwrap_or(0.0)); if n == 0.0 { return 0.0; } let d = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64()) - q) / 86400.0; n.sqrt() * 10.0 / (1.0 + d / 4.0) }
/// Quanto o nome combina com o que foi digitado; 0 nao combina.
fn nota(nome: &str, outras: &str, t: &str) -> f64 {
    if nome == t { return 100.0; }
    if nome.starts_with(t) { return 80.0; }
    if nome.split([' ', '-', '_', '.']).any(|p| p.starts_with(t)) { return 62.0; }
    let ini: String = nome.split([' ', '-']).filter_map(|p| p.chars().next()).collect();
    if t.len() > 1 && ini.starts_with(t) { return 55.0; }
    if nome.contains(t) { return 42.0; }
    if t.len() > 2 && t.split(' ').all(|p| nome.contains(p) || outras.contains(p)) { return 30.0; }
    if !outras.is_empty() && outras.split(' ').any(|p| p.starts_with(t)) { return 28.0; }
    if t.len() > 2 { let mut c = nome.chars(); if t.chars().filter(|x| *x != ' ').all(|x| c.any(|y| y == x)) { return 12.0; } }
    0.0
}
/// Conta simples: + - * / ^ % e parenteses, com virgula ou ponto.
fn conta(s: &str) -> Option<f64> {
    if !s.chars().any(|c| c.is_ascii_digit()) || !s.chars().any(|c| "+-*/^%x×÷(".contains(c)) { return None; }
    let v: Vec<char> = s.replace(',', ".").replace(['x', '×'], "*").replace('÷', "/").chars().filter(|c| !c.is_whitespace()).collect();
    struct P { v: Vec<char>, i: usize, n: u32 }
    impl P {
        fn ve(&self) -> char { *self.v.get(self.i).unwrap_or(&'\0') }
        fn soma(&mut self) -> Option<f64> { let mut a = self.vezes()?; while matches!(self.ve(), '+' | '-') { let o = self.ve(); self.i += 1; let b = self.vezes()?; if o == '+' { a += b } else { a -= b } } Some(a) }
        fn vezes(&mut self) -> Option<f64> { let mut a = self.pot()?; while matches!(self.ve(), '*' | '/') { let o = self.ve(); self.i += 1; let b = self.pot()?; if o == '*' { a *= b } else { a /= b } } Some(a) }
        fn pot(&mut self) -> Option<f64> { let a = self.um()?; if self.ve() == '^' { self.i += 1; return Some(a.powf(self.pot()?)); } Some(a) }
        fn um(&mut self) -> Option<f64> {
            self.n += 1; if self.n > 200 { return None; }
            if self.ve() == '-' { self.i += 1; return self.um().map(|v| -v); }
            let mut a = if self.ve() == '(' { self.i += 1; let a = self.soma()?; if self.ve() != ')' { return None; } self.i += 1; a } else { let k = self.i; while self.ve().is_ascii_digit() || self.ve() == '.' { self.i += 1; } self.v[k..self.i].iter().collect::<String>().parse().ok()? };
            while self.ve() == '%' { self.i += 1; a /= 100.0; }
            Some(a)
        }
    }
    let mut p = P { v, i: 0, n: 0 };
    let r = p.soma()?;
    (p.i == p.v.len() && r.is_finite()).then_some(r)
}
fn numero(v: f64) -> String { let s = format!("{:.6}", v); let s = s.trim_end_matches('0').trim_end_matches('.'); let (a, b) = s.split_once('.').unwrap_or((s, "")); let neg = a.starts_with('-'); let a = a.trim_start_matches('-'); let mut o = String::new(); for (k, c) in a.chars().enumerate() { if k > 0 && (a.len() - k) % 3 == 0 { o.push('.'); } o.push(c); } format!("{}{o}{}", if neg { "-" } else { "" }, if b.is_empty() { String::new() } else { format!(",{b}") }) }

impl Busca {
    pub fn nova() -> Busca { Busca { f: Folha::nova("Busca", true), t: String::new(), l: vec![], sel: 0, rol: Fis::nova(0.0, 420.0, 40.0), max: 0.0, op: Fis::nova(0.0, 700.0, 50.0), fundo: None, bf: None, abriu: Instant::now(), lugar: (0, 0), rato: (0.0, 0.0), mexeu: false, perdeu: None } }
    pub fn sumir(&mut self) { self.op.para(0.0); self.f.mostrar(false); self.fundo = None; self.bf = None; }
    pub fn fechar(&mut self) { self.op.alvo = 0.0; self.f.suja = true; }
    fn alt(i: &It) -> f32 { if matches!(i, It::Sec(_)) { SEC } else { LIN } }
    fn y_de(&self, k: usize) -> f32 { self.l[..k].iter().map(Self::alt).sum() }
    fn sob(&self, p: (f32, f32)) -> Option<usize> { if p.0 < M + 6.0 || p.0 > M + W - 6.0 || p.1 < M + TOPO + 1.0 || p.1 > M + H - PE { return None; } let mut y = M + TOPO + 6.0 - self.rol.v; for (k, i) in self.l.iter().enumerate() { let a = Self::alt(i); if p.1 >= y && p.1 < y + a { return (!matches!(i, It::Sec(_))).then_some(k); } y += a; } None }
    fn andar(&mut self, d: i32) { let n = self.l.len() as i32; let mut k = self.sel as i32; for _ in 0..n { k = (k + d).rem_euclid(n); if !matches!(self.l[k as usize], It::Sec(_)) { break; } } self.sel = k as usize; let (y, a, v) = (self.y_de(self.sel), LIN, H - TOPO - PE - 10.0); let topo = if self.sel > 0 && matches!(self.l[self.sel - 1], It::Sec(_)) { y - SEC } else { y }; if topo < self.rol.alvo { self.rol.alvo = topo; } if y + a > self.rol.alvo + v { self.rol.alvo = y + a - v; } self.rol.alvo = self.rol.alvo.clamp(0.0, self.max); }
}
fn filtrar(c: &mut Casca) {
    let j = usos();
    let b = &mut c.bus;
    let t = sem_acento(b.t.trim());
    let ap = c.progs.nomes();
    let mut l = vec![];
    if t.is_empty() {
        let mut v: Vec<(f64, usize)> = ap.iter().enumerate().map(|(k, a)| (peso(&j, &a.2), k)).collect();
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        if !v.is_empty() { l.push(It::Sec("Sugestões")); l.extend(v.iter().take(5).map(|x| It::App(x.1))); }
        l.push(It::Sec("Comandos"));
        l.extend((0..CMDS.len()).map(It::Cmd));
    } else {
        if let Some(v) = conta(b.t.trim()) { l.push(It::Sec("Conta")); l.push(It::Conta(b.t.trim().into(), numero(v))); }
        let mut v: Vec<(f64, It)> = ap.iter().enumerate().filter_map(|(k, a)| { let n = nota(&a.1, "", &t); (n > 0.0).then(|| (n + peso(&j, &a.2).min(18.0), It::App(k))) }).collect();
        v.extend(CMDS.iter().enumerate().filter_map(|(k, x)| { let n = nota(&sem_acento(x.0), x.1, &t); (n > 0.0).then(|| (n - 3.0 + peso(&j, x.4).min(12.0), It::Cmd(k))) }));
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        if !v.is_empty() { l.push(It::Sec("Resultados")); l.extend(v.into_iter().take(40).map(|x| x.1)); }
        l.push(It::Sec("Internet"));
        let q = b.t.trim();
        if q.contains('.') && !q.contains(' ') && q.rsplit('.').next().is_some_and(|x| x.len() > 1 && x.chars().take_while(|c| *c != '/').all(|c| c.is_ascii_alphabetic())) { l.push(It::Site(q.into())); }
        l.push(It::Web(q.into()));
    }
    b.l = l;
    b.sel = b.l.iter().position(|i| !matches!(i, It::Sec(_))).unwrap_or(0);
    b.max = (b.l.iter().map(Busca::alt).sum::<f32>() + 12.0 - (H - TOPO - PE)).max(0.0);
    b.rol.para(0.0);
    b.f.suja = true;
}
pub fn aberta(c: &Casca) -> bool { c.bus.f.vis && c.bus.op.alvo > 0.5 }
pub fn perdeu(c: &Casca) -> Option<Instant> { c.bus.perdeu }
pub fn alternar(c: &mut Casca) {
    if c.bus.perdeu.take().is_some_and(|t| t.elapsed().as_millis() < 350) { return; } // o proprio clique no botao ja fechou
    if c.bus.f.vis && c.bus.op.alvo > 0.5 { return fechar(c); }
    if c.progs.f.vis { c.progs.sumir(); }
    let t = win::principal();
    let vidro = c.cfg.b("vidro", true) && !solido();
    let b = &mut c.bus;
    let e = b.f.esc();
    let (w, h) = (((W + 2.0 * M) * e) as i32, ((H + 2.0 * M) * e) as i32);
    let (x, y) = (t.left + (t.right - t.left - w) / 2, t.top + ((t.bottom - t.top - h) as f32 * 0.36) as i32);
    b.lugar = (x, y);
    b.fundo = if vidro { win::foto(RECT { left: x, top: y, right: x + w, bottom: y + h }).map(|f| f.embacar(14)) } else { None };
    b.bf = None;
    b.t.clear();
    b.f.por(x, y, w, h);
    b.op.para(0.0); b.op.alvo = 1.0; b.f.op = 0.0; b.abriu = Instant::now(); b.mexeu = true;
    b.rato = b.f.cursor();
    c.progs.procurar();
    filtrar(c);
    c.bus.f.mostrar(true);
    quadro(c);
    win::no_topo(c.bus.f.h);
    win::focar(c.bus.f.h);
    c.bus.abriu = Instant::now();
    for ms in [60, 180] { c.em(ms, |c| if c.bus.f.vis && c.bus.op.alvo > 0.5 && c.menu.is_none() && win::frente() != c.bus.f.h { win::focar(c.bus.f.h); }); }
}
fn fechar(c: &mut Casca) { c.bus.op.alvo = 0.0; c.bus.f.suja = true; }
fn fazer(c: &mut Casca, k: usize) {
    let Some(i) = c.bus.l.get(k).cloned() else { return };
    if matches!(i, It::Sec(_)) { return; }
    fechar(c);
    match i {
        It::App(k) => { let Some(l) = c.progs.nomes().get(k).map(|a| a.2.clone()) else { return }; usar(&l); crate::programas::fora(l); }
        It::Cmd(k) => { let a = CMDS[k].4; usar(a); comando(c, a); }
        It::Conta(_, v) => { crate::captura::copiar_texto(c.bus.f.h, &v); c.dizer(&format!("{v} copiado")); }
        It::Web(q) => { acoes::abrir(&format!("https://www.google.com/search?q={}", hub::url(&q)), ""); }
        It::Site(q) => { acoes::abrir(&if q.contains("://") { q } else { format!("https://{q}") }, ""); }
        It::Sec(_) => {}
    }
}
fn comando(c: &mut Casca, a: &str) {
    use crate::midia::{manda, Cmd};
    match a {
        "tocar" => manda(Cmd::Tocar), "proxima" => manda(Cmd::Prox), "painel" => crate::fundo::eu(&["--painel"]),
        "iniciar" => win::teclas(&[windows::Win32::UI::Input::KeyboardAndMouse::VK_LWIN]), "lixeira" => { acoes::abrir("explorer.exe", "shell:RecycleBinFolder"); }
        "pc_reiniciar" => c.confirmar(true), "pc_desligar" => c.confirmar(false),
        a => if let Some(p) = a.strip_prefix("pg:") { c.pagina(p) } else if let Some(p) = a.strip_prefix("acao:") { crate::fundo::eu(&["--acao", p]) } else if let Some(p) = a.strip_prefix("url:") { acoes::abrir(p, ""); } else { c.fazer(a) },
    }
}
fn acoes_do(c: &mut Casca, k: usize, x: i32, y: i32) {
    match c.bus.l.get(k).cloned() {
        Some(It::App(a)) => crate::programas::menu_busca(c, a, x, y),
        Some(It::Sec(_)) | None => {}
        _ => c.abrir_menu(x, y, false, vec![("Abrir".into(), Some(Box::new(move |c: &mut Casca| fazer(c, k))))]),
    }
}
pub fn quadro(c: &mut Casca) -> bool {
    if !c.bus.f.vis { return false; }
    if c.bus.op.alvo > 0.5 && c.menu.is_none() && c.bus.abriu.elapsed().as_millis() > 1200 && win::tampa(win::frente()) { fechar(c); }
    if c.bus.op.alvo < 0.5 { c.bus.f.suja = true; }
    let ks: Vec<usize> = c.bus.l.iter().filter_map(|i| if let It::App(k) = i { Some(*k) } else { None }).take(24).collect();
    let n = c.progs.nomes().len();
    if crate::programas::chegou(c, &ks) { c.bus.f.suja = true; c.bus.mexeu = true; if c.progs.nomes().len() != n { filtrar(c); } }
    if !c.bus.f.suja { return false; }
    let b = &mut c.bus;
    let dt = b.f.dt();
    let rolou = b.rol.passo(dt, 0.2);
    let abre = b.op.passo(dt, 0.004);
    if b.op.alvo < 0.5 && b.op.v < 0.04 { b.sumir(); return true; }
    let v = b.op.v.clamp(0.0, 1.0);
    if !b.mexeu && !rolou && abre { b.f.op = v; b.f.andar(0, ((1.0 - v) * -10.0) as i32); b.f.suja = true; return true; } // so aparece ou some: a mesma imagem serve
    b.f.op = v;
    if b.f.mouse != b.rato && b.f.mouse.0 >= 0.0 { b.rato = b.f.mouse; if let Some(k) = b.sob(b.f.mouse) { b.sel = k; } }
    let es = estilo();
    let cor = crate::visual::hex(&c.cfg.s("prog_cor", "")).or(es.painel).unwrap_or(0x1b1b1e);
    let vd = if solido() { 1.0 } else { c.cfg.g("prog_opac").and_then(|v| v.as_f64()).map_or(if b.fundo.is_some() { 0.84 } else { 0.985 }, |v| v as f32) };
    let ap = c.progs.nomes();
    let png = c.progs.pngs();
    let abertos = c.dock.abertos();
    let mut bf = b.bf.take();
    let fl: *mut Folha = &mut b.f;
    let g = &*b;
    let chegando = unsafe { &mut *fl }.pintar(&mut c.ui, dt, |u, w, h| {
        u.fixo = true;
        u.carga = 6;
        let br = |a: f32| Cor(0xffffff, a);
        if bf.is_none() { bf = g.fundo.as_ref().and_then(|f| u.de_pontos(&f.px, f.w, f.h)); }
        let q = r(M, M, W, H);
        let z = 14.0 * es.canto;
        for k in 0..9 { let k = k as f32 * 1.8; u.ret(r(q.x - k, q.y - k * 0.5 + 2.0, q.w + 2.0 * k, q.h + 1.5 * k), z + k, Cor(1, 0.026)); }
        if let Some(b) = &bf { let t = u.tinta_foto(b, r(0.0, 0.0, w, h), 1.0); u.ret_com(q, z, t.as_ref()); }
        u.ret(q, z, Cor(cor, vd));
        // campo
        u.ico(q.x + 28.0, q.y + TOPO / 2.0, 19.0, ic::LUPA_B, br(0.6));
        let lt = q.w - 190.0;
        if g.t.is_empty() { u.txt(r(q.x + 50.0, q.y, lt, TOPO), "Buscar apps, comandos ou fazer uma conta", 18.0, 500, br(0.42), Al::E); } else { u.txt(r(q.x + 50.0, q.y, lt, TOPO), &g.t, 18.0, 500, br(0.98), Al::E); }
        let l = u.larg(&g.t, 18.0, 500).min(lt);
        u.ret(r(q.x + if g.t.is_empty() { 47.0 } else { 51.0 } + l, q.y + TOPO / 2.0 - 11.0, 1.8, 22.0), 0.9, Cor(acento(), 1.0));
        let tecla = |u: &mut Ui, x: f32, y: f32, t: &str| -> f32 { let l = u.larg(t, 11.0, 600) + 13.0; let k = r(x - l, y - 10.0, l, 20.0); u.ret(k, 5.0, br(0.09)); u.borda(k, 5.0, br(0.12), 1.0); u.txt(k, t, 11.0, 600, br(0.72), Al::C); x - l };
        tecla(u, q.x + q.w - 20.0, q.y + TOPO / 2.0, "Esc");
        u.ret(r(q.x, q.y + TOPO, q.w, 1.0), 0.0, br(0.1));
        // lista
        let area = r(q.x, q.y + TOPO + 1.0, q.w, q.h - TOPO - PE - 1.0);
        u.recortar(area);
        let mut y = q.y + TOPO + 6.0 - g.rol.v;
        for (k, i) in g.l.iter().enumerate() {
            let a = Busca::alt(i);
            if y + a < area.y || y > area.y + area.h { y += a; continue; }
            if let It::Sec(s) = i { u.txt(r(q.x + 18.0, y + 4.0, 300.0, a - 4.0), s, 12.0, 600, br(0.5), Al::E); y += a; continue; }
            if k == g.sel { u.ret(r(q.x + 8.0, y + 1.0, q.w - 16.0, a - 2.0), 9.0, br(0.12)); }
            let cx = q.x + 28.0;
            let cy = y + a / 2.0;
            let lad = |u: &mut Ui, i: char, c: u32| { u.degrade(r(cx - 12.0, cy - 12.0, 24.0, 24.0), 7.0, Cor(mistura(c, 0xffffff, 0.14), 1.0), Cor(mistura(c, 0, 0.12), 1.0), true); u.ico(cx, cy, 13.5, i, br(1.0)); };
            let (n, s, d) = match i {
                It::Sec(_) => continue,
                It::App(a) => { let Some((n, _, l)) = ap.get(*a) else { y += LIN; continue }; if !png.get(*a).and_then(|p| p.as_ref()).is_some_and(|p| u.foto(&p.to_string_lossy(), r(cx - 14.0, cy - 14.0, 28.0, 28.0), 0.0)) { u.ret(r(cx - 12.0, cy - 12.0, 24.0, 24.0), 7.0, br(0.08)); } if abertos.iter().any(|x| crate::dock::casa(&x.0, &x.1, l) || x.1.eq_ignore_ascii_case(n)) { u.ret(r(cx - 3.0, y + LIN - 4.5, 6.0, 2.0), 1.0, br(0.55)); } (n.clone(), String::new(), "Aplicativo") }
                It::Cmd(k) => { let x = CMDS[*k]; lad(u, x.2, x.3); (x.0.to_string(), String::new(), "Comando") }
                It::Conta(c, v) => { lad(u, ic::CALCULADORA, 0xff9f0a); (v.clone(), format!("= {c}"), "Copiar") }
                It::Web(t) => { lad(u, ic::GLOBO, 0x0a84ff); (format!("Pesquisar “{t}”"), String::new(), "Google") }
                It::Site(t) => { lad(u, ic::LINK, 0x30d158); (format!("Abrir {t}"), String::new(), "Site") }
            };
            let ln = u.larg(&n, 14.0, 500).min(q.w - 220.0);
            u.txt(r(q.x + 52.0, y, ln + 4.0, a), &n, 14.0, 500, br(0.96), Al::E);
            if !s.is_empty() { u.txt(r(q.x + 62.0 + ln, y, q.w - 220.0 - ln, a), &s, 13.0, 500, br(0.45), Al::E); }
            u.txt(r(q.x + q.w - 150.0, y, 130.0, a), d, 12.5, 500, br(0.45), Al::D);
            y += a;
        }
        u.soltar();
        if g.max > 0.0 { let t = area.h * area.h / (area.h + g.max); u.ret(r(q.x + q.w - 5.0, area.y + 3.0 + (area.h - t - 6.0) * g.rol.v / g.max, 3.0, t), 1.5, br(0.16)); }
        // rodape
        let yp = q.y + q.h - PE;
        u.ret(r(q.x, yp, q.w, 1.0), 0.0, br(0.1));
        u.ico(q.x + 24.0, yp + PE / 2.0, 15.0, ic::SPARKLE, Cor(acento(), 0.95));
        u.txt(r(q.x + 40.0, yp, 220.0, PE), "Gustavo Customizer", 12.0, 600, br(0.5), Al::E);
        let mut x = tecla(u, q.x + q.w - 16.0, yp + PE / 2.0, "K") - 4.0;
        x = tecla(u, x, yp + PE / 2.0, "Ctrl") - 8.0;
        u.txt(r(x - 80.0, yp, 80.0, PE), "Ações", 12.5, 600, br(0.6), Al::D);
        x -= u.larg("Ações", 12.5, 600) + 14.0;
        u.ret(r(x, yp + 14.0, 1.0, PE - 28.0), 0.0, br(0.18));
        x = tecla(u, x - 14.0, yp + PE / 2.0, "Enter") - 8.0;
        let n = match g.l.get(g.sel) { Some(It::Conta(..)) => "Copiar", Some(It::Web(_)) => "Pesquisar", Some(It::Cmd(_)) => "Fazer", _ => "Abrir" };
        u.txt(r(x - 120.0, yp, 120.0, PE), n, 12.5, 600, br(0.96), Al::D);
        u.borda(q, z, Cor(es.borda.unwrap_or(0xffffff), if es.borda.is_some() { 0.9 } else { 0.16 }), 1.0);
        u.mao = g.sob(g.f.mouse).is_some();
        u.fixo = false;
    });
    b.bf = bf;
    b.mexeu = chegando || rolou;
    b.f.suja = chegando || rolou || abre;
    if v < 1.0 { b.f.andar(0, ((1.0 - v) * -10.0) as i32); }
    b.f.suja
}
pub fn entrada(c: &mut Casca, e: Ent, p: (f32, f32)) {
    if c.menu.is_some() && !matches!(e, Ent::Move | Ent::Sai) { return; }
    c.bus.mexeu = true;
    c.bus.f.suja = true;
    if c.bus.op.alvo < 0.5 { return; }
    match e {
        Ent::Sobe(Bt::E) => if let Some(k) = c.bus.sob(p) { fazer(c, k); } else if !r(M, M, W, H).tem(p) { fechar(c); },
        Ent::Sobe(Bt::D) => if let Some(k) = c.bus.sob(p) { let q = cursor(); acoes_do(c, k, q.0, q.1); },
        Ent::Roda(d) => { let b = &mut c.bus; b.rol.alvo = (b.rol.alvo - d * 90.0).clamp(0.0, b.max); }
        Ent::Letra('\u{b}') => { let b = &c.bus; let e = b.f.esc(); let (k, x, y) = (b.sel, b.lugar.0 + ((M + W - 230.0) * e) as i32, b.lugar.1 + ((M + TOPO + b.y_de(b.sel) - b.rol.v + LIN) * e) as i32); acoes_do(c, k, x, y); } // Ctrl+K
        Ent::Letra(x) => { let b = &mut c.bus; match x { '\u{8}' => { b.t.pop(); } '\u{7f}' => { while b.t.ends_with(' ') { b.t.pop(); } while !b.t.is_empty() && !b.t.ends_with(' ') { b.t.pop(); } } '\u{16}' => if let Some(t) = crate::paginas::colado() { b.t.push_str(t.lines().next().unwrap_or("")); }, x if !x.is_control() && b.t.chars().count() < 120 => b.t.push(x), _ => return } filtrar(c); }
        Ent::Tecla(t) => match t {
            0x1b => if c.bus.t.is_empty() { fechar(c) } else { c.bus.t.clear(); filtrar(c); },
            0x0d => { let k = c.bus.sel; fazer(c, k); }
            0x26 => c.bus.andar(-1), 0x28 => c.bus.andar(1), 0x09 => c.bus.andar(1),
            _ => {}
        },
        Ent::Perdeu if c.bus.abriu.elapsed().as_millis() > 400 => { if c.bus.op.alvo > 0.5 { c.bus.perdeu = Some(Instant::now()); } fechar(c) }
        _ => {}
    }
}
