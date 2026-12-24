//! Debloat, programas que iniciam junto e arquivos temporarios.
use crate::reg::{ler, nomes, por, sz, Raiz, Raiz::*, Val};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use windows::core::HSTRING;
use windows::Management::Deployment::PackageManager;

#[derive(Clone, Debug)]
pub struct App { pub nome: String, pub desc: String, pub id: String, pub sobra: bool }

/// Conhecidos: comeco do nome do pacote, nome, o que e.
const SOBRAS: &[(&str, &str, &str)] = &[
    ("Microsoft.BingNews", "Notícias", "Jornal da Microsoft"), ("Microsoft.BingWeather", "Clima", "Previsão do tempo"), ("Microsoft.BingSearch", "Bing", "Busca da Microsoft"),
    ("Microsoft.GetHelp", "Obter Ajuda", "Suporte da Microsoft"), ("Microsoft.Getstarted", "Dicas", "Tutorial do Windows"), ("Microsoft.Microsoft3DViewer", "Visualizador 3D", "Abre modelos 3D"),
    ("Microsoft.MicrosoftOfficeHub", "Office", "Atalho para assinar o Office"), ("Microsoft.MicrosoftSolitaireCollection", "Paciência", "Jogo com anúncios"), ("Microsoft.MixedReality.Portal", "Realidade Misturada", "Para óculos VR da Microsoft"),
    ("Microsoft.Office.OneNote", "OneNote", "Anotações"), ("Microsoft.People", "Pessoas", "Contatos"), ("Microsoft.Print3D", "Imprimir 3D", "Impressora 3D"), ("Microsoft.SkypeApp", "Skype", "Encerrado pela Microsoft"),
    ("Microsoft.Todos", "To Do", "Lista de tarefas"), ("Microsoft.WindowsFeedbackHub", "Hub de Comentários", "Envia opinião à Microsoft"), ("Microsoft.WindowsMaps", "Mapas", "Mapas offline"),
    ("Microsoft.YourPhone", "Vincular ao Celular", "Espelha o telefone"), ("Microsoft.ZuneVideo", "Filmes e TV", "Vídeos da Microsoft"), ("Microsoft.ZuneMusic", "Groove / Media Player", "Tocador da Microsoft"),
    ("Microsoft.Copilot", "Copilot", "Assistente da Microsoft"), ("Microsoft.549981C3F5F10", "Cortana", "Encerrada pela Microsoft"), ("microsoft.windowscommunicationsapps", "Email e Calendário", "Substituído pelo Outlook"),
    ("Microsoft.OutlookForWindows", "Outlook novo", "Email da Microsoft"), ("Microsoft.PowerAutomateDesktop", "Power Automate", "Automação de tarefas"), ("MicrosoftTeams", "Teams", "Reuniões"), ("MSTeams", "Teams", "Reuniões"),
    ("Clipchamp.Clipchamp", "Clipchamp", "Editor de vídeo"), ("Microsoft.Windows.DevHome", "Dev Home", "Encerrado pela Microsoft"), ("MicrosoftCorporationII.MicrosoftFamily", "Família", "Controle dos pais"),
    ("king.com", "Candy Crush", "Joguinho instalado sozinho"), ("Disney", "Disney+", "Instalado sozinho"), ("4DF9E0F8.Netflix", "Netflix", "App da Store"), ("SpotifyAB", "Spotify", "Versão da Store"),
    ("Facebook", "Facebook", "App da Store"), ("BytedancePte", "TikTok", "App da Store"), ("AmazonVideo", "Prime Video", "App da Store"), ("Microsoft.MSPaint", "Paint 3D", "Não é o Paint comum"),
    ("Microsoft.Wallet", "Carteira", "Pagamentos"), ("Microsoft.OneConnect", "Planos Móveis", "Chip de dados"), ("Microsoft.WindowsAlarms", "Relógio", "Alarmes"), ("Microsoft.WindowsSoundRecorder", "Gravador de Voz", "Grava áudio"),
];
/// Nunca aparecem: loja, codecs, Xbox (login de jogos), drivers e partes do sistema.
const FICA: &[&str] = &["Microsoft.WindowsStore", "Microsoft.StorePurchaseApp", "Microsoft.DesktopAppInstaller", "Microsoft.Xbox", "Microsoft.Gaming", "Microsoft.SecHealthUI", "Microsoft.VCLibs", "Microsoft.UI", "Microsoft.NET", "Microsoft.WindowsAppRuntime",
    "Microsoft.Windows.", "MicrosoftWindows", "Microsoft.Winget", "Extension", "Microsoft.DirectX", "Microsoft.Services", "NVIDIA", "AdvancedMicroDevices", "AppUp.Intel", "Realtek", "Microsoft.Win32", "Microsoft.AAD", "Microsoft.Accounts", "Microsoft.Lock", "Microsoft.Cred", "Microsoft.Bio", "Microsoft.EC", "Microsoft.AV1", "Microsoft.MicrosoftEdge", "Claude", "windows.immersive", "Windows."];

pub fn listar() -> Result<Vec<App>, String> {
    let f = || -> windows::core::Result<Vec<App>> {
        let mut out: Vec<App> = vec![];
        for p in PackageManager::new()?.FindPackagesByUserSecurityId(&HSTRING::new())? {
            if p.IsFramework().unwrap_or(false) || p.IsResourcePackage().unwrap_or(false) || p.IsBundle().unwrap_or(false) { continue; }
            if p.SignatureKind().map(|k| k == windows::ApplicationModel::PackageSignatureKind::System).unwrap_or(false) { continue; }
            let id = p.Id()?;
            let (n, cheio) = (id.Name()?.to_string(), id.FullName()?.to_string());
            if let Some(s) = SOBRAS.iter().find(|s| n.to_lowercase().contains(&s.0.to_lowercase())) {
                out.push(App { nome: s.1.into(), desc: s.2.into(), id: cheio, sobra: true });
            } else if !FICA.iter().any(|f| n.contains(f)) {
                let bonito = p.DisplayName().map(|d| d.to_string()).unwrap_or_default();
                out.push(App { nome: if bonito.is_empty() { n.clone() } else { bonito }, desc: p.PublisherDisplayName().map(|d| d.to_string()).unwrap_or_default(), id: cheio, sobra: false });
            }
        }
        out.sort_by(|a, b| b.sobra.cmp(&a.sobra).then(a.nome.to_lowercase().cmp(&b.nome.to_lowercase())));
        Ok(out)
    };
    f().map_err(|e| e.message())
}

/// So para o usuario atual: da para instalar de novo pela Microsoft Store.
pub fn remover(id: &str) -> Result<(), String> {
    let r = PackageManager::new().and_then(|m| m.RemovePackageAsync(&HSTRING::from(id))).and_then(|o| o.get()).map_err(|e| e.message())?;
    let t = r.ErrorText().map(|t| t.to_string()).unwrap_or_default();
    if t.is_empty() { Ok(()) } else { Err(t) }
}

#[derive(Clone, Debug)]
pub struct Inicio { pub nome: String, pub cmd: String, pub ligado: bool, raiz: Raiz, aprovado: &'static str, valor: String }

const CV: &str = r"Software\Microsoft\Windows\CurrentVersion";
pub fn inicio() -> Vec<Inicio> {
    let mut out = vec![];
    let ap = |r: Raiz, a: &str, v: &str| !matches!(ler(r, &format!(r"{CV}\Explorer\StartupApproved\{a}"), v), Some(Val::Bin(b)) if b.first().is_some_and(|x| x & 1 == 1));
    for (r, p, a) in [(U, format!(r"{CV}\Run"), "Run"), (M, format!(r"{CV}\Run"), "Run"), (M, r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run".into(), "Run32")] {
        for n in nomes(r, &p) {
            if n.is_empty() { continue; }
            out.push(Inicio { cmd: sz(r, &p, &n).unwrap_or_default(), ligado: ap(r, a, &n), nome: n.clone(), raiz: r, aprovado: a, valor: n });
        }
    }
    let pastas = [(U, std::env::var("APPDATA").unwrap_or_default() + r"\Microsoft\Windows\Start Menu\Programs\Startup"), (M, std::env::var("ProgramData").unwrap_or_default() + r"\Microsoft\Windows\Start Menu\Programs\StartUp")];
    for (r, p) in pastas {
        for e in std::fs::read_dir(&p).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if n.eq_ignore_ascii_case("desktop.ini") { continue; }
            out.push(Inicio { nome: Path::new(&n).file_stem().unwrap_or_default().to_string_lossy().into(), cmd: "Pasta Inicializar".into(), ligado: ap(r, "StartupFolder", &n), raiz: r, aprovado: "StartupFolder", valor: n });
        }
    }
    out
}

/// O mesmo interruptor do Gerenciador de Tarefas: nada e apagado.
pub fn por_inicio(i: &Inicio, on: bool) -> Result<(), String> {
    let mut b = vec![if on { 2u8 } else { 3 }, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    if !on { let t = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_nanos() as u64 / 100 + 116444736000000000; b[4..].copy_from_slice(&t.to_le_bytes()); }
    por(i.raiz, &format!(r"{CV}\Explorer\StartupApproved\{}", i.aprovado), &i.valor, Some(&Val::Bin(b)))
}

fn pastas_temp() -> Vec<PathBuf> {
    let mut v = vec![];
    if let Ok(l) = std::env::var("LOCALAPPDATA") { v.push(PathBuf::from(l).join("Temp")); }
    if let Ok(w) = std::env::var("SystemRoot") { v.push(PathBuf::from(w).join("Temp")); }
    v
}

/// Soma (ou apaga) temporarios parados ha mais de 2 dias. Nao segue atalhos de pasta.
pub fn temporarios(apagar: bool) -> (u64, u32) {
    fn andar(p: &Path, apagar: bool, lim: SystemTime, s: &mut (u64, u32), nivel: u32) {
        for e in std::fs::read_dir(p).into_iter().flatten().flatten() {
            let Ok(m) = std::fs::symlink_metadata(e.path()) else { continue };
            use std::os::windows::fs::MetadataExt;
            if m.file_attributes() & 0x400 != 0 { continue; } // atalho ou juncao
            if m.is_dir() {
                if nivel < 12 { andar(&e.path(), apagar, lim, s, nivel + 1); }
                if apagar && m.modified().is_ok_and(|t| t < lim) { let _ = std::fs::remove_dir(e.path()); } // so sai se ficou vazia
            } else if m.modified().is_ok_and(|t| t < lim) && m.created().is_ok_and(|t| t < lim) {
                if !apagar || std::fs::remove_file(e.path()).is_ok() { s.0 += m.len(); s.1 += 1; }
            }
        }
    }
    let mut s = (0, 0);
    let lim = SystemTime::now() - Duration::from_secs(48 * 3600);
    for p in pastas_temp() { if p.ends_with("Temp") { andar(&p, apagar, lim, &mut s, 0); } }
    s
}
