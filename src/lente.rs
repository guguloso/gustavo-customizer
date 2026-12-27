//! Vidro que entorta o que esta atras, como uma lente: as bordas puxam a imagem, pegam luz e fazem uma sombra leve.
//! Tudo calculado ponto a ponto, so no pedaco que o vidro ocupa.
use crate::win::{self, Foto};
use std::sync::{atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}, Mutex};

/// `vira`: de cabeca para baixo, para a barra presa no alto da tela.
/// O contorno, em pontos da imagem de saida. `topo` diz onde o vidro comeca em cada coluna, entao ele pode ondular.
pub struct Forma<'a> { pub x0: f32, pub x1: f32, pub base: f32, pub topo: &'a [f32], pub canto: f32, pub vira: bool }
/// `tinta`: cor, segunda cor (vai aparecendo para a direita) e quanto ela cobre. `lente`: 0 a 1. `esc`: escala da tela. `sombra`: 0 a 1.
#[derive(Clone, Copy, PartialEq)] pub struct Vidro { pub tinta: (u32, u32, f32), pub lente: f32, pub brilho: f32, pub esc: f32, pub sombra: f32 }

/// Monta a imagem do vidro (`w` x `h`, transparencia ja aplicada). `o` e onde ela cai dentro da foto do que esta atras.
pub fn assar(f: &Foto, o: (i32, i32), w: usize, h: usize, q: &Forma, v: &Vidro, out: &mut Vec<u8>) {
    out.clear();
    out.resize(w * h * 4, 0);
    if q.topo.len() < w || q.x1 - q.x0 < 4.0 || f.w < 2 || f.h < 2 { return; }
    let e = v.esc;
    let (larg, puxa, somb) = (21.0 * e, 31.0 * e * v.lente, 11.0 * e);
    let (cx, mx) = ((q.x0 + q.x1) / 2.0, (q.x1 - q.x0) / 2.0);
    let c3 = |c: u32| [(c & 255) as f32, (c >> 8 & 255) as f32, (c >> 16 & 255) as f32];
    let (t1, t2, ta) = (c3(v.tinta.0), c3(v.tinta.1), v.tinta.2);
    let (fw, fh) = (f.w as usize, f.h as usize);
    let px = &f.px[..];
    let pega = |x: f32, y: f32, k: usize| -> f32 {
        let (x, y) = (x.clamp(0.0, fw as f32 - 1.001), y.clamp(0.0, fh as f32 - 1.001));
        let (i, j) = (x as usize, y as usize);
        let (a, b) = (x - i as f32, y - j as f32);
        let p = |i: usize, j: usize| px[(j * fw + i) * 4 + k] as f32;
        (p(i, j) * (1.0 - a) + p(i + 1, j) * a) * (1.0 - b) + (p(i, j + 1) * (1.0 - a) + p(i + 1, j + 1) * a) * b
    };
    // inclinacao do topo em cada coluna
    let inc: Vec<f32> = (0..w).map(|x| (q.topo[(x + 1).min(w - 1)] - q.topo[x.saturating_sub(1)]) / 2.0).collect();
    let (xi, xf) = (((q.x0 - somb).floor().max(0.0)) as usize, ((q.x1 + somb).ceil().max(0.0) as usize).min(w));
    for x in xi..xf {
        let t = q.topo[x];
        let hh = ((q.base - t) / 2.0).max(1.0);
        let cy = t + hh;
        let z = q.canto.min(hh).min(mx);
        let s = inc[x];
        let nn = (1.0 + s * s).sqrt();
        let qx = (x as f32 + 0.5 - cx).abs() - mx + z;
        let sx = if (x as f32) < cx { -1.0 } else { 1.0 };
        let g = ((x as f32 - q.x0) / (q.x1 - q.x0)).clamp(0.0, 1.0);
        let tin = [t1[0] + (t2[0] - t1[0]) * g, t1[1] + (t2[1] - t1[1]) * g, t1[2] + (t2[2] - t1[2]) * g];
        let (yi, yf) = (((t - somb).floor().max(0.0)) as usize, ((q.base + somb).ceil().max(0.0) as usize).min(h));
        for y in yi..yf {
            let py = y as f32 + 0.5 - cy;
            let qy = py.abs() - hh + z;
            let sy = if py < 0.0 { -1.0 } else { 1.0 };
            // distancia ate a borda (positiva por dentro) e para onde ela aponta
            let (mut d, mut nx, mut ny) = if qx > 0.0 && qy > 0.0 { let l = (qx * qx + qy * qy).sqrt(); (z - l, sx * qx / l, sy * qy / l) } else if qx > qy { (z - qx, sx, 0.0) } else { (z - qy, 0.0, sy) };
            if ny < 0.0 && s != 0.0 { d /= 1.0 + (nn - 1.0) * -ny; let k = -ny; nx += s * k; let l = (nx * nx + ny * ny).sqrt().max(0.001); nx /= l; ny /= l; }
            let a = (d + 0.5).clamp(0.0, 1.0);
            let sm = if d < 0.5 { let k = (1.0 + d / somb).clamp(0.0, 1.0); k * k * 0.3 * v.sombra } else { 0.0 };
            let (yr, ny) = if q.vira { (h - 1 - y, -ny) } else { (y, ny) };
            let i = (yr * w + x) * 4;
            if a <= 0.0 { out[i + 3] = (sm * 255.0) as u8; continue; }
            let (fx, fy) = ((x as i32 + o.0) as f32, (yr as i32 + o.1) as f32);
            let mut c = [0f32; 3];
            if d < larg && puxa > 0.0 {
                let k = 1.0 - (d.max(0.0) / larg);
                let r = puxa * (1.0 - (1.0 - k * k).max(0.0).sqrt());
                for (n, (c, m)) in c.iter_mut().zip([1.07, 1.0, 0.93]).enumerate() { *c = pega(fx - nx * r * m, fy - ny * r * m, n); } // cada cor entorta um pouco diferente
            } else {
                let j = (fy.clamp(0.0, fh as f32 - 1.0) as usize * fw + fx.clamp(0.0, fw as f32 - 1.0) as usize) * 4;
                for n in 0..3 { c[n] = px[j + n] as f32; }
            }
            let alto = (1.0 - (y as f32 - t) / (q.base - t)).clamp(0.0, 1.0);
            let alto = if q.vira { 1.0 - alto } else { alto };
            let luz = -(nx * 0.45 + ny * 0.89);
            let fio = (1.0 - (d - 0.9 * e).abs() / (1.1 * e)).clamp(0.0, 1.0) * (0.2 + 0.5 * luz.max(0.0) + 0.24 * (-luz).max(0.0));
            let dentro = (1.0 - d / larg).clamp(0.0, 1.0).powi(3) * 0.13 * luz.max(0.0);
            let br = ((fio + dentro + 0.05 * alto) * v.brilho).min(1.0);
            for n in 0..3 { let b = c[n] * (1.0 - ta) + tin[n] * ta; out[i + n] = ((b + (255.0 - b) * br) * a) as u8; }
            out[i + 3] = ((a + (1.0 - a) * sm) * 255.0) as u8;
        }
    }
}
/// Um cartao comum: retangulo de cantos redondos do tamanho da imagem.
pub fn cartao(f: &Foto, o: (i32, i32), w: usize, h: usize, borda: f32, canto: f32, v: &Vidro) -> Vec<u8> {
    let (mut out, topo) = (vec![], vec![borda; w]);
    assar(f, o, w, h, &Forma { x0: borda, x1: w as f32 - borda, base: h as f32 - borda, topo: &topo, canto, vira: false }, v, &mut out);
    out
}
/// Gira a foto para as contas de uma barra em pe: x corre para baixo na tela e y cresce ate a borda. `esq`: a borda e a da esquerda.
pub fn deitar(f: &Foto, esq: bool) -> Foto { Foto { px: girar(&f.px, f.w as usize, f.h as usize, esq).into(), w: f.h, h: f.w } }
/// Troca linhas por colunas.
fn girar(px: &[u8], w: usize, h: usize, esq: bool) -> Vec<u8> {
    let mut o = vec![0u8; w * h * 4];
    for y in 0..h { for x in 0..w { let j = if esq { w - 1 - x } else { x }; let (a, b) = ((y * w + x) * 4, (j * h + y) * 4); o[b..b + 4].copy_from_slice(&px[a..a + 4]); } }
    o
}
/// O contrario: do deitado (`w` ao longo, `h` ate a borda) para a tela, `h` de largura e `w` de altura.
pub fn levantar(px: &[u8], w: usize, h: usize, esq: bool) -> Vec<u8> {
    let mut o = vec![0u8; w * h * 4];
    for y in 0..h { let x = if esq { h - 1 - y } else { y }; for k in 0..w { let (a, b) = ((y * w + k) * 4, (k * h + x) * 4); o[b..b + 4].copy_from_slice(&px[a..a + 4]); } }
    o
}
/// Desfoque leve sem perder o tamanho da foto.
pub fn suave(f: &Foto, raio: usize) -> Foto {
    if raio == 0 || f.w < 4 || f.h < 4 { return f.clone(); }
    let (w, h) = (f.w as usize, f.h as usize);
    let mut a = f.px.to_vec();
    let mut b = vec![0u8; a.len()];
    let d = (2 * raio + 1) as u32;
    for _ in 0..2 {
        for (n, m, pn, pm) in [(h, w, w, 1usize), (w, h, 1usize, w)] {
            for l in 0..n {
                let p = |i: isize| (l * pn + i.clamp(0, m as isize - 1) as usize * pm) * 4;
                let mut s = [0u32; 3];
                for i in -(raio as isize)..=raio as isize { let p = p(i); for k in 0..3 { s[k] += a[p + k] as u32; } }
                for i in 0..m as isize {
                    let o = p(i);
                    for k in 0..3 { b[o + k] = (s[k] / d) as u8; }
                    let (e, q) = (p(i + raio as isize + 1), p(i - raio as isize));
                    for k in 0..3 { s[k] = s[k] + a[e + k] as u32 - a[q + k] as u32; }
                }
            }
            std::mem::swap(&mut a, &mut b);
        }
    }
    Foto { px: a.into(), w: f.w, h: f.h }
}

// o papel de parede, para o vidro dos widgets ------------------------------------------
static PAPEL: Mutex<Option<(u32, Foto)>> = Mutex::new(None);
static LENDO: AtomicBool = AtomicBool::new(false);
static VEZ: AtomicU32 = AtomicU32::new(0);
static VISTO: Mutex<String> = Mutex::new(String::new());
/// O papel de parede do tamanho da tela. Le em outra linha; enquanto isso devolve o que ja tinha.
pub fn mesa() -> Option<(u32, Foto)> { PAPEL.lock().unwrap().clone() }
/// Olha se o papel mudou. Barato: so confere o nome e a hora do arquivo.
pub fn olhar_mesa() {
    let Some(a) = crate::reg::sz(crate::reg::Raiz::U, r"Control Panel\Desktop", "WallPaper").filter(|a| !a.is_empty()) else { return };
    let t = win::principal();
    let (w, h) = (t.right - t.left, t.bottom - t.top);
    let k = format!("{a}|{w}x{h}|{:?}", std::fs::metadata(&a).and_then(|m| m.modified()).ok());
    if *VISTO.lock().unwrap() == k || LENDO.swap(true, Relaxed) { return; }
    *VISTO.lock().unwrap() = k;
    std::thread::spawn(move || {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let f = crate::ui::Ui::novo().ok().and_then(|u| u.abrir_pontos(Some(&a), &[]));
        if let Some(f) = f { let f = suave(&cobrir(&f, w, h), 3); *PAPEL.lock().unwrap() = Some((VEZ.fetch_add(1, Relaxed) + 1, f)); }
        LENDO.store(false, Relaxed);
    });
}
/// Estica para cobrir a tela inteira, cortando o que sobra, como o Windows faz.
fn cobrir(f: &Foto, w: i32, h: i32) -> Foto {
    if (f.w, f.h) == (w, h) { return f.clone(); }
    let e = (w as f32 / f.w as f32).max(h as f32 / f.h as f32);
    let (ox, oy) = ((f.w as f32 - w as f32 / e) / 2.0, (f.h as f32 - h as f32 / e) / 2.0);
    let mut o = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h { let j = ((y as f32 / e + oy) as i32).clamp(0, f.h - 1); for x in 0..w { let i = ((x as f32 / e + ox) as i32).clamp(0, f.w - 1); let p = ((j * f.w + i) * 4) as usize; o.extend_from_slice(&f.px[p..p + 4]); } }
    Foto { px: o.into(), w, h }
}
