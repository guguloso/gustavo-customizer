//! Escuta o som do PC por alguns segundos e descobre em que ponto do clipe a musica esta. Nada e gravado nem enviado.
use std::f32::consts::PI;
pub const FPS: f32 = 100.0; // quadros de impressao por segundo
const N: usize = 256;
const SALTO: usize = 80;
pub const FAIXAS: usize = 12;

/// Impressao do som: quanto a energia de cada faixa sobe ou desce. 8 kHz, mono.
pub fn impressao(s: &[f32]) -> Vec<[f32; FAIXAS]> {
    let jan: Vec<f32> = (0..N).map(|i| 0.5 - 0.5 * (2.0 * PI * i as f32 / N as f32).cos()).collect();
    let lim: Vec<usize> = (0..=FAIXAS).map(|k| (3.0 * (120.0f32 / 3.0).powf(k as f32 / FAIXAS as f32)).round() as usize).collect();
    let mut e: Vec<[f32; FAIXAS]> = vec![];
    let (mut re, mut im) = ([0f32; N], [0f32; N]);
    let mut p = 0;
    while p + N <= s.len() {
        for i in 0..N { re[i] = s[p + i] * jan[i]; im[i] = 0.0; }
        fft(&mut re, &mut im);
        let mut f = [0f32; FAIXAS];
        for (k, f) in f.iter_mut().enumerate() { *f = ((lim[k]..lim[k + 1].max(lim[k] + 1)).map(|i| re[i] * re[i] + im[i] * im[i]).sum::<f32>() + 1e-7).ln(); }
        e.push(f);
        p += SALTO;
    }
    // tira a media em volta: some a diferenca de volume e de equalizacao
    let v = 40usize;
    (0..e.len()).map(|t| { let (a, b) = (t.saturating_sub(v), (t + v).min(e.len())); let mut o = [0f32; FAIXAS]; for k in 0..FAIXAS { o[k] = e[t][k] - e[a..b].iter().map(|x| x[k]).sum::<f32>() / (b - a) as f32; } o }).collect()
}

fn fft(re: &mut [f32; N], im: &mut [f32; N]) {
    let mut j = 0;
    for i in 1..N { let mut b = N >> 1; while j & b != 0 { j ^= b; b >>= 1; } j |= b; if i < j { re.swap(i, j); im.swap(i, j); } }
    let mut l = 2;
    while l <= N {
        for i in (0..N).step_by(l) { for k in 0..l / 2 {
            let (s, c) = (-2.0 * PI * k as f32 / l as f32).sin_cos();
            let (a, b) = (i + k, i + k + l / 2);
            let (x, y) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
            re[b] = re[a] - x; im[b] = im[a] - y; re[a] += x; im[a] += y;
        } }
        l <<= 1;
    }
}

/// Procura o trecho no clipe. Devolve (segundo do clipe onde o trecho comeca, semelhanca 0 a 1, folga sobre o segundo lugar).
pub fn casar(clipe: &[[f32; FAIXAS]], trecho: &[[f32; FAIXAS]], de: f32, ate: f32) -> Option<(f32, f32, f32)> {
    let n = trecho.len();
    if n < 200 || clipe.len() < n { return None; }
    let nt = trecho.iter().flatten().map(|x| x * x).sum::<f32>().sqrt();
    if nt < 1.0 { return None; }
    let nota = |o: usize, passo: usize| { let (mut a, mut b) = (0f32, 0f32); for t in (0..n).step_by(passo) { for k in 0..FAIXAS { a += clipe[o + t][k] * trecho[t][k]; b += clipe[o + t][k] * clipe[o + t][k]; } } (a, b) };
    let nt4 = trecho.iter().step_by(4).flatten().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
    let (i, f) = (((de * FPS).max(0.0) as usize).min(clipe.len() - n), ((ate * FPS).max(0.0) as usize).min(clipe.len() - n));
    let v: Vec<(usize, f32)> = (i..=f).map(|o| { let (a, b) = nota(o, 4); (o, a / (nt4 * b.sqrt().max(1e-6))) }).collect();
    let m = v.iter().max_by(|a, b| a.1.total_cmp(&b.1))?.0;
    let fino: Vec<(usize, f32)> = (m.saturating_sub(4)..=(m + 4).min(clipe.len() - n)).map(|o| { let (a, b) = nota(o, 1); (o, a / (nt * b.sqrt().max(1e-6))) }).collect();
    let m = *fino.iter().max_by(|a, b| a.1.total_cmp(&b.1))?;
    let outro = v.iter().filter(|x| x.0.abs_diff(m.0) > 30).map(|x| x.1).fold(0.0, f32::max);
    Some((m.0 as f32 / FPS, m.1, m.1 - outro))
}

pub fn guardar(v: &[[f32; FAIXAS]]) -> Vec<u8> { v.iter().flatten().map(|x| (x * 12.0).round().clamp(-127.0, 127.0) as i8 as u8).collect() }
pub fn abrir(b: &[u8]) -> Vec<[f32; FAIXAS]> { b.chunks_exact(FAIXAS).map(|c| { let mut o = [0f32; FAIXAS]; for (o, c) in o.iter_mut().zip(c) { *o = *c as i8 as f32 / 12.0; } o }).collect() }
