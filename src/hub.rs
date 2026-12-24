//! Descobrir: procura papeis de parede em varios sites, mostra as previas e baixa o escolhido.
use crate::papel::{self, pedir, Pedido, Tipo};
use crate::ajustes::dados;
use serde_json::{json, Value};
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Item { pub nome: String, pub mini: String, pub arq: String, pub site: String, pub tipo: Tipo, pub info: String, pub fonte: Fonte, pub id: String }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fonte { Tudo, Wallhaven, Oficina, Motion, Nasa, Bing, Wikimedia, Pexels, Pixabay }
use Fonte::*;
pub const FONTES: &[(Fonte, &str)] = &[(Tudo, "Tudo"), (Oficina, "Oficina da Steam"), (Wallhaven, "Wallhaven"), (Motion, "Motion Backgrounds"), (Pexels, "Pexels"), (Pixabay, "Pixabay"), (Nasa, "NASA"), (Wikimedia, "Wikimedia"), (Bing, "Bing do dia")];
pub fn nome(f: Fonte) -> &'static str { FONTES.iter().find(|x| x.0 == f).map_or("", |x| x.1) }
/// Filtro de tipo faz sentido nesta fonte?
pub fn tem_tipo(f: Fonte) -> bool { matches!(f, Tudo | Oficina | Pexels | Pixabay | Nasa) }
pub fn tem_ordem(f: Fonte) -> bool { matches!(f, Tudo | Wallhaven | Oficina) }

fn chaves() -> Value { std::fs::read_to_string(dados().join("chaves.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({})) }
pub fn chave(f: Fonte) -> String { chaves()[nome(f)].as_str().unwrap_or("").to_string() }
pub fn por_chave(f: Fonte, k: &str) { let mut c = chaves(); c[nome(f)] = json!(k.trim()); let _ = std::fs::write(dados().join("chaves.json"), c.to_string()); }
pub fn precisa_chave(f: Fonte) -> bool { matches!(f, Pexels | Pixabay) }
pub fn site_da_chave(f: Fonte) -> &'static str { if f == Pexels { "https://www.pexels.com/api/" } else { "https://pixabay.com/api/docs/" } }

pub fn url(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
fn t(v: &Value) -> String { v.as_str().map(|s| s.to_string()).unwrap_or_else(|| if v.is_number() { v.to_string() } else { String::new() }) }
fn limpo(s: &str) -> String { let mut o = String::new(); let mut d = false; for c in s.chars() { match c { '<' => d = true, '>' => d = false, c if !d => o.push(c), _ => {} } } o.replace("&amp;", "&").replace("&#39;", "'").replace("&#x27;", "'").replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").split_whitespace().collect::<Vec<_>>().join(" ") }
fn ler(u: &str, cab: &str) -> Result<Vec<u8>, String> { Ok(pedir("GET", u, cab, &[], 12 << 20, &|_, _| ())?.corpo) }
fn js(u: &str, cab: &str) -> Result<Value, String> { serde_json::from_slice(&ler(u, cab)?).map_err(|_| "o site respondeu algo estranho".to_string()) }

/// `tipo`: 0 tudo, 1 animado, 2 foto. `ordem`: 0 em alta, 1 novos, 2 mais vistos, 3 sorteio.
pub fn buscar(f: Fonte, termo: &str, ordem: usize, tipo: usize, pag: u32) -> Result<(Vec<Item>, bool), String> {
    let q = url(termo.trim());
    match f {
        Tudo => {
            let mut fs: Vec<Fonte> = vec![];
            if tipo != 2 { if crate::papel::motor_deles().is_some() || !crate::oficina::usuario().is_empty() { fs.push(Oficina); } fs.push(Motion); }
            if tipo != 1 { fs.push(Wallhaven); }
            for k in [Pexels, Pixabay] { if !chave(k).is_empty() { fs.push(k); } }
            let l: Vec<_> = fs.into_iter().map(|f| { let te = termo.to_string(); std::thread::spawn(move || buscar(f, &te, ordem, tipo, pag)) }).collect();
            let l: Vec<Result<(Vec<Item>, bool), String>> = l.into_iter().map(|h| h.join().unwrap_or(Err("falhou".into()))).collect();
            if l.iter().all(|r| r.is_err()) { return Err(l.into_iter().find_map(|r| r.err()).unwrap_or_default()); }
            let mais = l.iter().any(|r| r.as_ref().is_ok_and(|r| r.1));
            let mut v: Vec<std::vec::IntoIter<Item>> = l.into_iter().filter_map(|r| r.ok()).map(|r| r.0.into_iter()).collect();
            let mut o = vec![];
            loop { let n = o.len(); for i in &mut v { o.extend(i.next()); } if o.len() == n { break; } }
            Ok((o, mais))
        }
        Wallhaven => {
            let o = ["toplist&topRange=1M", "date_added", "views", "random"][ordem.min(3)];
            let o = if !q.is_empty() && ordem == 0 { "favorites" } else { o };
            let j = js(&format!("https://wallhaven.cc/api/v1/search?q={q}&categories=111&purity=100&sorting={o}&atleast=1920x1080&ratios=landscape&page={pag}"), "")?;
            let v = j["data"].as_array().cloned().unwrap_or_default().iter().map(|x| Item { nome: format!("Wallhaven {}", t(&x["id"])), mini: t(&x["thumbs"]["large"]), arq: t(&x["path"]), site: t(&x["url"]), tipo: Tipo::Imagem, info: t(&x["resolution"]).replace('x', " x "), fonte: f, id: t(&x["id"]) }).collect();
            Ok((v, j["meta"]["current_page"].as_i64() < j["meta"]["last_page"].as_i64()))
        }
        Oficina => {
            let o = if q.is_empty() { ["trend", "mostrecent", "totaluniquesubscribers", "trend"][ordem.min(3)] } else { ["textsearch", "mostrecent", "totaluniquesubscribers", "textsearch"][ordem.min(3)] };
            let h = String::from_utf8_lossy(&ler(&format!("https://steamcommunity.com/workshop/browse/?appid=431960&searchtext={q}&browsesort={o}&section=readytouseitems&days=30&requiredtags%5B%5D=Wallpaper&requiredtags%5B%5D=Everyone&p={pag}"), "")?).to_string();
            let ids = ids_da_oficina(&h);
            if ids.is_empty() { return if pag == 1 && q.is_empty() { Err("a Steam mudou a página da oficina".into()) } else { Ok((vec![], false)) }; }
            let mut c = format!("itemcount={}", ids.len());
            for (k, i) in ids.iter().enumerate() { c += &format!("&publishedfileids%5B{k}%5D={i}"); }
            let r = pedir("POST", "https://api.steampowered.com/ISteamRemoteStorage/GetPublishedFileDetails/v1/", "Content-Type: application/x-www-form-urlencoded", c.as_bytes(), 8 << 20, &|_, _| ())?;
            let j: Value = serde_json::from_slice(&r.corpo).map_err(|_| "a Steam respondeu algo estranho".to_string())?;
            Ok((da_oficina(&j), ids.len() >= 20))
        }
        Motion => {
            let u = if q.is_empty() { if pag == 1 { "https://motionbgs.com/".to_string() } else { format!("https://motionbgs.com/{pag}/") } } else if pag == 1 { format!("https://motionbgs.com/search?q={q}") } else { format!("https://motionbgs.com/tag:{}/{pag}/", termo.trim().to_lowercase().replace(' ', "-")) };
            let v = match ler(&u, "") { Ok(h) => da_motion(&String::from_utf8_lossy(&h)), Err(e) if pag == 1 => return Err(e), Err(_) => vec![] };
            let m = v.len() >= 20;
            Ok((v, m))
        }
        Nasa => {
            let q = if q.is_empty() { "nebula".to_string() } else { q };
            let m = ["image,video", "video", "image"][tipo.min(2)];
            let j = js(&format!("https://images-api.nasa.gov/search?q={q}&media_type={m}&page={pag}&page_size=24"), "")?;
            let v: Vec<Item> = j["collection"]["items"].as_array().cloned().unwrap_or_default().iter().filter_map(|x| {
                let d = &x["data"][0];
                let mini = x["links"].as_array()?.iter().find(|l| l["render"] == "image" || t(&l["href"]).ends_with(".jpg"))?["href"].as_str()?.replacen("http://", "https://", 1).replace(' ', "%20");
                let i = t(&d["nasa_id"]);
                Some(Item { nome: t(&d["title"]), mini, arq: format!("https://images-api.nasa.gov/asset/{}", url(&i)), site: format!("https://images.nasa.gov/details/{}", url(&i)), tipo: if d["media_type"] == "video" { Tipo::Video } else { Tipo::Imagem }, info: "NASA".into(), fonte: f, id: i })
            }).collect();
            let mais = j["collection"]["links"].as_array().is_some_and(|l| l.iter().any(|l| l["rel"] == "next"));
            Ok((v, mais))
        }
        Bing => {
            let mut v = vec![];
            for i in [0, 8] {
                let Ok(j) = js(&format!("https://www.bing.com/HPImageArchive.aspx?format=js&idx={i}&n=8&mkt=pt-BR"), "") else { if i == 0 { return Err("o Bing não respondeu".into()); } continue };
                for x in j["images"].as_array().into_iter().flatten() { let b = t(&x["urlbase"]); if b.is_empty() || v.iter().any(|y: &Item| y.id == b) { continue; } v.push(Item { nome: t(&x["title"]), mini: format!("https://www.bing.com{b}_640x360.jpg"), arq: format!("https://www.bing.com{b}_UHD.jpg"), site: t(&x["copyrightlink"]), tipo: Tipo::Imagem, info: t(&x["copyright"]), fonte: f, id: b }); }
            }
            let te = termo.trim().to_lowercase();
            if !te.is_empty() { v.retain(|x| format!("{} {}", x.nome, x.info).to_lowercase().contains(&te)); }
            Ok((v, false))
        }
        Wikimedia => {
            let s = url(&format!("{} filemime:jpeg filew:>2559 incategory:\"Featured pictures on Wikimedia Commons\"", if termo.trim().is_empty() { "landscape" } else { termo.trim() }));
            let j = js(&format!("https://commons.wikimedia.org/w/api.php?action=query&format=json&generator=search&gsrnamespace=6&gsrlimit=30&gsroffset={}&gsrsearch={s}&prop=imageinfo&iiprop=url%7Csize%7Cextmetadata&iiurlwidth=640&iiextmetadatafilter=Artist%7CLicenseShortName", (pag - 1) * 30), "")?;
            let v = j["query"]["pages"].as_object().map(|o| o.values().filter_map(|p| {
                let i = &p["imageinfo"][0];
                let (w, h) = (i["width"].as_i64()?, i["height"].as_i64()?);
                if w * 10 < h * 12 { return None; } // so deitadas
                let n = t(&p["title"]);
                let n = n.trim_start_matches("File:").rsplit_once('.').map_or(n.clone(), |x| x.0.to_string());
                Some(Item { nome: n, mini: t(&i["thumburl"]), arq: t(&i["url"]), site: t(&i["descriptionurl"]), tipo: Tipo::Imagem, info: format!("{w} x {h}, {} ({})", limpo(&t(&i["extmetadata"]["Artist"]["value"])), t(&i["extmetadata"]["LicenseShortName"]["value"])), fonte: f, id: t(&p["pageid"]) })
            }).collect()).unwrap_or_default();
            Ok((v, !j["continue"].is_null()))
        }
        Pexels => {
            let k = chave(f);
            if k.is_empty() { return Err("falta a chave".into()); }
            let c = format!("Authorization: {k}");
            let mut v = vec![];
            let mut mais = false;
            if tipo != 2 {
                let j = js(&if q.is_empty() { format!("https://api.pexels.com/videos/popular?min_width=1920&per_page=24&page={pag}") } else { format!("https://api.pexels.com/videos/search?query={q}&orientation=landscape&per_page=24&page={pag}") }, &c)?;
                mais |= j["next_page"].is_string();
                for x in j["videos"].as_array().into_iter().flatten() {
                    let Some(a) = x["video_files"].as_array().and_then(|l| l.iter().filter(|a| a["file_type"] == "video/mp4" && a["width"].as_i64().unwrap_or(0) <= 2600).max_by_key(|a| a["width"].as_i64().unwrap_or(0))) else { continue };
                    if x["width"].as_i64() < x["height"].as_i64() { continue; }
                    v.push(Item { nome: t(&x["url"]).trim_end_matches('/').rsplit('/').next().unwrap_or("Pexels").trim_end_matches(|c: char| c.is_ascii_digit()).replace('-', " ").trim().into(), mini: t(&x["image"]), arq: t(&a["link"]), site: t(&x["url"]), tipo: Tipo::Video, info: format!("{} x {}, por {}", a["width"], a["height"], t(&x["user"]["name"])), fonte: f, id: x["id"].to_string() });
                }
            }
            if tipo != 1 {
                let j = js(&if q.is_empty() { format!("https://api.pexels.com/v1/curated?per_page=24&page={pag}") } else { format!("https://api.pexels.com/v1/search?query={q}&orientation=landscape&per_page=24&page={pag}") }, &c)?;
                mais |= j["next_page"].is_string();
                for x in j["photos"].as_array().into_iter().flatten() { if x["width"].as_i64() < x["height"].as_i64() { continue; } v.push(Item { nome: t(&x["alt"]), mini: t(&x["src"]["large"]), arq: t(&x["src"]["original"]), site: t(&x["url"]), tipo: Tipo::Imagem, info: format!("{} x {}, por {}", x["width"], x["height"], t(&x["photographer"])), fonte: f, id: x["id"].to_string() }); }
            }
            Ok((v, mais))
        }
        Pixabay => {
            let k = url(&chave(f));
            if k.is_empty() { return Err("falta a chave".into()); }
            let mut v = vec![];
            let mut mais = false;
            if tipo != 2 {
                let j = js(&format!("https://pixabay.com/api/videos/?key={k}&q={q}&safesearch=true&per_page=24&page={pag}"), "")?;
                mais |= j["totalHits"].as_i64().unwrap_or(0) > pag as i64 * 24;
                for x in j["hits"].as_array().into_iter().flatten() { let g = &x["videos"]; let a = if t(&g["large"]["url"]).is_empty() { &g["medium"] } else { &g["large"] }; v.push(Item { nome: t(&x["tags"]), mini: t(&g["medium"]["thumbnail"]), arq: t(&a["url"]), site: t(&x["pageURL"]), tipo: Tipo::Video, info: format!("{} x {}, por {}", a["width"], a["height"], t(&x["user"])), fonte: f, id: x["id"].to_string() }); }
            }
            if tipo != 1 {
                let j = js(&format!("https://pixabay.com/api/?key={k}&q={q}&image_type=photo&orientation=horizontal&min_width=1920&safesearch=true&per_page=24&page={pag}"), "")?;
                mais |= j["totalHits"].as_i64().unwrap_or(0) > pag as i64 * 24;
                for x in j["hits"].as_array().into_iter().flatten() { v.push(Item { nome: t(&x["tags"]), mini: t(&x["webformatURL"]), arq: t(&x["largeImageURL"]), site: t(&x["pageURL"]), tipo: Tipo::Imagem, info: format!("{} x {}, por {}", x["imageWidth"], x["imageHeight"], t(&x["user"])), fonte: f, id: x["id"].to_string() }); }
            }
            Ok((v, mais))
        }
    }
}
fn ids_da_oficina(h: &str) -> Vec<String> {
    let mut v: Vec<String> = vec![];
    for m in ["filedetails/?id=", "data-publishedfileid=\"", "publishedfileid\\\":\\\"", "publishedfileid\":\""] {
        for p in h.split(m).skip(1) { let i: String = p.chars().take_while(|c| c.is_ascii_digit()).collect(); if i.len() > 6 && !v.contains(&i) { v.push(i); } }
        if v.len() >= 8 { break; }
    }
    v.truncate(30);
    v
}
fn da_oficina(j: &Value) -> Vec<Item> {
    j["response"]["publishedfiledetails"].as_array().into_iter().flatten().filter(|x| x["result"] == 1 && x["preview_url"].is_string()).map(|x| {
        let tg: Vec<String> = x["tags"].as_array().into_iter().flatten().map(|y| t(&y["tag"])).collect();
        let (tipo, n) = if tg.iter().any(|y| y == "Scene") { (Tipo::Cena, "Cena") } else if tg.iter().any(|y| y == "Web") { (Tipo::Pagina, "Página") } else { (Tipo::Video, "Vídeo") };
        let i = t(&x["publishedfileid"]);
        let p = t(&x["preview_url"]);
        let res = tg.iter().find(|y| y.contains(" x ") || y.contains("3840") || y.contains("1920")).cloned().unwrap_or_default();
        let ins = x["lifetime_subscriptions"].as_i64().or(x["subscriptions"].as_i64()).unwrap_or(0);
        let ins = if ins >= 1000 { format!("{} mil inscritos", ins / 1000) } else { format!("{ins} inscritos") };
        Item { nome: t(&x["title"]), mini: if p.contains('?') { p } else { format!("{p}?imw=512&imh=288&ima=fit&impolicy=Letterbox") }, arq: String::new(), site: format!("https://steamcommunity.com/sharedfiles/filedetails/?id={i}"), tipo, info: [n.to_string(), res, ins].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", "), fonte: Oficina, id: i }
    }).collect()
}
fn da_motion(h: &str) -> Vec<Item> {
    let mut v: Vec<Item> = vec![];
    for b in h.split("<a ").skip(1) {
        let b = b.split("</a>").next().unwrap_or("");
        let tag = b.split('>').next().unwrap_or("");
        let Some(u) = papel::attr(tag, "href") else { continue };
        let s = u.trim_start_matches("https://motionbgs.com").trim_matches('/');
        if s.is_empty() || s.contains(['/', ':', '#', '.', '?']) { continue; }
        let Some(k) = b.find("/media/") else { continue };
        let i: String = b[k + 7..].chars().take_while(|c| c.is_ascii_digit()).collect();
        if i.is_empty() || v.iter().any(|x| x.id == i) { continue; }
        // a miniatura: pega do comeco do endereco ate o fim
        let a = b[..k].rfind(['"', '\'', ' ', '=', ',']).map_or(0, |x| x + 1);
        let e = b[a..].find(['"', '\'', ' ', '>', ',']).map_or(b.len(), |x| x + a);
        let m = &b[a..e];
        let n = papel::attr(tag, "title").or_else(|| b.split("<img").nth(1).and_then(|x| papel::attr(x, "alt"))).unwrap_or_else(|| s.replace('-', " "));
        let n = limpo(&n);
        let n = n.trim_end_matches(" live wallpaper").trim_end_matches(" Live Wallpaper").to_string();
        let mut c = n.chars();
        let n = c.next().map_or(String::new(), |x| x.to_uppercase().collect::<String>() + c.as_str());
        let k4 = b.contains("4K");
        v.push(Item { nome: n, mini: if m.starts_with("http") { m.into() } else { format!("https://motionbgs.com{m}") }, arq: format!("https://motionbgs.com/dl/{}/{i}", if k4 && tela_grande() { "4k" } else { "hd" }), site: format!("https://motionbgs.com/{s}"), tipo: Tipo::Video, info: if k4 { "Vídeo 4K" } else { "Vídeo HD" }.into(), fonte: Motion, id: i });
    }
    v
}
fn tela_grande() -> bool { unsafe { windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(windows::Win32::UI::WindowsAndMessaging::SM_CXSCREEN) > 1920 } }

/// Baixa o item. Os da oficina passam pela propria Steam.
pub fn baixar(i: &Item, andou: &dyn Fn(usize, usize)) -> Result<Pedido, String> {
    if i.fonte == Oficina { return papel::do_link(&i.site, andou); }
    let mut u = i.arq.clone();
    if i.fonte == Nasa {
        let j = js(&u, "")?;
        let l: Vec<String> = j["collection"]["items"].as_array().into_iter().flatten().map(|x| t(&x["href"])).collect();
        let o: &[&str] = if i.tipo == Tipo::Video { &["~large.mp4", "~orig.mp4", "~medium.mp4", ".mp4"] } else { &["~orig.jpg", "~large.jpg", "~orig.png", ".jpg", ".png"] };
        u = o.iter().find_map(|f| l.iter().find(|x| x.to_lowercase().ends_with(f))).ok_or("a NASA não tem esse em um formato que sirva")?.replacen("http://", "https://", 1).replace(' ', "%20");
    }
    papel::salvar(&u, &i.nome, andou)
}
pub fn mini(i: &Item) -> PathBuf { dados().join("miniaturas").join(format!("{:016x}", crate::ui::id(&i.mini))) }
/// Baixa as miniaturas que faltam, quatro por vez.
pub fn minis(l: &[Item], pronta: impl Fn() + Clone + Send + 'static) {
    let d = dados().join("miniaturas");
    let _ = std::fs::create_dir_all(&d);
    let f = std::sync::Arc::new(std::sync::Mutex::new(l.iter().filter(|i| !i.mini.is_empty() && !mini(i).exists()).map(|i| (i.mini.clone(), mini(i))).collect::<std::collections::VecDeque<_>>()));
    for _ in 0..4 { let (f, p) = (f.clone(), pronta.clone()); std::thread::spawn(move || loop {
        let x = f.lock().unwrap().pop_front();
        let Some((u, a)) = x else { break };
        if let Ok(r) = pedir("GET", &u, "", &[], 6 << 20, &|_, _| ()) { let t = a.with_extension("baixando"); if std::fs::write(&t, r.corpo).is_ok() { let _ = std::fs::rename(t, a); } }
        p();
    }); }
}
/// Miniaturas de mais de uma semana saem.
pub fn faxina() { for e in std::fs::read_dir(dados().join("miniaturas")).into_iter().flatten().flatten() { if e.metadata().and_then(|m| m.modified()).ok().and_then(|m| m.elapsed().ok()).is_some_and(|d| d.as_secs() > 7 * 86400) { let _ = std::fs::remove_file(e.path()); } } }
