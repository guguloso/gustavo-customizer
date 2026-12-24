//! Raycast como busca principal, com as cores da barra.
use crate::{acoes, hub::url, reg, ui, win};
fn rodando() -> bool { crate::memoria::processos().iter().any(|p| p.1.to_lowercase().starts_with("raycast")) }
/// So conta se o programa existe mesmo: os dados e o registro continuam la depois de desinstalar.
pub fn instalado() -> bool {
    let l = std::env::var("LOCALAPPDATA").unwrap_or_default();
    if std::fs::read_dir(format!(r"{l}\Packages")).into_iter().flatten().flatten().any(|e| e.file_name().to_string_lossy().contains("Raycast")) { return true; }
    for r in [reg::Raiz::U, reg::Raiz::M] { if let Some(c) = reg::sz(r, r"Software\Classes\raycast\shell\open\command", "") { let p: Vec<&str> = c.split('"').collect(); if std::path::Path::new(if p.len() > 1 { p[1] } else { c.split(' ').next().unwrap_or("") }).is_file() { return true; } } }
    rodando()
}
pub fn abrir() { if rodando() { win::teclas(&[windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU, windows::Win32::UI::Input::KeyboardAndMouse::VK_SPACE]); } else { acoes::abrir("raycast://", ""); } }
pub fn tema() {
    let a = format!("#{:06X}", ui::acento());
    let (f, g, t) = if ui::claro() { ("#F6F6F8", "#E9E9EE", "#141418") } else { ("#1C1C1F", "#121214", "#F5F5F7") };
    // ordem do link: fundo, fundo 2, texto, selecao, carregando e 7 cores de apoio
    let c: Vec<String> = [f, g, t, &a, &a, "#FF453A", "#FF9F0A", "#FFD60A", "#30D158", "#0A84FF", "#BF5AF2", "#FF4F8B"].iter().map(|c| url(c)).collect();
    acoes::abrir(&format!("raycast://theme?version=1&name={}&appearance={}&colors={}", url(crate::NOME), if ui::claro() { "light" } else { "dark" }, c.join(",")), "");
}
