//! Qual papel de parede entra em cada musica, e as musicas que tocaram ha pouco.
use crate::{ajustes::dados, midia::{chave, limpar, solto, Faixa}, papel::{Papel, Tipo}};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

fn arq() -> PathBuf { dados().join("musicas.json") }
fn arq_rec() -> PathBuf { dados().join("musicas_recentes.json") }
fn quando(p: PathBuf) -> Option<SystemTime> { std::fs::metadata(p).and_then(|m| m.modified()).ok() }
pub fn hora() -> Option<SystemTime> { quando(arq()) }
pub fn hora_rec() -> Option<SystemTime> { quando(arq_rec()) }
fn ler(p: PathBuf) -> Value { std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null) }
fn gravar(p: PathBuf, v: &Value) { let n = p.with_extension("novo"); if std::fs::write(&n, serde_json::to_string_pretty(v).unwrap()).is_ok() { let _ = std::fs::rename(n, p); } }
pub fn lista() -> Vec<Value> { ler(arq()).as_array().cloned().unwrap_or_default() }
pub fn txt(v: &Value, k: &str) -> String { v[k].as_str().unwrap_or("").to_string() }

/// O artista principal, sem "- Topic", VEVO e convidados.
fn quem(a: &str) -> String { let a = limpar(a.trim_end_matches(" - Topic").trim_end_matches("VEVO")); chave(a.split([',', '&', ';']).next().unwrap_or("")) }
/// No navegador o titulo costuma vir como "Artista - Musica".
fn nomes(t: &str, a: &str) -> (String, String) { let m = limpar(t); let m = m.split_once(" - ").filter(|(q, _)| !quem(a).is_empty() && (chave(q).contains(&quem(a)) || quem(a).contains(&chave(q)))).map_or(m.clone(), |x| x.1.to_string()); (if solto(&m).is_empty() { t.trim().to_lowercase() } else { solto(&m) }, quem(a)) }
/// 2 a propria musica, 1 vale para o artista todo, 0 nao e.
fn nota(v: &Value, t: &str, a: &str) -> u8 {
    let ((m, q), (vm, vq)) = (nomes(t, a), nomes(&txt(v, "titulo"), &txt(v, "artista")));
    let artista = q == vq || !vq.is_empty() && !q.is_empty() && (chave(t).contains(&vq) || q.contains(&vq) || vq.contains(&q));
    if v["todas"] == true { (artista && !vq.is_empty()) as u8 } else if artista && (m == vm || vm.len() >= 5 && m.ends_with(&vm)) { 2 } else { 0 }
}
/// A escolha da propria musica vale mais que a do artista.
pub fn achar(l: &[Value], t: &str, a: &str) -> Option<usize> { if t.is_empty() { return None; } (0..l.len()).filter(|i| nota(&l[*i], t, a) > 0).max_by_key(|i| (nota(&l[*i], t, a), usize::MAX - i)) }
pub fn tipo(p: &Papel) -> Option<&'static str> { match p.tipo { Tipo::Video => Some("video"), Tipo::Imagem => Some("imagem"), Tipo::Cena if p.arq.parent().is_some_and(crate::cena::serve) => Some("cena"), _ => None } }
pub fn definir(t: &str, a: &str, todas: bool, p: &Papel) -> Result<(), String> {
    let ti = tipo(p).ok_or("páginas da internet e cenas 3D não entram na troca por música")?;
    let mut l = lista();
    let q = nomes(t, a);
    l.retain(|v| (v["todas"] == true) != todas || if todas { quem(&txt(v, "artista")) != q.1 } else { nomes(&txt(v, "titulo"), &txt(v, "artista")) != q });
    l.insert(0, json!({"titulo": t, "artista": a, "todas": todas, "tipo": ti, "arq": p.arq.to_string_lossy(), "nome": p.nome, "previa": p.previa.to_string_lossy()}));
    gravar(arq(), &json!(l));
    Ok(())
}
/// O videoclipe desta musica: toca mudo e no ponto certo.
pub fn definir_clipe(t: &str, a: &str, arq: &Path) {
    let mut l = lista();
    let q = nomes(t, a);
    l.retain(|v| v["todas"] == true || nomes(&txt(v, "titulo"), &txt(v, "artista")) != q);
    l.insert(0, json!({"titulo": t, "artista": a, "todas": false, "tipo": "clipe", "arq": arq.to_string_lossy(), "nome": "Videoclipe", "previa": crate::yt::mini(arq).to_string_lossy()}));
    gravar(self::arq(), &json!(l));
}
pub fn tirar(i: usize) { let mut l = lista(); if i < l.len() { l.remove(i); gravar(arq(), &json!(l)); } }
/// O papel escolhido para esta musica, se o arquivo ainda existe: tipo e caminho.
pub fn papel(l: &[Value], t: &str, a: &str) -> Option<(String, String)> { let v = &l[achar(l, t, a)?]; let p = txt(v, "arq"); Path::new(&p).is_file().then(|| (txt(v, "tipo"), p)) }

pub fn capa(t: &str, a: &str) -> PathBuf { let n = nomes(t, a); dados().join("capas").join(format!("{:016x}.jpg", crate::ui::id(&format!("{}|{}", n.0, n.1)))) }
pub fn recentes() -> Value { ler(arq_rec()) }
/// Guarda a musica de agora no comeco da lista. `None`: nada tocando.
pub fn tocou(f: Option<&Faixa>) {
    let mut r = recentes();
    if !r.is_object() { r = json!({}); }
    let mut l = r["lista"].as_array().cloned().unwrap_or_default();
    if let Some(f) = f {
        let q = nomes(&f.titulo, &f.artista);
        l.retain(|v| nomes(&txt(v, "titulo"), &txt(v, "artista")) != q);
        l.insert(0, json!({"titulo": f.titulo, "artista": f.artista}));
        for v in l.iter().skip(40) { let _ = std::fs::remove_file(capa(&txt(v, "titulo"), &txt(v, "artista"))); }
        l.truncate(40);
        if let Some(c) = &f.capa { let p = capa(&f.titulo, &f.artista); let _ = std::fs::create_dir_all(dados().join("capas")); if std::fs::metadata(&p).map_or(0, |m| m.len()) != c.len() as u64 { let _ = std::fs::write(p, c.as_slice()); } }
    }
    r["agora"] = f.map_or(Value::Null, |f| json!({"titulo": f.titulo, "artista": f.artista}));
    r["lista"] = json!(l);
    gravar(arq_rec(), &r);
}

#[cfg(test)]
mod prova {
    use super::*;
    fn v(t: &str, a: &str, x: bool) -> Value { json!({"titulo": t, "artista": a, "todas": x}) }
    #[test] fn casa() {
        let l = [v("", "Nebrugg", true), v("13 Balas", "Nebrugg", false), v("Evidências", "Chitãozinho & Xororó", false), v("夜に駆ける", "YOASOBI", false)];
        assert_eq!(achar(&l, "13 Bala", "Nebrugg"), Some(1));
        assert_eq!(achar(&l, "Nebrugg - 13 Balas (Clipe Oficial)", "Nebrugg"), Some(1));
        assert_eq!(achar(&l, "Outra", "Nebrugg"), Some(0));
        assert_eq!(achar(&l, "Outra", "Alguém"), None);
        assert_eq!(achar(&l, "13 Balas", "Alguém"), None);
        assert_eq!(achar(&l, "Evidencias", "Chitãozinho & Xororó"), Some(2));
        assert_eq!(achar(&l, "夜に駆ける", "YOASOBI"), Some(3));
        assert_eq!(achar(&l, "群青", "YOASOBI"), None);
    }
}
