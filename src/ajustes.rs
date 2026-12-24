//! Lista de otimizacoes. Cada uma sabe ler o estado, aplicar, desfazer e dizer se combina com este PC.
use crate::pc::Pc;
use crate::reg::{self, Raiz, Raiz::*, Val};
use serde_json::{json, Map, Value};
use std::{path::PathBuf, sync::Mutex};

pub enum Ac {
    /// raiz, chave, nome, ligado, padrao do Windows (None = nao existe)
    Dw(Raiz, &'static str, &'static str, u32, Option<u32>),
    Sz(Raiz, &'static str, &'static str, &'static str, Option<&'static str>),
    /// servico, inicio ligado, inicio padrao (2 automatico, 3 manual, 4 desativado)
    Sv(&'static str, u32, u32),
}
use Ac::*;

#[derive(Clone, PartialEq, Debug)]
pub enum Rec { Sim(String), Opcional(String), Nao(String) }

#[derive(Clone, Copy, PartialEq)]
pub enum Depois { Nada, Explorador, Reiniciar }

pub struct Aj {
    pub id: &'static str, pub grupo: &'static str, pub nome: &'static str, pub desc: &'static str, pub icone: char, pub cor: u32,
    pub ac: &'static [Ac], pub depois: Depois, pub rec: fn(&Pc) -> Rec,
}

fn sim(s: &str) -> Rec { Rec::Sim(s.into()) }
fn opc(s: &str) -> Rec { Rec::Opcional(s.into()) }
fn nao(s: &str) -> Rec { Rec::Nao(s.into()) }

const CV: &str = r"Software\Microsoft\Windows\CurrentVersion";
const CDM: &str = r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";
const PSIS: &str = r"SOFTWARE\Policies\Microsoft\Windows\System";

pub static LISTA: &[Aj] = &[
    Aj { id: "modo_jogo", grupo: "jogos", nome: "Modo de Jogo", desc: "Dá prioridade ao jogo aberto e segura atualizações durante a partida", icone: '\u{e26e}', cor: 0x30d158, depois: Depois::Nada,
        ac: &[Dw(U, r"Software\Microsoft\GameBar", "AutoGameModeEnabled", 1, None)], rec: |_| sim("Vale para qualquer PC que joga") },
    Aj { id: "gravacao", grupo: "jogos", nome: "Desligar gravação em segundo plano", desc: "O Xbox grava a tela o tempo todo para o \"o que aconteceu\"", icone: '\u{e3ee}', cor: 0xff453a, depois: Depois::Nada,
        ac: &[Dw(U, r"System\GameConfigStore", "GameDVR_Enabled", 0, Some(1)), Dw(U, r"Software\Microsoft\Windows\CurrentVersion\GameDVR", "AppCaptureEnabled", 0, Some(1))],
        rec: |p| if p.ram_gb() <= 16 { sim("Libera GPU e memória nos jogos. Medal e OBS continuam funcionando") } else { sim("Libera GPU nos jogos. Medal e OBS continuam funcionando") } },
    Aj { id: "hags", grupo: "jogos", nome: "Agendamento de GPU por hardware", desc: "A própria placa organiza a fila de quadros", icone: '\u{e612}', cor: 0x5e5ce6, depois: Depois::Reiniciar,
        ac: &[Dw(M, r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers", "HwSchMode", 2, Some(1))],
        rec: |p| if !p.tem_hags() { nao(&format!("A {} não tem esse recurso", p.gpu)) } else if p.vram > 0 && p.vram < 6 << 30 { opc("Gasta um pouco de memória de vídeo, e a sua placa tem pouca") } else { sim(&format!("A {} aceita. Necessário para gerar quadros", p.gpu)) } },
    Aj { id: "mouse", grupo: "jogos", nome: "Mouse sem aceleração", desc: "O cursor anda sempre a mesma distância que a sua mão", icone: '\u{e33a}', cor: 0x0a84ff, depois: Depois::Nada,
        ac: &[Sz(U, r"Control Panel\Mouse", "MouseSpeed", "0", Some("1")), Sz(U, r"Control Panel\Mouse", "MouseThreshold1", "0", Some("6")), Sz(U, r"Control Panel\Mouse", "MouseThreshold2", "0", Some("10"))],
        rec: |p| if p.notebook { opc("Bom para mira. No touchpad pode estranhar") } else { sim("Mira mais previsível em jogos de tiro") } },
    Aj { id: "midia", grupo: "jogos", nome: "Mais CPU para o jogo", desc: "Reduz de 20% para 10% a fatia reservada a tarefas de fundo", icone: '\u{e2de}', cor: 0xff9f0a, depois: Depois::Reiniciar,
        ac: &[Dw(M, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile", "SystemResponsiveness", 10, Some(20))],
        rec: |p| if p.threads <= 8 { opc("Ganho pequeno, mais perceptível com poucos núcleos") } else { opc(&format!("Com {} threads quase não muda", p.threads)) } },
    Aj { id: "power_thr", grupo: "jogos", nome: "Não economizar energia em programas", desc: "Impede o Windows de reduzir a CPU de programas em segundo plano", icone: '\u{e0ba}', cor: 0xffd60a, depois: Depois::Reiniciar,
        ac: &[Dw(M, r"SYSTEM\CurrentControlSet\Control\Power\PowerThrottling", "PowerThrottlingOff", 1, None)],
        rec: |p| if p.notebook { nao("Em notebook gasta bateria") } else { opc("Ajuda quem joga com gravador ou Discord aberto") } },

    Aj { id: "fundo", grupo: "sistema", nome: "Apps da Store fora do segundo plano", desc: "Eles param de rodar escondidos. O Spotify da Store também para de tocar", icone: '\u{e330}', cor: 0x64d2ff, depois: Depois::Nada,
        ac: &[Dw(U, r"Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications", "GlobalUserDisabled", 1, Some(0))],
        rec: |p| if spotify_da_loja() { nao("Você usa o Spotify da Store, e ele ficaria mudo") } else if p.build >= 22000 { opc("No Windows 11 isso é por app") } else if p.ram_gb() <= 8 { sim(&format!("Com {} GB de RAM cada app conta", p.ram_gb())) } else { sim("Menos coisa rodando à toa") } },
    Aj { id: "atraso", grupo: "sistema", nome: "Abrir programas do início sem espera", desc: "O Windows segura uns segundos antes de abrir o que inicia junto", icone: '\u{e3fe}', cor: 0xff9f0a, depois: Depois::Reiniciar,
        ac: &[Dw(U, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Serialize", "StartupDelayInMSec", 0, None)],
        rec: |p| if p.ssd == Some(false) { nao("No HD essa espera ajuda o PC a respirar") } else if p.ssd.is_none() { opc("Bom com SSD. Não consegui ler o tipo do seu disco") } else { sim("Com SSD não precisa esperar") } },
    Aj { id: "menus", grupo: "sistema", nome: "Menus mais rápidos", desc: "A espera para abrir um submenu cai de 400 para 80 ms", icone: '\u{e2f0}', cor: 0xbf5af2, depois: Depois::Reiniciar,
        ac: &[Sz(U, r"Control Panel\Desktop", "MenuShowDelay", "80", Some("400"))], rec: |_| sim("O sistema parece mais ágil") },
    Aj { id: "entrega", grupo: "sistema", nome: "Não enviar atualizações a outros PCs", desc: "O Windows usa a sua internet para distribuir atualizações", icone: '\u{e408}', cor: 0x30d158, depois: Depois::Nada,
        ac: &[Dw(M, r"SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization", "DODownloadMode", 0, None)], rec: |_| sim("Ajuda no ping. As atualizações continuam chegando") },
    Aj { id: "sysmain", grupo: "sistema", nome: "Desligar SysMain", desc: "Serviço que carrega programas na memória antes de você abrir", icone: '\u{e1de}', cor: 0x98989d, depois: Depois::Nada,
        ac: &[Sv("SysMain", 4, 2)],
        rec: |p| match p.ssd { Some(false) => nao("Você usa HD, e nele esse serviço acelera a abertura"), _ if p.ram_gb() <= 8 => opc("Pode aliviar o disco. Se algo abrir mais devagar, religue"), _ => opc("Com SSD faz pouca diferença") } },
    Aj { id: "indice", grupo: "sistema", nome: "Desligar indexação de arquivos", desc: "Para de catalogar arquivos. A busca do Explorador fica mais lenta", icone: '\u{e30c}', cor: 0x98989d, depois: Depois::Nada,
        ac: &[Sv("WSearch", 4, 2)],
        rec: |p| if p.ssd == Some(false) { opc("No HD alivia bastante, se você quase não busca arquivos") } else { opc("Só se você não busca arquivos pelo Windows") } },
    Aj { id: "rapida", grupo: "sistema", nome: "Desligar inicialização rápida", desc: "Desligar passa a desligar de verdade, limpando a memória do sistema", icone: '\u{e3da}', cor: 0x0a84ff, depois: Depois::Nada,
        ac: &[Dw(M, r"SYSTEM\CurrentControlSet\Control\Session Manager\Power", "HiberbootEnabled", 0, Some(1))],
        rec: |p| if p.ssd == Some(false) { nao("No HD o PC demoraria bem mais para ligar") } else { opc("Resolve travamentos que só somem ao reiniciar") } },

    Aj { id: "telemetria", grupo: "privacidade", nome: "Reduzir dados enviados à Microsoft", desc: "Envio no mínimo permitido e serviço de diagnóstico desligado", icone: '\u{e150}', cor: 0x0a84ff, depois: Depois::Nada,
        ac: &[Dw(M, r"SOFTWARE\Policies\Microsoft\Windows\DataCollection", "AllowTelemetry", 0, None), Sv("DiagTrack", 4, 2)], rec: |_| sim("Também tira um serviço do fundo") },
    Aj { id: "anuncios", grupo: "privacidade", nome: "Sem identificador de anúncios", desc: "Apps deixam de montar um perfil seu para propaganda", icone: '\u{e324}', cor: 0xff4f8b, depois: Depois::Nada,
        ac: &[Dw(U, r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled", 0, Some(1)), Dw(U, r"Software\Microsoft\Windows\CurrentVersion\Privacy", "TailoredExperiencesWithDiagnosticDataEnabled", 0, Some(1))], rec: |_| sim("Não afeta nada que você usa") },
    Aj { id: "sugestoes", grupo: "privacidade", nome: "Sem propaganda e apps instalados sozinhos", desc: "Tira sugestões do Iniciar, da tela de bloqueio e das Configurações", icone: '\u{e0d4}', cor: 0xff9f0a, depois: Depois::Nada,
        ac: &[Dw(U, CDM, "SilentInstalledAppsEnabled", 0, Some(1)), Dw(U, CDM, "SystemPaneSuggestionsEnabled", 0, Some(1)), Dw(U, CDM, "SoftLandingEnabled", 0, Some(1)), Dw(U, CDM, "RotatingLockScreenOverlayEnabled", 0, Some(1)),
            Dw(U, CDM, "SubscribedContent-338388Enabled", 0, Some(1)), Dw(U, CDM, "SubscribedContent-338389Enabled", 0, Some(1)), Dw(U, CDM, "SubscribedContent-338393Enabled", 0, Some(1)), Dw(U, CDM, "SubscribedContent-353694Enabled", 0, Some(1)), Dw(U, CDM, "SubscribedContent-353696Enabled", 0, Some(1)), Dw(U, CDM, "SubscribedContent-310093Enabled", 0, Some(1))],
        rec: |_| sim("Impede joguinhos de aparecerem sozinhos no PC") },
    Aj { id: "bing", grupo: "privacidade", nome: "Busca do Windows sem internet", desc: "O que você digita no Iniciar não vai para o Bing", icone: '\u{e30c}', cor: 0x64d2ff, depois: Depois::Explorador,
        ac: &[Dw(U, r"Software\Policies\Microsoft\Windows\Explorer", "DisableSearchBoxSuggestions", 1, None), Dw(U, r"Software\Microsoft\Windows\CurrentVersion\Search", "BingSearchEnabled", 0, None)], rec: |_| sim("A busca também responde mais rápido") },
    Aj { id: "historico", grupo: "privacidade", nome: "Sem histórico de atividades", desc: "O Windows não guarda nem envia o que você abriu", icone: '\u{e1a0}', cor: 0x5e5ce6, depois: Depois::Nada,
        ac: &[Dw(M, PSIS, "EnableActivityFeed", 0, None), Dw(M, PSIS, "PublishUserActivities", 0, None), Dw(M, PSIS, "UploadUserActivities", 0, None)], rec: |_| sim("Não afeta nada que você usa") },
    Aj { id: "digitacao", grupo: "privacidade", nome: "Sem aprender com o que você digita", desc: "Desliga a coleta de texto e escrita para personalizar", icone: '\u{e2d8}', cor: 0xbf5af2, depois: Depois::Nada,
        ac: &[Dw(U, r"Software\Microsoft\InputPersonalization", "RestrictImplicitTextCollection", 1, Some(0)), Dw(U, r"Software\Microsoft\InputPersonalization", "RestrictImplicitInkCollection", 1, Some(0)), Dw(U, r"Software\Microsoft\InputPersonalization\TrainedDataStore", "HarvestContacts", 0, Some(1))], rec: |_| sim("O corretor continua funcionando") },
    Aj { id: "feedback", grupo: "privacidade", nome: "Sem pedidos de opinião", desc: "O Windows para de perguntar o que você achou", icone: '\u{e168}', cor: 0x30d158, depois: Depois::Nada,
        ac: &[Dw(U, r"Software\Microsoft\Siuf\Rules", "NumberOfSIUFInPeriod", 0, None)], rec: |_| sim("Menos interrupção") },
    Aj { id: "copilot", grupo: "privacidade", nome: "Desligar o Copilot do Windows", desc: "Tira o assistente da barra e do atalho", icone: '\u{e762}', cor: 0x98989d, depois: Depois::Explorador,
        ac: &[Dw(U, r"Software\Policies\Microsoft\Windows\WindowsCopilot", "TurnOffWindowsCopilot", 1, None)], rec: |_| opc("Só se você não usa") },
    Aj { id: "local", grupo: "privacidade", nome: "Desligar localização", desc: "Apps deixam de saber onde você está. O clima da ilha usa a cidade escolhida", icone: '\u{e316}', cor: 0xff453a, depois: Depois::Nada,
        ac: &[Sz(U, r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\location", "Value", "Deny", Some("Allow"))], rec: |_| opc("Desligue se não usa mapas neste PC") },
    Aj { id: "erros", grupo: "privacidade", nome: "Não enviar relatórios de erro", desc: "Quando um programa trava, nada é mandado", icone: '\u{e5f4}', cor: 0xffd60a, depois: Depois::Nada,
        ac: &[Dw(M, r"SOFTWARE\Microsoft\Windows\Windows Error Reporting", "Disabled", 1, None)], rec: |_| opc("Esses relatórios ajudam a corrigir travamentos") },
];

pub fn dados() -> PathBuf {
    let p = PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into())).join("GustavoCustomizer");
    let _ = std::fs::create_dir_all(&p);
    p
}

static TRAVA: Mutex<()> = Mutex::new(());
fn arq() -> PathBuf { dados().join("otimizacao_originais.json") }
pub fn guardados() -> Map<String, Value> {
    std::fs::read_to_string(arq()).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_default()
}
/// Anota o valor original uma unica vez, antes de qualquer mudanca.
pub fn guardar(chave: &str, v: Value) -> Result<(), String> {
    let _t = TRAVA.lock();
    let mut m = guardados();
    if m.contains_key(chave) { return Ok(()); }
    m.insert(chave.into(), v);
    std::fs::write(arq(), serde_json::to_string_pretty(&m).unwrap()).map_err(|_| "não consegui guardar o valor original, então não mexi".to_string())
}
pub fn tirar(chave: &str) -> Option<Value> {
    let _t = TRAVA.lock();
    let mut m = guardados();
    let v = m.shift_remove(chave);
    if v.is_some() { let _ = std::fs::write(arq(), serde_json::to_string_pretty(&m).unwrap()); }
    v
}

pub fn para_json(v: Option<Val>) -> Value {
    match v { None => Value::Null, Some(Val::Dw(d)) => json!(d), Some(Val::Sz(s) | Val::Ex(s)) => json!(s), Some(Val::Bin(b)) => json!(b) }
}
pub fn de_json(v: &Value) -> Option<Val> {
    match v {
        Value::Number(n) => Some(Val::Dw(n.as_u64().unwrap_or(0) as u32)),
        Value::String(s) => Some(Val::Sz(s.clone())),
        Value::Array(a) => Some(Val::Bin(a.iter().map(|x| x.as_u64().unwrap_or(0) as u8).collect())),
        _ => None,
    }
}

fn chave(r: Raiz, p: &str, n: &str) -> String { format!("{}\\{p}|{n}", if r == U { "HKCU" } else { "HKLM" }) }

pub fn mudar(r: Raiz, p: &str, n: &str, v: Option<Val>) -> Result<(), String> {
    let velho = reg::ler(r, p, n);
    if velho == v { return Ok(()); }
    guardar(&chave(r, p, n), para_json(velho))?;
    reg::por(r, p, n, v.as_ref())
}
/// Volta ao que era; se nunca guardamos (ja vinha ligado), usa o padrao do Windows.
fn voltar(r: Raiz, p: &str, n: &str, padrao: Option<Val>) -> Result<(), String> {
    let c = chave(r, p, n);
    let v = match guardados().get(&c) { Some(v) => de_json(v), None => padrao };
    reg::por(r, p, n, v.as_ref())?;
    tirar(&c);
    Ok(())
}

fn servico(s: &str) -> String { format!(r"SYSTEM\CurrentControlSet\Services\{s}") }

/// Muda como o servico inicia e ja para ou liga agora.
fn por_servico(s: &str, inicio: u32) -> Result<(), String> {
    use windows::Win32::System::Services::*;
    unsafe {
        let g = OpenSCManagerW(None, None, SC_MANAGER_CONNECT).map_err(|_| "sem acesso aos serviços".to_string())?;
        let r = (|| {
            let h = OpenServiceW(g, &reg::w(s), SERVICE_CHANGE_CONFIG | SERVICE_START | SERVICE_STOP).map_err(|_| "precisa de administrador".to_string())?;
            let r = ChangeServiceConfigW(h, ENUM_SERVICE_TYPE(SERVICE_NO_CHANGE), SERVICE_START_TYPE(inicio), SERVICE_ERROR(SERVICE_NO_CHANGE), None, None, None, None, None, None, None).map_err(|e| e.message());
            if r.is_ok() {
                if inicio == 4 { let mut st = SERVICE_STATUS::default(); let _ = ControlService(h, SERVICE_CONTROL_STOP, &mut st); } else if inicio == 2 { let _ = StartServiceW(h, None); }
            }
            let _ = CloseServiceHandle(h);
            r
        })();
        let _ = CloseServiceHandle(g);
        r
    }
}

impl Ac {
    fn feito(&self) -> bool {
        match self {
            Dw(r, p, n, v, _) => reg::dw(*r, p, n) == Some(*v),
            Sz(r, p, n, v, _) => reg::sz(*r, p, n).as_deref() == Some(*v),
            Sv(s, v, _) => reg::dw(M, &servico(s), "Start").is_none_or(|x| x == *v), // servico removido conta como desligado
        }
    }
    fn fazer(&self) -> Result<(), String> {
        match self {
            Dw(r, p, n, v, _) => mudar(*r, p, n, Some(Val::Dw(*v))),
            Sz(r, p, n, v, _) => mudar(*r, p, n, Some(Val::Sz(v.to_string()))),
            Sv(s, v, _) => {
                let Some(a) = reg::dw(M, &servico(s), "Start") else { return Ok(()) };
                if a == *v { return Ok(()); }
                guardar(&format!("servico|{s}"), json!(a))?;
                por_servico(s, *v)
            }
        }
    }
    fn desfazer(&self) -> Result<(), String> {
        match self {
            Dw(r, p, n, _, d) => voltar(*r, p, n, d.map(Val::Dw)),
            Sz(r, p, n, _, d) => voltar(*r, p, n, d.map(|s| Val::Sz(s.into()))),
            Sv(s, _, d) => {
                if reg::dw(M, &servico(s), "Start").is_none() { return Ok(()); }
                let c = format!("servico|{s}");
                por_servico(s, guardados().get(&c).and_then(|v| v.as_u64()).map_or(*d, |v| v as u32))?;
                tirar(&c);
                Ok(())
            }
        }
    }
}

/// O Spotify da Microsoft Store precisa de permissao para tocar em segundo plano.
pub fn spotify_da_loja() -> bool { std::env::var_os("LOCALAPPDATA").is_some_and(|d| std::fs::read_dir(PathBuf::from(d).join("Packages")).into_iter().flatten().flatten().any(|e| e.file_name().to_string_lossy().starts_with("SpotifyAB.SpotifyMusic"))) }
/// Quem ligou o ajuste antes de sabermos disso: desfaz, para a musica voltar.
pub fn soltar_spotify() { if spotify_da_loja() { if let Some(a) = LISTA.iter().find(|a| a.id == "fundo") { if a.ligado() && a.chaves().iter().any(|c| guardados().contains_key(c)) && a.por(false).is_ok() { let _ = std::fs::write(dados().join("recado.txt"), "O Spotify pode tocar no fundo de novo"); } } } }
impl Aj {
    /// Tudo que ele mexe nao existe neste Windows (comum em versoes enxutas).
    pub fn ausente(&self) -> bool { self.ac.iter().all(|a| matches!(a, Sv(s, ..) if reg::dw(M, &servico(s), "Start").is_none())) }
    pub fn chaves(&self) -> Vec<String> { self.ac.iter().map(|a| match a { Dw(r, p, n, ..) => chave(*r, p, n), Sz(r, p, n, ..) => chave(*r, p, n), Sv(s, ..) => format!("servico|{s}") }).collect() }
    pub fn ligado(&self) -> bool { self.ac.iter().all(|a| a.feito()) }
    pub fn por(&self, on: bool) -> Result<(), String> {
        for a in self.ac { if on { a.fazer()? } else { a.desfazer()? } }
        if self.id == "mouse" {
            use windows::Win32::UI::WindowsAndMessaging::*;
            let mut v = if on { [0i32, 0, 0] } else { [6, 10, 1] };
            unsafe { let _ = SystemParametersInfoW(SPI_SETMOUSE, 0, Some(v.as_mut_ptr() as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); }
        }
        Ok(())
    }
}

pub fn achar(id: &str) -> Option<&'static Aj> { LISTA.iter().find(|a| a.id == id) }
#[allow(dead_code)]
pub const RUN: &str = CV;
