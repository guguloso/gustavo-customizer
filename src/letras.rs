//! Letra com tempo: arquivo da pessoa, o que ja foi achado antes e, na internet, um lugar depois do outro.
use crate::{ajustes::dados, hub::url as u, midia::{chave, limpar, versao}, papel::pedir};
use serde_json::{json, Value};
use std::path::PathBuf;

pub type Letra = Vec<(f64, String)>;
#[derive(Clone, Default)] pub struct Achada { pub l: Letra, pub de: String }
/// Os lugares, na ordem em que sao procurados. A pessoa desliga os que nao quer.
pub const FONTES: &[(&str, &str, &str)] = &[("lrclib", "LRCLIB", "Aberto, feito por fãs"), ("netease", "NetEase", "Forte em músicas novas e de fora"), ("kugou", "KuGou", "Outro acervo grande"), ("lrcmux", "LRCMux", "Junta Deezer, YouTube Music e KuGou")];
struct Quem { art: String, tit: String, ver: String, dur: f64, pares: Vec<(String, String)> }

pub fn pasta() -> PathBuf { std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("letras"))).unwrap_or_else(|| dados().join("letras")) }
fn guarda(a: &str, t: &str) -> PathBuf { dados().join("letras").join(format!("{:016x}.json", crate::ui::id(&format!("{}|{}", chave(a), chave(t))))) }
fn ajustes_() -> Value { std::fs::read_to_string(dados().join("letras_tempo.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({})) }
/// Quanto a pessoa adiantou (+) ou atrasou (-) a letra desta musica, em segundos.
pub fn ajuste(a: &str, t: &str) -> f64 { ajustes_()[format!("{}|{}", chave(a), chave(t))].as_f64().unwrap_or(0.0) }
pub fn ajustar(a: &str, t: &str, v: f64) { let mut j = ajustes_(); let k = format!("{}|{}", chave(a), chave(t)); if let Some(o) = j.as_object_mut() { if v.abs() < 0.01 { o.remove(&k); } else { o.insert(k, json!((v * 100.0).round() / 100.0)); } } let _ = std::fs::write(dados().join("letras_tempo.json"), j.to_string()); crate::midia::reler_letra(); }
/// Esquece o que foi achado para procurar de novo.
pub fn esquecer(a: &str, t: &str) { let _ = std::fs::remove_file(guarda(a, t)); crate::midia::reler_letra(); }

pub fn lrc(t: &str) -> Letra {
    let mut des = 0.0;
    let mut v: Letra = vec![];
    for l in t.trim_start_matches('\u{feff}').lines() {
        let (mut l, mut ts) = (l.trim(), vec![]);
        while let Some((a, b)) = l.strip_prefix('[').and_then(|r| r.split_once(']')) { // uma linha pode ter varios tempos
            let Some((m, s)) = a.split_once(':') else { break };
            if m.eq_ignore_ascii_case("offset") { des = s.trim().parse::<f64>().unwrap_or(0.0) / 1000.0; }
            match (m.trim().parse::<f64>(), s.trim().replacen(':', ".", 1).parse::<f64>()) { (Ok(m), Ok(s)) => ts.push(m * 60.0 + s), _ => break }
            l = b.trim();
        }
        if ts.is_empty() { continue; }
        let mut s = String::new(); // tira os tempos por palavra <00:12.3>
        let mut d = false;
        for c in l.chars() { match c { '<' => d = true, '>' if d => d = false, _ if !d => s.push(c), _ => {} } }
        let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
        for t in ts { v.push((t, s.clone())); }
    }
    for x in &mut v { x.0 = (x.0 - des).max(0.0); }
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v
}
/// Tem versos de verdade? Alguns lugares devolvem so os creditos.
fn boa(v: &Letra) -> bool { v.iter().filter(|l| !l.1.is_empty() && !credito(&l.1)).count() >= 4 }
fn credito(s: &str) -> bool { let s = s.to_lowercase(); s.contains('：') && s.chars().count() < 60 || ["作词", "作曲", "编曲", "制作人", "lyrics by", "composed by", "produced by", "written by"].iter().any(|c| s.starts_with(c)) || s.contains("纯音乐") }
fn limpa(v: Letra) -> Letra { v.into_iter().filter(|l| !credito(&l.1)).collect() }

impl Quem {
    fn novo(artista: &str, titulo: &str, dur: f64) -> Quem {
        let art = limpar(artista.trim_end_matches(" - Topic").trim_end_matches("VEVO"));
        let (nome, ver) = versao(titulo);
        let tit = limpar(&nome);
        let mut pares = if let Some((a, b)) = tit.split_once(" - ") { vec![(a.to_string(), b.to_string()), (art.clone(), b.to_string()), (art.clone(), tit.clone())] } else { vec![(art.clone(), tit.clone())] };
        let pri = art.split([',', '&']).next().unwrap_or("").split(" x ").next().unwrap_or("").split(" e ").next().unwrap_or("").trim().to_string();
        if pri != art { let t = pares[0].1.clone(); pares.push((pri, t)); }
        Quem { art, tit, ver, dur, pares }
    }
    /// E a mesma musica? `com`: tem de ser a mesma versao (remix, ao vivo).
    fn mesma(&self, a: &str, t: &str, com: bool, nome: &str, quem: &str) -> bool {
        let corta = |s: &str| chave(s).chars().take(6).collect::<String>();
        let (n, v) = versao(nome);
        let (n, m) = (chave(&limpar(&n)), chave(t));
        let (g, h) = (chave(quem), chave(a));
        !n.is_empty() && (n == m || n.len().min(m.len()) > 3 && (n.contains(&m) || m.contains(&n))) && !g.is_empty() && (g.contains(&corta(a)) || h.contains(&g.chars().take(6).collect::<String>()))
            && (if com { chave(&v).contains(&corta(&self.ver)) || !v.is_empty() && chave(&self.ver).contains(&corta(&v)) } else { !self.ver.is_empty() || v.is_empty() || !["remix", "sped", "slowed", "live", "vivo", "acust"].iter().any(|x| chave(&v).contains(x)) || self.dur > 0.0 })
    }
    /// Diferenca de duracao aceita. A original no lugar do remix so com quase o mesmo tamanho.
    fn folga(&self, com: bool) -> f64 { if self.ver.is_empty() || com { 8.0 } else { 3.5 } }
    fn voltas(&self) -> &'static [bool] { if self.ver.is_empty() { &[false] } else { &[true, false] } }
    fn nome(&self, t: &str, com: bool) -> String { if com { format!("{t} {}", self.ver) } else { t.into() } }
}
fn ler(x: &str, cab: &str) -> Option<Value> { let r = pedir("GET", x, cab, &[], 4 << 20, &|_, _| ()).ok()?; serde_json::from_slice(&r.corpo).ok() }
fn s(x: &Value, k: &str) -> String { x[k].as_str().unwrap_or("").to_string() }
type R = Option<Letra>; // None: nao respondeu

fn lrclib(q: &Quem) -> R {
    let mut ok = false;
    for com in q.voltas() { for (a, t) in &q.pares {
        if t.is_empty() { continue; }
        let tq = q.nome(t, *com);
        for p in [format!("track_name={}&artist_name={}", u(&tq), u(a)), format!("q={}", u(&format!("{a} {tq}")))] {
            let Some(Value::Array(l)) = ler(&format!("https://lrclib.net/api/search?{p}"), "") else { continue };
            ok = true;
            let mut b: Vec<&Value> = l.iter().filter(|x| x["syncedLyrics"].as_str().is_some_and(|s| !s.is_empty()) && q.mesma(a, t, *com, &s(x, "trackName"), &s(x, "artistName"))).collect();
            let d = |x: &Value| (x["duration"].as_f64().unwrap_or(0.0) - q.dur).abs();
            if q.dur > 0.0 { let lim = q.folga(*com) + if q.ver.is_empty() || *com { 4.0 } else { 0.0 }; b.retain(|x| d(x) < lim); b.sort_by(|x, y| d(x).total_cmp(&d(y))); } else if !q.ver.is_empty() && !*com { b.clear(); }
            for x in b.iter().take(3) { let v = lrc(x["syncedLyrics"].as_str().unwrap()); if boa(&v) { return Some(v); } }
        }
    } }
    ok.then(Vec::new)
}
fn netease(q: &Quem) -> R {
    if q.dur <= 0.0 { return Some(vec![]); } // sem a duracao o risco de pegar outra versao e grande
    let mut ok = false;
    for com in q.voltas() { for (a, t) in q.pares.iter().take(2) {
        let Some(j) = ler(&format!("https://music.163.com/api/search/get?s={}&type=1&limit=10", u(&format!("{a} {}", q.nome(t, *com)))), "Referer: https://music.163.com/\r\n") else { continue };
        ok = true;
        let mut l: Vec<(f64, i64)> = j["result"]["songs"].as_array().into_iter().flatten().filter_map(|x| {
            let quem = x["artists"].as_array()?.iter().map(|a| s(a, "name")).collect::<Vec<_>>().join(", ");
            let d = (x["duration"].as_f64()? / 1000.0 - q.dur).abs();
            (d < q.folga(*com).min(5.0) && q.mesma(a, t, *com, &s(x, "name"), &quem)).then_some((d, x["id"].as_i64()?))
        }).collect();
        l.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, id) in l.iter().take(3) { if let Some(j) = ler(&format!("https://music.163.com/api/song/lyric?id={id}&lv=1&kv=1&tv=-1"), "Referer: https://music.163.com/\r\n") { let v = lrc(j["lrc"]["lyric"].as_str().unwrap_or("")); if boa(&v) { return Some(limpa(v)); } } }
    } }
    ok.then(Vec::new)
}
fn kugou(q: &Quem) -> R {
    if q.dur <= 0.0 { return Some(vec![]); }
    let mut ok = false;
    for com in q.voltas() { let (a, t) = &q.pares[0];
        let Some(j) = ler(&format!("https://lyrics.kugou.com/search?ver=1&man=yes&client=pc&keyword={}&duration={:.0}&hash=", u(&format!("{a} - {}", q.nome(t, *com))), q.dur * 1000.0), "") else { continue };
        ok = true;
        for x in j["candidates"].as_array().into_iter().flatten().take(6) {
            let d = (x["duration"].as_f64().unwrap_or(0.0) / 1000.0 - q.dur).abs();
            if d > q.folga(*com).min(5.0) || !q.mesma(a, t, *com, &s(x, "song"), &s(x, "singer")) { continue; }
            let id = x["id"].as_str().map(|s| s.to_string()).unwrap_or_else(|| x["id"].to_string());
            let Some(j) = ler(&format!("https://lyrics.kugou.com/download?ver=1&client=pc&id={}&accesskey={}&fmt=lrc&charset=utf8", u(&id), u(&s(x, "accesskey"))), "") else { continue };
            let v = lrc(&String::from_utf8_lossy(&de64(j["content"].as_str().unwrap_or(""))));
            if boa(&v) { return Some(limpa(v)); }
        }
    }
    ok.then(Vec::new)
}
/// Servico gratis com poucas perguntas por hora: por isso e o ultimo, e o que ele acha fica guardado.
fn lrcmux(q: &Quem) -> R {
    let mut ok = false;
    for com in q.voltas() { let (a, t) = q.pares.last().unwrap();
        let dur = if q.dur > 0.0 { format!("&duration={:.0}", q.dur) } else { String::new() };
        let r = match pedir("GET", &format!("https://api.lrcmux.dev/get?artist={}&title={}&level=line&format=json{dur}", u(a), u(&if *com { format!("{t} ({})", q.ver) } else { t.clone() })), "", &[], 4 << 20, &|_, _| ()) { Ok(r) => r, Err(e) => { if e.contains("404") { ok = true; } continue } };
        let Ok(j) = serde_json::from_slice::<Value>(&r.corpo) else { continue };
        ok = true;
        let k = &j["track"];
        if q.dur > 0.0 && k["duration"].as_f64().is_some_and(|d| d > 0.0 && (d - q.dur).abs() > q.folga(*com)) || !q.mesma(a, t, *com, &s(k, "title"), &s(k, "artist")) { continue; }
        let v: Letra = j["lines"].as_array().into_iter().flatten().filter_map(|l| Some((l["start"].as_f64()? / 1000.0, s(l, "text").trim().to_string()))).collect();
        if boa(&v) { return Some(v); }
    }
    ok.then(Vec::new)
}
fn de64(t: &str) -> Vec<u8> { let (mut o, mut b, mut n) = (vec![], 0u32, 0); for c in t.bytes() { let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, b'/' => 63, _ => continue }; b = b << 6 | v as u32; n += 6; if n >= 8 { n -= 8; o.push((b >> n) as u8); } } o }

/// Arquivo .lrc da pessoa: "Artista - Musica.lrc" ou so "Musica.lrc".
fn minha(q: &Quem) -> Option<Letra> {
    let (t, a) = (chave(&format!("{}{}", q.tit, q.ver)), chave(&q.art));
    let mut l: Vec<(bool, PathBuf)> = std::fs::read_dir(pasta()).ok()?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lrc"))).filter_map(|p| {
        let n = p.file_stem()?.to_string_lossy().to_string();
        match n.split_once(" - ") { Some((x, y)) if chave(y) == t && (a.contains(&chave(x)) || chave(x).contains(&a)) => Some((false, p)), _ if chave(&n) == t => Some((true, p)), _ => None }
    }).collect();
    l.sort();
    let b = std::fs::read(&l.first()?.1).ok()?;
    let s = String::from_utf8(b).unwrap_or_else(|e| e.into_bytes().iter().map(|b| *b as char).collect());
    Some(lrc(&s)).filter(|v| !v.is_empty())
}
pub fn ligada(c: &Value, f: &str) -> bool { !c["letra_sem"].as_array().is_some_and(|l| l.iter().any(|x| x == f)) }
/// `None` quando ninguem respondeu; vazia quando a musica nao tem letra com tempo em lugar nenhum.
pub fn buscar(artista: &str, titulo: &str, dur: f64) -> Option<Achada> {
    let q = Quem::novo(artista, titulo, dur);
    if let Some(l) = minha(&q) { return Some(Achada { l, de: "Seu arquivo".into() }); }
    let g = guarda(artista, titulo);
    if let Some(j) = std::fs::read_to_string(&g).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()) {
        let l: Letra = j["l"].as_array().into_iter().flatten().filter_map(|x| Some((x[0].as_f64()?, x[1].as_str()?.to_string()))).collect();
        let velho = std::fs::metadata(&g).and_then(|m| m.modified()).ok().and_then(|m| m.elapsed().ok()).is_some_and(|d| d.as_secs() > 3 * 86400);
        let d = j["dur"].as_f64().unwrap_or(0.0);
        if (dur <= 0.0 || (d - dur).abs() < 3.0) && !(l.is_empty() && velho) { return Some(Achada { l, de: s(&j, "de") }); }
    }
    let c = crate::barra::Cfg::ler();
    let c = Value::Object(c.v.clone());
    let (mut todas, mut alguma) = (true, false);
    for (id, nome, _) in FONTES {
        if !ligada(&c, id) { continue; }
        match match *id { "lrclib" => lrclib(&q), "netease" => netease(&q), "kugou" => kugou(&q), _ => lrcmux(&q) } {
            Some(l) if !l.is_empty() => { let a = Achada { l, de: nome.to_string() }; gravar(&g, &a, dur); return Some(a); }
            Some(_) => alguma = true, None => todas = false,
        }
    }
    if todas && alguma && dur > 0.0 { gravar(&g, &Achada::default(), dur); } // so vale como "nao existe" se todos responderam
    alguma.then(Achada::default)
}
fn gravar(g: &std::path::Path, a: &Achada, dur: f64) {
    if let Some(p) = g.parent() { let _ = std::fs::create_dir_all(p); let mut l: Vec<_> = std::fs::read_dir(p).into_iter().flatten().flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect(); if l.len() > 600 { l.sort(); for x in &l[..100] { let _ = std::fs::remove_file(&x.1); } } }
    let _ = std::fs::write(g, json!({"de": a.de, "dur": dur, "l": a.l.iter().map(|x| json!([x.0, x.1])).collect::<Vec<_>>()}).to_string());
}
#[cfg(feature = "teste")]
pub fn prova(t: &str) { for l in std::fs::read_to_string(t).unwrap_or_default().lines() { let p: Vec<&str> = l.split('|').collect(); if p.len() < 3 { continue; } let q = Quem::novo(p[0], p[1], p[2].parse().unwrap_or(0.0)); for (n, r) in [("lrclib", lrclib(&q)), ("netease", netease(&q)), ("kugou", kugou(&q)), ("lrcmux", lrcmux(&q))] { println!("{} | {} | {n}: {}", p[0], p[1], match r { None => "nao respondeu".into(), Some(v) if v.is_empty() => "nao tem".into(), Some(v) => format!("{} versos, 1o em {:.1}s", v.len(), v[0].0) }); } } }
