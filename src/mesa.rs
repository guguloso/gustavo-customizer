//! Icones no estilo do macOS na area de trabalho: atalhos, jogos da Steam, pastas e a Lixeira. O original de tudo fica guardado e volta ao desligar.
use crate::ajustes::dados;
use crate::{casca::Casca, reg, ui::Ui, win::{self, Foto}};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::{atomic::{AtomicU32, Ordering::Relaxed}, Mutex};
use std::path::{Path, PathBuf};
use windows::core::{Interface, GUID, HSTRING};
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;

const LIXO: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\CLSID\{645FF040-5081-101B-9F08-00AA002F954E}\DefaultIcon";
const PASTAS: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Shell Icons";
fn guarda() -> PathBuf { dados().join("icones_mesa_originais.json") }
fn guarda_sis() -> PathBuf { dados().join("icones_sistema_originais.json") }
fn casa() -> PathBuf { dados().join("icones_mesa") }
fn ler_mapa(p: &Path) -> Map<String, Value> { std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
fn pasta(id: &GUID) -> Option<PathBuf> { unsafe { let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?; let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as *const _)); s.map(PathBuf::from) } }
fn e(p: &Path, x: &str) -> bool { p.extension().is_some_and(|e| e.eq_ignore_ascii_case(x)) }
fn nosso(s: &str) -> bool { s.to_lowercase().contains(r"\icones_mesa\") }

// atalhos -------------------------------------------------------------------
fn atalho(l: &str, m: STGM) -> Option<IShellLinkW> { unsafe { let s: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?; s.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(l), m).ok()?; Some(s) } }
/// Le um arquivo de texto do Windows guardando a codificacao.
fn texto(p: &str) -> Option<(String, bool)> { let b = std::fs::read(p).ok()?; if b.starts_with(&[0xff, 0xfe]) { let w: Vec<u16> = b[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect(); Some((String::from_utf16_lossy(&w), true)) } else { Some((b.iter().map(|c| *c as char).collect(), false)) } }
fn campo(t: &str, k: &str) -> Option<String> { t.lines().find_map(|l| { let (a, b) = l.split_once('=')?; a.trim().eq_ignore_ascii_case(k).then(|| b.trim().to_string()) }) }
/// "arquivo,numero" do icone atual.
fn lido(l: &str) -> Option<String> {
    if e(Path::new(l), "url") { let t = texto(l)?.0; return Some(format!("{},{}", campo(&t, "IconFile").unwrap_or_default(), campo(&t, "IconIndex").unwrap_or("0".into()))); }
    let (mut b, mut n) = ([0u16; 1024], 0);
    let s = atalho(l, STGM_READ)?;
    unsafe { s.GetIconLocation(&mut b, &mut n) }.ok()?;
    Some(format!("{},{n}", String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)])))
}
fn por(l: &str, i: &str) {
    let (a, n) = i.rsplit_once(',').unwrap_or((i, "0"));
    if e(Path::new(l), "url") {
        let Some((t, largo)) = texto(l) else { return };
        let mut o: Vec<String> = vec![];
        let mut dentro = false;
        for x in t.lines() {
            let k = x.split('=').next().unwrap_or("").trim().to_lowercase();
            if dentro && (k == "iconfile" || k == "iconindex") { continue; }
            o.push(x.trim_end_matches('\r').to_string());
            if x.trim_start().starts_with('[') { dentro = x.trim().eq_ignore_ascii_case("[InternetShortcut]"); if dentro && !a.is_empty() { o.push(format!("IconIndex={n}")); o.push(format!("IconFile={a}")); } }
        }
        let s = o.join("\r\n") + "\r\n";
        let b: Vec<u8> = if largo || s.chars().any(|c| c as u32 > 255) { [0xff, 0xfe].into_iter().chain(s.encode_utf16().flat_map(|c| c.to_le_bytes())).collect() } else { s.chars().map(|c| c as u8).collect() };
        if std::fs::read(l).ok().as_deref() != Some(&b[..]) { let _ = std::fs::write(l, b); }
    } else if let Some(s) = atalho(l, STGM_READWRITE) { unsafe { let _ = s.SetIconLocation(&HSTRING::from(a), n.trim().parse().unwrap_or(0)); if let Ok(p) = s.cast::<IPersistFile>() { let _ = p.Save(&HSTRING::from(l), true); } } }
}
/// Numa linha separada, porque o Explorador demora a responder.
/// Conta cada mudanca: uma gravacao antiga para assim que chega outra.
static GER: AtomicU32 = AtomicU32::new(0);
fn gravar(g: u32, t: Vec<(String, String)>, limpar: Option<HashSet<PathBuf>>) {
    static VEZ: Mutex<()> = Mutex::new(()); // ligar e desligar depressa: um de cada vez
    let _v = VEZ.lock();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        for (l, i) in t { if GER.load(Relaxed) != g { return; } if lido(&l).as_deref() != Some(&i) { por(&l, &i); } let w = HSTRING::from(l.as_str()); SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW, Some(w.as_ptr() as *const _), None); }
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_FLUSHNOWAIT, None, None);
        if let Some(ficam) = limpar { for x in std::fs::read_dir(casa()).into_iter().flatten().flatten().map(|x| x.path()) { if e(&x, "ico") && !ficam.contains(&x) { let _ = std::fs::remove_file(x); } } }
    }
}

// jogos da Steam que perderam o icone -------------------------------------------
fn jogo(l: &str) -> Option<u32> { if !e(Path::new(l), "url") { return None; } campo(&texto(l)?.0, "URL")?.to_lowercase().strip_prefix("steam://rungameid/")?.trim_end_matches('/').parse().ok() }
/// O nome do icone de cada jogo, lido do indice da propria Steam (appcache\appinfo.vdf).
pub fn nomes(b: &[u8], ids: &HashSet<u32>) -> HashMap<u32, String> {
    let mut o = HashMap::new();
    let u = |p: usize| b.get(p..p + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]));
    let Some(v) = u(0).filter(|v| v >> 8 == 0x075644) else { return o };
    // da versao 29 em diante os nomes dos campos ficam numa tabela no fim
    let (mut p, chave) = if v & 0xff >= 0x29 {
        let t = b.get(8..16).map_or(0, |x| i64::from_le_bytes(x.try_into().unwrap())) as usize;
        let Some(k) = b.get(t + 4..).and_then(|x| x.split(|c| *c == 0).position(|s| s == b"clienticon")) else { return o };
        (16, [&[1u8][..], &(k as u32).to_le_bytes()].concat())
    } else { (8, b"\x01clienticon\0".to_vec()) };
    while let (Some(id), Some(n)) = (u(p), u(p + 4)) {
        if id == 0 || o.len() == ids.len() { break; }
        let f = (p + 8 + n as usize).min(b.len());
        if ids.contains(&id) { if let Some(i) = b[p + 8..f].windows(chave.len()).position(|w| w == chave) { let h = b[p + 8 + i + chave.len()..f].split(|c| *c == 0).next().unwrap_or(&[]); if h.len() == 40 && h.iter().all(|c| c.is_ascii_hexdigit()) { o.insert(id, String::from_utf8_lossy(h).to_string()); } } }
        p = f;
    }
    o
}
/// Acha o icone de verdade: o que ja esta na pasta da Steam, o do jogo instalado ou o do site dela.
fn da_steam(ids: &HashSet<u32>) -> HashMap<u32, PathBuf> {
    let casas = crate::papel::steam();
    let mut o = HashMap::new();
    let n = casas.iter().find_map(|s| std::fs::read(s.join(r"appcache\appinfo.vdf")).ok()).map(|b| nomes(&b, ids)).unwrap_or_default();
    for id in ids {
        for r in [r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall", r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"] { if let Some(i) = reg::sz(reg::Raiz::M, &format!(r"{r}\Steam App {id}"), "DisplayIcon").map(PathBuf::from).filter(|i| i.exists()) { o.insert(*id, i); break; } }
        if o.contains_key(id) { continue; }
        let Some(h) = n.get(id) else { continue };
        if let Some(i) = casas.iter().map(|s| s.join(format!(r"steam\games\{h}.ico"))).find(|i| i.exists()) { o.insert(*id, i); continue; }
        let g = dados().join("icones_steam"); let i = g.join(format!("{h}.ico"));
        if !i.exists() { let _ = std::fs::create_dir_all(&g); if let Ok(r) = crate::papel::pedir("GET", &format!("https://cdn.cloudflare.steamstatic.com/steamcommunity/public/images/apps/{id}/{h}.ico"), "", &[], 2 << 20, &|_, _| ()) { if r.corpo.starts_with(&[0, 0, 1, 0]) { let _ = std::fs::write(&i, r.corpo); } } }
        if i.exists() { o.insert(*id, i); }
    }
    o
}
/// Atalhos que apontam para um icone que nao existe mais. Conserta numa linha separada e avisa a barra; cada um so e tentado uma vez.
fn consertar(velho: &Map<String, Value>, ligado: bool) -> bool {
    static JA: Mutex<Option<HashSet<String>>> = Mutex::new(None);
    let some = |i: &str| { let a = i.rsplit_once(',').map_or(i, |x| x.0); a.is_empty() || !Path::new(a).exists() };
    let (mut jogos, mut soltos) = (vec![], vec![]);
    for l in [pasta(&FOLDERID_Desktop), pasta(&FOLDERID_PublicDesktop)].into_iter().flatten().flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten()).map(|x| x.path().to_string_lossy().to_string()) {
        let Some(i) = (if e(Path::new(&l), "lnk") || e(Path::new(&l), "url") { lido(&l) } else { None }) else { continue };
        let orig = if nosso(&i) { velho.get(&l).and_then(|v| v.as_str()).unwrap_or(",0") } else { &i };
        if let Some(id) = jogo(&l) { if some(orig) { jogos.push((l, id)); } } else if nosso(&i) && some(&i) || nosso(&i) && !ligado && !velho.contains_key(&l) { soltos.push((l, ",0".to_string())); }
    }
    { let mut j = JA.lock().unwrap(); let j = j.get_or_insert_default(); jogos.retain(|x| j.insert(x.0.clone())); soltos.retain(|x| j.insert(x.0.clone())); }
    if jogos.is_empty() && soltos.is_empty() { return false; }
    let g = GER.load(Relaxed);
    std::thread::spawn(move || {
        let m = da_steam(&jogos.iter().map(|x| x.1).collect());
        crate::casca::log(&format!("icones: {} de {} jogos e {} atalhos consertados", jogos.iter().filter(|x| m.contains_key(&x.1)).count(), jogos.len(), soltos.len()));
        let mut t = soltos;
        for (l, id) in jogos { if let Some(i) = m.get(&id) { t.push((l, format!("{},0", i.display()))); } else if lido(&l).is_some_and(|i| nosso(&i) && some(&i)) { t.push((l, ",0".into())); } }
        gravar(g, t, None);
        crate::casca::avisar(crate::casca::Ev::Icones);
    });
    true
}

// arquivo .ico -----------------------------------------------------------------
/// Reduz pela media, com a transparencia certa. Entra e sai BGRA ja multiplicado.
fn menor(p: &[u8], a: usize, b: usize) -> Vec<u8> {
    let mut o = vec![0u8; b * b * 4];
    let k = a as f32 / b as f32;
    for y in 0..b { for x in 0..b {
        let (mut s, mut t) = ([0f32; 4], 0f32);
        let (y0, y1, x0, x1) = (y as f32 * k, (y + 1) as f32 * k, x as f32 * k, (x + 1) as f32 * k);
        for j in y0 as usize..(y1.ceil() as usize).min(a) { for i in x0 as usize..(x1.ceil() as usize).min(a) {
            let w = ((j + 1) as f32).min(y1) - (j as f32).max(y0); let w = w * (((i + 1) as f32).min(x1) - (i as f32).max(x0));
            for c in 0..4 { s[c] += p[(j * a + i) * 4 + c] as f32 * w; } t += w;
        } }
        for c in 0..4 { o[(y * b + x) * 4 + c] = (s[c] / t.max(0.0001)).round() as u8; }
    } }
    o
}
fn ico(u: &Ui, px: &[u8]) -> Option<Vec<u8>> {
    if px.len() != 256 * 256 * 4 || !px.chunks_exact(4).any(|p| p[3] > 200) { return None; } // vazio viraria um quadrado preto
    let mut im = vec![];
    for t in [16u32, 20, 24, 32, 40, 48, 64, 96, 128, 256] {
        let q = if t == 256 { px.to_vec() } else { menor(px, 256, t as usize) };
        im.push((t, if t >= 128 { u.png(&q, t, t)? } else {
            let mut b: Vec<u8> = vec![]; // pequenos em BMP, que todo lugar do Windows entende
            for v in [40u32, t, t * 2] { b.extend(v.to_le_bytes()); } b.extend(1u16.to_le_bytes()); b.extend(32u16.to_le_bytes()); b.extend([0; 24]);
            for y in (0..t as usize).rev() { for p in q[y * t as usize * 4..][..t as usize * 4].chunks_exact(4) { let a = p[3] as u32; let d = |v: u8| if a == 0 { 0 } else { (v as u32 * 255 / a).min(255) as u8 }; b.extend([d(p[0]), d(p[1]), d(p[2]), p[3]]); } }
            let l = (t.div_ceil(32) * 4) as usize; // mascara antiga: 1 onde e transparente, para quem ignora a transparencia nova nao pintar preto
            for y in (0..t as usize).rev() { let mut m = vec![0u8; l]; for x in 0..t as usize { if q[(y * t as usize + x) * 4 + 3] < 8 { m[x / 8] |= 0x80 >> (x % 8); } } b.extend(m); }
            b
        }));
    }
    let mut o = vec![0, 0, 1, 0, im.len() as u8, 0];
    let mut p = 6 + 16 * im.len() as u32;
    for (t, b) in &im { o.extend([*t as u8, *t as u8, 0, 0, 1, 0, 32, 0]); o.extend((b.len() as u32).to_le_bytes()); o.extend(p.to_le_bytes()); p += b.len() as u32; }
    for (_, b) in im { o.extend(b); }
    Some(o)
}
fn guardar(u: &Ui, nome: &str, px: Option<Vec<u8>>) -> Option<PathBuf> { let i = casa().join(format!("{nome}.ico")); if !i.exists() { std::fs::write(&i, ico(u, &px?)?).ok()?; } Some(i) }

/// O desenho verdadeiro do atalho: o icone escolhido nele, o do programa ou o que o Explorador mostra.
fn verdadeiro(l: &str, orig: &str, alvo: &str, trocado: bool) -> Option<Foto> {
    let (a, n) = orig.rsplit_once(',').unwrap_or((orig, "0"));
    if !a.is_empty() && !nosso(a) { if let Some(f) = win::icone_de(a, n.trim().parse().unwrap_or(0), 256) { return Some(f); } }
    if alvo.to_lowercase().ends_with(".exe") { if let Some(f) = win::icone(alvo, 256) { return Some(f); } }
    if !alvo.is_empty() { if let Some(f) = win::desenho_de(alvo) { return Some(f); } }
    if trocado { None } else { win::desenho_de(l) }
}
/// Refaz os icones numa linha separada: eram eles que seguravam a barra quando a cor mudava.
pub fn aplicar(c: &mut Casca) {
    let g = GER.fetch_add(1, Relaxed) + 1;
    let mut cfg = crate::barra::Cfg { v: c.cfg.v.clone(), em: c.cfg.em.clone() };
    if !cfg.b("tema_segue_mesa", true) { cfg.v.insert("tema_segue".into(), json!("nada")); }
    std::thread::spawn(move || {
        static FILA: Mutex<()> = Mutex::new(());
        let _f = FILA.lock();
        if GER.load(Relaxed) != g { return; } // ja chegou outra troca
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        if let Ok(ui) = Ui::novo() { refazer(&mut Alvo { cfg, ui, tiles: Default::default() }, g); }
    });
}
struct Alvo { cfg: crate::barra::Cfg, ui: Ui, tiles: crate::tiles::Tiles }
fn refazer(c: &mut Alvo, g: u32) {
    let mut velho = ler_mapa(&guarda());
    if !c.cfg.b("icones_mesa", false) {
        sistema(None);
        // o guardado so some depois que todos voltaram: se o programa fechar no meio, da para continuar
        if consertar(&velho, false) { return; }
        if !velho.is_empty() { std::thread::spawn(move || { gravar(g, originais(velho), Some(HashSet::new())); if GER.load(Relaxed) == g { let _ = std::fs::remove_file(guarda()); } }); }
        return;
    }
    if consertar(&velho, true) { return; }
    let _ = std::fs::create_dir_all(casa());
    let mut presos = vec![];
    let est = format!("{}|{}", crate::tiles::em_uso(&c.cfg), crate::pacotes::marca(&c.cfg));
    let mut t = vec![];
    let px = if casa().join("pasta1.ico").exists() { None } else { c.tiles.pasta(&mut c.ui) };
    let azul = guardar(&c.ui, "pasta1", px);
    for d in [pasta(&FOLDERID_Desktop), pasta(&FOLDERID_PublicDesktop)].into_iter().flatten() {
        for l in std::fs::read_dir(d).into_iter().flatten().flatten().map(|x| x.path()).filter(|p| e(p, "lnk") || e(p, "url")) {
            let s = l.to_string_lossy().to_string();
            if GER.load(Relaxed) != g { return; }
            let Some(agora) = lido(&s) else { continue };
            let ja = nosso(&agora);
            if !velho.contains_key(&s) || !nosso(&agora) { velho.insert(s.clone(), json!(if nosso(&agora) { ",0".to_string() } else { agora.clone() })); } // reinstalou ou mudou por fora: vale o novo
            let orig = velho[&s].as_str().unwrap_or(",0").to_string();
            let alvo = if e(&l, "lnk") { win::alvo(&l).unwrap_or_default() } else { String::new() };
            let nome = l.file_stem().unwrap_or_default().to_string_lossy().to_string();
            let i = if Path::new(&alvo).is_dir() && (orig.starts_with(',') || orig.to_lowercase().contains("shell32") || orig.to_lowercase().contains("imageres")) { azul.clone() } else {
                let troca = c.cfg.v.get("icones").and_then(|v| v.get(s.to_lowercase())).cloned().unwrap_or(Value::Null);
                let hora = |p: &str| std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
                let k = format!("{:016x}", crate::ui::id(&format!("m4|{est}|{nome}|{alvo}|{orig}|{troca}|{}|{}", hora(&alvo), hora(orig.rsplit_once(',').map_or("", |x| x.0)))));
                if casa().join(format!("{k}.ico")).exists() { guardar(&c.ui, &k, None) } else { let f = verdadeiro(&s, &orig, &alvo, ja); let p = if f.is_none() && ja { None } else { c.tiles.grande(&mut c.ui, &c.cfg, &alvo, &nome, &s, f) }; guardar(&c.ui, &k, p) }
            };
            if i.is_none() && ja { presos.push(PathBuf::from(agora.rsplit_once(',').map_or("", |x| x.0))); } // sem desenho novo: o que esta em uso fica
            if let Some(i) = i { t.push((s, format!("{},0", i.display()))); }
        }
    }
    let _ = std::fs::write(guarda(), Value::Object(velho).to_string()); // antes de mexer em qualquer atalho
    let (v, ch) = (c.tiles.cesto(&mut c.ui, false), c.tiles.cesto(&mut c.ui, true));
    let (v, ch) = (guardar(&c.ui, "lixeira1", v), guardar(&c.ui, "lixeira1-cheia", ch));
    let ficam: HashSet<PathBuf> = t.iter().map(|x| PathBuf::from(x.1.trim_end_matches(",0"))).chain(presos).chain([&azul, &v, &ch].into_iter().flatten().cloned()).collect();
    if let (Some(v), Some(ch), Some(p)) = (v, ch, azul) { sistema(Some((v, ch, p))); }
    std::thread::spawn(move || gravar(g, t, Some(ficam)));
}
/// Lixeira e pastas do Windows. As pastas valem para o PC todo e pedem administrador; sem ele, ficam como estao.
fn sistema(n: Option<(PathBuf, PathBuf, PathBuf)>) {
    use reg::Raiz::*;
    let mut g = ler_mapa(&guarda_sis());
    match n {
        Some((v, c, p)) => {
            let i = |p: &Path| format!("{},0", p.display());
            for (r, k, n, x) in [(U, LIXO, "", i(&v)), (U, LIXO, "empty", i(&v)), (U, LIXO, "full", i(&c)), (M, PASTAS, "3", i(&p)), (M, PASTAS, "4", i(&p))] {
                let ch = format!("{}|{k}|{n}", if r == U { "U" } else { "M" });
                let a = reg::sz(r, k, n);
                if a.as_deref() == Some(&x) { continue; }
                if !g.contains_key(&ch) { g.insert(ch.clone(), json!(a.filter(|a| !nosso(a)))); let _ = std::fs::write(guarda_sis(), Value::Object(g.clone()).to_string()); }
                if reg::por(r, k, n, Some(&reg::Val::Sz(x))).is_err() { g.remove(&ch); let _ = std::fs::write(guarda_sis(), Value::Object(g.clone()).to_string()); }
            }
        }
        None => {
            if g.is_empty() { return; }
            for (ch, a) in g { let v: Vec<&str> = ch.splitn(3, '|').collect(); if v.len() == 3 { let _ = reg::por(if v[0] == "U" { U } else { M }, v[1], v[2], a.as_str().map(|s| if s.contains('%') { reg::Val::Ex(s.into()) } else { reg::Val::Sz(s.into()) }).as_ref()); } }
            let _ = std::fs::remove_file(guarda_sis());
        }
    }
}
fn originais(v: Map<String, Value>) -> Vec<(String, String)> { v.into_iter().filter(|(l, _)| Path::new(l).exists()).map(|(l, i)| (l, i.as_str().unwrap_or(",0").to_string())).collect() }
/// Usado ao desinstalar.
pub fn devolver() { sistema(None); let v = ler_mapa(&guarda()); if !v.is_empty() { gravar(GER.load(Relaxed), originais(v), None); let _ = std::fs::remove_file(guarda()); } }

/// Icones da area de trabalho que ficaram atras da barra do topo descem para dentro da area livre. Numa linha separada: o Explorador pode demorar.
pub fn descer() { std::thread::spawn(|| unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); match descer2() { Ok(0) => {} Ok(n) => crate::casca::log(&format!("{n} ícones da área de trabalho estavam atrás da barra: desci")), Err(e) => crate::casca::log(&format!("ícones atrás da barra: {}", e.message())) } }); }
unsafe fn descer2() -> windows::core::Result<u32> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_YVIRTUALSCREEN};
    let topo = win::area_util().top - GetSystemMetrics(SM_YVIRTUALSCREEN); // o Explorador conta a partir do canto de todos os monitores juntos
    if topo <= 0 { return Ok(0); }
    let ws: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
    let mut h = 0i32;
    let v = windows::Win32::System::Variant::VARIANT::default();
    let d = ws.FindWindowSW(&v, &v, SWC_DESKTOP, &mut h, SWFO_NEEDDISPATCH)?;
    let b: IShellBrowser = d.cast::<IServiceProvider>()?.QueryService(&windows::core::GUID::from_u128(0x4c96be40_915c_11cf_99d3_00aa004ae837))?;
    let f: IFolderView = b.QueryActiveShellView()?.cast()?;
    let mut l: Vec<(*mut windows::Win32::UI::Shell::Common::ITEMIDLIST, POINT)> = vec![];
    for i in 0..f.ItemCount(SVGIO_ALLVIEW)?.min(400) { let p = f.Item(i)?; if let Ok(q) = f.GetItemPosition(p) { l.push((p, q)); } else { CoTaskMemFree(Some(p as *const _)); } }
    let menor = l.iter().map(|x| x.1.y).min().unwrap_or(topo);
    let mut n = 0;
    if menor < topo { // a coluna inteira desce junto, para dois icones nao ficarem no mesmo lugar
        let mut e = POINT::default(); let _ = f.GetSpacing(&mut e);
        let passo = topo - menor + 2;
        let fundo = win::area_util().bottom - GetSystemMetrics(SM_YVIRTUALSCREEN) - e.y;
        let cols: HashSet<i32> = l.iter().filter(|x| x.1.y < topo).map(|x| x.1.x / e.x.max(40)).collect();
        for (p, q) in l.iter().filter(|x| cols.contains(&(x.1.x / e.x.max(40)))) { if q.y >= topo && q.y + passo > fundo { continue; } let z = POINT { x: q.x, y: q.y + passo }; if f.SelectAndPositionItems(1, &(*p as *const _), Some(&z), SVSI_POSITIONITEM.0 as u32).is_ok() { n += 1; } }
    }
    for (p, _) in l { CoTaskMemFree(Some(p as *const _)); }
    Ok(n)
}
