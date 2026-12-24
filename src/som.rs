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

/// Grava o que o PC esta tocando por `seg`. Devolve (som a 8 kHz, instante do primeiro som em segundos do relogio).
/// `olha` recebe o que ja foi ouvido cada vez que passa de uma das `marcas` (segundos); devolver `true` encerra.
pub fn escutar(marcas: &[f32], vivo: &dyn Fn() -> bool, olha: &mut dyn FnMut(&[f32], f64) -> bool) -> Result<(), String> {
    let seg = marcas.last().copied().unwrap_or(5.0);
    let mut k = 0;
    use windows::Win32::Media::Audio::*;
    use windows::Win32::System::Com::*;
    let mut f = || -> windows::core::Result<()> { unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let c: IAudioClient = en.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
        let pf = c.GetMixFormat()?;
        let fm = std::ptr::read_unaligned(pf);
        let (can, taxa, bits) = (fm.nChannels as usize, fm.nSamplesPerSec as f64, fm.wBitsPerSample);
        c.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 10_000_000, 0, pf, None)?;
        CoTaskMemFree(Some(pf as *const _));
        let g: IAudioCaptureClient = c.GetService()?;
        c.Start()?;
        let (mut out, mut ini) = (vec![], None::<f64>);
        let (mut soma, mut q, mut fase) = (0f32, 0f32, 0f64);
        let fim = agora() + seg as f64 + 1.5;
        while agora() < fim && (out.len() as f32) < seg * 8000.0 && vivo() {
            std::thread::sleep(std::time::Duration::from_millis(20));
            while g.GetNextPacketSize()? > 0 {
                let (mut p, mut n, mut fl, mut t) = (std::ptr::null_mut(), 0u32, 0u32, 0u64);
                g.GetBuffer(&mut p, &mut n, &mut fl, None, Some(&mut t))?;
                let qt = t as f64 / 1e7;
                match ini { None => ini = Some(qt), Some(i) => { let falta = qt - i - (out.len() as f64 / 8000.0); if falta > 0.03 && falta < 5.0 { out.resize(out.len() + (falta * 8000.0) as usize, 0.0); } } } // silencio nao gera pacote
                for k in 0..n as usize {
                    let mut v = 0f32;
                    if fl & 2 == 0 { for ch in 0..can.min(2) { v += match bits { 32 => *(p as *const f32).add(k * can + ch), 16 => *(p as *const i16).add(k * can + ch) as f32 / 32768.0, _ => 0.0 }; } }
                    soma += v; q += 1.0; fase += 8000.0 / taxa;
                    if fase >= 1.0 { out.push(soma / q); soma = 0.0; q = 0.0; fase -= 1.0; }
                }
                g.ReleaseBuffer(n)?;
            }
            if k < marcas.len() && out.len() as f32 >= marcas[k] * 8000.0 { k += 1; if olha(&out, ini.unwrap_or(0.0)) { break; } }
        }
        let _ = c.Stop();
        Ok(())
    } };
    f().map_err(|e| e.message())
}

/// Segundos do relogio de precisao do Windows, o mesmo que marca o som.
pub fn agora() -> f64 {
    use windows::Win32::System::Performance::*;
    let (mut f, mut c) = (0i64, 0i64);
    unsafe { let _ = QueryPerformanceFrequency(&mut f); let _ = QueryPerformanceCounter(&mut c); }
    c as f64 / f.max(1) as f64
}

pub fn guardar(v: &[[f32; FAIXAS]]) -> Vec<u8> { v.iter().flatten().map(|x| (x * 12.0).round().clamp(-127.0, 127.0) as i8 as u8).collect() }
/// Impressao do som de um video, feita uma vez e guardada. `None`: o video nao tem som.
pub fn do_video(p: &std::path::Path) -> Option<Vec<[f32; FAIXAS]>> {
    if let Ok(b) = std::fs::read(p.with_extension("som")) { if b.len() > FAIXAS * 200 { return Some(abrir(&b)); } }
    let m = std::fs::metadata(p).ok()?;
    let d = crate::ajustes::dados().join("clipes_som");
    let _ = std::fs::create_dir_all(&d);
    let g = d.join(format!("{:016x}", crate::ui::id(&format!("{}{}", p.display(), m.len()))));
    if let Ok(b) = std::fs::read(&g) { return (b.len() > FAIXAS * 200).then(|| abrir(&b)); }
    let l = crate::tocador::Som::novo(p).ok();
    let mut out: Vec<f32> = vec![];
    if let Some(l) = &l {
        let (mut soma, mut q, mut fase, passo) = (0f32, 0f32, 0f64, 8000.0 / l.taxa as f64);
        let mut pri = true;
        while let Some((t, v)) = l.proximo() {
            if pri { pri = false; if t > 0.0 && t < 30.0 { out.resize((t * 8000.0) as usize, 0.0); } } // o som pode comecar depois da imagem
            for c in v.chunks_exact(l.can) { soma += c[0] + c[1.min(l.can - 1)]; q += 1.0; fase += passo; if fase >= 1.0 { out.push(soma / q); soma = 0.0; q = 0.0; fase -= 1.0; } }
            if out.len() > 8000 * 1500 { break; }
        }
    }
    let i = impressao(&out);
    let _ = std::fs::write(&g, guardar(&i)); // vazio tambem fica anotado, para nao tentar toda vez
    (i.len() > 200).then_some(i)
}
pub fn abrir(b: &[u8]) -> Vec<[f32; FAIXAS]> { b.chunks_exact(FAIXAS).map(|c| { let mut o = [0f32; FAIXAS]; for (o, c) in o.iter_mut().zip(c) { *o = *c as i8 as f32 / 12.0; } o }).collect() }
