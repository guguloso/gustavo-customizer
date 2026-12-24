//! Conversa com a barra, o dock e a ilha: grava o config.json, que eles releem na hora.
use crate::ajustes::dados;
use serde_json::{json, Map, Value};
use std::process::Command;

/// `v`: o que a pessoa escolheu. `em`: o que o visual em uso poe por cima, so enquanto ele esta ligado.
pub struct Cfg { pub v: Map<String, Value>, pub em: Map<String, Value> }

impl Cfg {
    pub fn ler() -> Cfg {
        let v = std::fs::read_to_string(dados().join("config.json")).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_default();
        Cfg { v, em: Map::new() }
    }
    pub fn g(&self, k: &str) -> Option<&Value> { self.em.get(k).or_else(|| self.v.get(k)) }
    pub fn b(&self, k: &str, d: bool) -> bool { self.g(k).and_then(|v| v.as_bool()).unwrap_or(d) }
    pub fn n(&self, k: &str, d: i64) -> i64 { self.g(k).and_then(|v| v.as_i64()).unwrap_or(d) }
    pub fn f(&self, k: &str, d: f64) -> f64 { self.g(k).and_then(|v| v.as_f64()).unwrap_or(d) }
    pub fn s(&self, k: &str, d: &str) -> String { self.g(k).and_then(|v| v.as_str()).unwrap_or(d).to_string() }
    /// Rele antes de gravar, para nao passar por cima do que o dock salvou (ordem, fixados).
    pub fn por(&mut self, mudas: &[(&str, Value)]) {
        self.v = Cfg::ler().v;
        self.v.insert("versao".into(), json!(2));
        for (k, x) in mudas { self.v.insert(k.to_string(), x.clone()); }
        let (a, t) = (dados().join("config.json"), dados().join("config.novo"));
        if std::fs::write(&t, serde_json::to_string_pretty(&self.v).unwrap()).is_ok() { let _ = std::fs::rename(&t, &a); }
    }
}

pub fn rodando() -> bool {
    use windows::Win32::{Foundation::CloseHandle, System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE}};
    unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &crate::reg::w("VisualClean_unica")).map(|h| { let _ = CloseHandle(h); }).is_ok() }
}

pub fn ligar(on: bool) -> Result<(), String> {
    if !on { return std::fs::write(dados().join("sair"), "").map_err(|e| e.to_string()); }
    let e = std::env::current_exe().map_err(|e| e.to_string())?;
    Command::new(e).args(["--barra", "--esperar"]).spawn().map(|_| ()).map_err(|e| e.to_string())
}
