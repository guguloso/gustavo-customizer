//! Atualizacao pelo GitHub. O repositorio so tem o programa pronto: `versao.json` diz a versao e a impressao digital, e o setup e o proprio programa.
use crate::ajustes::dados;
use crate::{instala, papel::pedir, regras};
use serde_json::{json, Value};
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

pub const ATUAL: &str = env!("CARGO_PKG_VERSION");
/// As versoes podem sair como "release" ou direto na pasta do repositorio; vale a mais nova das duas.
const CASAS: [&str; 2] = ["https://github.com/guguloso/gustavo-customizer/releases/latest/download/", "https://raw.githubusercontent.com/guguloso/gustavo-customizer/main/baixar/"];
const SETUP: &str = "GustavoCustomizer-Setup.exe";
#[derive(Clone, Debug)] pub struct Nova { pub versao: String, pub novidades: Vec<String>, sha: String, casa: &'static str }

fn partes(v: &str) -> Option<[u32; 3]> { let p: Vec<u32> = v.split('.').map(|x| x.parse().ok()).collect::<Option<_>>()?; (p.len() == 3).then(|| [p[0], p[1], p[2]]) }
/// Versao curta, para mostrar: 4.7.0 vira 4.7.
pub fn curta(v: &str) -> String { v.strip_suffix(".0").unwrap_or(v).to_string() }
/// Ha versao mais nova que esta?
pub fn ver() -> Result<Option<Nova>, String> {
    let l: Vec<_> = CASAS.iter().map(|c| ver_em(c)).collect();
    if l.iter().all(|r| r.is_err()) { return Err(l.into_iter().find_map(|r| r.err()).unwrap_or_default()); }
    Ok(l.into_iter().filter_map(|r| r.ok().flatten()).max_by_key(|n| partes(&n.versao)))
}
fn ver_em(casa: &'static str) -> Result<Option<Nova>, String> {
    let r = pedir("GET", &format!("{casa}versao.json"), "", &[], 64 << 10, &|_, _| ())?;
    let j: Value = serde_json::from_slice(&r.corpo).map_err(|_| "resposta estranha".to_string())?;
    let v = j["versao"].as_str().unwrap_or("").to_string();
    let s = j["sha256"].as_str().unwrap_or("").to_lowercase();
    let (Some(n), Some(a)) = (partes(&v), partes(ATUAL)) else { return Err("resposta estranha".into()) };
    if s.len() != 64 { return Err("resposta estranha".into()); }
    if n <= a { return Ok(None); }
    let l = j["novidades"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).take(6).map(|s| s.chars().filter(|c| !c.is_control()).take(110).collect()).collect();
    Ok(Some(Nova { versao: v, novidades: l, sha: s, casa }))
}
pub fn digital(b: &[u8]) -> String {
    use windows::Win32::Security::Cryptography::*;
    let mut o = [0u8; 32];
    if unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, b, &mut o) }.is_err() { return String::new(); }
    o.iter().map(|b| format!("{b:02x}")).collect()
}
/// Baixa, confere e deixa ao lado do programa. A barra e os outros processos trocam sozinhos.
pub fn baixar(n: &Nova, andou: &dyn Fn(usize, usize)) -> Result<(), String> {
    let r = pedir("GET", &format!("{}{SETUP}", n.casa), "", &[], 60 << 20, andou)?;
    if !r.corpo.starts_with(b"MZ") || digital(&r.corpo) != n.sha { return Err("o arquivo veio diferente do esperado e foi descartado".into()); }
    let e = std::env::current_exe().map_err(|e| e.to_string())?;
    let t = e.with_extension("baixando");
    std::fs::write(&t, r.corpo).and_then(|_| std::fs::rename(&t, e.with_extension("novo.exe"))).map_err(|_| "não consegui gravar na pasta do programa".to_string())?;
    if !instala::trocar() { return Err("não consegui trocar o programa. Feche e abra ele de novo".into()); }
    instala::carteira(&n.versao);
    Ok(())
}
fn anotado() -> Value { std::fs::read_to_string(dados().join("atualizacao.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({})) }
/// `pular`: nao falar mais desta versao; senao, volta a perguntar no outro dia.
pub fn depois(v: &str, pular: bool) { let q = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()); let _ = std::fs::write(dados().join("atualizacao.json"), json!({"versao": v, "quando": q, "pular": pular}).to_string()); }
fn calado(v: &str) -> bool { let a = anotado(); let q = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()); a["versao"] == v && (a["pular"] == true || q.saturating_sub(a["quando"].as_u64().unwrap_or(0)) < 20 * 3600) }
/// Fica na barra: olha um minuto depois de abrir e a cada seis horas. Nunca aparece por cima de jogo.
pub fn vigiar() {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(if cfg!(feature = "teste") { 6 } else { 60 }));
        loop {
            if regras::ler()["atualizar"] != false { if let Ok(Some(n)) = ver() { if !calado(&n.versao) {
                while crate::monitores::PAUSA.load(Relaxed) { std::thread::sleep(Duration::from_secs(20)); }
                depois(&n.versao, false);
                crate::fundo::eu(&["--atualizar"]);
            } } }
            std::thread::sleep(Duration::from_secs(6 * 3600));
        }
    });
}
