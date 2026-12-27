//! As telas.
#[path = "papel_pg.rs"]
pub mod papel_pg;
#[path = "musicas_pg.rs"]
pub mod musicas_pg;
#[path = "clipes_pg.rs"]
pub mod clipes_pg;
#[path = "versoes_pg.rs"]
pub mod versoes_pg;
#[path = "visuais_pg.rs"]
pub mod visuais_pg;
#[path = "estilo_pg.rs"]
pub mod estilo_pg;
use crate::ajustes::{self, achar, Aj, Depois, Rec, LISTA};
use crate::{apps, barra, captura, energia, fundo, ic, regras, sons, terminal, memoria, msi, papel, pc::Pc, reg, ui::*, Correio, Msg};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Pg { Inicio, Versoes, Papel, Descobrir, Icones, Dock, Barra, Ilha, Janelas, Aparencia, Estilo, Animacoes, Programas, Letras, Plugins, Visuais, Loja, Captura, Clipes, Terminal, Atalhos, Otimizar, Energia, Memoria, Placas, Privacidade, Debloat, Junto, Geral }
use Pg::*;
const MENU: &[(&str, &[(Pg, char, &str)])] = &[
    ("", &[(Inicio, ic::HOUSE, "Início")]),
    ("Visual", &[(Versoes, ic::SPARKLE, "Versões"), (Aparencia, ic::PALETA, "Aparência"), (Estilo, ic::FORMAS, "Estilo"), (Animacoes, ic::ONDA, "Animações"), (Plugins, ic::MAIS, "Plugins"), (Visuais, ic::VARINHA, "Visuais"), (Papel, ic::IMAGEM, "Papel de parede"), (Descobrir, ic::GLOBO, "Descobrir"), (Icones, ic::IMAGEM, "Ícones"), (Dock, ic::APP_WINDOW, "Dock"), (Programas, ic::GRADE, "Programas"), (Barra, ic::BROWSER, "Barra de cima"), (Ilha, ic::PILL, "Dynamic Island"), (Letras, ic::MUSIC, "Letras"), (Janelas, ic::STACK, "Janelas")]),
    ("Ferramentas", &[(Captura, ic::CAMERA, "Print e gravação"), (Clipes, ic::FILME, "Clipes"), (Terminal, ic::TERMINAL, "Terminal"), (Atalhos, ic::TECLADO, "Atalhos"), (Loja, ic::VITRINE, "Loja Rust")]),
    ("Desempenho", &[(Otimizar, ic::LIGHTNING, "Otimizar"), (Energia, ic::GAUGE, "Processador"), (Memoria, ic::MEMORY, "Memória e limpeza"), (Placas, ic::GRAPHICS_CARD, "Placas (MSI)")]),
    ("Sistema", &[(Privacidade, ic::EYE_SLASH, "Privacidade"), (Debloat, ic::TRASH, "Debloat"), (Junto, ic::ROCKET, "Inicialização"), (Geral, ic::GEAR, "Geral")]),
];
/// O que a busca encontra, com outras palavras que a pessoa pode digitar.
const BUSCA: &[(Pg, usize, &str, &str)] = &[
    (Aparencia, 0, "Tema e cor de destaque", "acento cores claro escuro modo"), (Aparencia, 0, "Vidro e transparência", "blur fosco intensidade"),
    (Versoes, 0, "Trocar de versão", "estilo tema mac liquida cristal obsidiana porcelana aurora vidro lente onda barra unica alternativa"), (Versoes, 0, "Widgets de vidro", "relogio clima calendario musica area de trabalho"),
    (Visuais, 0, "Visuais por script", "tema script dock barra personalizar custom neon onda codigo javascript"), (Visuais, 1, "Visuais da comunidade", "hub compartilhar baixar tema pessoas"), (Loja, 0, "Loja de apps em Rust", "playstore instalar programa app zed alacritty rustdesk"), (Descobrir, 0, "Descobrir papéis de parede", "hub baixar wallhaven steam oficina motion nasa pexels animado foto site"), (Papel, 0, "Papéis de parede", "wallpaper engine wallhaven video link"), (Papel, 1, "Pausar papel em tela cheia", "jogo maximizada bateria desempenho regras"), (Papel, 1, "Volume e velocidade do papel", "som"), (Papel, 1, "Trocar papel sozinho", "playlist lista sorteio"), (Papel, 4, "Papel de parede de cada música", "musica spotify youtube videoclipe clipe 13 balas nebrugg artista"),
    (Icones, 0, "Trocar ícone de um programa", "ios app padrao imagem"), (Icones, 0, "Ícones na área de trabalho", "ios desktop"), (Icones, 0, "Trazer pacote de ícones", "fora zip png ico importar"), (Versoes, 1, "Barra de cima, dock e ilha", "lugar em cima transparente flutuante dynamic island mostra"), (Versoes, 1, "Botões da barra de baixo", "volume rede hora setinha tirar esconder"), (Versoes, 2, "O que a central mostra", "botoes cartoes partes"), (Versoes, 3, "Tirar ou pôr widgets", "hora clima musica calendario"), (Dock, 0, "Tamanho e zoom do dock", "espaço cantos distancia"), (Barra, 0, "O que aparece na barra", "relogio data segundos cpu rede busca som"), (Ilha, 0, "Letra da música e avisos", "lyrics notificação clima"), (Animacoes, 0, "Animação das janelas", "genio minimizar abrir fechar elastico onda"), (Animacoes, 3, "Criar a minha animação", "curva propria editor tempo"), (Animacoes, 4, "Velocidade das animações", "ritmo mola lento rapido"), (Janelas, 0, "Janelas transparentes e Alt+Tab", "vidro"), (Janelas, 0, "Tirar a transparência", "solido opaco explorador janela vidro"),
    (Estilo, 0, "Tema que segue a música ou o papel", "cor capa acento automatico"), (Estilo, 0, "Fonte e tamanho das letras", "tipografia"), (Estilo, 1, "Cor e lugar do dock", "lateral esquerda direita borda opacidade"), (Estilo, 2, "Cor, altura e ordem da barra", "flutuante itens posicao"), (Estilo, 3, "Cor e largura da ilha", "notch borda"), (Estilo, 4, "Cor dos menus e painéis", "central cantos"), (Programas, 0, "Formato da tela de programas", "launchpad lateral lista menu iniciar icones colunas"), (Letras, 0, "Letras das músicas", "lyrics lrc fontes tempo adiantar"), (Plugins, 0, "Plugins e widgets", "seelen rainmeter relogio calendario script area de trabalho"), (Plugins, 1, "Plugins da comunidade", "compartilhar baixar"),
    (Captura, 0, "Print da tela", "screenshot captura pasta foto recorte jpg png"), (Captura, 1, "Gravar a tela", "gravador gravacao video som audio microfone fps mp4 qualidade"), (Clipes, 0, "Meus clipes", "medal clipar video jogo cortar editar discord"), (Clipes, 1, "Clipar os últimos segundos", "medal obs replay gravar jogo qualidade 60 fps bitrate microfone"), (Captura, 0, "Conta-gotas", "cor hex rgb"), (Terminal, 0, "Tema do terminal", "cores fonte cursor"), (Terminal, 1, "Comandos prontos", "kit dns ip sfc ping"), (Terminal, 2, "Prompt e comandos curtos", "powershell perfil git"),
    (Atalhos, 0, "Teclas de atalho", "bind keybind hotkey teclado"), (Atalhos, 0, "Criar atalho para programa ou site", "bind abrir"),
    (Otimizar, 0, "Otimizar este PC", "fps jogos mouse"), (Energia, 0, "Plano de energia e núcleos", "cpu turbo parking"), (Memoria, 0, "Liberar memória e temporários", "ram limpar"), (Placas, 0, "Modo MSI", "gpu latencia"), (Privacidade, 0, "Privacidade", "telemetria anuncios"), (Debloat, 0, "Remover apps do Windows", "bloatware"), (Junto, 0, "Programas que abrem com o Windows", "startup inicializar"), (Geral, 0, "Discord sem som", "notificação mudo"), (Geral, 0, "Desfazer tudo e ponto de restauração", "backup"),
];

pub enum Acao { Prompt(bool, bool), Lote(Vec<&'static str>), Desfazer, Remover(Vec<String>), Temp, Hz(u32), ApagarClipe(std::path::PathBuf), ApagarVisual(String), ApagarPlugin(String), LigarPlugin(String), EstiloPadrao, InstalarApp(usize), TirarPapel(papel::Papel), Voltar(Vec<&'static str>), PontoRest }
struct Modal { titulo: String, texto: String, itens: Vec<String>, botao: String, perigo: bool, acao: Acao }

pub struct App {
    pub cor: Correio, pg: Pg, rol: HashMap<Pg, (f32, f32)>, pub outra: bool, exe: Option<std::time::SystemTime>, nova: Option<crate::atualiza::Nova>, pc: Option<Pc>, cfg: barra::Cfg, ligada: bool, admin: bool,
    modal: Option<Modal>, cores: Option<Cores>, feita: Option<(u64, u32)>, aviso: Option<(String, bool, Instant)>, estado: HashMap<&'static str, bool>, reiniciar: bool,
    uso: energia::Uso, mem: memoria::Mem, maiores: Vec<(String, u64, u32)>, planos: Vec<energia::Plano>, ops: HashMap<&'static str, Option<u32>>,
    placas: Vec<msi::Disp>, apps: Option<Result<Vec<apps::App>, String>>, marcados: HashSet<String>, junto: Vec<apps::Inicio>,
    temp: Option<(u64, u32)>, ocupado: Option<String>, papel: String, volta: u32,
    papeis: Option<Vec<papel::Papel>>, filtro: usize, usando: String, refoto: bool,
    pacs: Option<Vec<(String, Vec<std::path::PathBuf>)>>, aba: usize, pcfg: Value, cap: Option<Cap>, ocupadas: Vec<String>,
    rol_lado: f32, busca: String, campos: HashMap<&'static str, String>, dock_l: Vec<(String, String, String)>, escolhido: Option<usize>, cor_i: usize, fontes: Vec<&'static str>, wt: bool, hub: papel_pg::Hub, opcoes: bool, mus: musicas_pg::Mus, clp: clipes_pg::Clp, vis: visuais_pg::Vis, est: estilo_pg::Est, digita: bool, tira: Option<papel::Papel>,
}
#[derive(Clone, Copy, PartialEq)]
enum Cap { Tecla(&'static str), Meu(usize) }

const TEMAS: &[(&str, u32, u32, &str, &str, &str, &str)] = &[ // nome, cor 1, cor 2, acento, icones, ilha, modo
    ("Noite", 0x1c2a4a, 0x0a84ff, "Azul", "iOS", "musica", "escuro"), ("Rosa", 0x5a1030, 0xff4f8b, "Rosa", "Rosa", "musica", "escuro"), ("Fogo", 0x4a1606, 0xff7a2a, "Laranja", "Fogo", "musica", "escuro"),
    ("Aurora", 0x04302c, 0x30d158, "Verde", "Menta", "vidro", "escuro"), ("Preto e branco", 0x101012, 0x8e8e93, "Grafite", "Preto e branco", "preta", "escuro"), ("Lilás", 0x2a1a55, 0xbf5af2, "Roxo", "Lilás", "musica", "escuro"), ("Claro", 0x9db8dc, 0xf0f3f8, "Azul", "iOS", "vidro", "claro"),
];
const ACENTOS: &[(&str, u32)] = &[("Azul", 0x0a84ff), ("Roxo", 0xbf5af2), ("Rosa", 0xff4f8b), ("Laranja", 0xff9f0a), ("Verde", 0x30d158), ("Gelo", 0x8db8f5), ("Grafite", 0x98989d)];

fn gb(b: u64) -> String { let g = b as f64 / 1073741824.0; if g >= 1.0 { format!("{g:.1} GB").replace('.', ",") } else { format!("{:.0} MB", b as f64 / 1048576.0) } }

impl App {
    /// Pedido de outra janela: abre as opcoes do papel em uso.
    pub fn ir_opcoes(&mut self) { self.usando = papel::atual(); self.pg = Papel; self.aba = 3; self.outra = true; }
    fn pg_de(p: Option<&str>) -> Pg { match p { Some("papel" | "opcoes" | "musicas") => Papel, Some("descobrir") => Descobrir, Some("icones") => Icones, Some("aparencia") => Aparencia, Some("captura") => Captura, Some("galeria" | "galeria_ajustes") => Clipes, Some("visuais") => Visuais, Some("versoes" | "versoes-barra") => Versoes, Some("loja") => Loja, Some("terminal") => Terminal, Some("atalhos") => Atalhos, Some("dock") => Dock, Some("barra") => Barra, Some("ilha") => Ilha, Some("janelas") => Janelas, Some("otimizar") => Otimizar, Some("processador") => Energia, Some("memoria") => Memoria, Some("placas") => Placas, Some("privacidade") => Privacidade, Some("debloat") => Debloat, Some("inicializacao") => Junto, Some("geral") => Geral, Some("estilo") => Estilo, Some("animacoes") => Animacoes, Some("programas") => Programas, Some("letras") => Letras, Some("plugins") => Plugins, _ => Inicio } }
    /// Outra janela pediu uma pagina e esta ja estava aberta.
    pub fn ir(&mut self, p: &str) { self.modal = None; self.cores = None; if p == "opcoes" { return self.ir_opcoes(); } let g = Self::pg_de(Some(p)); self.entrar(g); if p == "musicas" { self.aba = 4; } if p == "versoes-barra" { self.aba = 1; } if p == "galeria_ajustes" { self.aba = 1; } self.outra = true; }
    pub fn novo(cor: Correio, pg: Option<String>) -> App {
        let op = pg.as_deref().map(|p| p == "opcoes");
        let mu = pg.as_deref() == Some("musicas");
        let vb = pg.as_deref() == Some("versoes-barra");
        let pg = Self::pg_de(pg.as_deref());
        let op = op == Some(true);
        let ga = std::env::args().any(|a| a == "--galeria_ajustes");
        let mut a = App { cor, pg, rol: HashMap::new(), outra: false, exe: crate::fundo::hora_exe(), nova: None, pc: None, cfg: barra::Cfg::ler(), ligada: barra::rodando(), admin: memoria::admin(), modal: None, cores: None, feita: None, aviso: None, estado: HashMap::new(), reiniciar: false,
            uso: Default::default(), mem: memoria::ler(), maiores: vec![], planos: vec![], ops: HashMap::new(), placas: vec![], apps: None, marcados: HashSet::new(), junto: vec![], temp: None, ocupado: None,
            papel: reg::sz(reg::Raiz::U, r"Control Panel\Desktop", "WallPaper").unwrap_or_default(), volta: 0, papeis: None, filtro: 0, usando: papel::atual(), refoto: false, pacs: None, aba: if op { 3 } else { 0 }, pcfg: regras::ler(), cap: None, ocupadas: vec![], rol_lado: 0.0, busca: String::new(), campos: HashMap::new(), dock_l: vec![], escolhido: None, cor_i: 0, fontes: vec![], wt: false, hub: Default::default(), opcoes: false, mus: Default::default(), clp: Default::default(), vis: Default::default(), est: Default::default(), digita: false,  tira: None };
        a.vestir();
        a.reler();
        a.entrar(pg);
        if mu { a.aba = 4; }
        if ga || vb { a.aba = 1; }
        a
    }
    /// Cor de destaque e tema deste app acompanham a barra.
    fn vestir(&self) { let segue = (self.cfg.s("tema_segue", "nada") != "nada").then(|| std::fs::read_to_string(ajustes::dados().join("tema_cor.txt")).ok()).flatten().and_then(|c| crate::visual::hex(c.trim())); aparencia(segue.unwrap_or(cor_de(&self.cfg.s("acento", "Azul"))), self.cfg.s("modo", "escuro") == "claro"); }
    fn reler(&mut self) { for a in LISTA { self.estado.insert(a.id, a.ligado()); } }
    fn entrar(&mut self, p: Pg) {
        self.pg = p;
        if self.cap.take().is_some() { fundo::reler(); }
        self.aba = 0;
        self.mus_sair();
        self.clp_sair();
        self.pcfg = regras::ler();
        match p {
            Atalhos | Captura => self.ler_ocupadas(),
            Visuais => { self.cfg = barra::Cfg::ler(); self.vis_entrar(); }
            Loja => self.loja_entrar(),
            Estilo | Animacoes | Programas | Letras | Plugins => self.est_entrar(),
            Clipes => { self.ler_ocupadas(); self.clp_entrar(); }
            Terminal => { self.fontes = terminal::fontes(); self.wt = terminal::tem_wt(); self.ler_ocupadas(); }
            Icones => { self.cfg = barra::Cfg::ler(); self.ler_dock(); }
            Otimizar | Privacidade => self.reler(),
            Energia => self.energia_ler(),
            Memoria => { self.maiores = memoria::maiores(7); if self.temp.is_none() { self.cor.fundo(|c| { let (b, n) = apps::temporarios(false); c.manda(Msg::Temp(b, n)); }); } }
            Placas => self.placas = msi::listar(),
            Debloat => if self.apps.is_none() { self.cor.fundo(|c| c.manda(Msg::Apps(apps::listar()))); },
            Junto => self.junto = apps::inicio(),
            Descobrir => self.hub_entrar(),
            Papel => { self.usando = papel::atual(); self.pcfg = regras::ler(); self.ler_ocupadas(); self.procurar(); }
            _ => self.cfg = barra::Cfg::ler(),
        }
    }
    fn energia_ler(&mut self) {
        use energia::Op::*;
        self.planos = energia::planos();
        for (n, o) in [("parque", Parque), ("min", Minimo), ("max", Maximo), ("turbo", Turbo), ("usb", Usb), ("pcie", Pcie)] { self.ops.insert(n, energia::ler(o)); }
    }
    /// O arquivo do programa mudou no disco e ninguem esta no meio de nada.
    pub fn trocado(&self) -> bool { self.ocupado.is_none() && self.modal.is_none() && self.cores.is_none() && self.pg != Clipes && self.exe.is_some() && crate::fundo::hora_exe().is_some_and(|x| Some(x) != self.exe) }
    pub fn nome_pg(&self) -> &'static str { match self.pg { Papel => "papel", Descobrir => "descobrir", Icones => "icones", Aparencia => "aparencia", Captura => "captura", Clipes => "galeria", Visuais => "visuais", Versoes => "versoes", Estilo => "estilo", Animacoes => "animacoes", Programas => "programas", Letras => "letras", Plugins => "plugins", Loja => "loja", Terminal => "terminal", Atalhos => "atalhos", Dock => "dock", Barra => "barra", Ilha => "ilha", Janelas => "janelas", Otimizar => "otimizar", Energia => "processador", Memoria => "memoria", Placas => "placas", Privacidade => "privacidade", Debloat => "debloat", Junto => "inicializacao", Geral => "geral", _ => "inicio" } }
    pub fn tique(&mut self) -> bool {
        self.volta += 1;
        let l = barra::rodando();
        let mudou = l != self.ligada;
        self.ligada = l;
        if self.pg == Clipes { return self.clp_tique(); }
        if self.cfg.s("tema_segue", "nada") != "nada" { let c = std::fs::read_to_string(ajustes::dados().join("tema_cor.txt")).unwrap_or_default(); if c != self.campos.get("tema_cor").cloned().unwrap_or_default() { self.campos.insert("tema_cor", c); self.vestir(); self.est_tique(); return true; } }
        if matches!(self.pg, Plugins | Letras) { return self.est_tique(); }
        if self.pg == Visuais { if self.aba == 0 && self.volta % 2 == 0 { self.vis_ler(false); } return true; }
        if self.pg == Energia { self.uso.medir(); return true; }
        if self.pg == Memoria { self.mem = memoria::ler(); if self.volta % 3 == 0 { self.maiores = memoria::maiores(7); } return true; }
        mudou || self.aviso.is_some()
    }
    /// Devolve true quando a tecla foi usada aqui (escolhendo um atalho).
    pub fn tecla(&mut self, k: u16) -> bool {
        use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState;
        let Some(c) = self.cap else { if self.cores.is_some() { if k == 27 { self.cores = None; self.outra = true; } else if k == 13 { self.usar_cor(); } return k == 27; } if k == 27 { self.modal = None; } return !self.digita && self.clp_tecla(k) };
        if matches!(k, 0x10..=0x12 | 0x5b | 0x5c | 0xa0..=0xa5) { return true; } // ainda segurando Ctrl, Alt...
        let ap = |v: i32| unsafe { GetKeyState(v) } < 0;
        let m = ap(0x12) as u32 | (ap(0x11) as u32) << 1 | (ap(0x10) as u32) << 2 | ((ap(0x5b) || ap(0x5c)) as u32) << 3;
        if m == 0 && k == 27 { self.cap = None; fundo::reler(); return true; }
        self.ligar_tecla(c, m, k as u32);
        true
    }
    /// O Print Screen so avisa quando a tecla sobe.
    pub fn tecla_sobe(&mut self, k: u16) -> bool { use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState; let Some(c) = self.cap.filter(|_| k == 0x2c) else { return false }; let ap = |v: i32| unsafe { GetKeyState(v) } < 0; self.ligar_tecla(c, ap(0x12) as u32 | (ap(0x11) as u32) << 1 | (ap(0x10) as u32) << 2, 0x2c); true }
    fn ligar_tecla(&mut self, c: Cap, m: u32, k: u32) {
        let livre = (0x70..=0x87).contains(&k) || k == 0x2c || k == 0x13 || (0xa6..=0xb7).contains(&k);
        let tirar = m == 0 && k == 8; // Backspace deixa sem atalho
        if m & 0b1011 == 0 && !livre && !tirar { self.dizer("Use junto com Ctrl, Alt ou Windows, ou uma tecla F".into(), false); return; }
        let v = if tirar { json!([0, 0]) } else { json!([m, k]) };
        let meus = fundo::meus(&self.pcfg);
        if !tirar {
            let outra = fundo::TECLAS.iter().find(|t| c != Cap::Tecla(t.0) && fundo::tecla(&self.pcfg, t.0) == (m, k)).map(|t| t.1.to_string()).or_else(|| meus.iter().enumerate().find(|(i, x)| c != Cap::Meu(*i) && fundo::par(&x["tecla"]) == (m, k)).map(|(_, x)| x["nome"].as_str().unwrap_or("").to_string()));
            if let Some(o) = outra { self.dizer(format!("Já é o atalho de: {o}"), false); return; }
        }
        self.cap = None;
        match c {
            Cap::Tecla(n) => { let mut t = self.pcfg["teclas"].clone(); if !t.is_object() { t = json!({}); } t[n] = v; self.pap("teclas", t); }
            Cap::Meu(i) => { let mut l = meus; if let Some(x) = l.get_mut(i) { x["tecla"] = v; } self.pap("meus_atalhos", json!(l)); }
        }
        fundo::reler();
        self.cor.fundo(|c| { std::thread::sleep(std::time::Duration::from_millis(900)); c.manda(Msg::Teclas); });
    }
    fn ler_dock(&mut self) { self.dock_l = std::fs::read_to_string(ajustes::dados().join("icones_dock.json")).ok().and_then(|s| serde_json::from_str::<Vec<Value>>(&s).ok()).unwrap_or_default().iter().map(|v| { let t = |k: &str| v[k].as_str().unwrap_or("").to_string(); (t("ch"), t("nome"), t("png")) }).collect(); }
    fn ler_ocupadas(&mut self) { self.ocupadas = std::fs::read_to_string(ajustes::dados().join("teclas_ocupadas.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(); }
    fn pap(&mut self, k: &str, v: Value) { regras::por(k, v); self.pcfg = regras::ler(); fundo::ligar(); }
    pub fn chegou(&mut self, m: Msg) {
        match m {
            Msg::Est(m) => self.est_chegou(m),
            Msg::Pc(p) => self.pc = Some(*p),
            Msg::Apps(a) => self.apps = Some(a),
            Msg::Temp(b, n) => self.temp = Some((b, n)),
            Msg::Aviso(s, ok) => { self.ocupado = None; self.dizer(s, ok); self.mem = memoria::ler(); if self.pg == Papel { self.usando = papel::atual(); self.papel = reg::sz(reg::Raiz::U, r"Control Panel\Desktop", "WallPaper").unwrap_or_default(); self.refoto = true; self.procurar(); } }
            Msg::Removido(id, r) => { match r { Ok(()) => { self.marcados.remove(&id); if let Some(Ok(a)) = &mut self.apps { a.retain(|x| x.id != id); } } Err(e) => { self.marcados.remove(&id); self.dizer(format!("Não saiu: {}", e.lines().next().unwrap_or("erro")), false) } } }
            Msg::Dock => self.ler_dock(),
            Msg::Acorda => {}
            Msg::Clipes(m) => self.clp_chegou(m),
            Msg::Vis(m) => self.vis_chegou(m),
            Msg::Mus(m) => self.mus_chegou(m),
            Msg::Hub(m) => self.hub_chegou(m),
            Msg::Teclas => self.ler_ocupadas(),
            Msg::Papeis(l) => self.papeis = Some(l),
            Msg::Pacote(p) => { self.pacs = None; self.cfgp(&[("pacote_icones", json!(p))]); self.cor.fundo(|c| for _ in 0..4 { std::thread::sleep(std::time::Duration::from_millis(500)); c.manda(Msg::Dock); }); }
            Msg::Baixando(t) => self.ocupado = Some(t),
            Msg::Nova(n) => { self.ocupado = None; self.dizer(format!("Versão {} disponível. Clique em Atualizar", crate::atualiza::curta(&n.versao)), true); self.nova = Some(n); }
            Msg::Fim => { self.ocupado = None; self.dizer("Pronto. Para ter algum de volta, use a Microsoft Store".into(), true); }
        }
    }
    fn dizer(&mut self, s: String, ok: bool) { self.aviso = Some((s, ok, Instant::now())); }
    fn cfgp(&mut self, m: &[(&str, Value)]) {
        self.cfg.por(m);
        self.vestir();
        if !self.ligada { self.dizer("Guardado. Vale quando a barra estiver ligada".into(), true); }
    }

    fn por(&mut self, a: &'static Aj, on: bool) {
        match a.por(on) {
            Ok(()) => { if a.depois == Depois::Reiniciar { self.reiniciar = true; self.dizer("Pronto. Vale depois de reiniciar o PC".into(), true); } else if a.depois == Depois::Explorador { self.dizer("Pronto. Vale depois de sair e entrar na conta".into(), true); } }
            Err(e) => self.dizer(format!("Não mudou: {e}"), false),
        }
        self.estado.insert(a.id, a.ligado());
    }
    fn indicados(&self, g: &[&str]) -> Vec<&'static Aj> {
        let Some(p) = &self.pc else { return vec![] };
        LISTA.iter().filter(|a| g.contains(&a.grupo) && matches!((a.rec)(p), Rec::Sim(_))).collect()
    }

    fn agir(&mut self, a: Acao) {
        match a {
            Acao::Lote(ids) => { let (mut ok, mut e) = (0, vec![]);
                for i in ids { if let Some(a) = achar(i) { match a.por(true) { Ok(()) => { ok += 1; self.reiniciar |= a.depois == Depois::Reiniciar; } Err(x) => e.push(format!("{}: {x}", a.nome)) } } }
                self.reler();
                if e.is_empty() { self.dizer(format!("{ok} {}{}", if ok == 1 { "ajuste aplicado" } else { "ajustes aplicados" }, if self.reiniciar { ". Reinicie o PC para completar" } else { "" }), true) } else { self.dizer(format!("{ok} aplicados, {} não. {}", e.len(), e[0]), false) } }
            Acao::Voltar(ids) => { let mut e = 0; for i in ids { if let Some(a) = achar(i) { if a.ligado() && a.por(false).is_err() { e += 1; } } } self.reler(); self.dizer(if e == 0 { "Tudo desta tela voltou ao que era".into() } else { format!("{e} não voltaram") }, e == 0); }
            Acao::Desfazer => { let e = desfazer_tudo();
                self.reler(); self.placas = msi::listar(); self.reiniciar = true;
                self.dizer(if e == 0 { "Tudo voltou ao original. Reinicie o PC para completar".into() } else { format!("{e} itens não voltaram. Abra como administrador e tente de novo") }, e == 0); }
            Acao::Remover(v) => { self.ocupado = Some("Removendo...".into()); self.cor.fundo(move |c| { for i in v { let r = apps::remover(&i); c.manda(Msg::Removido(i, r)); } c.manda(Msg::Fim); }); }
            Acao::Temp => { self.ocupado = Some("Limpando...".into()); self.cor.fundo(|c| { let (b, n) = apps::temporarios(true); let (rb, rn) = apps::temporarios(false); c.manda(Msg::Temp(rb, rn)); c.manda(Msg::Aviso(format!("{} liberados em {n} arquivos", gb(b)), true)); }); }
            Acao::Hz(h) => match crate::pc::por_hz(h) { Ok(()) => { if let Some(p) = &mut self.pc { p.hz = h; } self.dizer(format!("Monitor em {h} Hz"), true) } Err(e) => self.dizer(format!("Não mudou: {e}"), false) },
            Acao::ApagarVisual(n) => self.vis_apagar(&n), Acao::ApagarPlugin(n) => self.pl_apagar(&n), Acao::LigarPlugin(n) => self.pl_ligar(&n, true), Acao::EstiloPadrao => self.est_padrao(),
            Acao::InstalarApp(k) => self.loja_instalar(k),
            Acao::ApagarClipe(p) => self.clp_apagar(p),
            Acao::TirarPapel(p) => self.tirar_papel(p),
            Acao::Prompt(p, c) => { match terminal::liberar_scripts().and_then(|_| terminal::perfil(p, c)) { Ok(()) => { self.pap("term_prompt", json!(p)); self.pap("term_curtos", json!(c)); self.dizer("Pronto. Abra um PowerShell novo".into(), true) } Err(e) => self.dizer(e, false) } }
            Acao::PontoRest => { self.ocupado = Some("Criando ponto de restauração...".into()); self.cor.fundo(|c| match ponto() { Ok(()) => c.manda(Msg::Aviso("Ponto de restauração criado".into(), true)), Err(e) => c.manda(Msg::Aviso(e, false)) }); }
        }
    }

    // moldura ---------------------------------------------------
    pub fn desenhar(&mut self, u: &mut Ui, w: f32, h: f32, hw: HWND) {
        let (rato, cl) = (u.mouse, u.clique);
        self.digita = u.foco.is_some();
        let (roda, preso) = (u.roda, u.preso);
        let caixa = self.modal.is_some() || self.cores.is_some();
        if caixa { u.mouse = (-1.0, -1.0); u.clique = false; u.roda = 0.0; }
        const L: f32 = 244.0;
        let ac = acento();
        // um brilho leve da cor de destaque no alto
        let fd = if claro() { 0xf2f2f6 } else { FUNDO };
        u.fixo = true;
        u.degrade(r(0.0, 0.0, w, 260.0), 0.0, Cor(mistura(fd, ac, if claro() { 0.13 } else { 0.10 }), 1.0), Cor(fd, 1.0), true);
        u.fixo = false;
        let lado = r(10.0, 10.0, L - 14.0, h - 20.0);
        u.ret(lado, 18.0, Cor(LADO, 0.92));
        u.borda(lado, 18.0, Cor(BR, 0.06), 1.0);
        u.degrade(r(24.0, 22.0, 26.0, 26.0), 8.0, Cor(mistura(ac, 0xffffff, 0.25), 1.0), Cor(mistura(ac, 0x000001, 0.2), 1.0), false);
        u.ico(37.0, 35.0, 15.0, ic::SPARKLE, Cor(if luz(ac) > 0.7 { 1 } else { 0xfffffe }, 1.0));
        u.txt(r(60.0, 21.0, 160.0, 28.0), "Gustavo Customizer", 13.5, 700, Cor(BR, 0.96), Al::E);
        let ld = r(L - 40.0, 22.0, 24.0, 26.0);
        if u.area(ld).1 { match barra::ligar(!self.ligada) { Ok(()) => self.dizer(if self.ligada { "Desligando a barra..." } else { "Ligando a barra..." }.into(), true), Err(e) => self.dizer(e, false) } }
        u.ico(ld.x + 12.0, 35.0, 16.0, ic::POWER, Cor(if self.ligada { VERDE } else { 0x8e8e93 }, 1.0));
        let mut b = std::mem::take(&mut self.busca);
        let bq = u.campo(id("busca"), r(20.0, 60.0, L - 34.0, 34.0), &mut b, "Buscar ajuste", Some(ic::LUPA));
        self.busca = b;
        let corpo = r(10.0, 102.0, L - 14.0, h - 116.0);
        u.recortar(corpo);
        let sem = |s: &str| s.to_lowercase().chars().map(|c| match c { 'á' | 'à' | 'â' | 'ã' => 'a', 'é' | 'ê' => 'e', 'í' => 'i', 'ó' | 'ô' | 'õ' => 'o', 'ú' => 'u', 'ç' => 'c', c => c }).collect::<String>();
        let mut ir: Option<(Pg, usize)> = None;
        if self.busca.trim().is_empty() {
            let alt: f32 = MENU.iter().map(|g| 34.0 * g.1.len() as f32 + if g.0.is_empty() { 4.0 } else { 30.0 }).sum();
            if corpo.tem(u.mouse) { self.rol_lado = (self.rol_lado - u.roda * 90.0).clamp(0.0, (alt - corpo.h).max(0.0)); } else { self.rol_lado = self.rol_lado.min((alt - corpo.h).max(0.0)); }
            let mut y = corpo.y - u.mola(id("rol_lado"), self.rol_lado, 260.0, 32.0);
            for (t, g) in MENU {
                if !t.is_empty() { u.txt(r(26.0, y + 8.0, 150.0, 18.0), t, 11.0, 600, Cor(BR, 0.4), Al::E); y += 28.0; }
                for (p, i, n) in *g {
                    let q = r(18.0, y, L - 30.0, 32.0);
                    let (s, k) = u.area(q);
                    let sel = self.pg == *p;
                    let v = u.mola(id(n), if sel { 1.0 } else if s { 0.4 } else { 0.0 }, 420.0, 36.0);
                    if sel { u.ret(q, 9.0, Cor(ac, 0.17 * v)); } else { u.ret(q, 9.0, Cor(BR, 0.12 * v)); }
                    u.ico(36.0, y + 16.0, 17.0, *i, if sel { Cor(mistura(ac, if claro() { 1 } else { 0xfffffe }, 0.18), 1.0) } else { Cor(BR, 0.55 + 0.35 * v) });
                    u.txt(r(56.0, y, L - 76.0, 32.0), n, 13.0, if sel { 600 } else { 500 }, Cor(BR, if sel { 1.0 } else { 0.78 }), Al::E);
                    if k { ir = Some((*p, 0)); }
                    y += 34.0;
                }
                y += if t.is_empty() { 4.0 } else { 2.0 };
            }
        } else {
            let ps: Vec<String> = sem(&self.busca).split_whitespace().map(|s| s.to_string()).collect();
            let mut y = corpo.y;
            let nome = |p: Pg| MENU.iter().flat_map(|g| g.1).find(|x| x.0 == p).map_or(("", ic::GEAR), |x| (x.2, x.1));
            let mut n = 0;
            for (p, a, t, o) in BUSCA {
                let (pn, pi) = nome(*p);
                let tx = sem(&format!("{t} {o} {pn}"));
                if !ps.iter().all(|x| tx.contains(x.as_str())) || y > corpo.y + corpo.h { continue; }
                let q = r(18.0, y, L - 30.0, 46.0);
                let (s, k) = u.area(q);
                if s || n == 0 { u.ret(q, 9.0, Cor(BR, if s { 0.08 } else { 0.05 })); }
                u.ico(36.0, y + 23.0, 17.0, pi, Cor(ac, 1.0));
                u.txt(r(56.0, y + 6.0, L - 74.0, 18.0), t, 12.0, 600, Cor(BR, 0.95), Al::E);
                u.txt(r(56.0, y + 23.0, L - 74.0, 16.0), pn, 11.0, 400, Cor(BR, 0.5), Al::E);
                if k || n == 0 && bq == Some(true) { ir = Some((*p, *a)); }
                n += 1;
                y += 48.0;
            }
            if n == 0 { u.txt(r(26.0, y + 6.0, L - 50.0, 24.0), "Nada com esse nome", 12.5, 500, Cor(BR, 0.5), Al::E); }
        }
        u.soltar();
        if let Some((p, a)) = ir { self.entrar(p); self.aba = a; if p == Papel { self.aba = a; } self.busca.clear(); u.foco = None; u.pular(id("entra"), 0.0); u.clique = false; }
        // botoes da janela
        for k in 0..3 {
            let q = r(w - 138.0 + 46.0 * k as f32, 0.0, 46.0, 34.0);
            let (s, c) = u.area(q);
            u.mao = u.mao && !s;
            if s { u.ret(q, 0.0, Cor(if k == 2 { 0xc42b1c } else { BR }, if k == 2 { 1.0 } else { 0.09 })); }
            if k == 0 { u.ret(r(q.x + 18.0, 17.0, 10.0, 1.0), 0.0, Cor(BR, 0.8)); } else if k == 1 { u.borda(r(q.x + 18.0, 12.0, 10.0, 10.0), 1.5, Cor(BR, 0.8), 1.0); } else { let (a, b) = (q.x + 18.0, q.x + 28.0); u.risco((a, 12.0), (b, 22.0), Cor(BR, 0.85), 1.1); u.risco((b, 12.0), (a, 22.0), Cor(BR, 0.85), 1.1); }
            if c { unsafe { match k { 0 => { let _ = ShowWindow(hw, SW_MINIMIZE); } 1 => { let _ = ShowWindow(hw, if IsZoomed(hw).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }); } _ => { let _ = PostMessageW(Some(hw), WM_CLOSE, WPARAM(0), LPARAM(0)); } } } }
        }
        // conteudo com rolagem
        let area = r(L + 1.0, 38.0, w - L - 1.0, h - 38.0);
        let larg = (area.w - 60.0).min(900.0);
        let x = area.x + (area.w - larg) / 2.0;
        let (mut alvo, alt) = self.rol.get(&self.pg).copied().unwrap_or((0.0, 0.0));
        let max = (alt - area.h).max(0.0);
        if area.tem(u.mouse) { alvo -= u.roda * 110.0; }
        alvo = alvo.clamp(0.0, max);
        let v = u.mola(id("rol") ^ self.pg as u64, alvo, 260.0, 32.0);
        let en = u.mola(id("entra"), 1.0, 260.0, 26.0);
        u.recortar(area);
        let y0 = area.y + 6.0 - v + 14.0 * (1.0 - en);
        let tinha = self.modal.is_some() || self.cores.is_some();
        let fim = self.pagina(u, x, y0, larg);
        if (self.modal.is_some() || self.cores.is_some()) != tinha { self.outra = true; } // a caixa abriu: desenha ja, sem esperar o mouse mexer
        
        u.soltar();
        let alt = fim - y0 + 34.0;
        if (alt - self.rol.get(&self.pg).map_or(0.0, |a| a.1)).abs() > 0.5 { self.outra = true; }
        self.rol.insert(self.pg, (alvo, alt));
        if max > 0.0 { let t = (area.h * area.h / alt).max(40.0); u.ret(r(w - 7.0, area.y + (area.h - t) * v / max, 3.0, t), 1.5, Cor(BR, 0.18)); }

        if caixa { u.roda = roda; if u.preso.is_none() { u.preso = preso; } }
        if self.cores.is_some() { u.mouse = rato; u.clique = cl; self.roda_de_cor(u, w, h); }
        if self.modal.is_some() { u.mouse = rato; u.clique = cl; self.janelinha(u, w, h); }
        if let Some(o) = self.ocupado.clone() { self.faixa(u, L, w, h, &o, None); }
        else if let Some((s, ok, t)) = self.aviso.clone() { if t.elapsed().as_secs_f32() > 4.5 { self.aviso = None; } else { self.faixa(u, L, w, h, &s, Some(ok)); } }
    }
    fn faixa(&mut self, u: &mut Ui, l: f32, w: f32, h: f32, s: &str, ok: Option<bool>) {
        let t = (u.larg(s, 13.0, 500) + 60.0).min(w - l - 40.0);
        let q = r(l + (w - l - t) / 2.0, h - 62.0, t, 42.0);
        u.ret(q, 21.0, Cor(0x2a2b2e, 1.0));
        u.borda(q, 21.0, Cor(BR, 0.1), 1.0);
        let (i, c) = match ok { Some(true) => (ic::CHECK_CIRCLE, VERDE), Some(false) => (ic::WARNING, AMARELO), None => (ic::HOURGLASS, 0x64d2ff) };
        u.ico(q.x + 23.0, q.y + 21.0, 18.0, i, Cor(c, 1.0));
        u.txt(r(q.x + 40.0, q.y, t - 54.0, 42.0), s, 13.0, 500, Cor(BR, 0.95), Al::E);
    }
    fn janelinha(&mut self, u: &mut Ui, w: f32, h: f32) {
        let m = self.modal.take().unwrap();
        u.ret(r(0.0, 0.0, w, h), 0.0, Cor(0, 0.6));
        let l = 440.0;
        let ht = u.par(0.0, 0.0, l - 48.0, &m.texto, 13.0, 400, Cor(BR, 0.0));
        let vis = m.itens.len().min(8);
        let a = 58.0 + ht + if vis > 0 { 14.0 + 22.0 * vis as f32 + if m.itens.len() > 8 { 20.0 } else { 0.0 } } else { 0.0 } + 70.0;
        let q = r((w - l) / 2.0, (h - a) / 2.0, l, a);
        u.ret(q, 16.0, Cor(0x1d1e21, 1.0));
        u.borda(q, 16.0, Cor(BR, 0.1), 1.0);
        u.txt(r(q.x + 24.0, q.y + 18.0, l - 48.0, 26.0), &m.titulo, 16.0, 700, Cor(BR, 1.0), Al::E);
        u.par(q.x + 24.0, q.y + 52.0, l - 48.0, &m.texto, 13.0, 400, Cor(BR, 0.7));
        let mut y = q.y + 52.0 + ht + 14.0;
        for t in m.itens.iter().take(8) { u.bola(q.x + 29.0, y + 11.0, 2.0, Cor(BR, 0.5)); u.txt(r(q.x + 40.0, y, l - 64.0, 22.0), t, 12.5, 500, Cor(BR, 0.92), Al::E); y += 22.0; }
        if m.itens.len() > 8 { u.txt(r(q.x + 40.0, y, l - 64.0, 20.0), &format!("e mais {}", m.itens.len() - 8), 12.0, 400, Cor(BR, 0.5), Al::E); }
        let b = u.larg(&m.botao, 12.5, 600) + 36.0;
        let sim = u.botao(r(q.x + l - 24.0 - b, q.y + a - 52.0, b, 32.0), &m.botao, if m.perigo { 2 } else { 1 }, true);
        let nao = u.botao(r(q.x + l - 34.0 - b - 92.0, q.y + a - 52.0, 92.0, 32.0), "Cancelar", 0, true);
        if sim { u.clique = false; self.agir(m.acao); self.outra = true; } else if !nao { self.modal = Some(m); } else { self.outra = true; }
    }

    // pecas de pagina -------------------------------------------
    fn titulo(&self, u: &mut Ui, x: f32, y: f32, w: f32, t: &str, s: &str) -> f32 {
        u.txt(r(x, y, w, 34.0), t, 24.0, 700, Cor(BR, 1.0), Al::E);
        if s.is_empty() { return y + 48.0; }
        y + 38.0 + u.par(x, y + 38.0, w * 0.82, s, 13.0, 400, Cor(BR, 0.58)) + 18.0
    }
    fn rotulo(&self, u: &mut Ui, x: f32, y: f32, t: &str) -> f32 { u.txt(r(x + 4.0, y, 500.0, 20.0), t, 12.0, 600, Cor(BR, 0.55), Al::E); y + 26.0 }
    fn cartao(&self, u: &mut Ui, x: f32, y: f32, w: f32, h: f32) { u.ret(r(x, y, w, h), 13.0, Cor(CARTAO, 1.0)); u.borda(r(x, y, w, h), 13.0, Cor(BR, 0.055), 1.0); }
    fn linha(&self, u: &mut Ui, q: R, k: usize, i: Option<(char, u32)>, n: &str, d: &str, dir: f32) {
        if k > 0 { let e = if i.is_some() { 54.0 } else { 16.0 }; u.ret(r(q.x + e, q.y, q.w - e, 1.0), 0.0, Cor(BR, 0.055)); }
        let mut x = q.x + 16.0;
        if let Some((i, c)) = i { u.ladrilho(q.x + 14.0, q.y + (q.h - 27.0) / 2.0, 27.0, i, c); x = q.x + 54.0; }
        let w = q.x + q.w - x - dir - 14.0;
        if d.is_empty() { u.txt(r(x, q.y, w, q.h), n, 13.0, 500, Cor(BR, 0.95), Al::E); } else {
            u.txt(r(x, q.y + q.h / 2.0 - 18.0, w, 18.0), n, 13.0, 500, Cor(BR, 0.95), Al::E);
            u.txt(r(x, q.y + q.h / 2.0 + 0.5, w, 17.0), d, 11.5, 400, Cor(BR, 0.5), Al::E);
        }
    }
    /// Grupo de interruptores ligados ao config.json.
    fn chaves(&mut self, u: &mut Ui, x: f32, y: f32, w: f32, l: &[(&str, bool, Option<(char, u32)>, &str, &str)]) -> f32 {
        self.cartao(u, x, y, w, 56.0 * l.len() as f32);
        for (k, (c, pad, i, n, d)) in l.iter().enumerate() {
            let q = r(x, y + 56.0 * k as f32, w, 56.0);
            self.linha(u, q, k, *i, n, d, 60.0);
            let v = self.cfg.b(c, *pad);
            if u.chave(id(c), x + w - 58.0, q.y + 15.5, v, true) { self.cfgp(&[(c, json!(!v))]); }
        }
        y + 56.0 * l.len() as f32 + 18.0
    }
    fn segs(&mut self, u: &mut Ui, x: f32, y: f32, w: f32, l: &[(&str, &str, &str, &[(&str, &str)])]) -> f32 {
        self.cartao(u, x, y, w, 54.0 * l.len() as f32);
        for (k, (c, n, d, op)) in l.iter().enumerate() {
            let q = r(x, y + 54.0 * k as f32, w, 54.0);
            self.linha(u, q, k, None, n, d, 270.0);
            let v = self.cfg.s(c, if *c == "dock_esconder" { "inteligente" } else { op[0].0 });
            let nomes: Vec<&str> = op.iter().map(|o| o.1).collect();
            if let Some(s) = u.seg(id(c), x + w - 14.0, q.y + 13.0, &nomes, op.iter().position(|o| o.0 == v).unwrap_or(0)) { self.cfgp(&[(c, json!(op[s].0))]); }
        }
        y + 54.0 * l.len() as f32 + 18.0
    }
    fn reguas(&mut self, u: &mut Ui, x: f32, y: f32, w: f32, l: &[(&str, i64, &str, &str, f32, f32, &str)]) -> f32 {
        self.cartao(u, x, y, w, 54.0 * l.len() as f32);
        for (k, (c, pad, n, d, a, b, s)) in l.iter().enumerate() {
            let q = r(x, y + 54.0 * k as f32, w, 54.0);
            self.linha(u, q, k, None, n, d, 300.0);
            let v = self.cfg.n(c, *pad);
            u.txt(r(x + w - 66.0, q.y, 50.0, 54.0), &format!("{v}{s}"), 12.0, 600, Cor(BR, 0.7), Al::D);
            if let Some(n) = u.regua(id(c), x + w - 280.0, q.y + 27.0, 200.0, v as f32, *a, *b) { self.cfgp(&[(c, json!(n as i64))]); }
        }
        y + 54.0 * l.len() as f32 + 18.0
    }

    fn ajs(&mut self, u: &mut Ui, x: f32, mut y: f32, w: f32, g: &str) -> f32 {
        let l: Vec<&'static Aj> = LISTA.iter().filter(|a| a.grupo == g).collect();
        const H: f32 = 76.0;
        self.cartao(u, x, y, w, H * l.len() as f32);
        for (k, a) in l.iter().enumerate() {
            let q = r(x, y, w, H);
            let on = self.estado.get(a.id).copied().unwrap_or(false);
            let sumiu = a.ausente();
            let rec = self.pc.as_ref().map(|p| if sumiu { Rec::Nao("Este Windows veio sem esse serviço, então já está resolvido".into()) } else { (a.rec)(p) });
            let (et, c, m) = match &rec { Some(Rec::Sim(m)) => ("Recomendado", VERDE, m.as_str()), Some(Rec::Opcional(m)) => ("Opcional", 0x8e8e93, m.as_str()), Some(Rec::Nao(m)) if sumiu => ("Já resolvido", 0x8e8e93, m.as_str()), Some(Rec::Nao(m)) => ("Não combina com este PC", AMARELO, m.as_str()), None => ("", 0, "Lendo o seu PC...") };
            if k > 0 { u.ret(r(x + 54.0, y, w - 54.0, 1.0), 0.0, Cor(BR, 0.055)); }
            u.ladrilho(x + 14.0, y + 14.0, 27.0, a.icone, a.cor);
            let n = u.larg(a.nome, 13.0, 500).min(w - 330.0);
            u.txt(r(x + 54.0, y + 10.0, n + 2.0, 19.0), a.nome, 13.0, 500, Cor(BR, 0.95), Al::E);
            if !et.is_empty() { let l = u.larg(et, 10.5, 600) + 14.0; u.etiqueta(x + 54.0 + n + 10.0 + l, y + 10.0, et, c); }
            u.txt(r(x + 54.0, y + 30.0, w - 130.0, 17.0), a.desc, 11.5, 400, Cor(BR, 0.55), Al::E);
            u.txt(r(x + 54.0, y + 48.0, w - 130.0, 17.0), m, 11.5, 500, Cor(if c == 0x8e8e93 || c == 0 { BR } else { c }, if c == 0x8e8e93 || c == 0 { 0.38 } else { 0.85 }), Al::E);
            let pode = !sumiu && on || !matches!(rec, Some(Rec::Nao(_)) | None);
            if u.chave(id(a.id), q.x + w - 58.0, y + 25.5, on, pode) { self.por(a, !on); }
            y += H;
        }
        y + 18.0
    }
    fn faixa_admin(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        if self.admin { return y; }
        u.ret(r(x, y, w, 46.0), 11.0, Cor(AMARELO, 0.12));
        u.ico(x + 24.0, y + 23.0, 18.0, ic::SHIELD, Cor(AMARELO, 1.0));
        u.txt(r(x + 46.0, y, w - 190.0, 46.0), "Parte destes ajustes só funciona como administrador", 12.5, 500, Cor(BR, 0.9), Al::E);
        if u.botao(r(x + w - 132.0, y + 8.0, 120.0, 30.0), "Reabrir assim", 0, true) { reabrir(self.pg); }
        y + 62.0
    }

    // paginas ----------------------------------------------------
    fn pagina(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        match self.pg {
            Inicio => self.p_inicio(u, x, y, w), Aparencia => self.p_aparencia(u, x, y, w), Icones => self.p_icones(u, x, y, w), Captura => self.p_captura(u, x, y, w), Clipes => self.p_clipes(u, x, y, w), Visuais => self.p_visuais(u, x, y, w), Versoes => self.p_versoes(u, x, y, w), Estilo => self.p_estilo(u, x, y, w), Animacoes => self.p_animacoes(u, x, y, w), Programas => self.p_programas(u, x, y, w), Letras => self.p_letras(u, x, y, w), Plugins => self.p_plugins(u, x, y, w), Loja => self.p_loja(u, x, y, w), Terminal => self.p_terminal(u, x, y, w), Atalhos => self.p_atalhos(u, x, y, w), Papel => self.p_papel(u, x, y, w), Descobrir => self.p_hub(u, x, y, w), Dock => self.p_dock(u, x, y, w), Barra => self.p_barra(u, x, y, w), Ilha => self.p_ilha(u, x, y, w), Janelas => self.p_janelas(u, x, y, w),
            Otimizar => self.p_otimizar(u, x, y, w), Energia => self.p_energia(u, x, y, w), Memoria => self.p_memoria(u, x, y, w), Placas => self.p_placas(u, x, y, w),
            Privacidade => self.p_privacidade(u, x, y, w), Debloat => self.p_debloat(u, x, y, w), Junto => self.p_junto(u, x, y, w), Geral => self.p_geral(u, x, y, w),
        }
    }

    fn previa(&mut self, u: &mut Ui, q: R) { let f = std::mem::replace(&mut u.fixo, true); self.previa_(u, q); u.fixo = f; }
    fn previa_(&mut self, u: &mut Ui, q: R) {
        let papel = self.papel.clone();
        if std::mem::take(&mut self.refoto) { u.esquecer(&papel); }
        if papel.is_empty() || !u.foto(&papel, q, 16.0) { u.degrade(q, 16.0, Cor(0x14324a, 1.0), Cor(0x0b0d18, 1.0), false); }
        u.ret(q, 16.0, Cor(0, 0.12));
        let ac = cor_de(&self.cfg.s("acento", "Azul"));
        let claro = self.cfg.s("modo", "escuro") == "claro";
        let (vid, tin) = if claro { (0xf6f6f8, 0x141418) } else { (0x1c1c1f, BR) };
        let b = u.mola(id("pv_b"), self.cfg.b("mostra_barra", true) as u8 as f32, 220.0, 24.0);
        let d = u.mola(id("pv_d"), self.cfg.b("mostra_dock", true) as u8 as f32, 220.0, 24.0);
        let i = u.mola(id("pv_i"), self.cfg.b("mostra_ilha", true) as u8 as f32, 220.0, 24.0);
        u.recortar(q);
        if b > 0.01 {
            let yb = q.y + 8.0 - 26.0 * (1.0 - b);
            u.ret(r(q.x + 8.0, yb, q.w - 16.0, 18.0), 7.0, Cor(vid, 0.62));
            u.ret(r(q.x + 17.0, yb + 6.0, 6.0, 6.0), 1.5, Cor(tin, 0.9));
            u.ret(r(q.x + 29.0, yb + 7.0, 40.0, 4.0), 2.0, Cor(tin, 0.6));
            for k in 0..4 { u.bola(q.x + q.w - 22.0 - 12.0 * k as f32, yb + 9.0, 2.6, Cor(tin, 0.8)); }
        }
        if i > 0.01 {
            let (l, yi) = (86.0 * (0.6 + 0.4 * i), q.y + 10.0 - 26.0 * (1.0 - i));
            u.ret(r(q.x + (q.w - l) / 2.0, yi, l, 14.0), 7.0, Cor(if self.cfg.s("ilha_cor", "musica") == "preta" { 0 } else { mistura(ac, 0, 0.55) }, 1.0));
            u.ret(r(q.x + (q.w - 34.0) / 2.0, yi + 5.0, 34.0, 4.0), 2.0, Cor(BR, 0.8));
        }
        let hora = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        u.txt(r(q.x + 24.0, q.y + 40.0, 220.0, 62.0), &format!("{:02}", hora.wHour), 60.0, 700, Cor(BR, 0.96), Al::E);
        u.txt(r(q.x + 24.0, q.y + 92.0, 220.0, 62.0), &format!("{:02}", hora.wMinute), 60.0, 700, Cor(BR, 0.96), Al::E);
        if d > 0.01 {
            let t = 12.0 + self.cfg.n("dock_tam", 44) as f32 * 0.22;
            let l = 7.0 * (t + 5.0) + 7.0;
            let yd = q.y + q.h - t - 21.0 + 46.0 * (1.0 - d);
            u.ret(r(q.x + (q.w - l) / 2.0, yd, l, t + 12.0), 9.0, Cor(vid, 0.62));
            for k in 0..7 { u.ret(r(q.x + (q.w - l) / 2.0 + 6.0 + k as f32 * (t + 5.0), yd + 6.0, t, t), t * 0.26, Cor(if k == 6 { 0x8e8e93 } else { mistura(ac, if k % 2 == 0 { BR } else { 0 }, 0.12 * k as f32) }, 1.0)); }
        }
        u.soltar();
        u.borda(q, 16.0, Cor(BR, 0.1), 1.0);
    }

    /// Bloco de ligar e desligar, como numa central de controle.
    fn tijolo(&mut self, u: &mut Ui, q: R, i: char, n: &str, d: &str, on: bool) -> bool {
        let (s, c) = u.area(q);
        let v = u.mola(id(n) ^ 0x7151, on as u8 as f32, 420.0, 34.0).clamp(0.0, 1.0);
        let ap = u.mola(id(n) ^ 0x7152, if s && u.baixo { 0.97 } else { 1.0 }, 900.0, 34.0);
        let q = r(q.x + q.w * (1.0 - ap) / 2.0, q.y + q.h * (1.0 - ap) / 2.0, q.w * ap, q.h * ap);
        let ac = acento();
        u.ret(q, 16.0, Cor(CARTAO, 1.0));
        if v > 0.01 { u.ret(q, 16.0, Cor(ac, 0.16 * v)); }
        if s { u.ret(q, 16.0, Cor(BR, 0.03)); }
        u.borda(q, 16.0, if v > 0.5 { Cor(ac, 0.35) } else { Cor(BR, 0.06) }, 1.0);
        u.bola(q.x + 32.0, q.y + q.h / 2.0, 17.0, Cor(BR, 0.09));
        if v > 0.01 { u.bola(q.x + 32.0, q.y + q.h / 2.0, 17.0, Cor(ac, v)); }
        let tinta = if v > 0.5 { Cor(if luz(ac) > 0.7 { 1 } else { 0xfffffe }, 1.0) } else { Cor(BR, 0.75) };
        u.ico(q.x + 32.0, q.y + q.h / 2.0, 17.0, i, tinta);
        u.txt(r(q.x + 60.0, q.y + q.h / 2.0 - 18.0, q.w - 72.0, 18.0), n, 13.0, 600, Cor(BR, 0.96), Al::E);
        u.txt(r(q.x + 60.0, q.y + q.h / 2.0 + 1.0, q.w - 72.0, 16.0), d, 11.5, 400, Cor(BR, 0.5), Al::E);
        c
    }
    /// Etiqueta com o atalho, alinhada a direita. Devolve a largura.
    fn tecla_em(&self, u: &mut Ui, dir: f32, y: f32, k: &str) -> f32 {
        let t = fundo::tecla(&self.pcfg, k);
        if t.1 == 0 || self.pcfg["atalhos"] == false { return 0.0; }
        let n = fundo::nome(t).replace(" + ", " ");
        let l = u.larg(&n, 10.5, 600) + 14.0;
        u.ret(r(dir - l, y, l, 20.0), 6.0, Cor(BR, 0.08));
        u.txt(r(dir - l, y, l, 20.0), &n, 10.5, 600, Cor(BR, 0.6), Al::C);
        l
    }
    fn p_inicio(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let hora = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }.wHour;
        let mut y = y;
        u.txt(r(x, y, w, 36.0), match hora { 5..=11 => "Bom dia", 12..=17 => "Boa tarde", _ => "Boa noite" }, 28.0, 700, Cor(BR, 1.0), Al::E);
        u.txt(r(x, y + 36.0, w, 20.0), if self.ligada { "Tudo ligado e funcionando" } else { "A barra, o dock e a ilha estão desligados. Ligue no botão ao lado do nome" }, 13.0, 400, Cor(BR, 0.55), Al::E);
        y += 74.0;
        let l = (w - 14.0) * 0.6;
        const A: f32 = 268.0;
        self.previa(u, r(x, y, l, A));
        let (bx, bw) = (x + l + 14.0, w - l - 14.0);
        let bh = (A - 30.0) / 4.0;
        const T: [(&str, char, &str, &str); 4] = [("mostra_dock", ic::APP_WINDOW, "Dock", "No lugar da barra de tarefas"), ("mostra_barra", ic::BROWSER, "Barra de cima", "Hora, internet e volume"), ("mostra_ilha", ic::PILL, "Dynamic Island", "Música e avisos"), ("anim_janelas", ic::SPARKLE, "Animações", "Abrir, fechar e minimizar")];
        for (k, (c, i, n, d)) in T.iter().enumerate() {
            let v = self.cfg.b(c, true);
            if self.tijolo(u, r(bx, y + k as f32 * (bh + 10.0), bw, bh), *i, n, d, v) { self.cfgp(&[(c, json!(!v))]); }
        }
        y = self.rotulo(u, x, y + A + 22.0, "Ferramentas");
        const F: [(&str, char, u32, &str, &str); 6] = [("print", ic::CAMERA, 0xff375f, "Tirar print", "Área, janela ou tela"), ("gravar", ic::FILMADORA, 0xff453a, "Gravar a tela", "Vídeo com som"), ("terminal", ic::TERMINAL, 0x48484e, "Terminal", "Desce do topo"), ("cor", ic::CONTA_GOTAS, 0xbf5af2, "Conta-gotas", "Copia a cor"), ("leque", ic::IMAGEM, 0x0a84ff, "Trocar papel", "Leque de papéis"), ("topo", ic::ALFINETE, 0xff9f0a, "Fixar janela", "Use pelo atalho")];
        let l = (w - 24.0) / 3.0;
        for (k, (a, i, c, n, d)) in F.iter().enumerate() {
            let q = r(x + (k % 3) as f32 * (l + 12.0), y + (k / 3) as f32 * 78.0, l, 66.0);
            let (s, cl) = u.area(q);
            u.ret(q, 16.0, Cor(CARTAO, 1.0));
            if s { u.ret(q, 16.0, Cor(BR, 0.035)); }
            u.borda(q, 16.0, Cor(BR, 0.06), 1.0);
            u.ladrilho(q.x + 14.0, q.y + 14.0, 38.0, *i, *c);
            let t = self.tecla_em(u, q.x + q.w - 12.0, q.y + 12.0, a);
            u.txt(r(q.x + 64.0, q.y + 14.0, q.w - 78.0 - t, 19.0), n, 13.0, 600, Cor(BR, 0.96), Al::E);
            u.txt(r(q.x + 64.0, q.y + 34.0, q.w - 76.0, 17.0), d, 11.5, 400, Cor(BR, 0.5), Al::E);
            if cl { if *a == "topo" { self.entrar(Atalhos); u.clique = false; return y; } fundo::pedir(a); }
        }
        y = self.rotulo(u, x, y + 170.0, "Seu PC");
        self.cartao(u, x, y, w, 84.0);
        let m = memoria::ler();
        let us = if m.total > 0 { 1.0 - m.livre as f32 / m.total as f32 } else { 0.0 };
        u.anel(x + 46.0, y + 42.0, 24.0, 6.0, us, Cor(if us > 0.85 { VERMELHO } else { acento() }, 1.0));
        u.txt(r(x + 22.0, y + 30.0, 48.0, 24.0), &format!("{:.0}%", us * 100.0), 12.0, 700, Cor(BR, 0.95), Al::C);
        let (a, b) = match &self.pc { Some(p) => (p.cpu.clone(), format!("{} · {} de memória, {} livres", if p.gpu.is_empty() { "Placa de vídeo" } else { &p.gpu }, gb(m.total), gb(m.livre))), None => ("Lendo o seu PC...".into(), String::new()) };
        u.txt(r(x + 88.0, y + 22.0, w - 330.0, 20.0), &a, 13.5, 600, Cor(BR, 0.96), Al::E);
        u.txt(r(x + 88.0, y + 43.0, w - 330.0, 18.0), &b, 12.0, 400, Cor(BR, 0.52), Al::E);
        if u.botao(r(x + w - 124.0, y + 25.0, 108.0, 34.0), "Otimizar", 1, true) { self.entrar(Otimizar); u.clique = false; return y; }
        if u.botao(r(x + w - 236.0, y + 25.0, 102.0, 34.0), "Memória", 0, true) { self.entrar(Memoria); u.clique = false; }
        y + 100.0
    }
    fn p_aparencia(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let mut y = self.titulo(u, x, y, w, "Aparência", "Vale para a barra, o dock, a ilha e este app.");
        self.previa(u, r(x, y, w, 220.0));
        y = self.rotulo(u, x, y + 240.0, "Temas prontos");
        let l = (w - 36.0) / 4.0;
        for (k, t) in TEMAS.iter().enumerate() {
            let q = r(x + (k % 4) as f32 * (l + 12.0), y + (k / 4) as f32 * 118.0, l, 82.0);
            let (s, c) = u.area(r(q.x, q.y, q.w, 106.0));
            let sel = self.cfg.s("acento", "Azul") == t.3 && self.cfg.s("tema_icones", "iOS") == t.4 && self.cfg.s("modo", "escuro") == t.6;
            let v = u.mola(id(t.0), s as u8 as f32, 420.0, 30.0);
            let q2 = q.dentro(-1.5 * v);
            let fx = std::mem::replace(&mut u.fixo, true);
            u.degrade(q2, 14.0, Cor(t.1, 1.0), Cor(t.2, 1.0), false);
            let (f, g) = if t.6 == "claro" { (0xfffffe, 0x141418) } else { (0x000001, 0xffffff) };
            u.ret(r(q.x + 8.0, q.y + 7.0, q.w - 16.0, 9.0), 4.0, Cor(f, 0.5));
            u.ret(r(q.x + q.w / 2.0 - 15.0, q.y + 8.0, 30.0, 7.0), 3.5, Cor(if t.5 == "preta" { 1 } else { mistura(t.2, 0, 0.5) | 1 }, 1.0));
            u.ret(r(q.x + q.w / 2.0 - 38.0, q.y + 60.0, 76.0, 15.0), 5.0, Cor(f, 0.5));
            for i in 0..5 { u.ret(r(q.x + q.w / 2.0 - 33.0 + 14.0 * i as f32, q.y + 62.5, 10.0, 10.0), 3.0, Cor(mistura(t.2, g, 0.12 * i as f32), 1.0)); }
            u.fixo = fx;
            if sel { u.borda(q.dentro(-3.0), 16.0, Cor(acento(), 1.0), 2.0); }
            u.txt(r(q.x, q.y + 87.0, q.w, 18.0), t.0, 11.5, if sel { 600 } else { 500 }, Cor(BR, if sel { 1.0 } else { 0.65 }), Al::C);
            if c { self.cfgp(&[("acento", json!(t.3)), ("tema_icones", json!(t.4)), ("ilha_cor", json!(t.5)), ("modo", json!(t.6))]); }
        }
        y = self.rotulo(u, x, y + 244.0, "Do seu jeito");
        y = self.segs(u, x, y, w, &[("modo", "Modo", "", &[("escuro", "Escuro"), ("claro", "Claro")])]);
        y = self.acentos(u, x, y, w);
        y = self.chaves(u, x, y, w, &[("solido", false, None, "Tirar a transparência de tudo", "Janelas, barra, dock, ilha, painéis e menu Iniciar"), ("vidro", true, None, "Vidro fosco", "Desfoca o que está atrás da barra e do dock")]);
        self.reguas(u, x, y, w, &[("forca", 45, "Intensidade do vidro", "Mais transparente ou mais sólido", 0.0, 100.0, "%")])
    }
    fn p_icones(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let mut y = self.titulo(u, x, y, w, "Ícones", "Escolha um estilo, traga ícones de fora ou clique em um programa para mudar só o dele.");
        y = self.rotulo(u, x, y, "Estilo");
        const E: &[(&str, u32, u32)] = &[("iOS", 0x0a84ff, 0xfffffe), ("Escuro", 0x2a2a2e, 0x6ea8ff), ("Vidro", 0x7c8aa0, 0xfffffe), ("Mangá", 0x3c3c40, 0xfffffe), ("Rosa", 0xff9ebf, 0xfffffe), ("Azul", 0x7db8ff, 0xfffffe), ("Lilás", 0xb9a3ff, 0xfffffe), ("Menta", 0x86d8b8, 0xfffffe), ("Pêssego", 0xffb38a, 0xfffffe), ("Pink", 0xffe3ec, 0xff1d65), ("Fogo", 0x1c1512, 0xff7a2a), ("Preto e branco", 0x161618, 0xf2f2f7)];
        let l = (w - 10.0 * 5.0) / 6.0;
        for (k, (n, c, t)) in E.iter().enumerate() {
            let q = r(x + (k % 6) as f32 * (l + 10.0), y + (k / 6) as f32 * 94.0, l, 84.0);
            let sel = self.cfg.s("tema_icones", "iOS") == *n;
            let (s, cl) = u.area(q);
            u.ret(q, 14.0, Cor(BR, if sel { 0.1 } else if s { 0.07 } else { 0.035 }));
            if sel { u.borda(q, 14.0, Cor(acento(), 1.0), 2.0); }
            let g = r(q.x + q.w / 2.0 - 18.0, q.y + 13.0, 36.0, 36.0);
            u.degrade(g, 10.0, Cor(mistura(*c, 0xffffff, 0.14), 1.0), Cor(mistura(*c, 1, 0.14), 1.0), true);
            u.ico(g.x + 18.0, g.y + 18.0, 20.0, ic::MUSIC, Cor(*t, 1.0));
            u.txt(r(q.x + 2.0, q.y + 56.0, q.w - 4.0, 18.0), n, 11.0, 500, Cor(BR, 0.8), Al::C);
            if cl { self.cfgp(&[("tema_icones", json!(n))]); }
        }
        y = self.icones_fora(u, x, y + 206.0, w);
        y = self.rotulo(u, x, y, "Programas do dock");
        if self.dock_l.is_empty() {
            self.cartao(u, x, y, w, 64.0);
            u.txt(r(x + 16.0, y, w - 32.0, 64.0), "A lista aparece quando o Gustavo Customizer estiver ligado", 13.0, 500, Cor(BR, 0.55), Al::C);
            y += 82.0;
        } else {
            u.carga = 4;
            let n = ((w + 10.0) / 96.0).floor().max(1.0) as usize;
            let l = (w - 10.0 * (n as f32 - 1.0)) / n as f32;
            let d = self.dock_l.clone();
            for (k, (_, nome, png)) in d.iter().enumerate() {
                let q = r(x + (k % n) as f32 * (l + 10.0), y + (k / n) as f32 * 98.0, l, 88.0);
                let (s, c) = u.area(q);
                let sel = self.escolhido == Some(k);
                u.ret(q, 14.0, Cor(BR, if sel { 0.1 } else if s { 0.07 } else { 0.0 }));
                if sel { u.borda(q, 14.0, Cor(acento(), 1.0), 2.0); }
                if !u.foto(png, r(q.x + q.w / 2.0 - 25.0, q.y + 9.0, 50.0, 50.0), 0.0) { u.ladrilho(q.x + q.w / 2.0 - 23.0, q.y + 11.0, 46.0, ic::APP_WINDOW, 0x8e8e93); }
                u.txt(r(q.x + 4.0, q.y + 63.0, q.w - 8.0, 18.0), nome, 11.0, 500, Cor(BR, 0.8), Al::C);
                if c { self.escolhido = if sel { None } else { Some(k) }; }
            }
            y += d.len().div_ceil(n) as f32 * 98.0 + 10.0;
            if let Some((ch, nome, _)) = self.escolhido.and_then(|k| d.get(k)) { y = self.editar_icone(u, x, y, w, ch, nome); }
        }
        self.chaves(u, x, y, w, &[("icones_mesa", false, None, "Também na área de trabalho", "Atalhos, jogos, pastas e a Lixeira. Desligar devolve os originais")])
    }
    /// Pacotes trazidos pela pessoa: .zip, pasta ou imagens.
    fn icones_fora(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let mut y = self.rotulo(u, x, y, "Ícones de fora");
        if self.pacs.is_none() { self.pacs = Some(crate::pacotes::lista().into_iter().map(|n| { let l = crate::pacotes::imagens(&n); (n, l) }).collect()); }
        let l = self.pacs.clone().unwrap_or_default();
        let livre = self.ocupado.is_none();
        self.cartao(u, x, y, w, 62.0 + 62.0 * l.len() as f32);
        self.linha(u, r(x, y, w, 62.0), 0, None, "Trazer ícones", "Pacote em .zip ou imagens PNG e ICO. Também dá para arrastar para cá", 250.0);
        if u.botao(r(x + w - 104.0, y + 15.0, 90.0, 32.0), "Escolher", 1, livre) { let l = escolher_varios(true); if !l.is_empty() { self.trazer_icones(l); } }
        if u.botao(r(x + w - 216.0, y + 15.0, 104.0, 32.0), "Abrir pasta", 0, true) { let _ = std::fs::create_dir_all(crate::pacotes::pasta()); crate::acoes::abrir(&crate::pacotes::pasta().to_string_lossy(), ""); }
        let em = self.cfg.s("pacote_icones", "");
        u.carga = 6;
        for (k, (n, im)) in l.iter().enumerate() {
            let q = r(x, y + 62.0 * (k + 1) as f32, w, 62.0);
            self.linha(u, q, k + 1, None, n, &format!("{} ícones", im.len()), 480.0);
            let cabe = 5;
            for (j, a) in im.iter().take(cabe).enumerate() { u.foto(&a.to_string_lossy(), r(x + w - 470.0 + 42.0 * j as f32, q.y + 15.0, 32.0, 32.0), 7.0); }
            if em == *n { if u.botao(r(x + w - 104.0, q.y + 15.0, 90.0, 32.0), "Parar", 0, true) { self.cfgp(&[("pacote_icones", json!(""))]); self.reler_dock(); } u.etiqueta(x + w - 116.0, q.y + 22.0, "Em uso", acento()); }
            else {
                if u.botao(r(x + w - 104.0, q.y + 15.0, 90.0, 32.0), "Usar", 1, true) { self.cfgp(&[("pacote_icones", json!(n))]); self.reler_dock(); }
                if u.botao(r(x + w - 200.0, q.y + 15.0, 88.0, 32.0), "Apagar", 0, true) { let ok = crate::pacotes::apagar(n); self.pacs = None; self.dizer(if ok { "Foi para a Lixeira".into() } else { "O Windows não deixou apagar".into() }, ok); }
            }
        }
        y += 62.0 + 62.0 * l.len() as f32 + 18.0;
        if !em.is_empty() { y = self.chaves(u, x, y, w, &[("icones_cru", true, None, "Manter a imagem como ela é", "Desligado, o ícone entra na moldura do estilo escolhido acima")]); }
        y
    }
    fn reler_dock(&self) { self.cor.fundo(|c| for _ in 0..4 { std::thread::sleep(std::time::Duration::from_millis(500)); c.manda(Msg::Dock); }); }
    fn editar_icone(&mut self, u: &mut Ui, x: f32, y: f32, w: f32, ch: &str, nome: &str) -> f32 {
        const S: &[(char, &str)] = &[(ic::HOUSE, "house"), (ic::PASTA, "folder"), (ic::GLOBO, "globe"), (ic::CHAT, "chat-circle"), (ic::ENVELOPE, "envelope"), (ic::MUSIC, "music-notes"), (ic::FONES, "headphones"), (ic::PLAY, "play"), (ic::CAMERA, "camera"), (ic::IMAGEM, "image"), (ic::JOGO, "game-controller"), (ic::LOJA, "storefront"), (ic::CODIGO, "code"), (ic::TERMINAL, "terminal-window"), (ic::BANCO, "database"), (ic::ROBO, "robot"), (ic::NOTA, "note-pencil"), (ic::CALCULADORA, "calculator"), (ic::CALENDARIO, "calendar-blank"), (ic::RELOGIO, "clock"), (ic::MAPA, "map-pin"), (ic::NUVEM, "cloud"), (ic::LIVRO, "book-open"), (ic::PINCEL, "paint-brush"), (ic::CORACAO, "heart"), (ic::ESTRELA, "star"), (ic::LIGHTNING, "lightning"), (ic::SPARKLE, "sparkle"), (ic::GEAR, "gear"), (ic::CADEADO, "lock")];
        const G: &[(u32, u32)] = &[(0x5cc3ff, 0x1583f0), (0x6f7bff, 0x3c3fd0), (0xb98bff, 0x7a3fe0), (0xff8fb8, 0xee3f78), (0xff7a6e, 0xe2352b), (0xffa552, 0xf26a1b), (0xffdb5e, 0xf2ab00), (0x67e08a, 0x1fa94b), (0x62d9d0, 0x169a94), (0xa5a8b0, 0x62656d), (0x4b4b55, 0x1d1d23), (0xf4f5f8, 0xcfd4dd)];
        let at = self.cfg.v.get("icones").and_then(|v| v.get(ch)).cloned().unwrap_or(Value::Null);
        let n = ((w - 32.0) / 44.0).floor() as usize;
        let ls = S.len().div_ceil(n) as f32;
        let h = 62.0 + ls * 44.0 + 58.0;
        self.cartao(u, x, y, w, h);
        u.txt(r(x + 16.0, y + 8.0, w - 300.0, 40.0), nome, 14.0, 600, Cor(BR, 0.96), Al::E);
        let mut novo: Option<Value> = None;
        // os icones do pacote em uso, para escolher a mao
        let em = self.cfg.s("pacote_icones", "");
        let do_pac: Vec<std::path::PathBuf> = self.pacs.as_ref().and_then(|l| l.iter().find(|p| p.0 == em)).map(|p| p.1.iter().take(n * 6).cloned().collect()).unwrap_or_default();
        let lp = do_pac.len().div_ceil(n) as f32;
        if lp > 0.0 {
            let y = y + h + 10.0;
            self.cartao(u, x, y, w, 20.0 + lp * 44.0);
            u.carga = 8;
            for (k, a) in do_pac.iter().enumerate() { let q = r(x + 16.0 + (k % n) as f32 * 44.0, y + 13.0 + (k / n) as f32 * 44.0, 38.0, 38.0); let (s, c) = u.area(q); let a = a.to_string_lossy(); if s || at["img"] == *a { u.ret(q, 10.0, Cor(BR, if s { 0.12 } else { 0.18 })); } u.foto(&a, q.dentro(3.0), 0.0); if c { novo = Some(json!({ "img": a, "cru": self.cfg.b("icones_cru", true) })); } }
        }
        if u.botao(r(x + w - 130.0, y + 12.0, 116.0, 32.0), "Voltar ao normal", 0, !at.is_null()) { novo = Some(Value::Null); }
        if u.botao(r(x + w - 256.0, y + 12.0, 116.0, 32.0), "Usar imagem", 0, true) { if let Some(a) = escolher(false) { novo = Some(json!({ "img": a, "cru": true })); } }
        if at["img"].is_string() { let cru = at["cru"] == true; if u.botao(r(x + w - 398.0, y + 12.0, 132.0, 32.0), if cru { "Pôr moldura" } else { "Tirar moldura" }, 0, true) { let mut v = at.clone(); v["cru"] = json!(!cru); novo = Some(v); } }
        let (c1, c2) = G[self.cor_i.min(G.len() - 1)];
        let simb = at["simb"].as_str().unwrap_or("").to_string();
        let hx = |c: u32| format!("#{c:06x}");
        for (k, (i, s)) in S.iter().enumerate() {
            let q = r(x + 16.0 + (k % n) as f32 * 44.0, y + 56.0 + (k / n) as f32 * 44.0, 38.0, 38.0);
            let nm = format!("ph.{s}-fill");
            let sel = simb == nm;
            let (so, c) = u.area(q);
            u.degrade(q.dentro(if so { -1.0 } else { 0.0 }), 10.5, Cor(if sel { c1 } else { 0x4a4a50 }, if sel { 1.0 } else { 0.5 }), Cor(if sel { c2 } else { 0x3a3a40 }, if sel { 1.0 } else { 0.5 }), true);
            u.ico(q.x + 19.0, q.y + 19.0, 20.0, *i, Cor(if sel && luz(c1) > 0.85 { 1 } else { 0xfffffe }, if sel { 1.0 } else { 0.85 }));
            if c { novo = Some(json!({ "simb": nm, "c1": hx(c1), "c2": hx(c2) })); }
        }
        let yc = y + 62.0 + ls * 44.0 + 14.0;
        for (k, (a, b)) in G.iter().enumerate() {
            let q = r(x + 18.0 + 40.0 * k as f32, yc, 30.0, 30.0);
            let c = u.area(q).1;
            u.degrade(q, 15.0, Cor(*a, 1.0), Cor(*b, 1.0), true);
            if self.cor_i == k { u.borda(q.dentro(-4.0), 19.0, Cor(BR, 0.9), 1.6); }
            if c { self.cor_i = k; if !simb.is_empty() { novo = Some(json!({ "simb": simb, "c1": hx(*a), "c2": hx(*b) })); } }
        }
        if let Some(v) = novo {
            let mut m = barra::Cfg::ler().v.get("icones").and_then(|v| v.as_object().cloned()).unwrap_or_default();
            if v.is_null() { m.shift_remove(ch); } else { m.insert(ch.into(), v); }
            self.cfgp(&[("icones", Value::Object(m))]);
            self.cor.fundo(|c| { for _ in 0..3 { std::thread::sleep(std::time::Duration::from_millis(500)); c.manda(Msg::Dock); } });
        }
        y + h + 18.0 + if lp > 0.0 { 30.0 + lp * 44.0 } else { 0.0 }
    }
    // ferramentas ---------------------------------------------------------
    fn chavesp(&mut self, u: &mut Ui, x: f32, y: f32, w: f32, l: &[(&'static str, bool, &str, &str)]) -> f32 {
        self.cartao(u, x, y, w, 54.0 * l.len() as f32);
        for (k, (c, pad, n, d)) in l.iter().enumerate() {
            let q = r(x, y + 54.0 * k as f32, w, 54.0);
            self.linha(u, q, k, None, n, d, 60.0);
            let v = self.pcfg[*c].as_bool().unwrap_or(*pad);
            if u.chave(id(c) ^ 0x77, x + w - 58.0, q.y + 14.5, v, true) { self.pap(c, json!(!v)); }
        }
        y + 54.0 * l.len() as f32 + 18.0
    }
    #[allow(clippy::type_complexity)]
    fn segsn(&mut self, u: &mut Ui, x: f32, y: f32, w: f32, l: &[(&'static str, &str, &str, i64, &[(i64, &str)])]) -> f32 {
        self.cartao(u, x, y, w, 54.0 * l.len() as f32);
        for (k, (c, n, d, pad, op)) in l.iter().enumerate() {
            let q = r(x, y + 54.0 * k as f32, w, 54.0);
            self.linha(u, q, k, None, n, d, 310.0);
            let v = regras::n(&self.pcfg, c, *pad);
            let nomes: Vec<&str> = op.iter().map(|o| o.1).collect();
            if let Some(s) = u.seg(id(c) ^ 0x77, x + w - 14.0, q.y + 13.0, &nomes, op.iter().position(|o| o.0 == v).unwrap_or(0)) { self.pap(c, json!(op[s].0)); }
        }
        y + 54.0 * l.len() as f32 + 18.0
    }
    fn reguasp(&mut self, u: &mut Ui, x: f32, y: f32, w: f32, l: &[(&'static str, &str, &str, i64, f32, f32, &str)]) -> f32 {
        self.cartao(u, x, y, w, 54.0 * l.len() as f32);
        for (k, (c, n, d, pad, a, b, s)) in l.iter().enumerate() {
            let q = r(x, y + 54.0 * k as f32, w, 54.0);
            self.linha(u, q, k, None, n, d, 310.0);
            let v = regras::n(&self.pcfg, c, *pad) as f32;
            u.txt(r(x + w - 74.0, q.y, 60.0, 54.0), &format!("{v:.0}{s}"), 12.0, 500, Cor(BR, 0.6), Al::D);
            if let Some(n) = u.regua(id(c) ^ 0x77, x + w - 280.0, q.y + 27.0, 196.0, v, *a, *b) { self.pap(c, json!(n as i64)); }
        }
        y + 54.0 * l.len() as f32 + 18.0
    }
    fn abas(&mut self, u: &mut Ui, x: f32, y: f32, l: &[&str]) -> f32 {
        let lg: f32 = l.iter().map(|a| u.larg(a, 12.0, 500) + 24.0).sum::<f32>() + 4.0;
        if let Some(k) = u.seg(id("abas") ^ self.pg as u64, x + lg, y, l, self.aba) { self.aba = k; if self.cap.take().is_some() { fundo::reler(); } self.ler_ocupadas(); }
        y + 46.0
    }
    fn pasta_linha(&mut self, u: &mut Ui, x: f32, y: f32, w: f32, video: bool) -> f32 {
        self.cartao(u, x, y, w, 56.0);
        let p = captura::pasta(&self.pcfg, video);
        self.linha(u, r(x, y, w, 56.0), 0, None, "Onde salvar", &p.to_string_lossy(), 220.0);
        if u.botao(r(x + w - 104.0, y + 13.0, 90.0, 30.0), "Mudar", 0, true) { if let Some(d) = escolher_pasta() { self.pap(if video { "video_pasta" } else { "print_pasta" }, json!(d)); } }
        if u.botao(r(x + w - 202.0, y + 13.0, 90.0, 30.0), "Abrir", 0, true) { crate::acoes::abrir(&p.to_string_lossy(), ""); }
        y + 74.0
    }
    fn p_captura(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let mut y = self.titulo(u, x, y, w, "Print e gravação", ["Arraste para escolher uma área ou clique numa janela. Depois dá para riscar, apontar e borrar antes de copiar.", "Grava em MP4 com o som do PC. O controle na tela não aparece no vídeo."][self.aba.min(1)]);
        y = self.abas(u, x, y, &["Print", "Gravação"]);
        if self.aba == 0 {
            if u.botao(r(x, y, 130.0, 36.0), "Tirar print", 1, true) { fundo::pedir("print"); }
            if u.botao(r(x + 140.0, y, 130.0, 36.0), "Conta-gotas", 0, true) { fundo::pedir("cor"); }
            y += 54.0;
            y = self.grupo_teclas(u, x, y, w, &["print", "print_tela", "print_janela", "cor"]);
            y = self.chavesp(u, x, y, w, &[("print_direto", false, "Copiar direto", "Sem a barra de lápis, seta e borrão"), ("print_salvar", true, "Salvar também quando copiar", ""), ("print_jpg", false, "Salvar em JPG", "Arquivo menor. Desligado, salva em PNG"), ("print_aviso", true, "Miniatura no canto", "Clique nela para abrir o arquivo"), ("cor_rgb", false, "Conta-gotas em RGB", "Desligado, copia no formato #RRGGBB")]);
            y = self.chaves(u, x, y, w, &[("print_win", true, None, "Usar também no Win + Shift + S", "Abre este print no lugar do recorte do Windows")]);
            y = self.segsn(u, x, y, w, &[("print_espera", "Esperar antes do print", "Para abrir um menu antes", 0, &[(0, "Não"), (2, "2 s"), (5, "5 s")])]);
            self.pasta_linha(u, x, y, w, false)
        } else {
            if u.botao(r(x, y, 130.0, 36.0), "Gravar a tela", 1, true) { fundo::pedir("gravar"); }
            if u.botao(r(x + 140.0, y, 130.0, 36.0), "Gravar uma área", 0, true) { fundo::pedir("gravar_area"); }
            y += 54.0;
            y = self.grupo_teclas(u, x, y, w, &["gravar", "gravar_area"]);
            let res = clipes_pg::resolucoes();
            let res: Vec<(i64, &str)> = res.iter().map(|x| (x.0, x.1.as_str())).collect();
            y = self.segsn(u, x, y, w, &[("video_fps", "Quadros por segundo", "60 deixa o movimento mais suave", 60, &[(30, "30"), (60, "60"), (120, "120")]), ("video_alt", "Resolução", "Menor deixa o arquivo mais leve", 0, &res), ("video_conta", "Contagem antes de começar", "", 3, &[(0, "Não"), (3, "3 s"), (5, "5 s")])]);
            y = self.segsn(u, x, y, w, &[("video_mbps", "Qualidade (Mbps)", "Mais alto deixa mais nítido e o arquivo maior", 0, &[(0, "Auto"), (15, "15"), (30, "30"), (50, "50"), (80, "80")])]);
            y = self.nota_tela(u, x, y, w);
            y = self.aparelhos(u, x, y, w);
            y = self.chavesp(u, x, y, w, &[("video_som", true, "Som do PC", ""), ("video_mic", false, "Microfone", "Grava junto com o som do PC"), ("video_cursor", true, "Mostrar o cursor", ""), ("video_pilula", false, "Botão flutuante enquanto grava", "Sem ele, o tempo e o parar ficam no painel de captura")]);
            y = self.reguasp(u, x, y, w, &[("video_vol_pc", "Volume do PC no vídeo", "", 100, 0.0, 200.0, "%"), ("video_vol_mic", "Volume do microfone no vídeo", "", 100, 0.0, 200.0, "%")]);
            self.pasta_linha(u, x, y, w, true)
        }
    }
    fn p_terminal(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let mut y = self.titulo(u, x, y, w, "Terminal", ["O tema vale para o Windows Terminal, o PowerShell e o cmd. O terminal suspenso desce do topo com um atalho.", "Tarefas comuns com um clique. Você também pode guardar os seus comandos.", "Deixa o PowerShell mais bonito e com comandos curtos."][self.aba.min(2)]);
        y = self.abas(u, x, y, &["Aparência", "Comandos", "PowerShell"]);
        match self.aba {
            0 => {
                let l = (w - 36.0) / 4.0;
                let at = self.pcfg["term_tema"].as_str().unwrap_or("").to_string();
                let antes = self.pcfg.clone();
                for (k, t) in terminal::TEMAS.iter().enumerate() {
                    let q = r(x + (k % 4) as f32 * (l + 12.0), y + (k / 4) as f32 * 132.0, l, 98.0);
                    let (s, c) = u.area(r(q.x, q.y, q.w, 120.0));
                    let v = u.mola(id(t.nome) ^ 0x33, s as u8 as f32, 420.0, 30.0);
                    let f = |c: u32| if c == 0xffffff { 0xfffffe } else { c };
                    let cx = |c: u32| Cor(f(c) | if luz(c) < 0.2 { 0x000001 } else { 0 }, 1.0);
                    let q2 = q.dentro(-1.5 * v);
                    let cl = std::mem::replace(&mut u.fixo, true);
                    u.ret(q2, 13.0, cx(t.fundo));
                    u.borda(q2, 13.0, Cor(0x808080, 0.25), 1.0);
                    for (i, c) in [0xff5f57, 0xfebc2e, 0x28c840].iter().enumerate() { u.bola(q.x + 14.0 + 11.0 * i as f32, q.y + 13.0, 3.4, Cor(*c, 1.0)); }
                    let li = |u: &mut Ui, y: f32, p: &[(f32, u32)]| { let mut o = q.x + 12.0; for (l, c) in p { u.ret(r(o, q.y + y, *l, 4.5), 2.2, cx(*c)); o += l + 5.0; } };
                    li(u, 30.0, &[(26.0, t.c[4]), (18.0, t.c[5])]); li(u, 41.0, &[(6.0, t.c[6]), (30.0, t.texto), (22.0, t.c[3])]); li(u, 52.0, &[(44.0, t.c[2]), (16.0, t.c[8])]); li(u, 63.0, &[(20.0, t.c[1]), (36.0, t.texto)]); li(u, 78.0, &[(6.0, t.c[6]), (3.0, t.cursor)]);
                    u.fixo = cl;
                    if at == t.nome { u.borda(q.dentro(-3.0), 15.0, Cor(acento(), 1.0), 2.0); }
                    u.txt(r(q.x, q.y + 102.0, q.w, 18.0), t.nome, 11.5, if at == t.nome { 600 } else { 500 }, Cor(BR, if at == t.nome { 1.0 } else { 0.65 }), Al::C);
                    if c { self.pap("term_tema", json!(t.nome)); }
                }
                y += 132.0 * terminal::TEMAS.len().div_ceil(4) as f32 + 8.0;
                y = self.reguasp(u, x, y, w, &[("term_opac", "Opacidade", "Mais transparente ou mais sólido", 88, 30.0, 100.0, "%"), ("term_tam", "Tamanho da letra", "", 12, 8.0, 24.0, ""), ("term_margem", "Margem", "Só no Windows Terminal", 14, 0.0, 40.0, "")]);
                y = self.chavesp(u, x, y, w, &[("term_vidro", true, "Vidro fosco", "Desfoca o que está atrás. Só no Windows Terminal")]);
                let fs = self.fontes.clone();
                self.cartao(u, x, y, w, 108.0);
                self.linha(u, r(x, y, w, 54.0), 0, None, "Fonte", "", 420.0);
                let fa = self.pcfg["term_fonte"].as_str().unwrap_or("").to_string();
                if let Some(k) = u.seg(id("term_fonte"), x + w - 14.0, y + 13.0, &fs, fs.iter().position(|f| *f == fa).unwrap_or(0)) { self.pap("term_fonte", json!(fs[k])); }
                self.linha(u, r(x, y + 54.0, w, 54.0), 1, None, "Cursor", "", 420.0);
                const CU: [(&str, &str); 3] = [("bar", "Barra"), ("filledBox", "Bloco"), ("underscore", "Linha")];
                let ca = self.pcfg["term_cursor"].as_str().unwrap_or("bar").to_string();
                if let Some(k) = u.seg(id("term_cursor"), x + w - 14.0, y + 67.0, &CU.map(|c| c.1), CU.iter().position(|c| c.0 == ca).unwrap_or(0)) { self.pap("term_cursor", json!(CU[k].0)); }
                y += 126.0;
                if antes != self.pcfg { self.campos.insert("term_sujo", if self.pcfg["term_tema"].is_string() { "1" } else { "" }.into()); }
                if !u.baixo && self.campos.get("term_sujo").is_some_and(|s| !s.is_empty()) { self.campos.remove("term_sujo"); let c = self.pcfg.clone(); self.cor.fundo(move |k| k.manda(match terminal::aplicar(&c) { Ok(s) => Msg::Aviso(s, true), Err(e) => Msg::Aviso(format!("Não deu: {e}"), false) })); }
                y = self.rotulo(u, x, y, "Terminal suspenso");
                y = self.grupo_teclas(u, x, y, w, &["terminal", "terminal_novo", "terminal_adm"]);
                y = self.reguasp(u, x, y, w, &[("term_larg", "Largura", "", 70, 30.0, 100.0, "%"), ("term_alt", "Altura", "", 48, 20.0, 100.0, "%")]);
                if u.botao(r(x, y, 190.0, 34.0), "Voltar ao terminal de antes", 0, terminal::mexido()) { match terminal::voltar() { Ok(()) => { self.pap("term_tema", Value::Null); self.dizer("O terminal voltou ao que era".into(), true) } Err(e) => self.dizer(e, false) } }
                if !self.wt { u.txt(r(x + 204.0, y, w - 204.0, 34.0), "O Windows Terminal não está instalado, então o tema fica no console clássico", 12.0, 400, Cor(BR, 0.5), Al::E); }
                y + 44.0
            }
            1 => {
                let n = terminal::KIT.len();
                let l = (w - 12.0) / 2.0;
                for (k, (t, d, c, adm)) in terminal::KIT.iter().enumerate() {
                    let q = r(x + (k % 2) as f32 * (l + 12.0), y + (k / 2) as f32 * 66.0, l, 56.0);
                    self.cartao(u, q.x, q.y, q.w, q.h);
                    self.linha(u, q, 0, None, t, if d.is_empty() { c } else { d }, if *adm { 150.0 } else { 96.0 });
                    if *adm { u.ico(q.x + q.w - 106.0, q.y + 28.0, 15.0, ic::SHIELD, Cor(BR, 0.4)); }
                    if u.botao(r(q.x + q.w - 84.0, q.y + 13.0, 70.0, 30.0), "Rodar", 0, true) { terminal::rodar(c, *adm); }
                }
                y += n.div_ceil(2) as f32 * 66.0 + 12.0;
                y = self.rotulo(u, x, y, "Meus comandos");
                let l: Vec<Value> = self.pcfg["term_meus"].as_array().cloned().unwrap_or_default();
                self.cartao(u, x, y, w, 54.0 * l.len() as f32 + 58.0);
                let mut novo = None;
                for (k, c) in l.iter().enumerate() {
                    let q = r(x, y + 54.0 * k as f32, w, 54.0);
                    self.linha(u, q, k, None, c["nome"].as_str().unwrap_or(""), c["cmd"].as_str().unwrap_or(""), 180.0);
                    if u.botao(r(x + w - 84.0, q.y + 12.0, 70.0, 30.0), "Rodar", 0, true) { terminal::rodar(c["cmd"].as_str().unwrap_or(""), false); }
                    if u.botao(r(x + w - 162.0, q.y + 12.0, 70.0, 30.0), "Tirar", 0, true) { let mut v = l.clone(); v.remove(k); novo = Some(v); }
                }
                let yl = y + 54.0 * l.len() as f32 + 12.0;
                let (mut a, mut b) = (self.campos.remove("cmd_nome").unwrap_or_default(), self.campos.remove("cmd").unwrap_or_default());
                let e1 = u.campo(id("cmd_nome"), r(x + 14.0, yl, 180.0, 34.0), &mut a, "Nome", None);
                let e2 = u.campo(id("cmd"), r(x + 204.0, yl, w - 330.0, 34.0), &mut b, "Comando, por exemplo: npm run dev", None);
                if (u.botao(r(x + w - 114.0, yl + 1.0, 100.0, 32.0), "Adicionar", 1, !b.trim().is_empty()) || e1.or(e2) == Some(true)) && !b.trim().is_empty() { let mut v = l.clone(); v.push(json!({ "nome": if a.trim().is_empty() { b.trim() } else { a.trim() }, "cmd": b.trim() })); novo = Some(v); a.clear(); b.clear(); u.foco = None; }
                self.campos.insert("cmd_nome", a); self.campos.insert("cmd", b);
                if let Some(v) = novo { self.pap("term_meus", json!(v)); }
                y + 54.0 * l.len() as f32 + 76.0
            }
            _ => {
                let (p, c) = (self.pcfg["term_prompt"] == true, self.pcfg["term_curtos"] == true);
                let mut quer = None;
                self.cartao(u, x, y, w, 108.0);
                self.linha(u, r(x, y, w, 54.0), 0, None, "Prompt novo", "Pasta, ramo do git e uma seta que fica vermelha quando dá erro", 60.0);
                if u.chave(id("t_prompt"), x + w - 58.0, y + 14.5, p, true) { quer = Some((!p, c)); }
                self.linha(u, r(x, y + 54.0, w, 54.0), 1, None, "Comandos curtos", "Os da lista abaixo, em qualquer PowerShell", 60.0);
                if u.chave(id("t_curtos"), x + w - 58.0, y + 68.5, c, true) { quer = Some((p, !c)); }
                if let Some((p, c)) = quer {
                    if (p || c) && !terminal::scripts_livres() { self.modal = Some(Modal { titulo: "Liberar scripts do PowerShell".into(), texto: "O Windows bloqueia o arquivo de perfil do PowerShell por padrão. Para isto funcionar, a regra deste usuário muda para RemoteSigned: scripts feitos neste PC passam a rodar, e os baixados da internet continuam precisando de assinatura. Desfazer tudo, em Geral, devolve a regra de antes.".into(), itens: vec![], botao: "Liberar".into(), perigo: false, acao: Acao::Prompt(p, c) }); }
                    else { match terminal::perfil(p, c) { Ok(()) => { self.pap("term_prompt", json!(p)); self.pap("term_curtos", json!(c)); self.dizer("Pronto. Abra um PowerShell novo".into(), true) } Err(e) => self.dizer(e, false) } }
                }
                y += 126.0;
                let f = std::mem::replace(&mut u.fixo, true);
                u.ret(r(x, y, w, 92.0), 13.0, Cor(0x101117, 1.0));
                u.borda(r(x, y, w, 92.0), 13.0, Cor(0x808080, 0.25), 1.0);
                let l1 = u.larg("~\\Documents\\site", 13.0, 500);
                u.txt(r(x + 18.0, y + 14.0, 300.0, 20.0), "~\\Documents\\site", 13.0, 500, Cor(0x6ea8ff, 1.0), Al::E);
                u.txt(r(x + 28.0 + l1, y + 14.0, 200.0, 20.0), "main*", 13.0, 500, Cor(0xc79bff, 1.0), Al::E);
                u.risco((x + 20.0, y + 42.0), (x + 25.0, y + 47.0), Cor(0x5fd7e6, 1.0), 2.0); u.risco((x + 25.0, y + 47.0), (x + 20.0, y + 52.0), Cor(0x5fd7e6, 1.0), 2.0);
                u.txt(r(x + 36.0, y + 37.0, 300.0, 20.0), "gst", 13.0, 500, Cor(0xe6e8ef, 1.0), Al::E);
                u.txt(r(x + 18.0, y + 60.0, 400.0, 20.0), "## main...origin/main", 13.0, 500, Cor(0x6fdc8c, 1.0), Al::E);
                u.fixo = f;
                y = self.rotulo(u, x, y + 112.0, "Comandos curtos");
                self.cartao(u, x, y, w, 36.0 * terminal::CURTOS.len() as f32 + 8.0);
                for (k, (a, b)) in terminal::CURTOS.iter().enumerate() { let yy = y + 4.0 + 36.0 * k as f32; u.txt(r(x + 16.0, yy, 200.0, 36.0), a, 12.5, 600, Cor(mistura(acento(), if claro() { 1 } else { 0xfffffe }, 0.2), 1.0), Al::E); u.txt(r(x + 220.0, yy, w - 236.0, 36.0), b, 12.5, 400, Cor(BR, 0.7), Al::E); }
                y + 36.0 * terminal::CURTOS.len() as f32 + 26.0
            }
        }
    }
    // atalhos -------------------------------------------------------------
    fn bt_tecla(&mut self, u: &mut Ui, q: R, c: Cap, t: (u32, u32), on: bool) {
        let cap = self.cap == Some(c);
        let s = if cap { "Aperte as teclas...".to_string() } else if t.1 == 0 { "Definir".into() } else { fundo::nome(t) };
        if u.botao(q, &s, if cap { 1 } else { 0 }, on) { u.foco = None; if cap { self.cap = None; fundo::reler(); } else { self.cap = Some(c); fundo::soltar(); } }
    }
    fn grupo_teclas(&mut self, u: &mut Ui, x: f32, y: f32, w: f32, l: &[&'static str]) -> f32 {
        let on = self.pcfg["atalhos"] != false;
        self.cartao(u, x, y, w, 52.0 * l.len() as f32);
        for (k, n) in l.iter().enumerate() {
            let Some(t) = fundo::TECLAS.iter().find(|t| t.0 == *n) else { continue };
            let q = r(x, y + 52.0 * k as f32, w, 52.0);
            let oc = on && self.ocupadas.iter().any(|o| o == t.0);
            self.linha(u, q, k, None, t.1, if oc { "Outro programa já usa essas teclas. Escolha outras" } else { t.2 }, 224.0);
            self.bt_tecla(u, r(x + w - 214.0, q.y + 10.0, 200.0, 32.0), Cap::Tecla(t.0), fundo::tecla(&self.pcfg, t.0), on);
        }
        y + 52.0 * l.len() as f32 + 18.0
    }
    fn p_atalhos(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let mut y = self.titulo(u, x, y, w, "Atalhos", "Clique num botão e aperte as teclas que quiser. Backspace deixa sem atalho, Esc cancela.");
        y = self.chavesp(u, x, y, w, &[("atalhos", true, "Teclas de atalho ligadas", "Funcionam em qualquer lugar do Windows")]);
        y = self.rotulo(u, x, y, "Meus atalhos");
        let l = fundo::meus(&self.pcfg);
        let on = self.pcfg["atalhos"] != false;
        self.cartao(u, x, y, w, 54.0 * l.len() as f32 + 58.0);
        let mut novo = None;
        for (k, c) in l.iter().enumerate() {
            let q = r(x, y + 54.0 * k as f32, w, 54.0);
            let oc = on && self.ocupadas.iter().any(|o| *o == format!("meu{k}"));
            self.linha(u, q, k, None, c["nome"].as_str().unwrap_or(""), if oc { "Outro programa já usa essas teclas. Escolha outras" } else { c["alvo"].as_str().unwrap_or("") }, 310.0);
            self.bt_tecla(u, r(x + w - 214.0, q.y + 11.0, 200.0, 32.0), Cap::Meu(k), fundo::par(&c["tecla"]), on);
            if u.botao(r(x + w - 292.0, q.y + 11.0, 70.0, 32.0), "Tirar", 0, true) { let mut v = l.clone(); v.remove(k); novo = Some(v); }
        }
        let yl = y + 54.0 * l.len() as f32 + 12.0;
        let (mut a, mut b) = (self.campos.remove("at_nome").unwrap_or_default(), self.campos.remove("at_alvo").unwrap_or_default());
        let e1 = u.campo(id("at_nome"), r(x + 14.0, yl, 160.0, 34.0), &mut a, "Nome", None);
        let e2 = u.campo(id("at_alvo"), r(x + 184.0, yl, w - 408.0, 34.0), &mut b, "Programa, pasta ou site", None);
        if u.botao(r(x + w - 214.0, yl + 1.0, 92.0, 32.0), "Procurar", 0, true) { if let Some(e) = escolher(true) { if a.is_empty() { a = std::path::Path::new(&e).file_stem().unwrap_or_default().to_string_lossy().into(); } b = e; } }
        if (u.botao(r(x + w - 114.0, yl + 1.0, 100.0, 32.0), "Adicionar", 1, !b.trim().is_empty() && l.len() < 40) || e1.or(e2) == Some(true)) && !b.trim().is_empty() && l.len() < 40 {
            let al = b.trim().trim_matches('"').to_string();
            let al = if !al.contains("://") && !al.contains('\\') && al.contains('.') && !al.to_lowercase().ends_with(".exe") && !al.contains(' ') { format!("https://{al}") } else { al };
            let mut v = l.clone(); v.push(json!({ "nome": if a.trim().is_empty() { al.clone() } else { a.trim().to_string() }, "alvo": al, "tecla": [0, 0] })); novo = Some(v); a.clear(); b.clear(); u.foco = None;
        }
        self.campos.insert("at_nome", a); self.campos.insert("at_alvo", b);
        if let Some(v) = novo { self.pap("meus_atalhos", json!(v)); fundo::reler(); }
        y += 54.0 * l.len() as f32 + 76.0;
        for (t, a, b) in fundo::GRUPOS {
            y = self.rotulo(u, x, y, t);
            let g: Vec<&'static str> = fundo::TECLAS[*a..*b].iter().map(|t| t.0).collect();
            y = self.grupo_teclas(u, x, y, w, &g);
        }
        if u.botao(r(x, y, 210.0, 34.0), "Voltar às teclas de fábrica", 0, self.pcfg["teclas"].is_object()) { self.pap("teclas", Value::Null); fundo::reler(); }
        y + 44.0
    }
    fn procurar(&mut self) {
        self.cor.fundo(|c| { let l = papel::acervo(); c.manda(Msg::Papeis(l.clone())); if papel::previas(&l) { c.manda(Msg::Papeis(papel::acervo())); } });
    }
    fn usar_papel(&mut self, p: papel::Papel) {
        self.ocupado = Some("Colocando...".into());
        self.cor.fundo(move |c| c.manda(match papel::aplicar(&p) { Ok(()) => Msg::Aviso(format!("{} no papel de parede", p.nome), true), Err(e) => Msg::Aviso(format!("Não deu: {e}"), false) }));
    }
    fn trazer(&mut self, l: String) {
        self.ocupado = Some("Abrindo o link...".into());
        self.cor.fundo(move |c| {
            let ult = std::cell::Cell::new(0);
            let r = papel::do_link(&l, &|a, t| if a / 400_000 != ult.get() { ult.set(a / 400_000); c.manda(Msg::Baixando(if t > 0 { format!("Baixando {}%", a * 100 / t) } else { format!("Baixando {}", gb(a as u64)) })); });
            c.manda(match papel_pg::concluir(c, r, true) { Ok(s) => Msg::Aviso(s, true), Err(e) => Msg::Aviso(format!("Não deu: {e}"), false) });
        });
    }
    /// Arquivos, pastas ou .zip que a pessoa ja tem. Um .zip pode trazer varios.
    fn trazer_papeis(&mut self, l: Vec<String>) {
        self.ocupado = Some("Trazendo...".into());
        self.cor.fundo(move |c| {
            let (mut v, mut erro) = (vec![], None);
            let n = l.len();
            for (k, a) in l.iter().enumerate() {
                if n > 1 { c.manda(Msg::Baixando(format!("Trazendo {} de {n}", k + 1))); }
                match papel::importar_varios(std::path::Path::new(a)) { Ok(p) => v.extend(p), Err(e) => erro = Some(e) }
            }
            let m = match (v.first(), erro) {
                (None, e) => Msg::Aviso(format!("Não deu: {}", e.unwrap_or("nada para trazer".into())), false),
                (Some(p), e) => match papel::aplicar(p) {
                    Err(x) => Msg::Aviso(format!("Trouxe, mas {x}"), false),
                    Ok(()) => Msg::Aviso(if v.len() == 1 { format!("{} no papel de parede", p.nome) } else { format!("{} papéis trazidos. {} em uso{}", v.len(), p.nome, if e.is_some() { ". Alguns não serviram" } else { "" }) }, true),
                },
            };
            c.manda(m);
        });
    }
    fn trazer_icones(&mut self, l: Vec<String>) {
        self.ocupado = Some("Trazendo os ícones...".into());
        self.cor.fundo(move |c| {
            let l: Vec<std::path::PathBuf> = l.into_iter().map(Into::into).collect();
            c.manda(match crate::pacotes::importar(&l) { Ok((p, n)) => { c.manda(Msg::Pacote(p.clone())); Msg::Aviso(format!("{n} ícones em {p}"), true) } Err(e) => Msg::Aviso(format!("Não deu: {e}"), false) });
        });
    }
    /// Arrastaram arquivos para a janela: icones ou papel, conforme a pagina e o que tem dentro.
    pub fn soltaram(&mut self, l: Vec<String>) {
        if l.is_empty() || self.ocupado.is_some() { return; }
        let p = std::path::Path::new(&l[0]);
        let ic = self.pg == Icones && !["mp4", "webm", "pkg"].iter().any(|e| l[0].to_lowercase().ends_with(e)) || crate::pacotes::parece(p);
        if ic { if self.pg != Icones { self.entrar(Icones); } self.trazer_icones(l); } else { if self.pg != Papel { self.entrar(Papel); } self.trazer_papeis(l); }
    }
    fn p_papel(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        if self.aba == 3 { let y = self.titulo(u, x, y, w, "Personalizar", "O que o autor deste papel deixou mudar. Aparece na hora."); return self.p_opcoes(u, x, y, w); }
        let mut y = self.titulo(u, x, y, w, "Papel de parede", if self.aba == 4 { "Escolha um papel para cada música. Ele entra devagar quando ela toca e sai quando acaba." } else { ["Cole um link, escolha arquivos ou arraste para cá. Aceita .zip do Wallpaper Engine, com um ou vários papéis.", "Quando ele deve pausar, som, velocidade e troca automática. As regras de pausa também valem para os papéis do Wallpaper Engine.", "Funcionam em qualquer lugar do Windows. Clique num atalho para trocar as teclas."][self.aba] });
        const ABAS: [&str; 4] = ["Papéis", "Músicas", "Ajustes", "Teclas de atalho"];
        const QUAL: [usize; 4] = [0, 4, 1, 2];
        let lg: f32 = ABAS.iter().map(|a| u.larg(a, 12.0, 500) + 24.0).sum::<f32>() + 4.0;
        if let Some(k) = u.seg(id("abas_papel"), x + lg, y, &ABAS, QUAL.iter().position(|q| *q == self.aba).unwrap_or(0)) { self.aba = QUAL[k]; self.mus_sair(); if self.cap.take().is_some() { fundo::reler(); } self.ler_ocupadas(); }
        y += 46.0;
        if self.aba == 4 { return self.p_musicas(u, x, y, w); }
        if self.aba == 1 { return self.p_papel_ajustes(u, x, y, w); }
        if self.aba == 2 { return self.p_papel_teclas(u, x, y, w); }
        let livre = self.ocupado.is_none();
        if u.botao(r(x, y, 100.0, 34.0), "Colar link", 1, livre) { match colado() { Some(l) => self.trazer(l), None => self.dizer("Copie um link primeiro".into(), false) } }
        if u.botao(r(x + 108.0, y, 134.0, 34.0), "Escolher arquivo", 0, livre) { let l = escolher_varios(false); if !l.is_empty() { self.trazer_papeis(l); } }
        if u.botao(r(x + 250.0, y, 112.0, 34.0), "Troca rápida", 0, true) { if let Ok(e) = std::env::current_exe() { let _ = std::process::Command::new(e).arg("--seletor").spawn(); } }
        if u.botao(r(x + 370.0, y, 72.0, 34.0), "Livre", 0, livre && !self.usando.is_empty()) { match papel::aplicar(&papel::papel_livre()) { Ok(()) => { self.usando.clear(); self.refoto = true; self.dizer("Sem papel animado. Voltou o fundo do Windows".into(), true) } Err(e) => self.dizer(e, false) } }
        if u.botao(r(x + 450.0, y, 106.0, 34.0), "Abrir pasta", 0, true) { crate::acoes::abrir(&papel::pasta().to_string_lossy(), ""); }
        if self.volta % 30 == 0 || u.clique { self.opcoes = self.tem_opcoes(); }
        if self.opcoes && u.botao(r(x + 564.0, y, 116.0, 34.0), "Personalizar", 0, true) { self.aba = 3; self.outra = true; u.clique = false; }
        y += 52.0;
        let Some(l) = self.papeis.clone() else { u.txt(r(x, y, w, 60.0), "Procurando...", 13.0, 500, Cor(BR, 0.55), Al::C); return y + 60.0 };
        let (nm, nw) = (l.iter().filter(|p| !p.we).count(), l.iter().filter(|p| p.we).count());
        u.txt(r(x + 4.0, y, 300.0, 28.0), &format!("{} no PC", l.len()), 12.0, 600, Cor(BR, 0.55), Al::E);
        if let Some(k) = u.seg(id("filtro"), x + w, y, &["Todos", &format!("Meus ({nm})"), &format!("Wallpaper Engine ({nw})")], self.filtro) { self.filtro = k; }
        y += 42.0;
        let g: Vec<&papel::Papel> = l.iter().filter(|p| match self.filtro { 1 => !p.we, 2 => p.we, _ => true }).collect();
        if g.is_empty() {
            self.cartao(u, x, y, w, 76.0);
            u.txt(r(x + 16.0, y, w - 32.0, 76.0), if self.filtro == 2 { "Não achei papéis do Wallpaper Engine na Steam deste PC" } else { "Nada aqui ainda. Copie um link e clique em Colar link" }, 13.0, 500, Cor(BR, 0.55), Al::C);
            return y + 76.0;
        }
        let sel = self.usando.clone();
        self.tira = None;
        let (toque, y) = self.grade(u, x, y, w, &g, &sel, livre);
        if let Some(p) = self.tira.take() { self.modal = Some(Modal { titulo: "Apagar este papel?".into(), texto: "O arquivo vai para a Lixeira do Windows. Dá para recuperar de lá.".into(), itens: vec![p.nome.clone()], botao: "Apagar".into(), perigo: true, acao: Acao::TirarPapel(p) }); }
        if let Some(p) = toque { self.usar_papel(p); }
        y
    }
    fn tirar_papel(&mut self, p: papel::Papel) {
        match papel::tirar(&p) { Ok(()) => { if let Some(l) = &mut self.papeis { l.retain(|x| x.arq != p.arq); } self.usando = papel::atual(); self.dizer("Foi para a Lixeira".into(), true); } Err(e) => self.dizer(format!("Não saiu: {e}"), false) }
    }
    /// Os papeis em quatro colunas. Devolve o que foi clicado e onde a grade acaba.
    fn grade(&mut self, u: &mut Ui, x: f32, y: f32, w: f32, g: &[&papel::Papel], usando: &str, livre: bool) -> (Option<papel::Papel>, f32) {
        let q = (w - 36.0) / 4.0;
        let a = q * 9.0 / 16.0;
        u.carga = 2;
        let mut toque = None;
        for (k, p) in g.iter().enumerate() {
            let c = r(x + (k % 4) as f32 * (q + 12.0), y + (k / 4) as f32 * (a + 36.0), q, a);
            if c.y > 1600.0 || c.y + a + 36.0 < 0.0 { continue; } // fora da tela: nem abre a previa
            let (s, mut cl) = u.area(c);
            let sel = p.arq.to_string_lossy() == usando;
            let v = u.mola(id(&p.arq.to_string_lossy()), s as u8 as f32, 420.0, 30.0);
            let c2 = c.dentro(-2.0 * v);
            if p.previa.as_os_str().is_empty() || !u.foto(&p.previa.to_string_lossy(), c2, 10.0) { u.ret(c2, 10.0, Cor(CARTAO, 1.0)); u.ico(c.x + q / 2.0, c.y + a / 2.0, 22.0, ic::IMAGEM, Cor(BR, 0.25)); }
            if sel { u.borda(c.dentro(-3.0), 12.0, Cor(acento(), 1.0), 2.0); }
            if p.tipo != papel::Tipo::Imagem { u.bola(c.x + q - 17.0, c.y + 17.0, 10.0, Cor(0, 0.6)); u.ico(c.x + q - 16.5, c.y + 17.0, 10.0, ic::PLAY, Cor(BR, 0.95)); }
            u.txt(r(c.x + 2.0, c.y + a + 5.0, q - 4.0, 18.0), &p.nome, 11.5, if sel { 600 } else { 500 }, Cor(BR, if sel { 1.0 } else { 0.7 }), Al::E);
            if s && livre && self.pg == Papel && self.aba == 0 && papel::apagavel(p).is_some() {
                let b = r(c.x + 7.0, c.y + 7.0, 26.0, 26.0);
                let (sb, cb) = u.area(b);
                u.bola(b.x + 13.0, b.y + 13.0, 13.0, if sb { Cor(VERMELHO, 1.0) } else { Cor(0, 0.65) });
                u.ico(b.x + 13.0, b.y + 13.0, 13.0, ic::TRASH, Cor(0xfffffe, 1.0));
                if cb { cl = false; self.tira = Some((*p).clone()); }
            }
            if cl && livre { toque = Some((*p).clone()); }
        }
        (toque, y + g.len().div_ceil(4) as f32 * (a + 36.0))
    }
    /// Como segs, mas gravando nos ajustes do papel de parede.
    /// De onde a captura grava. Clicar abre a lista ali mesmo.
    fn aparelhos(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        use crate::aparelhos::{lista, Que};
        let mut y = self.rotulo(u, x, y, "De onde gravar");
        for (q, i, n, d) in [(Que::Mic, ic::MIC, "Microfone", "Para a sua voz"), (Que::Som, ic::SPEAKER, "Som do PC", "O que toca nesta saída entra no vídeo"), (Que::Tela, ic::DESKTOP, "Monitor", "Automático segue o jogo ou o mouse")] {
            let l = lista(q);
            let k = q.chave();
            let at = self.pcfg[k].as_str().unwrap_or("").to_string();
            let sel = l.iter().position(|a| a.0 == at);
            let ab = *self.estado.get(k).unwrap_or(&false);
            let a = 56.0 + if ab { l.len() as f32 * 38.0 + 8.0 } else { 0.0 };
            self.cartao(u, x, y, w, a);
            self.linha(u, r(x, y, w, 56.0), 0, Some((i, 0x5e5ce6)), n, d, 330.0);
            let nome = sel.map_or("Desligado agora, usando o padrão".to_string(), |s| l[s].1.clone());
            let (s, c) = u.area(r(x, y, w, 56.0));
            u.txt(r(x + w - 340.0, y, 304.0, 56.0), &nome, 13.0, 600, Cor(BR, if s { 1.0 } else { 0.78 }), Al::D);
            u.divisa(x + w - 20.0, y + 28.0, 4.5, if ab { 3 } else { 1 }, Cor(BR, 0.6));
            if c { self.estado.insert(k, !ab); }
            if ab { for (j, (id_, nm)) in l.iter().enumerate() {
                let q = r(x + 8.0, y + 56.0 + j as f32 * 38.0, w - 16.0, 36.0);
                let (s, c) = u.area(q);
                if s || sel == Some(j) { u.ret(q, 9.0, Cor(BR, if s { 0.09 } else { 0.05 })); }
                u.txt(r(q.x + 46.0, q.y, q.w - 90.0, q.h), nm, 13.0, if sel == Some(j) { 600 } else { 500 }, Cor(BR, 0.92), Al::E);
                if sel == Some(j) { u.ico(q.x + 24.0, q.y + 18.0, 15.0, ic::CHECK, Cor(acento(), 1.0)); }
                if c { self.pap(k, json!(id_)); self.estado.insert(k, false); }
            } }
            y += a + 10.0;
        }
        y + 8.0
    }
    /// O que passa do monitor nao aparece no video: melhor dizer do que deixar parecer defeito.
    fn nota_tela(&self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let hz = unsafe { let mut d = windows::Win32::Graphics::Gdi::DEVMODEW { dmSize: size_of::<windows::Win32::Graphics::Gdi::DEVMODEW>() as u16, ..Default::default() }; let _ = windows::Win32::Graphics::Gdi::EnumDisplaySettingsW(None, windows::Win32::Graphics::Gdi::ENUM_CURRENT_SETTINGS, &mut d); d.dmDisplayFrequency };
        let sh = unsafe { windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(windows::Win32::UI::WindowsAndMessaging::SM_CYSCREEN) };
        u.txt(r(x + 4.0, y - 10.0, w - 8.0, 18.0), &format!("O seu monitor é {sh}p a {hz} Hz. Resolução ou quadros acima disso não deixam o vídeo melhor. A gravação usa o ajuste novo na próxima vez"), 11.5, 400, Cor(BR, 0.5), Al::E);
        y + 20.0
    }
    fn segsp(&mut self, u: &mut Ui, x: f32, y: f32, w: f32, l: &[(&'static str, &str, &str, &[(&str, &str)])]) -> f32 {
        self.cartao(u, x, y, w, 54.0 * l.len() as f32);
        for (k, (c, n, d, op)) in l.iter().enumerate() {
            let q = r(x, y + 54.0 * k as f32, w, 54.0);
            self.linha(u, q, k, None, n, d, 310.0);
            let v = regras::s(&self.pcfg, c);
            let nomes: Vec<&str> = op.iter().map(|o| o.1).collect();
            if let Some(s) = u.seg(id(c) ^ 0x77, x + w - 14.0, q.y + 13.0, &nomes, op.iter().position(|o| o.0 == v).unwrap_or(0)) { self.pap(c, json!(op[s].0)); }
        }
        y + 54.0 * l.len() as f32 + 18.0
    }
    fn p_papel_ajustes(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let a = regras::ACOES;
        let ap = &a[2..];
        let curto: [(&str, &str); 3] = [a[0], ap[0], ap[1]];
        let mut y = self.rotulo(u, x, y, "Quando pausar");
        y = self.segsp(u, x, y, w, &[
            ("cheia", "Jogo ou programa em tela cheia", "Parar também libera a memória", a),
            ("max", "Janela maximizada", "Só no monitor onde ela está", a),
            ("foco", "Outro programa em uso", "Qualquer janela na frente da área de trabalho", a),
            ("audio", "Outro programa tocando som", "Volta depois de 3 segundos de silêncio", a),
            ("tela", "Tela bloqueada ou desligada", "", &curto),
            ("bateria", "Notebook na bateria", "", &curto),
        ]);
        y = self.rotulo(u, x, y, "Regras por programa");
        let l: Vec<Value> = self.pcfg["programas"].as_array().cloned().unwrap_or_default();
        let mut novo: Option<Vec<Value>> = None;
        self.cartao(u, x, y, w, 54.0 * (l.len() + 1) as f32);
        for (k, p) in l.iter().enumerate() {
            let q = r(x, y + 54.0 * k as f32, w, 54.0);
            let e = p["exe"].as_str().unwrap_or("").to_string();
            self.linha(u, q, k, None, &e, "", 540.0);
            if u.botao(r(x + w - 84.0, q.y + 12.0, 70.0, 30.0), "Tirar", 0, true) { let mut v = l.clone(); v.remove(k); novo = Some(v); }
            let nomes: Vec<&str> = a.iter().map(|o| o.1).collect();
            let at = a.iter().position(|o| p["acao"] == o.0).unwrap_or(0);
            if let Some(s) = u.seg(id(&e) ^ 0x51, x + w - 94.0, q.y + 13.0, &nomes, at) { let mut v = l.clone(); v[k]["acao"] = json!(a[s].0); novo = Some(v); }
            if let Some(s) = u.seg(id(&e) ^ 0x52, x + w - 384.0, q.y + 13.0, &["Aberto", "Na frente"], (p["quando"] == "frente") as usize) { let mut v = l.clone(); v[k]["quando"] = json!(["aberto", "frente"][s]); novo = Some(v); }
        }
        let q = r(x, y + 54.0 * l.len() as f32, w, 54.0);
        self.linha(u, q, l.len(), None, "Adicionar programa", "Continuar libera o papel de parede mesmo que outra regra pausasse", 120.0);
        if u.botao(r(x + w - 104.0, q.y + 12.0, 90.0, 30.0), "Escolher", 0, true) { if let Some(e) = escolher(true) {
            let n = e.rsplit('\\').next().unwrap_or("").to_string();
            let n = n.strip_suffix(".exe").unwrap_or(&n).to_string();
            if !n.is_empty() && !l.iter().any(|p| p["exe"].as_str().is_some_and(|x| x.eq_ignore_ascii_case(&n))) { let mut v = l.clone(); v.push(json!({"exe": n, "quando": "aberto", "acao": "pausar"})); novo = Some(v); }
        } }
        if let Some(v) = novo { self.pap("programas", json!(v)); }
        y += 54.0 * (l.len() + 1) as f32 + 18.0;
        y = self.rotulo(u, x, y, "Vídeo e som");
        self.cartao(u, x, y, w, 54.0 * 3.0);
        self.linha(u, r(x, y, w, 54.0), 0, None, "Som do papel de parede", "Desligado de fábrica", 60.0);
        let som = self.pcfg["mudo"] == false;
        if u.chave(id("pp_som"), x + w - 58.0, y + 14.5, som, true) { self.pap("mudo", json!(som)); }
        for (k, (c, n, a, b, pad)) in [("volume", "Volume", 0.0, 100.0, 50), ("velocidade", "Velocidade", 25.0, 200.0, 100)].into_iter().enumerate() {
            let q = r(x, y + 54.0 * (k + 1) as f32, w, 54.0);
            self.linha(u, q, 1, None, n, "", 310.0);
            let v = regras::n(&self.pcfg, c, pad) as f32;
            u.txt(r(x + w - 64.0, q.y, 50.0, 54.0), &format!("{v:.0}%"), 12.0, 500, Cor(BR, 0.6), Al::D);
            if let Some(n) = u.regua(id(c) ^ 0x77, x + w - 270.0, q.y + 27.0, 196.0, v, a, b) { let n = if k == 1 { (n / 5.0).round() * 5.0 } else { n }; if n != v { self.pap(c, json!(n as i64)); } }
        }
        y += 54.0 * 3.0 + 18.0;
        y = self.segsp(u, x, y, w, &[("encaixe", "Encaixe na tela", "", &[("cobrir", "Preencher"), ("caber", "Inteiro"), ("esticar", "Esticar")])]);
        y = self.rotulo(u, x, y, "Cenas");
        y = self.segsp(u, x, y, w, &[("cena_res", "Qualidade", "Menor pesa menos na placa de vídeo", &[("auto", "Automática"), ("alta", "Alta"), ("media", "Média"), ("baixa", "Baixa")])]) - 18.0;
        self.cartao(u, x, y, w, 54.0);
        self.linha(u, r(x, y, w, 54.0), 1, None, "Quadros por segundo", "", 240.0);
        const FPS: [i64; 5] = [15, 30, 60, 120, 144];
        let at = regras::n(&self.pcfg, "cena_fps", 60);
        if let Some(k) = u.seg(id("cena_fps"), x + w - 14.0, y + 13.0, &["15", "30", "60", "120", "144"], FPS.iter().position(|f| *f == at).unwrap_or(2)) { self.pap("cena_fps", json!(FPS[k])); }
        y += 72.0;
        y = self.rotulo(u, x, y, "Trocar sozinho");
        y = self.segsp(u, x, y, w, &[
            ("lista", "Trocar a cada", "", &[("0", "Nunca"), ("5", "5 min"), ("15", "15 min"), ("30", "30 min"), ("60", "1 h")]),
            ("lista_de", "Quais entram", "Vale também para os atalhos", &[("todos", "Todos"), ("meus", "Meus"), ("we", "Engine"), ("videos", "Vídeos")]),
            ("ordem", "Ordem", "", &[("seguida", "Em sequência"), ("sorteio", "Sorteio")]),
        ]);
        y = self.rotulo(u, x, y, "Outros");
        self.cartao(u, x, y, w, 108.0);
        self.linha(u, r(x, y, w, 54.0), 0, None, "Abrir com o Windows", "Papel de parede animado e teclas de atalho", 60.0);
        let ini = self.pcfg["inicio"] != false;
        if u.chave(id("pp_ini"), x + w - 58.0, y + 14.5, ini, true) { self.pap("inicio", json!(!ini)); }
        self.linha(u, r(x, y + 54.0, w, 54.0), 1, None, "Usar o Wallpaper Engine nas cenas em 3D", "Desligado, ele nunca abre", 60.0);
        let we = self.pcfg["usa_we"] == true;
        if u.chave(id("pp_we"), x + w - 58.0, y + 68.5, we, true) { self.pap("usa_we", json!(!we)); }
        y += 108.0;
        y
    }
    fn p_papel_teclas(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let y = self.grupo_teclas(u, x, y, w, &["leque", "prox", "ant", "sorte", "pausa", "mudo"]);
        y + u.par(x + 4.0, y, w - 8.0, "Esc cancela. Backspace deixa sem atalho. No leque: roda do mouse ou setas escolhem, Enter aplica, Esc fecha.", 11.5, 400, Cor(BR, 0.45))
    }
    fn acentos(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        self.cartao(u, x, y, w, 54.0);
        self.linha(u, r(x, y, w, 54.0), 0, None, "Cor de destaque", "", 370.0);
        let at = self.cfg.s("acento", "Azul");
        for (k, (n, c)) in ACENTOS.iter().enumerate() {
            let cx = x + w - 140.0 - 30.0 * (ACENTOS.len() - 1 - k) as f32;
            u.bola(cx, y + 27.0, 9.0, Cor(*c, 1.0));
            if at == *n { u.borda(r(cx - 13.0, y + 14.0, 26.0, 26.0), 13.0, Cor(BR, 0.9), 1.5); }
            if u.area(r(cx - 14.0, y + 13.0, 28.0, 28.0)).1 { self.cfgp(&[("acento", json!(n))]); }
        }
        if at.starts_with('#') { u.bola(x + w - 140.0 - 30.0 * ACENTOS.len() as f32, y + 27.0, 9.0, Cor(cor_de(&at), 1.0)); u.borda(r(x + w - 153.0 - 30.0 * ACENTOS.len() as f32, y + 14.0, 26.0, 26.0), 13.0, Cor(BR, 0.9), 1.5); }
        if u.botao(r(x + w - 112.0, y + 12.0, 98.0, 30.0), "Outra cor", 0, true) { self.pedir_cor("acento", cor_de(&at)); }
        if let Some(c) = self.cor_nova("acento") { self.cfgp(&[("acento", json!(format!("#{c:06x}")))]); }
        y + 72.0
    }
    fn p_dock(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let mut y = self.titulo(u, x, y, w, "Dock", "Arraste os ícones no próprio dock para mudar a ordem. Clique direito fixa ou remove.");
        y = self.chaves(u, x, y, w, &[("mostra_dock", true, None, "Mostrar o dock", ""), ("dock_nomes", true, None, "Nomes ao passar o mouse", ""), ("musica_no_dock", false, None, "Música no dock", "Capa, nome e letra ao lado dos programas")]);
        y = self.reguas(u, x, y, w, &[("dock_tam", 44, "Tamanho", "", 30.0, 72.0, ""), ("dock_zoom", 55, "Zoom ao passar o mouse", "", 0.0, 100.0, "%"), ("dock_vao", 6, "Espaço entre os ícones", "", 0.0, 24.0, ""), ("dock_canto", 68, "Cantos", "Mais retos ou mais redondos", 0.0, 100.0, "%"), ("dock_baixo", 7, "Distância da borda", "", 0.0, 40.0, "")]);
        y = self.segs(u, x, y, w, &[("dock_esconder", "Esconder", "Inteligente some só quando uma janela chega perto", &[("nunca", "Nunca"), ("inteligente", "Inteligente"), ("sempre", "Sempre")])]);
        y = self.chaves(u, x, y, w, &[("dock_programas", true, None, "Botão Programas", "Abre a tela com todos os programas"), ("dock_lixeira", true, None, "Lixeira", "")]);
        if u.botao(r(x, y, 160.0, 34.0), "Trocar os ícones", 0, true) { self.entrar(Icones); u.clique = false; }
        y + 44.0
    }
    fn p_barra(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let mut y = self.titulo(u, x, y, w, "Barra de cima", "");
        y = self.chaves(u, x, y, w, &[("mostra_barra", true, None, "Mostrar a barra", ""), ("relogio_barra", false, None, "Relógio na barra", "A hora já aparece na ilha"), ("ver_data", true, None, "Data", ""), ("ver_segundos", false, None, "Segundos", "")]);
        y = self.chaves(u, x, y, w, &[("ver_uso", true, None, "CPU e memória", "Clique abre o gerenciador de tarefas"), ("ver_rede", false, None, "Velocidade da rede", "")]);
        y = self.rotulo(u, x, y, "Botões");
        self.chaves(u, x, y, w, &[("ver_titulo", true, None, "Título da janela", ""), ("ver_rede_botao", true, None, "Rede", ""), ("ver_sino", true, None, "Sino", "Abre os avisos do Windows"), ("ver_bandeja", true, None, "Setinha dos apps abertos", "Os programas em segundo plano, como no Windows"), ("ver_som", true, None, "Som", ""), ("ver_busca", true, None, "Busca", ""), ("ver_central", true, None, "Central de controle", "")])
    }
    fn p_ilha(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let y = self.titulo(u, x, y, w, "Dynamic Island", "");
        let y = self.chaves(u, x, y, w, &[("mostra_ilha", true, None, "Mostrar a ilha", ""), ("letra", true, None, "Letra da música", "Fontes e ajuste do tempo ficam em Letras"), ("avisos", true, None, "Notificações na ilha", "Substituem os avisos do Windows, que continuam na central"), ("clima", true, None, "Clima", "Temperatura quando não há música"), ("ilha_som", true, None, "Volume, equalizador e Boost", "Só na música, com a ilha aberta"), ("clipes", true, None, "Videoclipe junto com a música", "Mudo e sincronizado. Os vídeos ficam na pasta clipes")]);
        let y = self.segs(u, x, y, w, &[("ilha_mostra", "O que ela mostra parada", "Avisos, volume e downloads aparecem sempre", &[("musica", "Música"), ("hora", "Hora"), ("pc", "PC"), ("avisos", "Só avisos")]), ("ilha_lugar", "Lugar", "", &[("topo", "Em cima"), ("dock", "Junto do dock")])]);
        let y = self.segs(u, x, y, w, &[("ilha_forma", "Formato", "", &[("pilula", "Flutuante"), ("notch", "Notch")]), ("ilha_cor", "Fundo", "Música: usa as cores da capa", &[("musica", "Música"), ("vidro", "Vidro"), ("preta", "Preta"), ("propria", "Minha cor")])]);
        self.reguas(u, x, y, w, &[("aviso_tempo", 5, "Tempo das notificações", "", 2.0, 15.0, " s")])
    }
    fn p_janelas(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let y = self.titulo(u, x, y, w, "Janelas", "");
        let y = self.chaves(u, x, y, w, &[("anim_janelas", true, None, "Animar janelas", "Abrir, fechar, minimizar e restaurar"), ("alttab", true, None, "Alt+Tab novo", "Em vidro, no meio da tela. Setas escolhem, Q fecha"), ("alttab_janelas", false, None, "Um ícone por janela", "Só no estilo de ícones. Desligado, junta as janelas do mesmo programa"), ("explorador_limpo", true, None, "Explorador limpo", "Recolhe a faixa de opções. Vale nas próximas janelas")]);
        let y = self.segs(u, x, y, w, &[("alttab_modo", "Estilo do Alt+Tab", "", &[("previa", "Prévia"), ("icones", "Ícones")])]);
        if u.botao(r(x, y, 210.0, 34.0), "Escolher as animações", 0, true) { self.entrar(Animacoes); u.clique = false; return y; }
        let mut y = self.rotulo(u, x, y + 52.0, "Transparência");
        let tudo = self.cfg.b("solido", false);
        y = self.chaves(u, x, y, w, &[("solido", false, None, "Tirar a transparência de tudo", "Janelas, barra, dock, ilha, painéis e menu Iniciar")]);
        if tudo { return y; }
        y = self.chaves(u, x, y, w, &[("transp", true, None, "Janelas transparentes", "Escolha quais logo abaixo")]);
        if !self.cfg.b("transp", true) { return y; }
        y = self.chaves(u, x, y, w, &[("transp_explorador", true, None, "Explorador de Arquivos", ""), ("transp_notas", true, None, "Bloco de Notas", ""), ("transp_terminal", true, None, "Terminal", "Também o PowerShell e o Prompt"), ("transp_config", true, None, "Configurações", "E os apps da loja do Windows"), ("transp_outros", true, None, "Ferramentas do Windows", "Paint, Registro e Painel de Controle")]);
        self.reguas(u, x, y, w, &[("transp_forca", 88, "Opacidade", "Mais transparente ou mais sólido", 60.0, 98.0, "%")])
    }

    fn p_otimizar(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let mut y = self.titulo(u, x, y, w, "Otimizar", "O app leu as peças do seu PC e marcou o que vale a pena nele. Tudo guarda o valor original e pode ser desfeito.");
        y = self.faixa_admin(u, x, y, w);
        let Some(p) = self.pc.clone() else { u.txt(r(x, y, w, 60.0), "Lendo o seu PC...", 14.0, 500, Cor(BR, 0.6), Al::C); return y + 60.0 };
        // resumo
        let ind = self.indicados(&["jogos", "sistema"]);
        let falta: Vec<&'static Aj> = ind.iter().copied().filter(|a| !self.estado[a.id]).collect();
        let (n, t) = (ind.len() - falta.len(), ind.len());
        self.cartao(u, x, y, w, 118.0);
        let v = u.mola(id("anel"), n as f32 / t.max(1) as f32, 90.0, 18.0);
        u.anel(x + 62.0, y + 59.0, 36.0, 7.0, v, Cor(if n == t { VERDE } else { 0xff9f0a }, 1.0));
        u.txt(r(x + 26.0, y + 39.0, 72.0, 40.0), &format!("{n}/{t}"), 18.0, 700, Cor(BR, 1.0), Al::C);
        u.txt(r(x + 120.0, y + 26.0, w - 320.0, 24.0), &if n == t { "Tudo que vale a pena está ligado".to_string() } else if falta.len() == 1 { "Falta 1 ajuste recomendado".into() } else { format!("Faltam {} ajustes recomendados", falta.len()) }, 16.0, 600, Cor(BR, 1.0), Al::E);
        u.par(x + 120.0, y + 54.0, w - 330.0, "Escolhidos para este processador, placa de vídeo, memória e disco. Nada de atualização ou antivírus é desligado.", 12.0, 400, Cor(BR, 0.55));
        if u.botao(r(x + w - 178.0, y + 24.0, 160.0, 34.0), "Otimizar este PC", 1, !falta.is_empty()) {
            self.modal = Some(Modal { titulo: "Otimizar este PC".into(), texto: "Vou ligar estes ajustes. O valor original de cada um fica guardado.".into(), itens: falta.iter().map(|a| a.nome.to_string()).collect(), botao: "Aplicar".into(), perigo: false, acao: Acao::Lote(falta.iter().map(|a| a.id).collect()) });
        }
        if u.botao(r(x + w - 178.0, y + 66.0, 160.0, 30.0), "Desfazer esta tela", 0, LISTA.iter().any(|a| a.grupo != "privacidade" && self.estado[a.id] && !a.ausente())) {
            self.modal = Some(Modal { titulo: "Desfazer esta tela".into(), texto: "Tudo que está ligado em Jogos e Sistema volta ao valor que tinha antes, ou ao padrão do Windows.".into(), itens: vec![], botao: "Desfazer".into(), perigo: false, acao: Acao::Voltar(LISTA.iter().filter(|a| a.grupo != "privacidade").map(|a| a.id).collect()) });
        }
        y += 134.0;
        // pecas
        let tipo = match p.ssd { Some(true) => "SSD", Some(false) => "HD", None => "Disco" };
        let ram = format!("{} GB{}", p.ram_gb(), if p.ram_mhz > 0 { format!(" a {} MHz", p.ram_mhz) } else { String::new() });
        let pecas = [
            (ic::CPU, 0x0a84ff, "Processador", p.cpu.clone(), format!("{} núcleos, {} threads{}", p.nucleos, p.threads, if p.hibrida { ", híbrido" } else { "" })),
            (ic::GRAPHICS_CARD, 0x30d158, "Placa de vídeo", if p.gpu.is_empty() { "Não identificada".into() } else { p.gpu.clone() }, if p.vram > 0 { format!("{} de vídeo", gb(p.vram)) } else { "Memória não informada".into() }),
            (ic::MEMORY, 0xbf5af2, "Memória", ram, match p.pentes { 0 => "Pentes não informados".into(), 1 => "1 pente".into(), n => format!("{n} pentes") }),
            (ic::HARD_DRIVE, 0xff9f0a, tipo, if p.disco.is_empty() { "Disco do Windows".into() } else { p.disco.clone() }, format!("{} livres de {}", gb(p.livre), gb(p.total))),
            (ic::MONITOR, 0x64d2ff, "Monitor", format!("{} x {}", p.larg, p.alt), format!("{} Hz", p.hz)),
            (ic::WINDOWS, 0x5e5ce6, "Sistema", p.windows.clone(), format!("Compilação {}{}", p.build, if p.notebook { ", notebook" } else { "" })),
        ];
        let l = (w - 24.0) / 3.0;
        for (k, (i, c, a, b, d)) in pecas.iter().enumerate() {
            let q = r(x + (k % 3) as f32 * (l + 12.0), y + (k / 3) as f32 * 90.0, l, 78.0);
            self.cartao(u, q.x, q.y, q.w, q.h);
            u.ladrilho(q.x + 13.0, q.y + 14.0, 26.0, *i, *c);
            u.txt(r(q.x + 50.0, q.y + 9.0, l - 60.0, 16.0), a, 11.0, 500, Cor(BR, 0.5), Al::E);
            u.txt(r(q.x + 50.0, q.y + 25.0, l - 60.0, 20.0), b, 13.0, 600, Cor(BR, 0.97), Al::E);
            u.txt(r(q.x + 50.0, q.y + 46.0, l - 60.0, 17.0), d, 11.5, 400, Cor(BR, 0.5), Al::E);
        }
        y += 188.0;
        // achados
        let mut a: Vec<(char, u32, String, String, Option<(String, Acao)>)> = vec![];
        if p.hz_max > p.hz + 4 { a.push((ic::MONITOR, 0xff453a, format!("Seu monitor aceita {} Hz e está em {}", p.hz_max, p.hz), "É a mudança mais visível de todas: tudo se move mais liso".into(), Some((format!("Usar {} Hz", p.hz_max), Acao::Hz(p.hz_max))))); }
        if p.ram_mhz > 0 && p.ram_mhz < p.ram_max { a.push((ic::MEMORY, 0xff9f0a, format!("A memória roda a {} MHz e aguenta {}", p.ram_mhz, p.ram_max), "Ative o perfil XMP, EXPO ou DOCP na BIOS. Isso só dá para fazer lá".into(), None)); }
        else if (2133..=2666).contains(&p.ram_mhz) && !p.notebook { a.push((ic::MEMORY, 0xff9f0a, format!("A memória está em {} MHz", p.ram_mhz), "Se na caixa dos pentes diz 3000 ou mais, ative o perfil XMP na BIOS".into(), None)); }
        if p.pentes == 1 { a.push((ic::MEMORY, 0xff9f0a, "Só 1 pente de memória".into(), "Dois pentes iguais costumam render mais quadros do que qualquer ajuste daqui".into(), None)); }
        if p.ssd == Some(false) { a.push((ic::HARD_DRIVE, 0xff9f0a, "O Windows está em um HD".into(), "Trocar por um SSD é o que mais mudaria este PC".into(), None)); }
        if p.total > 0 && p.livre * 10 < p.total { a.push((ic::HARD_DRIVE, 0xff453a, format!("Só {} livres no disco do Windows", gb(p.livre)), "Abaixo de 10% ele perde velocidade. Veja Memória e limpeza".into(), None)); }
        if !a.is_empty() {
            y = self.rotulo(u, x, y, "Achei no seu PC");
            self.cartao(u, x, y, w, 58.0 * a.len() as f32);
            for (k, (i, c, n, d, b)) in a.into_iter().enumerate() {
                let q = r(x, y, w, 58.0);
                self.linha(u, q, k, Some((i, c)), &n, &d, if b.is_some() { 130.0 } else { 10.0 });
                if let Some((t, ac)) = b { if u.botao(r(x + w - 126.0, y + 14.0, 112.0, 30.0), &t, 1, true) { self.agir(ac); } }
                y += 58.0;
            }
            y += 18.0;
        }
        y = self.rotulo(u, x, y, "Jogos");
        y = self.ajs(u, x, y, w, "jogos");
        y = self.rotulo(u, x, y, "Sistema");
        self.ajs(u, x, y, w, "sistema")
    }

    fn p_energia(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        use energia::Op;
        let mut y = self.titulo(u, x, y, w, "Processador", "Vale para o plano de energia em uso, com o PC na tomada.");
        // uso ao vivo
        self.cartao(u, x, y, w, 132.0);
        let (at, mx) = energia::mhz(self.uso.nucleo.len());
        u.txt(r(x + 18.0, y + 14.0, 200.0, 30.0), &format!("{:.0}%", self.uso.total * 100.0), 24.0, 700, Cor(BR, 1.0), Al::E);
        u.txt(r(x + 18.0, y + 44.0, 200.0, 18.0), &if at > 0 { format!("{:.2} de {:.2} GHz", at as f32 / 1000.0, mx as f32 / 1000.0).replace('.', ",") } else { "Uso total".into() }, 12.0, 400, Cor(BR, 0.55), Al::E);
        let n = self.uso.nucleo.len().max(1);
        let (gx, gw) = (x + 190.0, w - 210.0);
        let e = (gw / n as f32).min(30.0);
        for k in 0..self.uso.nucleo.len() {
            let v = u.mola(id("nuc") ^ k as u64, self.uso.nucleo[k], 70.0, 14.0).clamp(0.0, 1.0);
            let q = r(gx + gw - e * (n - k) as f32, y + 18.0, e - 4.0, 96.0);
            u.ret(q, 4.0, Cor(BR, 0.06));
            let a = (96.0 * v).max(3.0);
            u.ret(r(q.x, q.y + 96.0 - a, q.w, a), 4.0f32.min(a / 2.0), Cor(if v > 0.85 { VERMELHO } else if v > 0.55 { 0xff9f0a } else { VERDE }, 1.0));
        }
        y += 150.0;
        y = self.rotulo(u, x, y, "Plano de energia");
        let at = energia::ativo();
        let ps = self.planos.clone();
        let tem_max = ps.iter().any(|p| p.nome.contains("máximo") || p.nome.contains("Ultimate"));
        let linhas = ps.len() + !tem_max as usize;
        self.cartao(u, x, y, w, 46.0 * linhas as f32);
        for (k, p) in ps.iter().enumerate() {
            let q = r(x, y, w, 46.0);
            self.linha(u, q, k, None, &p.nome, "", 60.0);
            let s = Some(p.id) == at;
            u.ico(x + w - 28.0, y + 23.0, 19.0, if s { ic::CHECK_CIRCLE } else { ic::CIRCLE }, Cor(if s { VERDE } else { BR }, if s { 1.0 } else { 0.14 }));
            if u.area(q).1 && !s { match energia::usar(p.id) { Ok(()) => { self.energia_ler(); } Err(e) => self.dizer(format!("Não mudou: {e}"), false) } }
            y += 46.0;
        }
        if !tem_max {
            self.linha(u, r(x, y, w, 46.0), ps.len(), None, "Desempenho máximo", "", 130.0);
            if u.botao(r(x + w - 104.0, y + 8.0, 90.0, 30.0), "Ativar", 0, true) { match energia::maximo() { Ok(()) => { self.energia_ler(); self.dizer("Plano Desempenho máximo em uso".into(), true) } Err(e) => self.dizer(format!("Não mudou: {e}"), false) } }
            y += 46.0;
        }
        y += 18.0;
        y = self.rotulo(u, x, y, "Ajuste fino");
        let nb = self.pc.as_ref().is_some_and(|p| p.notebook);
        let rs: [(&str, Op, &str, &str, f32); 3] = [("parque", Op::Parque, "Núcleos sempre acordados", if nb { "Em notebook, 100% gasta mais bateria" } else { "100% evita a demora de acordar um núcleo no meio do jogo" }, 0.0), ("min", Op::Minimo, "Velocidade mínima", "100% deixa a CPU sempre no máximo: mais calor, ganho pequeno", 0.0), ("max", Op::Maximo, "Velocidade máxima", "99% desliga o turbo e esfria o PC. 100% é o normal", 50.0)];
        self.cartao(u, x, y, w, 58.0 * 3.0 + 56.0 * 3.0);
        for (k, (c, o, n, d, a)) in rs.iter().enumerate() {
            let q = r(x, y, w, 58.0);
            self.linha(u, q, k, None, n, d, 300.0);
            if let Some(v) = self.ops.get(c).copied().flatten() {
                u.txt(r(x + w - 66.0, y, 50.0, 58.0), &format!("{v}%"), 12.0, 600, Cor(BR, 0.7), Al::D);
                if let Some(nv) = u.regua(id(c), x + w - 280.0, y + 29.0, 200.0, v as f32, *a, 100.0) { self.ops.insert(c, Some(nv as u32)); if let Err(e) = energia::por(*o, nv as u32) { self.dizer(format!("Não mudou: {e}"), false); self.energia_ler(); } }
            } else { u.txt(r(x + w - 216.0, y, 200.0, 58.0), "Não disponível", 12.0, 500, Cor(BR, 0.4), Al::D); }
            y += 58.0;
        }
        for (c, o, n, d, on, off) in [("turbo", Op::Turbo, "Turbo agressivo", "A CPU sobe mais rápido quando o jogo pede", 2, 1), ("usb", Op::Usb, "USB sempre acordado", "Evita mouse, teclado e headset dormindo", 0, 1), ("pcie", Op::Pcie, "Placa de vídeo sem economia no PCIe", "Evita a pequena espera ao voltar do repouso", 0, 1)] {
            self.linha(u, r(x, y, w, 56.0), 1, None, n, d, 60.0);
            let v = self.ops.get(c).copied().flatten();
            if u.chave(id(c), x + w - 58.0, y + 15.5, v == Some(on), v.is_some()) { if let Err(e) = energia::por(o, if v == Some(on) { off } else { on }) { self.dizer(format!("Não mudou: {e}"), false); } self.energia_ler(); }
            y += 56.0;
        }
        y += 16.0;
        if u.botao(r(x, y, 190.0, 32.0), "Voltar energia ao original", 0, ajustes::guardados().keys().any(|k| k.starts_with("energia"))) { let r = energia::desfazer(); self.energia_ler(); match r { Ok(()) => self.dizer("Energia voltou ao original".into(), true), Err(e) => self.dizer(e, false) } }
        y + 40.0
    }

    fn p_memoria(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let mut y = self.titulo(u, x, y, w, "Memória e limpeza", "");
        let m = self.mem.clone();
        let us = m.total.saturating_sub(m.livre);
        let f = us as f32 / m.total.max(1) as f32;
        self.cartao(u, x, y, w, 150.0);
        let v = u.mola(id("ram"), f, 60.0, 14.0);
        let c = if f > 0.88 { VERMELHO } else if f > 0.7 { 0xff9f0a } else { VERDE };
        u.anel(x + 76.0, y + 75.0, 50.0, 9.0, v, Cor(c, 1.0));
        u.txt(r(x + 26.0, y + 53.0, 100.0, 28.0), &format!("{:.0}%", v * 100.0), 22.0, 700, Cor(BR, 1.0), Al::C);
        u.txt(r(x + 26.0, y + 78.0, 100.0, 18.0), "em uso", 11.0, 500, Cor(BR, 0.5), Al::C);
        u.txt(r(x + 152.0, y + 24.0, w - 340.0, 22.0), &format!("{} usados de {}", gb(us), gb(m.total)), 15.0, 600, Cor(BR, 1.0), Al::E);
        let dica = if f > 0.85 { "Está quase cheia. Limpar encolhe só o que está parado no fundo. Fechar o que mais usa ajuda mais." } else { "Tem folga. Memória livre não deixa o PC mais rápido, então limpar agora quase não muda nada." };
        u.par(x + 152.0, y + 50.0, w - 350.0, dica, 12.0, 400, Cor(BR, 0.55));
        u.txt(r(x + 152.0, y + 108.0, w - 340.0, 18.0), &format!("{} guardados para reabrir programas rápido", gb(m.cache)), 11.5, 500, Cor(BR, 0.4), Al::E);
        let livre = self.ocupado.is_none();
        if u.botao(r(x + w - 176.0, y + 58.0, 158.0, 34.0), "Limpar memória", 1, livre) { self.limpar(); }
        y += 168.0;
        y = self.rotulo(u, x, y, "Quem mais usa");
        let l = self.maiores.clone();
        self.cartao(u, x, y, w, 40.0 * l.len() as f32 + 8.0);
        let mx = l.first().map_or(1, |a| a.1).max(1);
        y += 4.0;
        for (n, b, q) in &l {
            u.txt(r(x + 16.0, y, 210.0, 40.0), &if *q > 1 { format!("{n}  ({q})") } else { n.clone() }, 12.5, 500, Cor(BR, 0.92), Al::E);
            u.barra(id(n), r(x + 236.0, y + 17.0, w - 340.0, 6.0), *b as f32 / mx as f32, 0xbf5af2);
            u.txt(r(x + w - 96.0, y, 80.0, 40.0), &gb(*b), 12.0, 600, Cor(BR, 0.75), Al::D);
            y += 40.0;
        }
        y += 22.0;
        y = self.rotulo(u, x, y, "Limpeza");
        self.cartao(u, x, y, w, 62.0);
        let t = self.temp;
        self.linha(u, r(x, y, w, 62.0), 0, Some((ic::BROOM, 0x64d2ff)), "Arquivos temporários", &match t { Some((b, n)) => format!("{} em {n} arquivos parados há mais de 2 dias", gb(b)), None => "Calculando...".into() }, 120.0);
        if u.botao(r(x + w - 104.0, y + 16.0, 90.0, 30.0), "Limpar", 0, livre && t.is_some_and(|t| t.1 > 0)) {
            self.modal = Some(Modal { titulo: "Limpar temporários".into(), texto: format!("Vou apagar {} de arquivos temporários do Windows e dos programas, só os parados há mais de 2 dias. Eles não vão para a Lixeira.", gb(t.unwrap().0)), itens: vec![], botao: "Apagar".into(), perigo: true, acao: Acao::Temp });
        }
        y + 80.0
    }
    fn limpar(&mut self) {
        self.ocupado = Some("Limpando a memória...".into());
        self.cor.fundo(move |co| match memoria::limpar() { Ok(b) => co.manda(Msg::Aviso(if b > 20 << 20 { format!("{} liberados", gb(b)) } else { "Quase nada para liberar agora".into() }, true)), Err(e) => co.manda(Msg::Aviso(format!("Não limpou: {e}"), false)) });
    }

    fn p_placas(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let mut y = self.titulo(u, x, y, w, "Placas (MSI)", "No modo MSI a placa avisa o processador direto, sem dividir a fila com outras. Placas novas já vêm assim. Só aparecem as que declaram ter o recurso. Vale depois de reiniciar.");
        y = self.faixa_admin(u, x, y, w);
        let l = self.placas.clone();
        if l.is_empty() { self.cartao(u, x, y, w, 64.0); u.txt(r(x, y, w, 64.0), "Nenhuma placa deste PC declara o modo MSI", 13.0, 500, Cor(BR, 0.55), Al::C); return y + 64.0; }
        self.cartao(u, x, y, w, 58.0 * l.len() as f32);
        for (k, d) in l.iter().enumerate() {
            let ic = match d.tipo { "Placa de vídeo" => (ic::GRAPHICS_CARD, 0x30d158), "Rede" => (ic::WIFI, 0x0a84ff), "Som" => (ic::SPEAKER, 0xff4f8b), "USB" => (ic::USB, 0xff9f0a), _ => (ic::HARD_DRIVE, 0x8e8e93) };
            self.linha(u, r(x, y, w, 58.0), k, Some(ic), &d.nome, if d.seguro { d.tipo } else { "Armazenamento: só leitura, mudar pode impedir o Windows de iniciar" }, 60.0);
            if u.chave(id(&d.chave), x + w - 58.0, y + 16.5, d.ligado, d.seguro) { match msi::por(d, !d.ligado) { Ok(()) => { self.reiniciar = true; self.dizer("Pronto. Vale depois de reiniciar o PC".into(), true) } Err(e) => self.dizer(format!("Não mudou: {e}"), false) } self.placas = msi::listar(); }
            y += 58.0;
        }
        y + 10.0
    }

    fn p_privacidade(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let mut y = self.titulo(u, x, y, w, "Privacidade", "O que o Windows envia ou mostra sem você pedir. Atualizações, antivírus e proteção contra sites falsos ficam como estão.");
        y = self.faixa_admin(u, x, y, w);
        let falta: Vec<&'static Aj> = self.indicados(&["privacidade"]).into_iter().filter(|a| !self.estado[a.id]).collect();
        if u.botao(r(x, y, 180.0, 34.0), "Ligar recomendados", 1, !falta.is_empty()) {
            self.modal = Some(Modal { titulo: "Ligar recomendados".into(), texto: "Nenhum destes afeta programas ou jogos.".into(), itens: falta.iter().map(|a| a.nome.to_string()).collect(), botao: "Aplicar".into(), perigo: false, acao: Acao::Lote(falta.iter().map(|a| a.id).collect()) });
        }
        if u.botao(r(x + 190.0, y, 150.0, 34.0), "Desfazer esta tela", 0, LISTA.iter().any(|a| a.grupo == "privacidade" && self.estado[a.id] && !a.ausente())) { self.agir(Acao::Voltar(LISTA.iter().filter(|a| a.grupo == "privacidade").map(|a| a.id).collect())); }
        self.ajs(u, x, y + 52.0, w, "privacidade")
    }

    fn p_debloat(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let mut y = self.titulo(u, x, y, w, "Debloat", "Apps da Store que vieram no Windows. A loja, o Xbox, codecs e partes do sistema nem aparecem aqui. Dá para reinstalar pela Microsoft Store.");
        let l = match &self.apps {
            None => { u.txt(r(x, y, w, 60.0), "Procurando apps...", 13.0, 500, Cor(BR, 0.55), Al::C); return y + 60.0; }
            Some(Err(e)) => { let e = format!("O Windows não deixou listar os apps: {}", e.lines().next().unwrap_or("")); self.cartao(u, x, y, w, 64.0); u.txt(r(x + 16.0, y, w - 32.0, 64.0), &e, 12.5, 500, Cor(BR, 0.6), Al::C); return y + 64.0; }
            Some(Ok(l)) => l.clone(),
        };
        let n = self.marcados.len();
        let ns = l.iter().filter(|a| a.sobra).count();
        if u.botao(r(x, y, 170.0, 34.0), &if n == 0 { "Remover marcados".to_string() } else { format!("Remover marcados ({n})") }, 2, n > 0 && self.ocupado.is_none()) {
            self.modal = Some(Modal { titulo: if n == 1 { "Remover 1 app".into() } else { format!("Remover {n} apps") }, texto: "Os dados que eles guardaram neste PC também saem. Vale só para a sua conta.".into(), itens: l.iter().filter(|a| self.marcados.contains(&a.id)).map(|a| a.nome.clone()).collect(), botao: "Remover".into(), perigo: true, acao: Acao::Remover(self.marcados.iter().cloned().collect()) });
        }
        if u.botao(r(x + 180.0, y, 150.0, 34.0), if n >= ns && ns > 0 { "Desmarcar tudo" } else { "Marcar dispensáveis" }, 0, ns > 0) { if n >= ns { self.marcados.clear(); } else { self.marcados = l.iter().filter(|a| a.sobra).map(|a| a.id.clone()).collect(); } }
        y += 52.0;
        for (t, s) in [("Dispensáveis", true), ("Outros apps da Store", false)] {
            let g: Vec<&apps::App> = l.iter().filter(|a| a.sobra == s).collect();
            if g.is_empty() { if s { self.cartao(u, x, y, w, 58.0); u.txt(r(x, y, w, 58.0), "Este Windows já está limpo: nenhum app dispensável", 13.0, 500, Cor(VERDE, 0.9), Al::C); y += 76.0; } continue; }
            y = self.rotulo(u, x, y, t);
            self.cartao(u, x, y, w, 50.0 * g.len() as f32);
            for (k, a) in g.iter().enumerate() {
                let q = r(x, y, w, 50.0);
                self.linha(u, q, k, None, &a.nome, &a.desc, 50.0);
                let m = self.marcados.contains(&a.id);
                let c = r(x + w - 38.0, y + 15.0, 20.0, 20.0);
                let v = u.mola(id(&a.id), m as u8 as f32, 520.0, 32.0);
                u.ret(c, 6.0, Cor(mistura(0x3a3a3e, 0xff4f8b, v.clamp(0.0, 1.0)), 1.0));
                if v > 0.05 { u.ico(c.x + 10.0, c.y + 10.0, 13.0 * v.min(1.1), ic::CHECK, Cor(BR, 1.0)); }
                if u.area(q).1 { if m { self.marcados.remove(&a.id); } else { self.marcados.insert(a.id.clone()); } }
                y += 50.0;
            }
            y += 18.0;
        }
        y
    }

    fn p_junto(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let mut y = self.titulo(u, x, y, w, "Inicialização", "O que abre junto com o Windows. Desligar não desinstala nada: é o mesmo interruptor do Gerenciador de Tarefas.");
        let l = self.junto.clone();
        if l.is_empty() { self.cartao(u, x, y, w, 58.0); u.txt(r(x, y, w, 58.0), "Nada abre junto com o Windows", 13.0, 500, Cor(BR, 0.55), Al::C); return y + 58.0; }
        self.cartao(u, x, y, w, 54.0 * l.len() as f32);
        for (k, i) in l.iter().enumerate() {
            self.linha(u, r(x, y, w, 54.0), k, None, &i.nome, &i.cmd, 60.0);
            if u.chave(id(&i.nome) ^ k as u64, x + w - 58.0, y + 14.5, i.ligado, true) { if let Err(e) = apps::por_inicio(i, !i.ligado) { self.dizer(format!("Não mudou: {e}"), false); } self.junto = apps::inicio(); }
            y += 54.0;
        }
        y + 10.0
    }

    fn p_geral(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let mut y = self.titulo(u, x, y, w, "Geral", "");
        self.cartao(u, x, y, w, 56.0);
        self.linha(u, r(x, y, w, 56.0), 0, Some((ic::POWER, VERDE)), "Gustavo Customizer ligado", "Desligar devolve a barra de tarefas e o visual do Windows", 60.0);
        if u.chave(id("tudo"), x + w - 58.0, y + 15.5, self.ligada, true) { match barra::ligar(!self.ligada) { Ok(()) => self.dizer(if self.ligada { "Desligando..." } else { "Ligando..." }.into(), true), Err(e) => self.dizer(e, false) } }
        y += 74.0;
        y = self.chaves(u, x, y, w, &[("autostart", true, Some((ic::ROCKET, 0x64d2ff)), "Iniciar com o Windows", ""), ("esconder_icones", false, Some((ic::DESKTOP, 0x8e8e93)), "Esconder ícones da área de trabalho", "")]);
        self.cartao(u, x, y, w, 56.0);
        self.linha(u, r(x, y, w, 56.0), 0, Some((ic::SPEAKER, 0x5865f2)), "Discord sem som", "Tira do mudo e religa os avisos dele no Windows", 120.0);
        if u.botao(r(x + w - 104.0, y + 13.0, 90.0, 30.0), "Arrumar", 0, self.ocupado.is_none()) { self.ocupado = Some("Olhando o som...".into()); self.cor.fundo(|c| { let aberto = sons::discord_aberto(); let f = sons::arrumar(); c.manda(Msg::Aviso(if let Some(p) = f.first() { format!("Arrumado. {p}") } else if !aberto { "Abra o Discord e tente de novo".into() } else { "No Windows está tudo certo. Veja Notificações e Modo Streamer no Discord".into() }, !f.is_empty() || aberto)); }); }
        y += 74.0;
        self.cartao(u, x, y, w, 116.0);
        let (atual, nova) = (crate::atualiza::curta(crate::atualiza::ATUAL), self.nova.clone());
        self.linha(u, r(x, y, w, 58.0), 0, Some((ic::SALVAR, 0x0a84ff)), &nova.as_ref().map_or(format!("Versão {atual}"), |n| format!("Versão {} disponível", crate::atualiza::curta(&n.versao))), &if nova.is_some() { format!("Você está na {atual}. Seus ajustes continuam iguais") } else { "As versões novas vêm do GitHub do Gustavo".into() }, 140.0);
        if u.botao(r(x + w - 124.0, y + 14.0, 110.0, 30.0), if nova.is_some() { "Atualizar" } else { "Procurar nova" }, nova.is_some() as u8, self.ocupado.is_none()) {
            if let Some(n) = nova { // baixa aqui mesmo; quando o arquivo troca, a janela e a barra reabrem sozinhas
                self.ocupado = Some("Baixando...".into());
                self.cor.fundo(move |c| {
                    let ult = std::cell::Cell::new(200usize);
                    let r = crate::atualiza::baixar(&n, &|a, t| { let p = if t > 0 { a * 100 / t } else { 0 }; if p != ult.get() { ult.set(p); c.manda(Msg::Baixando(format!("Baixando {p}%"))); } });
                    c.manda(match r { Ok(()) => Msg::Aviso("Atualizado. Reabrindo...".into(), true), Err(e) => Msg::Aviso(format!("Não deu: {e}"), false) });
                });
            } else {
                self.ocupado = Some("Procurando...".into());
                self.cor.fundo(|c| c.manda(match crate::atualiza::ver() { Ok(Some(n)) => Msg::Nova(n), Ok(None) => Msg::Aviso("Você já está na versão mais nova".into(), true), Err(e) => Msg::Aviso(format!("Não consegui ver: {e}"), false) }));
            }
        }
        self.linha(u, r(x, y + 58.0, w, 58.0), 1, Some((ic::SINO, 0xff9f0a)), "Avisar de versão nova", "Pergunta antes de trocar. Nunca aparece no meio de um jogo", 60.0);
        let av = self.pcfg["atualizar"] != false;
        if u.chave(id("atualizar"), x + w - 58.0, y + 74.5, av, true) { self.pap("atualizar", json!(!av)); }
        y += 134.0;
        y = self.rotulo(u, x, y, "Segurança");
        self.cartao(u, x, y, w, 116.0);
        let n = ajustes::guardados().len();
        self.linha(u, r(x, y, w, 58.0), 0, Some((ic::UNDO, 0xff9f0a)), "Desfazer todas as otimizações", &if n == 0 { "Nada foi mudado por aqui".into() } else { format!("{n} valores originais guardados") }, 120.0);
        if u.botao(r(x + w - 104.0, y + 14.0, 90.0, 30.0), "Desfazer", 0, n > 0) { self.modal = Some(Modal { titulo: "Desfazer tudo".into(), texto: "Otimizações, privacidade, energia e placas voltam ao valor que tinham antes. Apps removidos e arquivos apagados não voltam.".into(), itens: vec![], botao: "Desfazer tudo".into(), perigo: false, acao: Acao::Desfazer }); }
        self.linha(u, r(x, y + 58.0, w, 58.0), 1, Some((ic::SHIELD, 0x0a84ff)), "Ponto de restauração", "O Windows guarda uma cópia do sistema, se esse recurso estiver ativo", 120.0);
        if u.botao(r(x + w - 104.0, y + 72.0, 90.0, 30.0), "Criar", 0, self.ocupado.is_none()) { self.agir(Acao::PontoRest); }
        y += 134.0;
        self.cartao(u, x, y, w, 58.0);
        self.linha(u, r(x, y, w, 58.0), 0, Some((ic::TRASH, 0xff453a)), "Remover o Gustavo Customizer", "Devolve o Windows como estava. Os papéis baixados ficam na pasta", 120.0);
        if u.botao(r(x + w - 104.0, y + 14.0, 90.0, 30.0), "Remover", 0, true) { crate::fundo::eu(&["--desinstalar"]); }
        y += 76.0;
        u.par(x + 4.0, y, w - 8.0, "Ícones Phosphor e barras do SQL-OS (MIT), logotipos Font Awesome (CC BY 4.0) e fonte Inter (OFL). As ideias de otimização vieram de Bloatynosy, MSI Utility, QuickCPU, ParkControl, ShutUp10, Winhance, Hone, Mem Reduct e MemClean. Nenhum código deles foi usado.", 11.5, 400, Cor(BR, 0.4)) + y
    }
}

/// Devolve cada valor guardado. Diz quantos nao voltaram.
pub fn desfazer_tudo() -> u32 {
    let mut e = 0;
    if terminal::perfil(false, false).is_err() { e += 1; }
    if terminal::voltar().is_err() { e += 1; }
    let mut c = regras::ler();
    if c["term_tema"].is_string() || c["term_prompt"] == true || c["term_curtos"] == true { for k in ["term_tema", "term_prompt", "term_curtos"] { c[k] = Value::Null; regras::por(k, Value::Null); } }
    for a in LISTA { if ajustes::guardados().keys().any(|k| a.chaves().contains(k)) && a.por(false).is_err() { e += 1; } }
    if energia::desfazer().is_err() { e += 1; }
    for (k, v) in ajustes::guardados() { // o que sobrou: placas (MSI)
        if let Some((c, n)) = k.split_once('|') { if let Some((h, p)) = c.split_once('\\') {
            let r = if h == "HKCU" { reg::Raiz::U } else { reg::Raiz::M };
            if reg::por(r, p, n, ajustes::de_json(&v).as_ref()).is_ok() { ajustes::tirar(&k); } else { e += 1; }
        } }
    }
    e
}

/// Texto copiado, se houver.
pub fn colado() -> Option<String> {
    use windows::Win32::System::{DataExchange::*, Memory::*};
    unsafe {
        OpenClipboard(None).ok()?;
        let r = GetClipboardData(13).ok().and_then(|h| { let g = HGLOBAL(h.0); let p = GlobalLock(g) as *const u16; if p.is_null() { return None; } let s = windows::core::PCWSTR(p).to_string().ok(); let _ = GlobalUnlock(g); s });
        let _ = CloseClipboard();
        r.map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && s.len() < 2000)
    }
}
pub fn escolher(exe: bool) -> Option<String> { abrir_janela(if exe { "Programas\0*.exe\0\0" } else { "Imagens e vídeos\0*.jpg;*.jpeg;*.png;*.ico;*.bmp;*.webp;*.gif;*.mp4;*.webm;*.mkv;*.mov;*.m4v;*.wmv;*.avi\0Cenas (.zip, .pkg, project.json)\0*.zip;*.pkg;project.json\0\0" }, false).into_iter().next() }
/// Varios de uma vez: papeis de parede ou icones.
pub fn escolher_varios(icones: bool) -> Vec<String> { abrir_janela(if icones { "Ícones e pacotes\0*.zip;*.png;*.ico;*.jpg;*.jpeg;*.bmp;*.webp\0\0" } else { "Papéis de parede\0*.zip;*.pkg;project.json;*.jpg;*.jpeg;*.png;*.bmp;*.webp;*.gif;*.mp4;*.webm;*.mkv;*.mov;*.m4v;*.wmv;*.avi\0Wallpaper Engine (.zip, .pkg, project.json)\0*.zip;*.pkg;project.json\0\0" }, true) }
fn abrir_janela(filtro: &str, varios: bool) -> Vec<String> {
    use windows::Win32::UI::Controls::Dialogs::*;
    let mut b = vec![0u16; 32_000];
    let f: Vec<u16> = filtro.encode_utf16().collect();
    let mut o = OPENFILENAMEW { lStructSize: size_of::<OPENFILENAMEW>() as u32, lpstrFilter: windows::core::PCWSTR(f.as_ptr()), lpstrFile: windows::core::PWSTR(b.as_mut_ptr()), nMaxFile: b.len() as u32, Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER | if varios { OFN_ALLOWMULTISELECT } else { Default::default() }, ..Default::default() };
    if !unsafe { GetOpenFileNameW(&mut o) }.as_bool() { return vec![]; }
    // um arquivo: o caminho inteiro. Varios: a pasta e depois os nomes
    let l: Vec<String> = b.split(|c| *c == 0).take_while(|p| !p.is_empty()).map(String::from_utf16_lossy).collect();
    if l.len() < 2 { l } else { l[1..].iter().map(|n| format!("{}\\{n}", l[0].trim_end_matches('\\'))).collect() }
}

fn reabrir(p: Pg) {
    use windows::Win32::UI::Shell::ShellExecuteW;
    let (Ok(e), a) = (std::env::current_exe(), match p { Otimizar => "--otimizar", Placas => "--placas", Privacidade => "--privacidade", _ => "" }) else { return };
    unsafe {
        let r = ShellExecuteW(None, windows::core::w!("runas"), &reg::w(&e.to_string_lossy()), &reg::w(&format!("{a} --troca")), None, SW_SHOWNORMAL);
        if r.0 as usize > 32 { std::process::exit(0); }
    }
}

/// Pede ao Windows um ponto de restauracao, se o recurso existir nesta instalacao.
fn ponto() -> Result<(), String> {
    use windows::Win32::System::LibraryLoader::*;
    #[repr(C, packed)]
    struct Info { evento: u32, tipo: u32, seq: i64, desc: [u16; 256] }
    #[repr(C, packed)]
    struct Est { status: u32, seq: i64 }
    unsafe {
        let falta = || "Este Windows veio sem pontos de restauração".to_string();
        let m = LoadLibraryExW(windows::core::w!("srclient.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).map_err(|_| falta())?;
        let f = GetProcAddress(m, windows::core::s!("SRSetRestorePointW")).ok_or_else(falta)?;
        let f: extern "system" fn(*const Info, *mut Est) -> i32 = std::mem::transmute(f);
        let mut i = Info { evento: 100, tipo: 12, seq: 0, desc: [0; 256] };
        let mut d = [0u16; 256];
        for (k, c) in "Antes das otimizações do Gustavo Customizer".encode_utf16().enumerate() { d[k] = c; }
        i.desc = d;
        let mut e = Est { status: 0, seq: 0 };
        if f(&i, &mut e) != 0 { return Ok(()); }
        let s = e.status;
        Err(match s { 1058 => "A proteção do sistema está desligada neste Windows".into(), 5 => "Precisa de administrador".to_string(), _ => format!("O Windows não criou o ponto (código {s})") })
    }
}

/// A cor de destaque que vale agora: a que o tema esta seguindo ou a escolhida.
pub fn cor_atual() -> u32 { let c = barra::Cfg::ler(); (c.s("tema_segue", "nada") != "nada").then(|| std::fs::read_to_string(ajustes::dados().join("tema_cor.txt")).ok()).flatten().and_then(|c| crate::visual::hex(c.trim())).unwrap_or_else(|| cor_de(&c.s("acento", "Azul"))) }
pub fn cor_de(n: &str) -> u32 { ACENTOS.iter().find(|a| a.0 == n).map(|a| a.1).or_else(|| u32::from_str_radix(n.strip_prefix('#')?, 16).ok()).unwrap_or(0x0a84ff) }
include!("cores_pg.rs");
fn escolher_pasta() -> Option<String> {
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::*;
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.SetOptions(d.GetOptions().ok()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        d.Show(None).ok()?;
        let p = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}
