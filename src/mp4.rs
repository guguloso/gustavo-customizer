//! MP4 escrito e lido aqui mesmo: juntar o que o codificador entrega, gravar sem recodificar e cortar no ponto exato.
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::Arc;

/// Um pedaco pronto do codificador. Tempo em segundos.
#[derive(Clone)] pub struct Pac { pub t: f64, pub chave: bool, pub d: Arc<Vec<u8>> }
/// Amostra ja no arquivo: lugar, tamanho, tempo na escala da trilha e atraso de exibicao.
#[derive(Clone, Copy, Debug)] pub struct Am { pub off: u64, pub tam: u32, pub t: i64, pub comp: i32, pub chave: bool }
#[derive(Clone)] pub struct Trilha { pub som: bool, pub w: u32, pub h: u32, pub escala: u32, stsd: Vec<u8>, pub am: Vec<Am>, /** onde a trilha acaba */ pub fim: i64, /** o que pular no comeco */ pub pula: i64 }

// caixas ------------------------------------------------------------------------
impl Trilha { /// Mesmo formato: da para juntar no mesmo video.
    pub fn igual(&self, o: &Trilha) -> bool { (self.w, self.h, self.escala) == (o.w, o.h, o.escala) && self.stsd == o.stsd } }
fn cx(n: &[u8; 4], c: &[&[u8]]) -> Vec<u8> { let t: usize = 8 + c.iter().map(|x| x.len()).sum::<usize>(); let mut o = Vec::with_capacity(t); o.extend((t as u32).to_be_bytes()); o.extend(n); for x in c { o.extend(*x); } o }
fn b4(l: &[u32]) -> Vec<u8> { l.iter().flat_map(|x| x.to_be_bytes()).collect() }
fn b2(l: &[u16]) -> Vec<u8> { l.iter().flat_map(|x| x.to_be_bytes()).collect() }
/// Ficha do H.264: medidas, SPS, PPS e cor BT.709.
pub fn ficha_video(w: u32, h: u32, sps: &[u8], pps: &[u8]) -> Trilha {
    let avcc = cx(b"avcC", &[&[1, sps[1], sps[2], sps[3], 0xff, 0xe1], &(sps.len() as u16).to_be_bytes(), sps, &[1], &(pps.len() as u16).to_be_bytes(), pps]);
    let colr = cx(b"colr", &[b"nclx", &b2(&[1, 1, 1]), &[0]]);
    let e = cx(b"avc1", &[&[0; 6], &b2(&[1]), &[0; 16], &b2(&[w as u16, h as u16]), &b4(&[0x480000, 0x480000, 0]), &b2(&[1]), &[0; 32], &b2(&[24, 0xffff]), &avcc, &colr]);
    Trilha { som: false, w, h, escala: 90000, stsd: cx(b"stsd", &[&b4(&[0, 1]), &e]), am: vec![], fim: 0, pula: 0 }
}
/// Ficha do AAC-LC, 48 kHz estereo.
pub fn ficha_som() -> Trilha {
    let asc = [0x11u8, 0x90];
    let d = |t: u8, c: &[u8]| { let mut o = vec![t, 0x80, 0x80, 0x80, c.len() as u8]; o.extend(c); o };
    let dc = [&[0x40u8, 0x15, 0, 0, 0][..], &b4(&[192000, 192000]), &d(5, &asc)].concat();
    let es = d(3, &[&[0u8, 1, 0][..], &d(4, &dc), &d(6, &[2])].concat());
    let e = cx(b"mp4a", &[&[0; 6], &b2(&[1]), &[0; 8], &b2(&[2, 16, 0, 0]), &b4(&[48000 << 16]), &cx(b"esds", &[&b4(&[0]), &es])]);
    Trilha { som: true, w: 0, h: 0, escala: 48000, stsd: cx(b"stsd", &[&b4(&[0, 1]), &e]), am: vec![], fim: 0, pula: 0 }
}
fn moov(trs: &[&Trilha], desloca: u64) -> Vec<u8> {
    const MS: u64 = 1000;
    let dur = |t: &Trilha| ((t.fim - t.am.first().map_or(0, |a| a.t) - t.pula).max(0) as u64 * MS / t.escala as u64) as u32;
    let total = trs.iter().map(|t| dur(t)).max().unwrap_or(0);
    let mat = b4(&[0x10000, 0, 0, 0, 0x10000, 0, 0, 0, 0x40000000]);
    let mut c = vec![cx(b"mvhd", &[&b4(&[0, 0, 0, MS as u32, total, 0x10000]), &b2(&[0x100, 0]), &[0; 8], &mat, &[0; 24], &b4(&[trs.len() as u32 + 1])])];
    for (k, t) in trs.iter().enumerate() {
        if t.am.is_empty() { continue; }
        let t0 = t.am[0].t;
        let bruto = (t.fim - t0).max(1) as u32;
        let tk = cx(b"tkhd", &[&b4(&[3, 0, 0, k as u32 + 1, 0, dur(t)]), &[0; 8], &b2(&[0, 0, if t.som { 0x100 } else { 0 }, 0]), &mat, &b4(&[t.w << 16, t.h << 16])]);
        let ed = cx(b"edts", &[&cx(b"elst", &[&b4(&[0, 1, dur(t), t.pula as u32, 0x10000])])]);
        let md = cx(b"mdhd", &[&b4(&[0, 0, 0, t.escala, bruto]), &b2(&[0x55c4, 0])]);
        let hd = cx(b"hdlr", &[&b4(&[0, 0]), if t.som { b"soun" } else { b"vide" }, &[0; 12], if t.som { b"Som\0" } else { b"Video\0" }]);
        // tempos: junta os iguais
        let mut stts: Vec<(u32, u32)> = vec![];
        for i in 0..t.am.len() { let d = (t.am.get(i + 1).map_or(t.fim, |a| a.t) - t.am[i].t).max(0) as u32; match stts.last_mut() { Some(u) if u.1 == d => u.0 += 1, _ => stts.push((1, d)) } }
        let mut st = vec![t.stsd.clone(), cx(b"stts", &[&b4(&[0, stts.len() as u32]), &b4(&stts.iter().flat_map(|x| [x.0, x.1]).collect::<Vec<_>>())])];
        if t.am.iter().any(|a| a.comp != 0) { let mut l: Vec<(u32, i32)> = vec![]; for a in &t.am { match l.last_mut() { Some(u) if u.1 == a.comp => u.0 += 1, _ => l.push((1, a.comp)) } } st.push(cx(b"ctts", &[&b4(&[1 << 24, l.len() as u32]), &b4(&l.iter().flat_map(|x| [x.0, x.1 as u32]).collect::<Vec<_>>())])); }
        if !t.som { let l: Vec<u32> = t.am.iter().enumerate().filter(|x| x.1.chave).map(|x| x.0 as u32 + 1).collect(); if l.len() < t.am.len() { st.push(cx(b"stss", &[&b4(&[0, l.len() as u32]), &b4(&l)])); } }
        st.push(cx(b"stsz", &[&b4(&[0, 0, t.am.len() as u32]), &b4(&t.am.iter().map(|a| a.tam).collect::<Vec<_>>())]));
        // blocos: amostras seguidas no arquivo
        let (mut bl, mut ns): (Vec<u64>, Vec<u32>) = (vec![], vec![]);
        for (i, a) in t.am.iter().enumerate() { if i > 0 && t.am[i - 1].off + t.am[i - 1].tam as u64 == a.off { *ns.last_mut().unwrap() += 1; } else { bl.push(a.off + desloca); ns.push(1); } }
        let mut sc: Vec<u32> = vec![]; for (i, n) in ns.iter().enumerate() { if i == 0 || ns[i - 1] != *n { sc.extend([i as u32 + 1, *n, 1]); } }
        st.push(cx(b"stsc", &[&b4(&[0, sc.len() as u32 / 3]), &b4(&sc)]));
        st.push(cx(b"co64", &[&b4(&[0, bl.len() as u32]), &bl.iter().flat_map(|x| x.to_be_bytes()).collect::<Vec<_>>()]));
        let stbl = cx(b"stbl", &st.iter().map(|x| &x[..]).collect::<Vec<_>>());
        let di = cx(b"dinf", &[&cx(b"dref", &[&b4(&[0, 1]), &cx(b"url ", &[&b4(&[1])])])]);
        let mh = if t.som { cx(b"smhd", &[&b4(&[0, 0])]) } else { cx(b"vmhd", &[&b4(&[1, 0, 0])]) };
        c.push(cx(b"trak", &[&tk, &ed, &cx(b"mdia", &[&md, &hd, &cx(b"minf", &[&mh, &di, &stbl])])]));
    }
    cx(b"moov", &c.iter().map(|x| &x[..]).collect::<Vec<_>>())
}
fn ftyp() -> Vec<u8> { cx(b"ftyp", &[b"isom", &b4(&[0x200]), b"isomiso2avc1mp41"]) }
fn cab_mdat(n: u64) -> Vec<u8> { let mut o = b4(&[1]); o.extend(b"mdat"); o.extend((n + 16).to_be_bytes()); o }

/// Grava indo direto para o disco. O indice sai no fim.
pub struct Escritor { f: BufWriter<File>, pos: u64, ini: u64, pub v: Trilha, pub s: Option<Trilha>, t0: Option<f64> }
impl Escritor {
    pub fn novo(p: &Path, v: Trilha, som: bool) -> io::Result<Escritor> { let mut f = BufWriter::with_capacity(1 << 20, File::create(p)?); let a = ftyp(); f.write_all(&a)?; f.write_all(&cab_mdat(0))?; let ini = a.len() as u64; Ok(Escritor { f, pos: ini + 16, ini, v, s: som.then(ficha_som), t0: None }) }
    /// O video manda no comeco: som de antes do primeiro quadro fica de fora.
    pub fn por(&mut self, som: bool, p: &Pac) -> io::Result<()> {
        if self.t0.is_none() { if som || !p.chave { return Ok(()); } self.t0 = Some(p.t); }
        let t = p.t - self.t0.unwrap();
        let k = if som { match &mut self.s { Some(s) => s, None => return Ok(()) } } else { &mut self.v };
        if t < 0.0 { return Ok(()); }
        let mut q = (t * k.escala as f64).round() as i64;
        if let Some(u) = k.am.last() { q = q.max(u.t + 1); }
        self.f.write_all(&p.d)?;
        k.am.push(Am { off: self.pos, tam: p.d.len() as u32, t: q, comp: 0, chave: p.chave });
        k.fim = q + if som { 1024 } else { (k.escala / 60) as i64 };
        self.pos += p.d.len() as u64;
        Ok(())
    }
    pub fn fim(mut self) -> io::Result<f64> {
        if self.v.am.is_empty() { return Err(io::Error::other("nenhum quadro")); }
        let mut l = vec![&self.v];
        if let Some(s) = self.s.as_ref().filter(|s| !s.am.is_empty()) { l.push(s); }
        let m = moov(&l, 0);
        self.f.write_all(&m)?;
        self.f.seek(SeekFrom::Start(self.ini))?;
        self.f.write_all(&cab_mdat(self.pos - self.ini - 16))?;
        self.f.flush()?;
        Ok(self.v.fim as f64 / self.v.escala as f64)
    }
}
/// Monta um arquivo com o indice na frente (toca enquanto baixa). `dados` entrega cada amostra.
fn montar(p: &Path, trs: &mut [Trilha], mut dados: impl FnMut(usize, usize, &Am) -> io::Result<Arc<Vec<u8>>>) -> io::Result<()> {
    // intercala meio segundo de cada trilha
    let mut ordem = vec![];
    let mut k = vec![0usize; trs.len()];
    let mut ate = 0.5;
    while (0..trs.len()).any(|i| k[i] < trs[i].am.len()) { for i in 0..trs.len() { let (t, t0) = (&trs[i], trs[i].am.first().map_or(0, |a| a.t)); while k[i] < t.am.len() && ((t.am[k[i]].t - t0) as f64 / t.escala as f64) < ate { ordem.push((i, k[i])); k[i] += 1; } } ate += 0.5; }
    let velhas: Vec<Vec<Am>> = trs.iter().map(|t| t.am.clone()).collect();
    let mut pos = 0u64;
    for (i, j) in &ordem { let a = &mut trs[*i].am[*j]; a.off = pos; pos += a.tam as u64; }
    let l: Vec<&Trilha> = trs.iter().collect();
    let a = ftyp();
    let n = moov(&l, 0).len(); // co64: o tamanho nao muda com os lugares
    let m = moov(&l, (a.len() + n + 16) as u64);
    let mut f = BufWriter::with_capacity(1 << 20, File::create(p)?);
    f.write_all(&a)?; f.write_all(&m)?; f.write_all(&cab_mdat(pos))?;
    for (i, j) in ordem { let d = dados(i, j, &velhas[i][j])?; if d.len() != velhas[i][j].tam as usize { return Err(io::Error::other("arquivo mudou")); } f.write_all(&d)?; }
    f.flush()
}
/// Salva o que esta na memoria. `de`: instante exato do comeco (a imagem parte do quadro inteiro anterior, escondido).
pub fn salvar(p: &Path, mut v: Trilha, video: &[Pac], som: &[Pac], de: f64, fps: f64) -> io::Result<f64> {
    let i0 = video.iter().rposition(|x| x.chave && x.t <= de).or_else(|| video.iter().position(|x| x.chave)).ok_or(io::Error::other("nenhum quadro"))?;
    let video = &video[i0..];
    let (t0, de) = (video[0].t, de.max(video[0].t));
    let por = |t: &mut Trilha, l: &[Pac], ult: i64| { for x in l { let mut q = ((x.t - t0) * t.escala as f64).round() as i64; if let Some(u) = t.am.last() { q = q.max(u.t + 1); } t.am.push(Am { off: 0, tam: x.d.len() as u32, t: q, comp: 0, chave: x.chave }); } t.fim = t.am.last().map_or(0, |a| a.t + ult); };
    por(&mut v, video, (90000.0 / fps) as i64);
    v.pula = ((de - t0) * 90000.0).round() as i64;
    let i1 = som.iter().position(|x| x.t + 1024.0 / 48000.0 > de).unwrap_or(som.len());
    let som = &som[i1..];
    let mut l = vec![v];
    if !som.is_empty() { let mut s = ficha_som(); por(&mut s, som, 1024); s.pula = (((de - som[0].t) * 48000.0).round() as i64).max(0); l.push(s); }
    let dur = (l[0].fim - l[0].pula) as f64 / 90000.0;
    montar(p, &mut l, |i, j, _| Ok(if i == 0 { &video[j] } else { &som[j] }.d.clone()))?;
    Ok(dur)
}

// H.264 -------------------------------------------------------------------------
/// Separa as partes de um quadro (inicio 00 00 01).
fn partes(b: &[u8]) -> Vec<&[u8]> {
    let mut l = vec![]; let (mut i, mut ini) = (0, None);
    while i + 3 <= b.len() { if b[i] == 0 && b[i + 1] == 0 && b[i + 2] == 1 { if let Some(a) = ini { let mut f = i; while f > a && b[f - 1] == 0 { f -= 1; } l.push(&b[a..f]); } ini = Some(i + 3); i += 3; } else { i += 1; } }
    if let Some(a) = ini { if a < b.len() { l.push(&b[a..]); } }
    l
}
/// O quadro no formato do MP4, se e inteiro, e as fichas que vieram junto.
pub fn arrumar(b: &[u8], sps: &mut Vec<u8>, pps: &mut Vec<u8>) -> (Vec<u8>, bool) {
    let (mut o, mut ch) = (Vec::with_capacity(b.len() + 16), false);
    for n in partes(b) { if n.is_empty() { continue; } match n[0] & 31 { 7 if n.len() > 4 => *sps = n.to_vec(), 8 => *pps = n.to_vec(), 9 | 12 => {} t => { ch |= t == 5; o.extend((n.len() as u32).to_be_bytes()); o.extend(n); } } }
    (o, ch)
}

// leitura -------------------------------------------------------------------------
fn n4(b: &[u8], i: usize) -> u32 { b.get(i..i + 4).map_or(0, |x| u32::from_be_bytes(x.try_into().unwrap())) }
fn n8(b: &[u8], i: usize) -> u64 { b.get(i..i + 8).map_or(0, |x| u64::from_be_bytes(x.try_into().unwrap())) }
fn filhas(b: &[u8]) -> HashMap<[u8; 4], Vec<&[u8]>> { let mut m: HashMap<[u8; 4], Vec<&[u8]>> = HashMap::new(); let mut i = 0; while i + 8 <= b.len() { let t = n4(b, i) as usize; let f = if t == 0 { b.len() } else { i + t }; if t != 0 && t < 8 || f > b.len() { break; } m.entry(b[i + 4..i + 8].try_into().unwrap()).or_default().push(&b[i + 8..f]); i = f; } m }
/// Le o indice de um MP4 comum. Trilhas que nao sao de video ou som ficam de fora.
pub fn ler(p: &Path) -> io::Result<Vec<Trilha>> {
    let ruim = || io::Error::other("não é um MP4 que dá para cortar");
    let mut f = File::open(p)?;
    let total = f.metadata()?.len();
    let mut i = 0u64;
    let m = loop {
        if i + 8 > total { return Err(ruim()); }
        let mut c = [0u8; 16];
        f.seek(SeekFrom::Start(i))?; let _ = f.read(&mut c)?;
        let (mut t, mut h) = (n4(&c, 0) as u64, 8);
        if t == 1 { t = n8(&c, 8); h = 16; } else if t == 0 { t = total - i; }
        if t < h || i + t > total { return Err(ruim()); }
        if &c[4..8] == b"moov" { if t > 400 << 20 { return Err(ruim()); } let mut b = vec![0u8; (t - h) as usize]; f.seek(SeekFrom::Start(i + h))?; f.read_exact(&mut b)?; break b; }
        i += t;
    };
    let mut l = vec![];
    for tk in filhas(&m).get(b"trak").into_iter().flatten() {
        let um = |b: &[u8], n: &[u8; 4]| -> Option<Vec<u8>> { filhas(b).get(n).map(|v| v[0].to_vec()) };
        let t = (|| {
            let md = um(tk, b"mdia")?;
            let hd = um(&md, b"hdlr")?;
            let som = match hd.get(8..12)? { b"soun" => true, b"vide" => false, _ => return None };
            let mh = um(&md, b"mdhd")?;
            let escala = if mh[0] == 1 { n4(&mh, 20) } else { n4(&mh, 12) }.max(1);
            let st = um(&um(&md, b"minf")?, b"stbl")?;
            let g = |n: &[u8; 4]| um(&st, n);
            let (stts, stsz, stsc) = (g(b"stts")?, g(b"stsz")?, g(b"stsc")?);
            let n = n4(&stsz, 8) as usize;
            if n > 8_000_000 { return None; }
            let fixo = n4(&stsz, 4);
            let tam = |i: usize| if fixo != 0 { fixo } else { n4(&stsz, 12 + i * 4) };
            let bl: Vec<u64> = if let Some(c) = g(b"co64") { (0..n4(&c, 4) as usize).map_while(|i| (c.len() >= 16 + i * 8).then(|| n8(&c, 8 + i * 8))).collect() } else { let c = g(b"stco")?; (0..n4(&c, 4) as usize).map_while(|i| (c.len() >= 12 + i * 4).then(|| n4(&c, 8 + i * 4) as u64)).collect() };
            let mut am: Vec<Am> = Vec::with_capacity(n);
            let ns = n4(&stsc, 4) as usize;
            let mut s = 0;
            for (b, o) in bl.iter().enumerate() {
                while s + 1 < ns && n4(&stsc, 8 + (s + 1) * 12) as usize <= b + 1 { s += 1; }
                let mut off = *o;
                for _ in 0..n4(&stsc, 12 + s * 12) { if am.len() >= n { break; } let t = tam(am.len()); am.push(Am { off, tam: t, t: 0, comp: 0, chave: true }); off += t as u64; }
            }
            let (mut k, mut t) = (0, 0i64);
            for e in 0..n4(&stts, 4) as usize { for _ in 0..n4(&stts, 8 + e * 8) { if k >= am.len() { break; } am[k].t = t; t += n4(&stts, 12 + e * 8) as i64; k += 1; } }
            if let Some(c) = g(b"ctts") { let mut k = 0; for e in 0..n4(&c, 4) as usize { for _ in 0..n4(&c, 8 + e * 8) { if k >= am.len() { break; } am[k].comp = n4(&c, 12 + e * 8) as i32; k += 1; } } }
            if let Some(c) = g(b"stss") { for a in &mut am { a.chave = false; } for i in 0..n4(&c, 4) as usize { if let Some(a) = am.get_mut((n4(&c, 8 + i * 4) as usize).wrapping_sub(1)) { a.chave = true; } } }
            let ts = um(tk, b"tkhd")?;
            let x = ts.len().checked_sub(8)?;
            // o pedaco escondido no comeco, se houver
            let pula = um(tk, b"edts").and_then(|e| um(&e, b"elst")).map_or(0, |e| (0..n4(&e, 4) as usize).map(|i| if e[0] == 1 { n8(&e, 16 + i * 20) as i64 } else { n4(&e, 12 + i * 12) as i32 as i64 }).find(|v| *v >= 0).unwrap_or(0));
            let sd = g(b"stsd")?;
            (!am.is_empty()).then(|| Trilha { som, w: n4(&ts, x) >> 16, h: n4(&ts, x + 4) >> 16, escala, stsd: cx(b"stsd", &[&sd]), am, fim: t, pula })
        })();
        if let Some(t) = t { if l.iter().all(|x: &Trilha| x.som != t.som) { l.push(t); } }
    }
    l.sort_by_key(|t| t.som);
    if l.first().is_none_or(|t| t.som) { return Err(ruim()); }
    Ok(l)
}
pub fn duracao(l: &[Trilha]) -> f64 { l.first().map_or(0.0, |t| (t.fim - t.pula) as f64 / t.escala as f64) }
/// Corta de `a` ate `b` segundos sem recodificar: a qualidade e a mesma e leva um instante.
pub fn cortar(o: &Path, d: &Path, a: f64, b: f64, com_som: bool) -> io::Result<()> {
    let mut l = ler(o)?;
    if !com_som { l.retain(|t| !t.som); }
    let mut v0 = 0.0; // inicio real da imagem, para o som casar
    for t in &mut l {
        let e = t.escala as f64;
        let (ia, ib) = ((a * e).round() as i64 + t.pula, (b * e).round() as i64 + t.pula);
        let mostra = |x: &Am| x.t + x.comp as i64;
        let i0 = t.am.iter().rposition(|x| x.chave && mostra(x) <= ia).unwrap_or(0);
        let i1 = t.am.iter().rposition(|x| x.t < ib).map_or(t.am.len(), |i| i + 1).max(i0 + 1);
        // o que vem depois de b na ordem do arquivo mas aparece antes dele tambem entra
        t.fim = t.am.get(i1).map_or(t.fim, |x| x.t).min(ib.max(t.am[i1 - 1].t + 1));
        t.am = t.am[i0..i1].to_vec();
        t.pula = (ia - t.am[0].t).max(0);
        if !t.som { v0 = t.am[0].t as f64 / e; }
    }
    let _ = v0;
    let mut f = File::open(o)?;
    montar(d, &mut l, |_, _, x| { let mut b = vec![0u8; x.tam as usize]; f.seek(SeekFrom::Start(x.off))?; f.read_exact(&mut b)?; Ok(Arc::new(b)) })
}

#[cfg(test)]
mod prova {
    use super::*;
    use std::path::PathBuf;
    fn t(n: &str) -> PathBuf { PathBuf::from(std::env::var("MP4_T").unwrap()).join(n) }
    /// Le o fluxo cru do x264 e do AAC como se fosse o codificador.
    fn fluxo() -> (Trilha, Vec<Pac>, Vec<Pac>) {
        let b = std::fs::read(t("v.h264")).unwrap();
        let (mut sps, mut pps) = (vec![], vec![]);
        // cada quadro comeca num AUD
        let mut cortes: Vec<usize> = (0..b.len() - 5).filter(|i| b[*i..].starts_with(&[0, 0, 0, 1, 9])).collect(); cortes.push(b.len());
        let v: Vec<Pac> = cortes.windows(2).enumerate().map(|(k, c)| { let (d, chave) = arrumar(&b[c[0]..c[1]], &mut sps, &mut pps); Pac { t: 100.0 + k as f64 / 60.0, chave, d: Arc::new(d) } }).collect();
        let a = std::fs::read(t("a.aac")).unwrap();
        let (mut s, mut i) = (vec![], 0);
        while i + 7 < a.len() { let n = ((a[i + 3] as usize & 3) << 11) | (a[i + 4] as usize) << 3 | a[i + 5] as usize >> 5; s.push(Pac { t: 100.0 + s.len() as f64 * 1024.0 / 48000.0, chave: true, d: Arc::new(a[i + 7..i + n].to_vec()) }); i += n; }
        (ficha_video(640, 360, &sps, &pps), v, s)
    }
    #[test] fn tudo() {
        let (f, v, s) = fluxo();
        assert!(v.len() > 500 && s.len() > 400);
        let d = salvar(&t("clipe.mp4"), f.clone(), &v, &s, 103.4, 60.0).unwrap();
        assert!((d - 6.6).abs() < 0.05, "{d}");
        let mut e = Escritor::novo(&t("grava.mp4"), f, true).unwrap();
        let (mut i, mut j) = (3, 0); // comeca no meio: espera o quadro inteiro
        while i < v.len() || j < s.len() { if j >= s.len() || i < v.len() && v[i].t <= s[j].t { e.por(false, &v[i]).unwrap(); i += 1; } else { e.por(true, &s[j]).unwrap(); j += 1; } }
        e.fim().unwrap();
        cortar(&t("clipe.mp4"), &t("corte.mp4"), 2.25, 4.75, true).unwrap();
        cortar(&t("bf.mp4"), &t("corte_bf.mp4"), 1.5, 3.0, true).unwrap();
        cortar(&t("clipe.mp4"), &t("mudo.mp4"), 0.0, 99.0, false).unwrap();
        assert!((duracao(&ler(&t("corte.mp4")).unwrap()) - 2.5).abs() < 0.03);
        assert!(ler(&t("a.aac")).is_err());
    }
}
