//! Leitura dos arquivos do Wallpaper Engine: pacote (.pkg), textura (.tex) e boneco (.mdl).
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub struct Rd<'a> { pub b: &'a [u8], pub p: usize }
impl<'a> Rd<'a> {
    pub fn novo(b: &'a [u8]) -> Rd<'a> { Rd { b, p: 0 } }
    pub fn pega(&mut self, n: usize) -> Option<&'a [u8]> { let r = self.b.get(self.p..self.p.checked_add(n)?)?; self.p += n; Some(r) }
    pub fn u32(&mut self) -> Option<u32> { Some(u32::from_le_bytes(self.pega(4)?.try_into().ok()?)) }
    pub fn i32(&mut self) -> Option<i32> { self.u32().map(|v| v as i32) }
    pub fn u16(&mut self) -> Option<u16> { Some(u16::from_le_bytes(self.pega(2)?.try_into().ok()?)) }
    pub fn f32(&mut self) -> Option<f32> { self.u32().map(f32::from_bits) }
    /// Texto terminado em zero.
    pub fn txt(&mut self) -> Option<String> { let r = self.b.get(self.p..)?; let n = r.iter().position(|c| *c == 0)?; self.p += n + 1; Some(String::from_utf8_lossy(&r[..n]).into()) }
}

/// Onde achar os arquivos de uma cena: o pacote, a pasta dela e as pecas comuns do Wallpaper Engine instalado.
pub struct Fonte { dados: Vec<u8>, mapa: HashMap<String, (usize, usize)>, dirs: Vec<PathBuf> }
/// So o arquivo da cena, sem carregar o pacote inteiro (alguns passam de 100 MB).
pub fn so_cena(dir: &Path) -> Option<serde_json::Value> {
    use std::io::{Read, Seek, SeekFrom};
    let ler = |b: &[u8]| serde_json::from_str(String::from_utf8_lossy(b).trim_start_matches('\u{feff}')).ok();
    for n in ["scene.pkg", "gifscene.pkg"] {
        let Ok(mut f) = std::fs::File::open(dir.join(n)) else { continue };
        let (mut b, mut achei) = (vec![], None);
        for lim in [1u64 << 16, 1 << 20, 1 << 24] {
            b.clear(); f.seek(SeekFrom::Start(0)).ok()?; (&f).take(lim).read_to_end(&mut b).ok()?;
            let mut r = Rd::novo(&b);
            achei = (|| { let n = r.u32()? as usize; r.pega(n)?; let q = r.u32()?; let mut v = vec![]; for _ in 0..q { let n = r.u32()? as usize; let s = String::from_utf8_lossy(r.pega(n)?).to_lowercase(); v.push((s, r.u32()? as u64, r.u32()? as u64)); } Some((v, r.p as u64)) })();
            if achei.is_some() || b.len() < lim as usize { break; }
        }
        let (v, base) = achei?;
        let (_, a, l) = v.iter().find(|x| x.0 == "scene.json").or(v.iter().find(|x| x.0 == "gifscene.json"))?;
        f.seek(SeekFrom::Start(base + a)).ok()?; b.clear(); f.take(*l).read_to_end(&mut b).ok()?;
        return ler(&b);
    }
    ["scene.json", "gifscene.json"].iter().find_map(|n| ler(&std::fs::read(dir.join(n)).ok()?))
}
impl Fonte {
    pub fn abrir(dir: &Path, comuns: Option<&Path>) -> Result<Fonte, String> {
        let mut f = Fonte { dados: vec![], mapa: HashMap::new(), dirs: vec![dir.to_path_buf()] };
        if let Some(c) = comuns { f.dirs.push(c.to_path_buf()); }
        for n in ["scene.pkg", "gifscene.pkg"] {
            let p = dir.join(n);
            if !p.is_file() { continue; }
            f.dados = std::fs::read(&p).map_err(|e| e.to_string())?;
            let mut r = Rd::novo(&f.dados);
            let m = (|| { let n = r.u32()? as usize; r.pega(n)?; let q = r.u32()?; let mut v = vec![]; for _ in 0..q { let n = r.u32()? as usize; let s = String::from_utf8_lossy(r.pega(n)?).to_lowercase(); v.push((s, r.u32()? as usize, r.u32()? as usize)); } Some((v, r.p)) })();
            let (v, base) = m.ok_or("o pacote da cena está estragado")?;
            f.mapa = v.into_iter().map(|(s, a, l)| (s, (base + a, l))).collect();
            break;
        }
        Ok(f)
    }
    pub fn ler(&self, p: &str) -> Option<std::borrow::Cow<'_, [u8]>> {
        let k = p.replace('\\', "/").to_lowercase();
        if k.contains("..") { return None; }
        if let Some((a, l)) = self.mapa.get(&k) { return self.dados.get(*a..a + l).map(|b| b.into()); }
        self.dirs.iter().find_map(|d| std::fs::read(d.join(p.replace('/', "\\"))).ok()).map(|b| b.into()).or_else(|| crate::basicos::arquivo(&k).map(|b| b.into()))
    }
    pub fn txt(&self, p: &str) -> Option<String> { self.ler(p).map(|b| String::from_utf8_lossy(&b).trim_start_matches('\u{feff}').to_string()) }
    pub fn json(&self, p: &str) -> Option<Value> { serde_json::from_str(&self.txt(p)?).ok() }
}

// textura ---------------------------------------------------------------
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fm { Rgba, Bc1, Bc2, Bc3, Bc7, Rg, R }
pub struct Mip { pub w: u32, pub h: u32, pub b: Vec<u8> }
#[derive(Clone, Copy, Debug)]
pub struct Quadrinho { pub img: usize, pub t: f32, pub x: f32, pub y: f32, pub wx: f32, pub wy: f32, pub hx: f32, pub hy: f32 }
/// `w`/`h` e o tamanho util; a textura pode ter sobra.
pub struct Tex { pub fm: Fm, pub flags: u32, pub w: u32, pub h: u32, pub imgs: Vec<Vec<Mip>>, pub seq: Vec<Quadrinho>, pub video: bool }

pub fn lz4(s: &[u8], n: usize) -> Option<Vec<u8>> {
    if n > 1 << 30 { return None; }
    let mut o: Vec<u8> = Vec::with_capacity(n);
    let mut i = 0;
    let mais = |i: &mut usize| -> Option<usize> { let mut t = 0; loop { let b = *s.get(*i)?; *i += 1; t += b as usize; if b != 255 { return Some(t); } } };
    while i < s.len() {
        let t = s[i]; i += 1;
        let mut l = (t >> 4) as usize;
        if l == 15 { l += mais(&mut i)?; }
        o.extend_from_slice(s.get(i..i + l)?); i += l;
        if i >= s.len() { break; }
        let d = u16::from_le_bytes([s[i], *s.get(i + 1)?]) as usize; i += 2;
        let mut m = (t & 15) as usize + 4;
        if t & 15 == 15 { m += mais(&mut i)?; }
        if d == 0 || d > o.len() || o.len() + m > n + 64 { return None; }
        let a = o.len() - d;
        for k in 0..m { let b = o[a + k]; o.push(b); }
    }
    (o.len() == n).then_some(o)
}
pub fn tex(b: &[u8], decodifica: &dyn Fn(&[u8]) -> Option<(u32, u32, Vec<u8>)>) -> Option<Tex> {
    let mut r = Rd::novo(b);
    if !r.txt()?.starts_with("TEXV") || !r.txt()?.starts_with("TEXI") { return None; }
    let (fm, flags, _tw, _th, w, h) = (r.u32()?, r.u32()?, r.u32()?, r.u32()?, r.u32()?, r.u32()?);
    r.u32()?;
    let v = r.txt()?;
    let ver: u32 = v.get(4..)?.parse().ok()?;
    let ni = r.u32()?;
    let fif = if ver >= 3 { r.i32()? } else { -1 };
    let video = if ver >= 4 { r.u32()? == 1 } else { false } || fif == 35;
    let mut f = match fm { 0 => Fm::Rgba, 4 => Fm::Bc3, 6 => Fm::Bc2, 7 => Fm::Bc1, 8 => Fm::Rg, 9 => Fm::R, 10 | 12 | 13 => Fm::Bc7, _ => return None };
    let mut imgs = vec![];
    for _ in 0..ni.min(4096) {
        let nm = r.u32()?;
        let mut mips = vec![];
        for k in 0..nm {
            if ver >= 4 && video { r.u32()?; r.u32()?; r.txt()?; r.u32()?; }
            let (mw, mh) = (r.u32()?, r.u32()?);
            let (c, cheio) = if ver >= 2 { (r.u32()? == 1, r.u32()? as usize) } else { (false, 0) };
            let n = r.u32()? as usize;
            let d = r.pega(n)?;
            if k > 0 && fif >= 0 { continue; }
            let d = if c { lz4(d, cheio)? } else { d.to_vec() };
            if fif >= 0 && !video && d.len() != (mw * mh * 4) as usize { let (w, h, p) = decodifica(&d)?; f = Fm::Rgba; mips.push(Mip { w, h, b: p }); } else { mips.push(Mip { w: mw, h: mh, b: d }); }
        }
        imgs.push(mips);
    }
    let mut seq = vec![];
    if let Some(s) = r.txt().filter(|s| s.starts_with("TEXS")) {
        let v: u32 = s.get(4..).and_then(|v| v.parse().ok()).unwrap_or(2);
        let n = r.u32().unwrap_or(0);
        if v >= 3 { r.u32(); r.u32(); }
        for _ in 0..n.min(8192) {
            let q = (|| { let img = r.u32()? as usize; let t = r.f32()?; let mut l = || if v == 1 { r.i32().map(|x| x as f32) } else { r.f32() }; Some(Quadrinho { img, t, x: l()?, y: l()?, wx: l()?, wy: l()?, hx: l()?, hy: l()? }) })();
            if let Some(q) = q { seq.push(q); }
        }
    }
    Some(Tex { fm: f, flags, w, h, imgs, seq, video })
}

// boneco ------------------------------------------------------------------
#[derive(Clone, Copy, Default)]
pub struct Vert { pub p: [f32; 3], pub i: [u32; 4], pub w: [f32; 4], pub uv: [f32; 2] }
pub struct Osso { pub pai: i32, pub m: [f32; 16] }
#[derive(Clone, Copy)]
pub struct Pose { pub p: [f32; 3], pub a: [f32; 3], pub s: [f32; 3] }
pub struct Anim { pub id: i32, pub modo: String, pub fps: f32, pub n: usize, pub ossos: Vec<Vec<Pose>> }
#[derive(Default)]
pub struct Mdl { pub vs: Vec<Vert>, pub is: Vec<u16>, pub ossos: Vec<Osso>, pub anims: Vec<Anim>, pub pontos: Vec<(String, usize, [f32; 16])> }
fn acha(b: &[u8], de: usize, s: &[u8]) -> Option<usize> { b.get(de..)?.windows(s.len()).position(|w| w == s).map(|i| i + de) }
pub fn mdl(b: &[u8]) -> Option<Mdl> {
    if !b.starts_with(b"MDLV") { return None; }
    let mut m = Mdl::default();
    let s = acha(b, 0, b"MDLS")?;
    // a malha: tamanho em bytes, vertices de 52 (ou 80, com normal e tangente), tamanho dos indices, indices
    let mut achou = None;
    'fora: for p in 9..s.min(600) {
        let Some(n) = b.get(p..p + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()) as usize) else { break };
        if n < 156 || p + 4 + n + 4 > s { continue; }
        let ni = u32::from_le_bytes(b[p + 4 + n..p + 8 + n].try_into().unwrap()) as usize;
        if ni < 6 || ni % 6 != 0 || p + 8 + n + ni > s { continue; }
        for passo in [52usize, 80, 84] {
            if n % passo != 0 { continue; }
            let nv = n / passo;
            let ix: Vec<u16> = b[p + 8 + n..p + 8 + n + ni].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            if ix.iter().all(|i| (*i as usize) < nv) && ix.iter().any(|i| *i as usize + 1 == nv) { achou = Some((p + 4, nv, passo, ix)); break 'fora; }
        }
    }
    let (p, nv, passo, ix) = achou?;
    for k in 0..nv {
        let v = &b[p + k * passo..p + (k + 1) * passo];
        let f = |o: usize| f32::from_le_bytes(v[o..o + 4].try_into().unwrap());
        let e = passo - 40; // indices, pesos e uv ficam no fim
        m.vs.push(Vert { p: [f(0), f(4), f(8)], i: std::array::from_fn(|j| f(e + j * 4).to_bits()), w: std::array::from_fn(|j| f(e + 16 + j * 4)), uv: [f(passo - 8), f(passo - 4)] });
    }
    m.is = ix;
    let mut r = Rd { b, p: s };
    r.txt()?; r.u32()?;
    let n = r.u16()?; r.u16()?;
    for _ in 0..n {
        r.txt()?; r.i32()?;
        let pai = r.i32()?;
        let t = r.u32()?;
        if t != 64 { return Some(m); }
        let mut x = [0f32; 16];
        for v in &mut x { *v = r.f32()?; }
        r.txt()?;
        m.ossos.push(Osso { pai, m: x });
    }
    // pontos de encaixe: onde outras camadas se prendem no boneco
    if let Some(a) = acha(b, r.p, b"MDAT") {
        let mut q = Rd { b, p: a + 13 };
        let _ = (|| -> Option<()> { for _ in 0..q.u16()? { let i = q.u16()? as usize; let n = q.txt()?; let mut x = [0f32; 16]; for v in &mut x { *v = q.f32()?; } m.pontos.push((n, i, x)); } Some(()) })();
    }
    let Some(a) = acha(b, r.p, b"MDLA") else { return Some(m) };
    r.p = a;
    let _ = (|| -> Option<()> {
        r.txt()?; r.u32()?;
        let na = r.u32()?;
        for _ in 0..na.min(256) {
            let mut id = 0;
            for _ in 0..64 { id = r.i32()?; if id != 0 { break; } }
            r.i32()?;
            let _nome = r.txt()?;
            let mut modo = r.txt()?;
            if modo.is_empty() { modo = r.txt()?; }
            let (fps, n) = (r.f32()?, r.i32()?);
            r.i32()?;
            let nb = r.u32()?;
            let mut ossos = vec![];
            for _ in 0..nb.min(1024) {
                r.i32()?;
                let q = r.u32()? as usize / 36;
                let mut v = Vec::with_capacity(q);
                for _ in 0..q { let mut t = || -> Option<[f32; 3]> { Some([r.f32()?, r.f32()?, r.f32()?]) }; v.push(Pose { p: t()?, a: t()?, s: t()? }); }
                ossos.push(v);
            }
            m.anims.push(Anim { id, modo, fps, n: n.max(1) as usize, ossos });
        }
        Some(())
    })();
    Some(m)
}
