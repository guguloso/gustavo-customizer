//! Icones dos programas em quadradinhos no estilo iOS. Marcas conhecidas usam simbolo proprio; o resto usa o icone real encaixado.
use crate::ajustes::dados;
use crate::{barra::Cfg, ic, ui::*, win::{self, Foto}};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// nome, estilo, cor, vidro do dock. Adaptados do SQL OS (trippinginmylaces, licenca MIT).
pub const TEMAS: &[(&str, &str, u32, &str)] = &[("iOS", "cor", 0xF2F2F7, "auto"), ("Escuro", "escuro", 0xF2F2F7, "preta"), ("Vidro", "vidro", 0xF2F2F7, "branca"), ("Mangá", "manga", 0xF2F2F7, "preta"), ("Rosa", "solido", 0xFF9EBF, "icone"), ("Azul", "solido", 0x7DB8FF, "icone"), ("Lilás", "solido", 0xB9A3FF, "icone"), ("Menta", "solido", 0x86DDBB, "icone"), ("Pêssego", "solido", 0xFFB38A, "icone"), ("Pink", "claro", 0xFF1D65, "icone"), ("Fogo", "tingido", 0xFF7A2A, "preta"), ("Preto e branco", "tingido", 0xF2F2F7, "preta")];
/// Cor que o tema esta seguindo, ja arredondada: so existem 18 tons e um cinza, para nao guardar um desenho novo a cada capa.
static SEGUE: std::sync::Mutex<Option<u32>> = std::sync::Mutex::new(None);
pub fn seguir(c: Option<u32>) -> bool {
    let c = c.map(|c| {
        let v = rgb(c); let (a, b) = (v.iter().fold(0f32, |a, b| a.max(*b)), v.iter().fold(255f32, |a, b| a.min(*b))); let d = a - b;
        if d < 26.0 { return 0x8e8e97; }
        let h = (if a == v[0] { ((v[1] - v[2]) / d).rem_euclid(6.0) } else if a == v[1] { (v[2] - v[0]) / d + 2.0 } else { (v[0] - v[1]) / d + 4.0 }) * 3.0;
        let h = h.round().rem_euclid(18.0) / 3.0;
        de(std::array::from_fn(|k| { let q = (h + [5.0, 3.0, 1.0][k]).rem_euclid(6.0); 226.0 * (1.0 - 0.6 * q.min(4.0 - q).clamp(0.0, 1.0)) }))
    });
    let mut s = SEGUE.lock().unwrap(); let m = *s != c; *s = c; m
}
/// Estilo dos icones que vale agora: o escolhido, ou a cor da musica ou do papel.
pub fn em_uso(c: &Cfg) -> String { if c.s("tema_segue", "nada") != "nada" && c.b("tema_segue_icones", true) { if let Some(x) = *SEGUE.lock().unwrap() { return format!("#{x:06x}"); } } c.s("tema_icones", "iOS") }
pub fn tema(n: &str) -> (&'static str, u32, &'static str) { if let Some(c) = n.strip_prefix('#').and_then(|h| u32::from_str_radix(h, 16).ok()) { return ("solido", c, "auto"); } let t = TEMAS.iter().find(|t| t.0 == n).unwrap_or(&TEMAS[0]); (t.1, t.2, t.3) }
const W: u32 = 0xffffff;
fn rgb(c: u32) -> [f32; 3] { [(c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32] }
fn de(v: [f32; 3]) -> u32 { v.iter().fold(0, |a, x| a << 8 | x.round().clamp(0.0, 255.0) as u32) }
/// Tons de cinza com contraste de nanquim.
fn nanquim(l: f32) -> f32 { let l = l.clamp(0.0, 1.0); l * 0.45 + l * l * (3.0 - 2.0 * l) * 0.55 }
/// (cor de cima, cor de baixo, cor do desenho, com sombra)
fn cores(est: &str, t: u32, c1: u32, c2: u32, simb: u32) -> (Cor, Cor, u32, bool) {
    let s = |a, b, c| (Cor(a, 1.0), Cor(b, 1.0), c, true);
    match est {
        "manga" => { if simb == W { return s(0x545456, 0x262628, simb); } let g = |c| { let v = nanquim(luz(c)) * 255.0; de([v; 3]) }; s(g(c1), g(c2), simb) }
        "escuro" | "tingido" => {
            let m = rgb(mistura(c1, c2, 0.5));
            let (mx, mn) = (m.iter().fold(0f32, |a, b| a.max(*b)), m.iter().fold(255f32, |a, b| a.min(*b)));
            let ink = if est == "tingido" { t } else if mx - mn < 40.0 { 0xf2f2f7 } else { let z = (245.0 / mx.max(1.0)).max(1.0); mistura(de(m.map(|v| v * z)), W, 0.12) };
            s(0x3a3a3d, 0x18181a, ink)
        }
        "vidro" => (Cor(W, 60.0 / 255.0), Cor(W, 33.0 / 255.0), W, false),
        "claro" => s(W, mistura(t, W, 0.84), t),
        "solido" => s(mistura(t, W, 0.16), mistura(t, 0, 0.12), W),
        _ => s(c1, c2, simb),
    }
}
/// Limites do desenho, quanto da caixa ele preenche e o brilho medio.
fn caixa(f: &Foto) -> Option<(R, f32, f32)> {
    let (mut x0, mut y0, mut x1, mut y1, mut n, mut l) = (48, 48, 0, 0, 0, 0f32);
    for y in 0..48 { for x in 0..48 { let i = ((y * f.h / 48 * f.w + x * f.w / 48) * 4) as usize; if f.px[i + 3] > 110 { x0 = x0.min(x); y0 = y0.min(y); x1 = x1.max(x + 1); y1 = y1.max(y + 1); n += 1; let c = &f.px[i..i + 3]; l += (*c.iter().max().unwrap() as f32 + *c.iter().min().unwrap() as f32) / 510.0; } } }
    if n == 0 { return None; }
    let (fx, fy) = (f.w as f32 / 48.0, f.h as f32 / 48.0);
    Some((r(x0 as f32 * fx, y0 as f32 * fy, (x1 - x0) as f32 * fx, (y1 - y0) as f32 * fy), n as f32 / ((x1 - x0) * (y1 - y0)) as f32, l / n as f32))
}
/// Cor mais viva do icone, usada no estilo escuro.
fn viva(f: &Foto) -> u32 { let (mut t, mut s) = ([0f32; 3], 1e-6); for p in f.px.chunks_exact(4).step_by(37) { let v = [p[2] as f32, p[1] as f32, p[0] as f32]; let k = (v.iter().fold(0f32, |a, b| a.max(*b)) - v.iter().fold(255f32, |a, b| a.min(*b))) * p[3] as f32 / 255.0 + 0.5; s += k; for c in 0..3 { t[c] += v[c] * k; } } de(t.map(|v| v / s)) }
/// Separa o desenho do fundo do icone e pinta tudo com uma cor so.
fn desenho(f: &Foto, cheio: bool, tinta: Option<u32>) -> Foto {
    let mut o = f.px.to_vec();
    let lu = |p: &[u8]| (p[2] as f32 * 0.299 + p[1] as f32 * 0.587 + p[0] as f32 * 0.114) / 255.0;
    match tinta {
        None => for p in o.chunks_exact_mut(4) { let v = (nanquim(lu(p)) * 255.0) as u8; p[0] = v; p[1] = v; p[2] = v; },
        Some(t) => {
            let i = (((f.h / 14).max(2) * f.w + f.w / 2) * 4) as usize;
            let fd: [i32; 3] = std::array::from_fn(|c| f.px[i + c] as i32);
            let dif = |p: &[u8]| (0..3).map(|c| (p[c] as i32 - fd[c]).abs()).max().unwrap();
            let mut v: Vec<i32> = f.px.chunks_exact(4).step_by((f.px.len() / 4 / 1024).max(1)).map(dif).collect();
            v.sort();
            let top = v[v.len().saturating_sub(24)].max(40) as f32;
            let c = rgb(t);
            for p in o.chunks_exact_mut(4) {
                let a = if cheio { let v = ((dif(p) as f32 / top - 0.3) / 0.5).clamp(0.0, 1.0); v * v * (3.0 - 2.0 * v) } else { p[3] as f32 / 255.0 * (0.35 + 0.65 * lu(p)) };
                p[0] = c[2] as u8; p[1] = c[1] as u8; p[2] = c[0] as u8; p[3] = (a * 255.0) as u8;
            }
        }
    }
    Foto { px: o.into(), w: f.w, h: f.h }
}
const T: f32 = 112.0;
/// Margem em volta: no dock o quadrado ocupa quase tudo; na area de trabalho segue a grade do macOS (824 de 1024).
const DOCK: (f32, f32, f32) = (0.06, 0.05, 0.88);
const MESA: (f32, f32, f32) = (0.09, 0.075, 0.82);
fn ladrilho(u: &mut Ui, tm: (f32, (f32, f32, f32)), c1: Cor, c2: Cor, sombra: bool, corta: bool, f: impl FnOnce(&mut Ui, R)) -> Option<Vec<u8>> {
    let (lado, g) = tm;
    u.em_foto(lado as u32, lado as u32, |u| {
        let fx = std::mem::replace(&mut u.fixo, true);
        let q = r(lado * g.0, lado * g.1, lado * g.2, lado * g.2);
        let e = lado / 112.0;
        if sombra { for k in 0..5 { let k = k as f32; if let Some(g) = u.esquilo(r(q.x - k * 0.52 * e, q.y + k * 0.7 * e, q.w + k * 1.04 * e, q.h + k * 0.4 * e)) { u.encher(&g, Cor(0, 0.05)); } } }
        if let Some(g) = u.esquilo(q) {
            let b = u.tinta((0.0, q.y), (0.0, q.y + q.h), &[(0.0, c1), (1.0, c2)], 1.0);
            u.encher_com(&g, b.as_ref());
            if corta { u.camada(Some(&g), 1.0, |u| f(u, q)); } else { f(u, q); }
        }
        if let Some(g) = u.esquilo(q.dentro(0.6 * e)) { let l = u.tinta((0.0, q.y), (0.0, q.y + q.h), &[(0.0, Cor(W, if sombra { 0.33 } else { 0.66 })), (1.0, Cor(W, if sombra { 0.024 } else { 0.2 }))], 1.0); u.tracar_com(&g, l.as_ref(), lado * 0.010); }
        u.fixo = fx;
    })
}
/// Copia do icone verdadeiro do programa, para nao tirar dele a cada troca de cor.
fn bruto(e: &str, lnk: &str) -> PathBuf { let q = if e.is_empty() || lnk.starts_with("shell:") || lnk.to_lowercase().ends_with(".url") { lnk } else { e }; let h = std::fs::metadata(q).and_then(|m| m.modified()).ok().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs()); dados().join("icones").join(format!("b{:016x}.png", id(&format!("{}|{h}", q.to_lowercase())))) }
/// O que a pessoa escolheu para este programa; sem escolha, o que o pacote de icones em uso tiver para ele.
fn troca(cfg: &Cfg, e: &str, nome: &str, lnk: &str) -> Value {
    if let Some(v) = cfg.v.get("icones").and_then(|v| v.get((if lnk.is_empty() { e } else { lnk }).to_lowercase())).filter(|v| !v.is_null()) { return v.clone(); }
    let alvo = if e.is_empty() && lnk.to_lowercase().ends_with(".lnk") { win::alvo(Path::new(lnk)).unwrap_or_default() } else { e.to_string() };
    crate::pacotes::achar(cfg, &alvo, nome).map_or(Value::Null, |p| { let h = p.metadata().and_then(|m| m.modified()).ok().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs()); serde_json::json!({ "img": p.to_string_lossy(), "cru": cfg.b("icones_cru", true), "h": h }) })
}
#[derive(Default)] pub struct Tiles { feitos: HashMap<String, PathBuf> }
impl Tiles {
    /// PNG pronto do programa. `tema` fixo ignora as trocas da pagina Icones.
    pub fn icone(&mut self, u: &mut Ui, cfg: &Cfg, e: &str, nome: &str, lnk: &str, tema_: Option<&str>) -> PathBuf {
        let nt = tema_.map(|t| t.to_string()).unwrap_or_else(|| em_uso(cfg));
        let (est, tin, _) = tema(&nt);
        let troca = if tema_.is_none() { troca(cfg, e, nome, lnk) } else { Value::Null };
        let hora = if e.is_empty() || e.starts_with(':') { 0 } else { std::fs::metadata(e).and_then(|m| m.modified()).ok().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs()) };
        let ch = format!("7|{}|{nome}|{lnk}|{nt}|{troca}|{hora}", e.to_lowercase());
        if let Some(p) = self.feitos.get(&ch) { return p.clone(); }
        let d = dados().join("icones");
        let _ = std::fs::create_dir_all(&d);
        let arq = d.join(format!("{:016x}.png", id(&ch)));
        if !arq.exists() { if let Some(b) = self.fazer(u, (T, DOCK), None, e, nome, lnk, est, tin, &troca).and_then(|p| u.png(&p, T as u32, T as u32)) { let _ = std::fs::write(&arq, b); } }
        self.feitos.insert(ch, arq.clone());
        arq
    }
    /// O mesmo desenho em 256 pontos, para a area de trabalho. `f` e o icone verdadeiro do atalho.
    pub fn grande(&self, u: &mut Ui, cfg: &Cfg, e: &str, nome: &str, lnk: &str, f: Option<Foto>) -> Option<Vec<u8>> {
        let (est, tin, _) = tema(&em_uso(cfg));
        let troca = troca(cfg, e, nome, lnk);
        self.fazer(u, (256.0, MESA), f, e, nome, lnk, est, tin, &troca)
    }
    /// Pasta de papel azul, com a aba atras e a frente mais clara.
    pub fn pasta(&self, u: &mut Ui) -> Option<Vec<u8>> {
        u.em_foto(256, 256, |u| {
            let fx = std::mem::replace(&mut u.fixo, true);
            for k in 0..7 { let k = k as f32; u.ret(r(20.0 - k, 60.0 + k * 1.4, 216.0 + 2.0 * k, 158.0 + k), 18.0 + k, Cor(0, 0.035)); }
            let g = |u: &mut Ui, q: R, z: f32, a: u32, b: u32| { let t = u.tinta((0.0, q.y), (0.0, q.y + q.h), &[(0.0, Cor(a, 1.0)), (1.0, Cor(b, 1.0))], 1.0); u.ret_com(q, z, t.as_ref()); };
            g(u, r(20.0, 40.0, 92.0, 60.0), 14.0, 0x53aeea, 0x3f97dc);
            g(u, r(20.0, 56.0, 216.0, 150.0), 16.0, 0x4aa5e4, 0x3489d0);
            g(u, r(20.0, 74.0, 216.0, 142.0), 16.0, 0x86d2fb, 0x4fb2f1);
            u.ret(r(34.0, 75.0, 188.0, 1.6), 0.8, Cor(W, 0.55));
            u.fixo = fx;
        })
    }
    /// Cesto de lixo claro; cheio, aparece papel amassado na boca.
    pub fn cesto(&self, u: &mut Ui, cheio: bool) -> Option<Vec<u8>> {
        u.em_foto(256, 256, |u| {
            let fx = std::mem::replace(&mut u.fixo, true);
            use windows_numerics::Vector2 as P;
            use windows::Win32::Graphics::Direct2D::Common::*;
            for k in 0..6 { let k = k as f32; u.ret(r(74.0 - k * 2.0, 220.0 - k * 0.6, 108.0 + 4.0 * k, 12.0 + k), 8.0 + k * 0.5, Cor(0, 0.045)); }
            if cheio { for (x, y, z, c) in [(98.0, 52.0, 25.0, 0xeef0f3), (150.0, 50.0, 27.0, 0xfafbfc), (124.0, 38.0, 25.0, 0xffffff), (174.0, 60.0, 17.0, 0xe4e7eb)] { u.bola(x, y + 2.0, z, Cor(0x9aa2ad, 0.55)); u.bola(x, y, z - 1.0, Cor(c, 1.0)); u.risco((x - z * 0.4, y - z * 0.2), (x + z * 0.3, y + z * 0.25), Cor(0xb4bbc5, 0.7), 1.6); } }
            let corpo = u.forma(|s| unsafe { s.BeginFigure(P { X: 48.0, Y: 58.0 }, D2D1_FIGURE_BEGIN_FILLED); s.AddLine(P { X: 208.0, Y: 58.0 }); s.AddLine(P { X: 188.0, Y: 212.0 }); s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: P { X: 186.0, Y: 232.0 }, point2: P { X: 70.0, Y: 232.0 }, point3: P { X: 68.0, Y: 212.0 } }); s.EndFigure(D2D1_FIGURE_END_CLOSED); });
            if let Some(c) = corpo {
                let t = u.tinta((48.0, 0.0), (208.0, 0.0), &[(0.0, Cor(0xc9ced6, 0.93)), (0.28, Cor(0xf7f8fa, 0.93)), (0.7, Cor(0xe6e9ee, 0.93)), (1.0, Cor(0xb9c0ca, 0.93))], 1.0);
                u.encher_com(&c, t.as_ref());
                for k in 0..7 { let k = k as f32 / 6.0; u.risco((68.0 + 120.0 * k, 78.0), (82.0 + 92.0 * k, 208.0), Cor(0x8f98a5, 0.42), 3.0); }
                u.tracar(&c, Cor(0x98a1ae, 0.7), 1.5);
            }
            let q = r(42.0, 48.0, 172.0, 17.0);
            let t = u.tinta((0.0, q.y), (0.0, q.y + q.h), &[(0.0, Cor(W, 1.0)), (1.0, Cor(0xc4cad3, 1.0))], 1.0);
            u.ret_com(q, 8.5, t.as_ref()); u.borda(q, 8.5, Cor(0x98a1ae, 0.7), 1.2);
            u.fixo = fx;
        })
    }
    #[allow(clippy::too_many_arguments)]
    fn fazer(&self, u: &mut Ui, tm: (f32, (f32, f32, f32)), pronta: Option<Foto>, e: &str, nome: &str, lnk: &str, est: &str, tin: u32, troca: &Value) -> Option<Vec<u8>> {
        let b = win::base(e);
        let n = nome.to_lowercase();
        let hx = |k: &str, d: u32| troca[k].as_str().and_then(|s| u32::from_str_radix(s.trim_start_matches('#'), 16).ok()).unwrap_or(d);
        let img = troca["img"].as_str().filter(|s| Path::new(s).is_file());
        let marca = if let Some(s) = troca["simb"].as_str().and_then(ic::nome) { Some((s, hx("c1", 0x8a93a6), hx("c2", 0x565e70))) }
            else if n.starts_with("steam ") && b != "steam" && b != "steamwebhelper" { None }
            else { [b.as_str(), n.as_str(), n.split(' ').next().unwrap_or("")].iter().find_map(|x| ic::MARCAS.iter().find(|m| m.0 == *x)).map(|m| (m.1, m.2, m.3)) };
        if let (Some((s, c1, c2)), None) = (marca, img) {
            let (a, z, ink, som) = cores(est, tin, c1, c2, if e == ":lixeira" { 0x5f6673 } else if luz(c1) > 0.9 { 0x3a3d45 } else { W });
            return ladrilho(u, tm, a, z, som, false, |u, q| u.ico(q.x + q.w / 2.0, q.y + q.h / 2.0, q.w * 0.58, s, Cor(ink, 1.0)));
        }
        let bruto = (img.is_none() && pronta.is_none()).then(|| bruto(e, lnk));
        let ico = img.filter(|a| a.to_lowercase().ends_with(".ico")).and_then(|a| win::icone(a, 256)); // o maior tamanho de dentro do .ico
        let f = if ico.is_some() { ico } else if let Some(a) = img { u.abrir_pontos(Some(a), &[]) } else if pronta.is_some() { pronta } else if let Some(g) = bruto.as_ref().filter(|g| g.exists()).and_then(|g| u.abrir_pontos(Some(&g.to_string_lossy()), &[])) { Some(g) } else if lnk.starts_with("shell:") || lnk.to_lowercase().ends_with(".url") { win::desenho_de(lnk).or_else(|| win::icone_arquivo(lnk)) } else if e.is_empty() { win::icone_arquivo(lnk) } else { win::icone(e, 256).or_else(|| win::icone_arquivo(if lnk.is_empty() { e } else { lnk })) };
        if let (Some(g), Some(f)) = (&bruto, &f) { if !g.exists() { if let Some(p) = u.png(&f.px, f.w as u32, f.h as u32) { let _ = std::fs::write(g, p); } } } // trocar a cor depois nao precisa abrir o programa de novo
        let Some((f, (cx, cheio, lum))) = f.and_then(|f| caixa(&f).map(|c| (f, c))) else {
            let (a, z, ink, som) = cores(est, tin, 0x8a93a6, 0x565e70, W);
            let l = nome.chars().chain(b.chars()).next().unwrap_or('?').to_uppercase().to_string();
            return ladrilho(u, tm, a, z, som, false, |u, q| u.txt(q, &l, tm.0 * 0.48, 700, Cor(ink, 1.0), Al::C));
        };
        if img.is_some() && troca["cru"] == true { // do jeito que o arquivo veio, sem moldura nem cor
            let f = f.cortar(cx.x as i32, cx.y as i32, cx.w.ceil() as i32, cx.h.ceil() as i32).unwrap_or(f);
            let (lado, g) = tm;
            return u.em_foto(lado as u32, lado as u32, |u| {
                let Some(b) = u.de_pontos(&f.px, f.w, f.h) else { return };
                let t = lado * g.2 * 1.05;
                let k = t / f.w.max(f.h) as f32;
                let (w, h) = (f.w as f32 * k, f.h as f32 * k);
                let (mx, my) = (lado * (g.0 + g.2 / 2.0), lado * (g.1 + g.2 / 2.0));
                u.bmp2(&b, r(mx - w / 2.0, my - h / 2.0, w, h), None, 1.0);
            });
        }
        let bloco = (0.86..1.16).contains(&(cx.w / cx.h)) && cheio > 0.90; // ja e um quadrado: so ganha os cantos
        let c = if bloco { (0x2c2c30, 0x1c1c1f) } else if lum < 0.62 { (W, 0xe3e6ec) } else { (0x4a4d57, 0x25272d) };
        let f = f.cortar(cx.x as i32, cx.y as i32, cx.w.ceil() as i32, cx.h.ceil() as i32).unwrap_or(f);
        let (a, z, som, f) = if est == "cor" { (Cor(c.0, 1.0), Cor(c.1, 1.0), true, f) } else {
            let m = viva(&f);
            let (a, z, ink, som) = if est == "escuro" { cores(est, tin, m, m, W) } else { cores(est, tin, c.0, c.1, if est == "manga" { 0 } else { W }) };
            (a, z, som, desenho(&f, bloco, if est == "manga" { None } else { Some(ink) }))
        };
        ladrilho(u, tm, a, z, som, true, |u, q| {
            let Some(b) = u.de_pontos(&f.px, f.w, f.h) else { return };
            let d = if bloco { q.dentro(-1.8 * tm.0 / 112.0) } else { let k = 0.70 * q.w / f.w.max(f.h) as f32; let (w, h) = (f.w as f32 * k, f.h as f32 * k); r(q.x + (q.w - w) / 2.0, q.y + (q.h - h) / 2.0, w, h) };
            u.bmp2(&b, d, None, 1.0);
        })
    }
}
