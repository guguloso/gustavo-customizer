//! Versoes: jeitos prontos de o PC inteiro ficar. Cada uma guarda os proprios ajustes, entao mudar algo numa nao mexe nas outras.
use crate::{ajustes::dados, barra::Cfg, plugins, win};
use serde_json::{json, Map, Value};

pub struct Jeito { pub id: &'static str, pub acao: &'static str, pub nome: &'static str, pub sobre: &'static str, op: &'static str, wid: &'static [(&'static str, f32, f32)] }
const LIQ: &str = r##""dock_forma":"liquida","mostra_barra":false,"ilha_lugar":"dock","ilha_forma":"pilula","vidro_tipo":"lente","dock_tam":38,"dock_zoom":42,"dock_vao":8,"dock_canto":100,"dock_baixo":10,"dock_onda":true,"musica_no_dock":true,"dock_lixeira":false,"dock_lado":"baixo","dock_mouse":"lupa","central_forma":"cartoes""##;
/// Os widgets: nome, coluna e linha (em pontos, a partir do meio do alto da tela).
pub const LISTA: &[Jeito] = &[
    Jeito { id: "mac", acao: "jeito:mac", nome: "Mac", sobre: "Barra em cima, ilha no meio e dock embaixo", op: "", wid: &[] },
    Jeito { id: "cristal", acao: "jeito:cristal", nome: "Cristal", sobre: "O Mac com vidro que distorce o fundo", op: r##""vidro_tipo":"lente","vidro_borrao":2,"barra_opac":0.0,"dock_cor":"#0b0b0f","dock_opac":0.16,"dock_canto":62,"dock_baixo":8,"ilha_cor":"preta","painel_cor":"#0c0c10","central_opac":0.34"##, wid: &[] },
    Jeito { id: "liquida", acao: "jeito:liquida", nome: "Líquida", sobre: "Barra única que ondula com a música", op: r##""vidro_borrao":3,"dock_cor":"#101016","dock_opac":0.14,"painel_cor":"#14141b","central_opac":0.55"##, wid: &[("Hora de vidro", -184.0, 90.0), ("Clima de vidro", 4.0, 90.0), ("Música de vidro", -184.0, 262.0)] },
    Jeito { id: "obsidiana", acao: "jeito:obsidiana", nome: "Obsidiana", sobre: "Líquida, em vidro quase preto", op: r##""vidro_borrao":8,"dock_cor":"#08080c","dock_opac":0.8,"painel_cor":"#0b0b10","central_opac":0.86,"modo":"escuro""##, wid: &[("Hora de vidro", -184.0, 90.0), ("Música de vidro", -184.0, 262.0)] },
    Jeito { id: "porcelana", acao: "jeito:porcelana", nome: "Porcelana", sobre: "Líquida, clara e com calendário", op: r##""vidro_borrao":10,"dock_cor":"#f6f2ee","dock_opac":0.84,"modo":"claro""##, wid: &[("Hora de vidro", -184.0, 90.0), ("Calendário de vidro", 4.0, 90.0)] },
    Jeito { id: "aurora", acao: "jeito:aurora", nome: "Aurora", sobre: "Líquida, do verde ao azul", op: r##""vidro_borrao":4,"dock_cor":"#0c7f74","dock_cor2":"#3b34d6","dock_opac":0.5,"painel_cor":"#0a2636","central_opac":0.66,"modo":"escuro""##, wid: &[("Clima de vidro", -184.0, 90.0), ("Ponteiros de vidro", 4.0, 90.0), ("Música de vidro", -184.0, 262.0)] },
];
pub const WIDGETS: &[&str] = &["Hora de vidro", "Clima de vidro", "Calendário de vidro", "Ponteiros de vidro", "Música de vidro"];
/// O que pertence a versao. Os de baixo passam de uma para a outra na primeira vez; os outros comecam do padrao.
const DELA: &[&str] = &["mostra_barra", "mostra_ilha", "barra_alt", "barra_forma", "barra_folga", "barra_canto", "barra_cor", "barra_cor2", "barra_opac", "barra_borda", "barra_texto", "relogio_barra",
    "dock_forma", "dock_tam", "dock_zoom", "dock_vao", "dock_baixo", "dock_canto", "dock_cor", "dock_cor2", "dock_borda", "dock_opac", "dock_ponto", "dock_mouse", "dock_lado", "dock_lixeira", "dock_onda", "dock_hora", "dock_bolha", "dock_onda_alto", "dock_mus_capa", "musica_no_dock", "mus_gira", "mus_abre", "onda_pc", "dock_ctrl", "dock_som", "dock_rede", "dock_bandeja", "dock_sino", "dock_busca",
    "vidro_tipo", "vidro_borrao", "vidro_lente", "ilha_forma", "ilha_cor", "ilha_tinta", "ilha_tinta2", "ilha_borda", "ilha_texto", "ilha_opac", "ilha_lugar", "central_forma", "painel_cor", "painel_borda", "painel_opac", "painel_canto", "central_opac", "ilha_mostra", "barra_ordem", "visual", "visual_meu"];
const PASSA: &[&str] = &["modo", "acento", "tema_segue", "vidro", "forca", "dock_esconder", "dock_nomes", "dock_programas", "dock_pulo"];

/// A primeira leva guardou a transparencia da central na opcao dos menus, que ficavam dificeis de ler. Passa para o lugar certo, em todas as versoes guardadas.
pub fn arrumar() {
    let mut v = Cfg::ler().v;
    let mut fez = false;
    let mut um = |id: &str, m: &mut Map<String, Value>| if let (Some(o), Some(p)) = (padrao(achar(id)).get("central_opac").and_then(|v| v.as_f64()), m.get("painel_opac").and_then(|v| v.as_f64())) { if !m.contains_key("central_opac") && (o - p).abs() < 0.001 { m.shift_remove("painel_opac"); m.insert("central_opac".into(), json!(o)); fez = true; } };
    let id = v.get("jeito").and_then(|x| x.as_str()).unwrap_or("mac").to_string();
    um(&id, &mut v);
    if let Some(g) = v.get_mut("jeitos").and_then(|g| g.as_object_mut()) { for (id, j) in g.iter_mut() { if let Some(o) = j["op"].as_object_mut() { um(id, o); } } }
    if fez { crate::barra::gravar(&v); }
}
pub fn achar(id: &str) -> &'static Jeito { LISTA.iter().find(|j| j.id == id).unwrap_or(&LISTA[0]) }
pub fn atual(c: &Cfg) -> &'static Jeito { achar(&c.s("jeito", "mac")) }
pub fn liquida(c: &Cfg) -> bool { c.s("dock_forma", "pilula") == "liquida" }
pub fn lente(c: &Cfg) -> bool { c.s("vidro_tipo", "fosco") == "lente" && !crate::ui::solido() }
fn padrao(j: &Jeito) -> Map<String, Value> {
    let liq = !["mac", "cristal"].contains(&j.id);
    let s = format!("{{{}{}{}}}", if liq { LIQ } else { "" }, if liq && !j.op.is_empty() { "," } else { "" }, j.op);
    serde_json::from_str::<Value>(&s).ok().and_then(|v| v.as_object().cloned()).unwrap_or_default()
}
fn foto(v: &Map<String, Value>) -> Value {
    let o: Map<String, Value> = DELA.iter().chain(PASSA).filter_map(|k| Some((k.to_string(), v.get(*k)?.clone()))).collect();
    let p = plugins::ler();
    let w: Map<String, Value> = WIDGETS.iter().filter(|n| p[**n]["on"] == true).map(|n| (n.to_string(), json!({"x": p[*n]["x"], "y": p[*n]["y"], "tam": p[*n]["tam"]}))).collect();
    json!({"op": o, "w": w})
}
/// Troca de versao: guarda como a de agora esta e poe a outra do jeito que a pessoa a deixou.
pub fn usar(id: &str) -> bool { trocar(id, false) }
/// A versao em uso volta ao desenho original.
pub fn refazer() -> bool { let id = atual(&Cfg::ler()).id; trocar(id, true) }
fn trocar(id: &str, zerar: bool) -> bool {
    let mut v = Cfg::ler().v;
    let j = achar(id);
    let de = v.get("jeito").and_then(|x| x.as_str()).unwrap_or("mac").to_string();
    if de == j.id && !zerar { return false; }
    let mut g = v.get("jeitos").and_then(|x| x.as_object()).cloned().unwrap_or_default();
    if zerar { g.shift_remove(j.id); } else { g.insert(de, foto(&v)); }
    let meu = g.get(j.id).cloned();
    match &meu {
        Some(m) => { for k in DELA.iter().chain(PASSA) { match m["op"].get(*k) { Some(x) => { v.insert(k.to_string(), x.clone()); } None => { v.shift_remove(*k); } } } }
        None => { for k in DELA { v.shift_remove(*k); } for (k, x) in padrao(j) { v.insert(k, x); } }
    }
    v.insert("jeito".into(), json!(j.id));
    v.insert("jeitos".into(), Value::Object(g));
    if !crate::barra::gravar(&v) { return false; }
    // widgets
    let (t, e) = (win::principal(), unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() } as f32 / 96.0);
    let mut p = plugins::ler();
    for n in WIDGETS {
        let c = match &meu { Some(m) => m["w"].get(*n).cloned(), None => j.wid.iter().find(|w| w.0 == *n).map(|w| json!({"x": (t.left + t.right) / 2 + (w.1 * e) as i32, "y": t.top + (w.2 * e) as i32, "tam": null})) };
        match c {
            Some(c) => { plugins::trazer_um(n); if !p[*n].is_object() { p[*n] = json!({}); } for k in ["x", "y", "tam"] { if c[k].is_null() { if let Some(o) = p[*n].as_object_mut() { o.shift_remove(k); } } else { p[*n][k] = c[k].clone(); } } p[*n]["on"] = json!(true); }
            None => if p[*n].is_object() { p[*n]["on"] = json!(false); },
        }
    }
    plugins::guardar(&p);
    let _ = dados();
    true
}
/// Um widget da lista, ligado ou desligado pela pagina. Na primeira vez aparece no alto, no meio.
pub fn widget(n: &str, on: bool) {
    if on { plugins::trazer_um(n); let p = plugins::ler(); if !p[n]["x"].is_i64() { let (t, e) = (win::principal(), unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() } as f32 / 96.0); let k = WIDGETS.iter().position(|w| *w == n).unwrap_or(0) as f32; plugins::por(n, "x", json!((t.left + t.right) / 2 + ((k * 60.0 - 200.0) * e) as i32)); plugins::por(n, "y", json!(t.top + ((90.0 + k * 40.0) * e) as i32)); } }
    plugins::por(n, "on", json!(on));
}
#[cfg(test)] mod t { use super::*; #[test] fn abre() { for j in LISTA { assert!(j.id == "mac" || !padrao(j).is_empty(), "{}", j.id); for k in padrao(j).keys() { assert!(DELA.contains(&k.as_str()) || PASSA.contains(&k.as_str()), "{k}"); } } } }
