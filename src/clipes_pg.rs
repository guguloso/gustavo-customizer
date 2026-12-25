//! Pagina "Clipes": a galeria, o editor e os ajustes do que fica guardado.
use super::*;
use crate::acoes::{insistir, para_lixeira};
use crate::{clipador, mp4, tocador::{Som, Tocador}, video::{Leitor, Quadro}};
use std::path::{Path, PathBuf};

use windows::core::Interface;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;

#[derive(Clone)]
pub struct Video { arq: PathBuf, jogo: String, nome: String, hora: u64, tam: u64, dur: f64, mini: String }
pub enum CMsg { Lista(Vec<Video>), Tira(PathBuf, usize, Quadro), Menor(Result<PathBuf, String>), Cortou(Result<PathBuf, String>) }
type Bit = (usize, ID2D1Bitmap); // de qual superficie e
struct Ed { v: Video, t: Option<Tocador>, q: Option<Quadro>, b: Option<Bit>, tira: Vec<Option<Quadro>>, tb: Vec<Option<Bit>>, a: f64, z: f64, som: bool, vol: f32, prop: f32, pausou: bool }
#[derive(Default)]
pub struct Clp { l: Option<Vec<Video>>, lendo: bool, ed: Option<Ed>, so: usize, jogo: String, copiar: Option<PathBuf>, assinatura: u64 }

fn arq_fav() -> PathBuf { ajustes::dados().join("clipes_fav.json") }
fn favs() -> Vec<String> { std::fs::read_to_string(arq_fav()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
fn tempo(t: f64, fino: bool) -> String { let s = t.max(0.0); let m = (s / 60.0) as u64; if fino { format!("{m}:{:05.2}", s - m as f64 * 60.0).replace('.', ",") } else { format!("{m}:{:02}", (s % 60.0) as u64) } }
fn ha(h: u64) -> String { let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()).saturating_sub(h); match n { 0..=89 => "agora".into(), 90..=5399 => format!("há {} min", n / 60), 5400..=86399 => format!("há {} h", n / 3600), 86400..=172799 => "ontem".into(), _ => format!("há {} dias", n / 86400) } }
fn livre(d: &Path, n: &str) -> PathBuf { (1..).map(|k| d.join(if k == 1 { format!("{n}.mp4") } else { format!("{n} {k}.mp4") })).find(|p| !p.exists()).unwrap() }
/// Todos os videos: a pasta de clipes (uma pasta por jogo) e as gravacoes da tela.
fn juntar(c: &Value) -> Vec<(PathBuf, String)> {
    let mut l = vec![];
    let mp = |p: &Path| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("mp4"));
    let raiz = clipador::pasta(c);
    for e in std::fs::read_dir(&raiz).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() { let n = e.file_name().to_string_lossy().into_owned(); l.extend(std::fs::read_dir(&p).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| mp(p)).map(|p| (p, n.clone()))); } else if mp(&p) { l.push((p, "Clipes".into())); }
    }
    l.extend(std::fs::read_dir(captura::pasta(c, true)).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file() && mp(p)).map(|p| (p, "Gravações".to_string())));
    l
}
/// A da tela primeiro, com o numero dela, e so as menores que ela.
pub fn resolucoes() -> Vec<(i64, String)> { let h = unsafe { GetSystemMetrics(SM_CYSCREEN) }; let mut l = vec![(0, format!("{h}p (sua tela)"))]; for k in [1440, 1080, 720, 480] { if k < h { l.push((k as i64, format!("{k}p"))); } } l }
fn assinar(c: &Value) -> u64 { juntar(c).iter().fold(7u64, |h, (p, _)| h.wrapping_mul(31).wrapping_add(id(&p.to_string_lossy()))) }
fn ler_lista(c: &Value, cor: &Correio) {
    let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
    let dm = ajustes::dados().join("clipes_mini");
    let _ = std::fs::create_dir_all(&dm);
    let mut l: Vec<Video> = juntar(c).into_iter().filter_map(|(p, jogo)| {
        let m = std::fs::metadata(&p).ok().filter(|m| m.len() > 0)?;
        let hora = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
        let mini = dm.join(format!("{:016x}.jpg", id(&format!("{}{}{hora}", p.display(), m.len()))));
        Some(Video { nome: p.file_stem()?.to_string_lossy().into(), jogo, hora, tam: m.len(), dur: mp4::ler(&p).map_or(0.0, |l| mp4::duracao(&l)), mini: mini.to_string_lossy().into(), arq: p })
    }).collect();
    l.sort_by_key(|v| std::cmp::Reverse(v.hora));
    // miniaturas de videos que nao existem mais
    for e in std::fs::read_dir(&dm).into_iter().flatten().flatten() { let p = e.path().to_string_lossy().into_owned(); if !l.iter().any(|v| v.mini == p) { let _ = std::fs::remove_file(p); } }
    let falta: Vec<Video> = l.iter().filter(|v| !Path::new(&v.mini).exists()).cloned().collect();
    cor.manda(Msg::Clipes(CMsg::Lista(l.clone())));
    for (k, v) in falta.iter().enumerate() {
        let Ok(r) = Leitor::novo(&v.arq) else { continue };
        r.ir(r.dur * 0.4);
        if let Some(b) = r.proximo().and_then(|(_, s)| r.quadro(&s, 480, 270)).and_then(|q| captura::codificar(&q.px, 480, 270, true).ok()) { let _ = std::fs::write(&v.mini, b); }
        if k % 3 == 2 || k + 1 == falta.len() { cor.manda(Msg::Clipes(CMsg::Lista(l.clone()))); }
    }
}
/// Refaz o trecho em tamanho e taxa menores, para caber em `mb` (o limite gratis do Discord e 10 MB).
fn menor(o: &Path, a: f64, z: f64, som: bool, mb: f64, diz: &dyn Fn(u32)) -> Result<PathBuf, String> {
    use crate::gravador::{para_nv12, Saida};
    let er = |e: windows::core::Error| e.message();
    unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
    let l = Leitor::novo(o).map_err(er)?;
    let dv = crate::tocador::desvio(o, l.dur);
    let dur = (z - a).max(0.2);
    let aud = if som { Som::novo(o).ok() } else { None };
    let total = mb * 8.0 * 1048576.0 * 0.93 / dur;
    let taxa = (total - if aud.is_some() { 200_000.0 } else { 0.0 }).clamp(250_000.0, 12e6);
    let alt = if taxa > 5.5e6 { 1080 } else if taxa > 2.2e6 { 720 } else if taxa > 0.9e6 { 480 } else { 360 }.min(l.h) & !1;
    let lar = ((l.w * alt / l.h.max(1)) & !1).max(64);
    let fps = if taxa > 5.5e6 { 60 } else { 30u32 };
    let mut d = livre(o.parent().unwrap_or(Path::new(".")), &format!("{} (leve)", o.file_stem().unwrap_or_default().to_string_lossy()));
    let nova = |d: &Path, placa: bool| Saida::nova(d, lar as u32, alt as u32, fps, taxa as u32, aud.is_some(), placa);
    let s = match nova(&d, true) { Ok(s) => s, Err(_) => {
        let _ = std::fs::remove_file(&d); // se o Windows ainda segura o arquivo da primeira tentativa, usa outro nome
        let v = d.clone();
        d = livre(o.parent().unwrap_or(Path::new(".")), &format!("{} (leve)", o.file_stem().unwrap_or_default().to_string_lossy()));
        match nova(&d, false) { Ok(s) => { if v != d { let _ = std::fs::remove_file(&v); } s } Err(e) => { let _ = std::fs::remove_file(&d); let _ = std::fs::remove_file(&v); return Err(if e.code() == windows::Win32::Media::MediaFoundation::MF_E_TOPO_CODEC_NOT_FOUND { "este Windows não tem o codificador de vídeo".into() } else { er(e) }); } }
    } };
    let foi = (|| -> windows::core::Result<()> {
        l.ir(a + dv);
        let aud = aud.as_ref().filter(|_| s.a.is_some());
        if let Some(x) = aud { x.ir(a + dv); }
        let (mut n, mut ns, mut fila, mut fase, mut fim) = (0u32, 0usize, Vec::<f32>::new(), 0f64, false);
        let (mut at, mut px): (Option<(f64, _)>, Option<Vec<u8>>) = (l.proximo(), None);
        let quant = (dur * fps as f64).ceil() as u32;
        while n < quant {
            let t = n as f64 / fps as f64;
            // o quadro que estava na tela nesse instante
            let mut q = None;
            while let Some((qt, _)) = &at { if *qt > a + dv + t + 0.004 && (px.is_some() || q.is_some()) { break; } q = at.take(); at = l.proximo(); if q.as_ref().is_some_and(|x: &(f64, _)| x.0 > a + dv + t) { break; } }
            if let Some((_, q)) = q { if let Some(q) = l.quadro(&q, lar, alt) { let mut o = vec![0u8; lar * alt * 3 / 2]; para_nv12(&q.px, lar, alt, &mut o); px = Some(o); } }
            let Some(p) = &px else { break };
            s.por(s.v, t, 1.0 / fps as f64, p.len(), |o| o.copy_from_slice(p))?;
            n += 1;
            if let (Some(x), Some(i)) = (aud, s.a) {
                let ate = (n as f64 / fps as f64 * 48000.0) as usize;
                let passo = x.taxa as f64 / 48000.0;
                while ns + fila.len() / 2 < ate && !fim {
                    match x.proximo() { None => fim = true, Some((qt, v)) => {
                        let m = v.len() / x.can;
                        let pula = if ns == 0 && fila.is_empty() { ((a + dv - qt) * x.taxa as f64).max(0.0) } else { fase };
                        let mut f = pula;
                        while (f as usize) < m { let k = f as usize * x.can; fila.push(v[k]); fila.push(v[k + 1.min(x.can - 1)]); f += passo; }
                        fase = f - m as f64;
                        if ns == 0 && fila.is_empty() { fase = 0.0; }
                    } }
                }
                let k = ate - ns;
                fila.resize(fila.len().max(k * 2), 0.0);
                s.por(i, ns as f64 / 48000.0, k as f64 / 48000.0, k * 4, |o| for (d, v) in o.chunks_exact_mut(2).zip(fila.drain(..k * 2)) { d.copy_from_slice(&((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()); })?;
                ns = ate;
            }
            if n % fps == 0 { diz(n * 100 / quant); }
        }
        unsafe { s.w.Finalize() }
    })();
    if let Err(e) = foi { drop(s); let _ = std::fs::remove_file(&d); return Err(er(e)); }
    Ok(d)
}
impl App {
    pub fn clp_sair(&mut self) { self.clp.ed = None; self.campos.remove("clp_nome"); }
    pub fn clp_entrar(&mut self) { self.clp_ler(); }
    fn clp_ler(&mut self) { if self.clp.lendo { return; } self.clp.lendo = true; let c = self.pcfg.clone(); self.clp.assinatura = assinar(&c); self.cor.fundo(move |cor| ler_lista(&c, cor)); }
    pub fn clp_tique(&mut self) -> bool { if self.volta % 3 == 0 && !self.clp.lendo && self.clp.ed.is_none() && self.aba == 0 && assinar(&self.pcfg) != self.clp.assinatura { self.clp_ler(); } true }
    pub fn clp_chegou(&mut self, m: CMsg) {
        match m {
            CMsg::Lista(l) => { self.clp.l = Some(l); self.clp.lendo = false; self.refoto = true; }
            CMsg::Tira(p, k, q) => if let Some(e) = self.clp.ed.as_mut().filter(|e| e.v.arq == p) { if let Some(x) = e.tira.get_mut(k) { *x = Some(q); } },
            CMsg::Cortou(r) => { self.ocupado = None; match r { Ok(p) => { self.dizer(format!("Salvo: {}", p.file_name().unwrap_or_default().to_string_lossy()), true); self.clp_ler(); } Err(e) => self.dizer(format!("Não cortou: {e}"), false) } }
            CMsg::Menor(r) => { self.ocupado = None; match r { Ok(p) => { self.dizer(format!("Pronto e copiado ({}). Cole no Discord com Ctrl+V", gb(std::fs::metadata(&p).map_or(0, |m| m.len()))), true); self.clp.copiar = Some(p); self.clp_ler(); } Err(e) => self.dizer(format!("Não deu para diminuir: {e}"), false) } }
        }
    }
    pub fn clp_tecla(&mut self, k: u16) -> bool {
        if self.pg != Clipes || self.modal.is_some() { return false; }
        let Some(e) = &mut self.clp.ed else { return false };
        let Some(t) = &e.t else { return false };
        match k {
            0x20 => t.tocar(!t.tocando()),
            0x25 | 0x27 => { t.tocar(false); t.ir(t.pos() + if k == 0x25 { -1.0 } else { 1.0 } / 60.0); }
            0x49 => { e.a = t.pos().min(e.z - 0.2).max(0.0); t.trecho(e.a, e.z); }
            0x4f => { e.z = t.pos().max(e.a + 0.2).min(t.dur); t.trecho(e.a, e.z); }
            0x1b => { self.clp_sair(); self.clp_ler(); }
            _ => return false,
        }
        true
    }
    pub fn clp_apagar(&mut self, p: PathBuf) {
        self.clp.ed = None; // solta o arquivo
        self.campos.remove("clp_nome");
        std::thread::sleep(std::time::Duration::from_millis(120));
        let ok = insistir(|| if para_lixeira(&p) { Ok(()) } else { Err(std::io::Error::other("em uso")) }).is_ok();
        self.dizer(if ok { "Foi para a Lixeira".into() } else { "Não apagou. O arquivo está aberto em outro programa?".into() }, ok);
        if ok { if let Some(l) = &mut self.clp.l { l.retain(|v| v.arq != p); } }
        self.clp_ler();
    }
    fn clp_abrir(&mut self, v: Video) {
        const N: usize = 14;
        let (lw, lh) = Leitor::novo(&v.arq).map_or((16, 9), |l| (l.w.max(1), l.h.max(1)));
        let pw = lw.min(1280) & !1;
        let ph = ((lh * pw / lw) & !1).max(2);
        let c = self.cor.clone();
        let t = match Tocador::novo(&v.arq, pw, ph, move || c.manda(Msg::Acorda)) { Ok(t) => { t.tocar(true); Some(t) } Err(e) => { self.dizer(format!("Este vídeo não abriu: {e}"), false); None } };
        let dur = t.as_ref().map_or(v.dur, |t| t.dur);
        let p = v.arq.clone();
        self.cor.fundo(move |c| {
            unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
            let Ok(l) = Leitor::novo(&p) else { return };
            for k in 0..N { l.ir(l.dur * (k as f64 + 0.5) / N as f64); if let Some(q) = l.proximo().and_then(|(_, s)| l.quadro(&s, 128, 108)) { c.manda(Msg::Clipes(CMsg::Tira(p.clone(), k, q))); } }
        });
        self.campos.insert("clp_nome", v.nome.clone());
        self.clp.ed = Some(Ed { v, t, q: None, b: None, tira: (0..N).map(|_| None).collect(), tb: (0..N).map(|_| None).collect(), a: 0.0, z: dur, som: true, vol: 1.0, prop: lw as f32 / lh as f32, pausou: false });
        self.rol.insert(Clipes, (0.0, 0.0));
        self.outra = true;
    }

    pub fn p_clipes(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        if let Some(p) = self.clp.copiar.take() { captura::copiar_arquivo(crate::hwnd(), &p); }
        if self.clp.ed.is_some() { return self.clp_editor(u, x, y, w); }
        let mut y = self.titulo(u, x, y, w, "Clipes", ["Aperte o atalho depois da jogada e os últimos segundos viram um vídeo. Aqui você corta, renomeia e manda.", "O que fica guardado enquanto você joga. Nada sai do seu PC."][self.aba.min(1)]);
        y = self.abas(u, x, y, &["Meus clipes", "Ajustes"]);
        if self.aba == 0 { self.clp_galeria(u, x, y, w) } else { self.clp_ajustes(u, x, y, w) }
    }
    fn clp_estado(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let on = self.pcfg["gr_on"] == true;
        let e = clipador::estado();
        let tecla = fundo::nome(fundo::tecla(&self.pcfg, "clipe"));
        let (t, d, c) = if !on { ("Clipes desligados".to_string(), "Guarda os últimos segundos na memória. Só vira arquivo com o atalho".to_string(), 0x8e8e93) }
            else if let Some(x) = e["erro"].as_str() { ("Não deu para gravar neste PC".into(), x.to_string(), AMARELO) }
            else if e["grava"] == true { (format!("Guardando os últimos {:.0} s", e["seg"].as_f64().unwrap_or(0.0)), format!("Aperte {tecla} para salvar · usando {} MB de memória", e["mb"]), VERMELHO) }
            else if clipador::aj(&self.pcfg).jogos { ("Esperando um jogo".into(), format!("Começa sozinho quando um jogo ocupar a tela · {tecla} salva"), VERDE) }
            else { ("Começando...".into(), "Leva alguns segundos".into(), AMARELO) };
        self.cartao(u, x, y, w, 72.0);
        let p = if e["grava"] == true && on { 0.55 + 0.45 * (crate::som::agora() * 2.4).sin().abs() as f32 } else { 1.0 };
        u.bola(x + 30.0, y + 36.0, 13.0, Cor(c, 0.18)); u.bola(x + 30.0, y + 36.0, 6.0, Cor(c, p));
        u.txt(r(x + 58.0, y + 16.0, w - 250.0, 20.0), &t, 14.0, 600, Cor(BR, 0.96), Al::E);
        u.txt(r(x + 58.0, y + 37.0, w - 250.0, 18.0), &d, 12.0, 400, Cor(BR, 0.58), Al::E);
        if on && u.botao(r(x + w - 178.0, y + 20.0, 96.0, 32.0), "Clipar", 1, e["grava"] == true) { clipador::clipar(); }
        if u.chave(id("gr_on") ^ 0x99, x + w - 60.0, y + 23.5, on, true) { self.pap("gr_on", json!(!on)); if !on { clipador::ligar(); } fundo::reler(); }
        y + 90.0
    }
    fn clp_galeria(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let mut y = self.clp_estado(u, x, y, w);
        let Some(l) = self.clp.l.clone() else { u.txt(r(x, y, w, 80.0), "Lendo os vídeos...", 13.0, 500, Cor(BR, 0.5), Al::C); return y + 80.0 };
        let fv = favs();
        let mut jogos: Vec<String> = vec![]; for v in &l { if !jogos.contains(&v.jogo) { jogos.push(v.jogo.clone()); } }
        if !self.clp.jogo.is_empty() && !jogos.contains(&self.clp.jogo) { self.clp.jogo.clear(); }
        let lt = u.larg("Todos", 12.0, 500) + u.larg("Favoritos", 12.0, 500) + 52.0;
        if let Some(k) = u.seg(id("clp_so"), x + lt, y, &["Todos", "Favoritos"], self.clp.so) { self.clp.so = k; }
        // um botao por jogo
        let mut bx = x + lt + 12.0;
        for j in jogos.iter().take(6) {
            let l = (u.larg(j, 12.0, 500) + 24.0).min(150.0);
            if bx + l > x + w - 122.0 { break; }
            let q = r(bx, y, l, 28.0);
            let (s, c) = u.area(q);
            let sel = self.clp.jogo == *j;
            u.ret(q, 14.0, if sel { Cor(acento(), 0.9) } else { Cor(BR, if s { 0.13 } else { 0.07 }) });
            u.txt(r(q.x + 10.0, q.y, l - 20.0, 28.0), j, 12.0, 500, Cor(if sel { 0xfffffe } else { BR }, if sel { 1.0 } else { 0.8 }), Al::C);
            if c { self.clp.jogo = if sel { String::new() } else { j.clone() }; }
            bx += l + 8.0;
        }
        if u.botao(r(x + w - 110.0, y - 1.0, 110.0, 30.0), "Abrir pasta", 0, true) { let p = clipador::pasta(&self.pcfg); let _ = std::fs::create_dir_all(&p); crate::acoes::abrir(&p.to_string_lossy(), ""); }
        y += 46.0;
        let l: Vec<Video> = l.into_iter().filter(|v| (self.clp.so == 0 || fv.contains(&v.arq.to_string_lossy().into_owned())) && (self.clp.jogo.is_empty() || v.jogo == self.clp.jogo)).collect();
        if l.is_empty() {
            u.ico(x + w / 2.0, y + 62.0, 38.0, ic::FILME, Cor(BR, 0.22));
            u.txt(r(x, y + 92.0, w, 24.0), if self.clp.so == 1 { "Nenhum favorito ainda" } else { "Nenhum clipe ainda" }, 14.0, 600, Cor(BR, 0.7), Al::C);
            u.txt(r(x, y + 116.0, w, 20.0), if self.clp.so == 1 { "Toque no coração de um clipe para guardar aqui" } else { "Os seus clipes e gravações aparecem aqui" }, 12.5, 400, Cor(BR, 0.5), Al::C);
            return y + 160.0;
        }
        u.carga = 4;
        if std::mem::take(&mut self.refoto) { for v in &l { if Path::new(&v.mini).exists() { u.esquecer_vazia(&v.mini); } } }
        let cw = (w - 28.0) / 3.0;
        let ch = cw * 9.0 / 16.0;
        let mut abrir = None;
        for (k, v) in l.iter().enumerate() {
            let q = r(x + (k % 3) as f32 * (cw + 14.0), y + (k / 3) as f32 * (ch + 62.0), cw, ch);
            if q.y > 1700.0 || q.y < -ch - 70.0 { continue; }
            let (s, mut c) = u.area(r(q.x, q.y, cw, ch + 46.0));
            let m = u.mola(id(&v.mini), s as u8 as f32, 420.0, 34.0);
            u.ret(q, 12.0, Cor(BR, 0.06));
            if !Path::new(&v.mini).exists() || !u.foto(&v.mini, q, 12.0) { u.ico(q.x + cw / 2.0, q.y + ch / 2.0, 26.0, ic::FILME, Cor(BR, 0.25)); }
            u.ret(q, 12.0, Cor(1, 0.28 * m));
            u.borda(q, 12.0, Cor(BR, 0.08 + 0.2 * m), 1.0);
            if m > 0.02 { u.bola(q.x + cw / 2.0, q.y + ch / 2.0, 21.0 * (0.8 + 0.2 * m), Cor(1, 0.55 * m)); u.ico(q.x + cw / 2.0 + 1.0, q.y + ch / 2.0, 19.0, ic::PLAY_C, Cor(0xfffffe, m)); }
            let t = tempo(v.dur, false);
            let tl = u.larg(&t, 11.0, 600) + 14.0;
            u.ret(r(q.x + cw - tl - 8.0, q.y + ch - 28.0, tl, 20.0), 6.0, Cor(1, 0.68));
            u.txt(r(q.x + cw - tl - 8.0, q.y + ch - 28.0, tl, 20.0), &t, 11.0, 600, Cor(0xfffffe, 1.0), Al::C);
            let nome = v.arq.to_string_lossy().into_owned();
            let fav = fv.contains(&nome);
            if fav || s {
                let b = r(q.x + cw - 36.0, q.y + 8.0, 28.0, 28.0);
                let (_, cf) = u.area(b);
                u.bola(b.x + 14.0, b.y + 14.0, 14.0, Cor(1, 0.5));
                u.ico(b.x + 14.0, b.y + 14.5, 15.0, ic::CORACAO_C, if fav { Cor(0xff4f6d, 1.0) } else { Cor(0xfffffe, 0.75) });
                if cf { c = false; let mut f = fv.clone(); if fav { f.retain(|x| *x != nome); } else { f.push(nome); } let _ = std::fs::write(arq_fav(), json!(f).to_string()); }
            }
            u.txt(r(q.x + 2.0, q.y + ch + 7.0, cw - 4.0, 18.0), &v.nome, 12.5, 600, Cor(BR, 0.93), Al::E);
            u.txt(r(q.x + 2.0, q.y + ch + 25.0, cw - 4.0, 16.0), &format!("{} · {} · {}", v.jogo, gb(v.tam), ha(v.hora)), 11.0, 400, Cor(BR, 0.5), Al::E);
            if c { abrir = Some(v.clone()); }
        }
        if let Some(v) = abrir { self.clp_abrir(v); }
        y + l.len().div_ceil(3) as f32 * (ch + 62.0)
    }
    fn clp_editor(&mut self, u: &mut Ui, x: f32, mut y: f32, w: f32) -> f32 {
        let Some(mut e) = self.clp.ed.take() else { return y };
        let sup = u.rt.as_ref().map_or(0, |t| t.as_raw() as usize);
        // cabecalho: voltar, nome, coracao
        if u.botao(r(x, y, 84.0, 32.0), "Voltar", 0, true) { self.campos.remove("clp_nome"); self.clp_ler(); self.outra = true; return y + 600.0; }
        let mut n = self.campos.remove("clp_nome").unwrap_or_default();
        let foi = u.campo(id("clp_nome"), r(x + 96.0, y - 1.0, w - 96.0 - 270.0, 34.0), &mut n, "Nome do clipe", None);
        let limpo: String = n.chars().filter(|c| !"\\/:*?\"<>|".contains(*c) && !c.is_control()).collect::<String>().trim().trim_end_matches('.').to_string();
        let mudou = !limpo.is_empty() && limpo != e.v.nome;
        let mut renomear = u.botao(r(x + w - 262.0, y, 92.0, 32.0), "Renomear", 0, mudou) || foi == Some(true) && mudou;
        let ap = u.botao(r(x + w - 78.0, y, 78.0, 32.0), "Apagar", 0, true);
        let ps = u.botao(r(x + w - 162.0, y, 76.0, 32.0), "Pasta", 0, true);
        self.campos.insert("clp_nome", n);
        y += 48.0;
        // imagem
        let pal = r(x, y, w, (w * 9.0 / 16.0).min(376.0));
        u.ret(pal, 14.0, Cor(0x000001, 1.0));
        if let Some(q) = e.t.as_mut().and_then(|t| t.quadro()) { e.b = u.bitmap(&q.px, q.w as u32, q.h as u32).map(|b| (sup, b)); e.q = Some(q); }
        else if e.b.as_ref().is_some_and(|b| b.0 != sup) { e.b = e.q.as_ref().and_then(|q| u.bitmap(&q.px, q.w as u32, q.h as u32)).map(|b| (sup, b)); }
        if let Some((_, b)) = &e.b {
            let (mut l, mut a) = (pal.w, pal.w / e.prop);
            if a > pal.h { a = pal.h; l = a * e.prop; }
            u.recortar(pal);
            u.bmp(b, r(pal.x + (pal.w - l) / 2.0, pal.y + (pal.h - a) / 2.0, l, a), None, false);
            u.soltar();
        } else { let f = e.t.as_ref().is_none_or(|t| t.falhou()); u.txt(pal, if f { "Este vídeo não abriu aqui" } else { "Abrindo..." }, 13.0, 500, Cor(0xfffffe, 0.6), Al::C); }
        let (dur, pos, toca) = e.t.as_ref().map_or((e.v.dur.max(0.1), 0.0, false), |t| (t.dur, t.pos(), t.tocando()));
        let (s, c) = u.area(pal);
        if c { if let Some(t) = &e.t { t.tocar(!toca); } }
        let m = u.mola(id("clp_play"), if !toca && e.b.is_some() { 1.0 } else if s { 0.0001 } else { 0.0 }, 420.0, 34.0);
        if m > 0.02 { let (cx, cy) = (pal.x + pal.w / 2.0, pal.y + pal.h / 2.0); u.bola(cx, cy, 30.0 * (0.8 + 0.2 * m), Cor(1, 0.5 * m)); u.ico(cx + 2.0, cy, 26.0, ic::PLAY_C, Cor(0xfffffe, m)); }
        y += pal.h + 14.0;
        // faixa de quadros
        let fx = r(x + 12.0, y, w - 24.0, 54.0);
        let px = |t: f64| fx.x + fx.w * (t / dur) as f32;
        let tm = |mx: f32| ((mx - fx.x) / fx.w).clamp(0.0, 1.0) as f64 * dur;
        u.ret(fx, 9.0, Cor(BR, 0.07));
        let k = fx.w / e.tira.len() as f32;
        u.recortar(fx);
        for i in 0..e.tira.len() {
            if e.tb[i].as_ref().is_none_or(|b| b.0 != sup) { e.tb[i] = e.tira[i].as_ref().and_then(|q| u.bitmap(&q.px, q.w as u32, q.h as u32)).map(|b| (sup, b)); }
            if let Some((_, b)) = &e.tb[i] { let q = r(fx.x + k * i as f32, fx.y, k + 0.5, fx.h); let (bw, bh) = (128.0f32, 108.0f32); let p = q.w / q.h; let (sw, sh) = if bw / bh > p { (bh * p, bh) } else { (bw, bw / p) }; u.bmp(b, q, Some(r((bw - sw) / 2.0, (bh - sh) / 2.0, sw, sh)), false); }
        }
        u.soltar();
        let (ia, iz, ip) = (id("clp_a"), id("clp_z"), id("clp_p"));
        let (xa, xz) = (px(e.a), px(e.z));
        let zona = r(fx.x - 14.0, fx.y - 4.0, fx.w + 28.0, fx.h + 8.0);
        if u.em(zona) && u.baixo && u.preso.is_none() && e.t.is_some() {
            let mx = u.mouse.0;
            u.preso = Some(if mx < xa + 5.0 && mx > xa - 16.0 { ia } else if mx > xz - 5.0 && mx < xz + 16.0 { iz } else { ip });
            e.pausou = toca;
        }
        if u.em(zona) { u.mao = true; }
        if let (Some(p), Some(t)) = (u.preso, &e.t) {
            if p == ia || p == iz || p == ip {
                let v = tm(u.mouse.0);
                if t.tocando() { t.tocar(false); }
                if p == ia { e.a = v.min(e.z - 0.2).max(0.0); t.ir_se(e.a); } else if p == iz { e.z = v.max(e.a + 0.2).min(dur); t.ir_se(e.z - 0.02); } else { t.ir_se(v); }
                t.trecho(e.a, e.z);
                if !u.baixo && e.pausou { if p != ip { t.ir(e.a); } t.tocar(true); }
            }
        }
        let (xa, xz) = (px(e.a), px(e.z));
        u.ret(r(fx.x, fx.y, xa - fx.x, fx.h), 0.0, Cor(1, 0.62));
        u.ret(r(xz, fx.y, fx.x + fx.w - xz, fx.h), 0.0, Cor(1, 0.62));
        let ac = acento();
        u.borda(r(xa - 2.0, fx.y - 2.0, xz - xa + 4.0, fx.h + 4.0), 8.0, Cor(ac, 1.0), 2.5);
        for (q, d) in [(xa, -10.0), (xz, 0.0)] { u.ret(r(q + d, fx.y - 2.0, 10.0, fx.h + 4.0), 4.0, Cor(ac, 1.0)); u.ret(r(q + d + 4.0, fx.y + 18.0, 2.0, 18.0), 1.0, Cor(0xfffffe, 0.9)); }
        let xp = px(pos);
        u.ret(r(xp - 1.5, fx.y - 6.0, 3.0, fx.h + 12.0), 1.5, Cor(1, 0.4)); u.ret(r(xp - 1.0, fx.y - 6.0, 2.0, fx.h + 12.0), 1.0, Cor(0xfffffe, 1.0));
        u.bola(xp, fx.y - 6.0, 4.5, Cor(0xfffffe, 1.0));
        y += 72.0;
        // controles
        let ico = |u: &mut Ui, x: f32, i: char, g: bool| { let q = r(x, y, 34.0, 34.0); let (s, c) = u.area(q); u.ret(q, 17.0, if g { Cor(ac, if s { 1.0 } else { 0.9 }) } else { Cor(BR, if s { 0.14 } else { 0.07 }) }); u.ico(q.x + 17.0, q.y + 17.0, 16.0, i, if g { Cor(0xfffffe, 1.0) } else { Cor(BR, 0.85) }); c };
        let ant = ico(u, x, ic::QUADRO_ANT, false);
        let tc = ico(u, x + 42.0, if toca { ic::PAUSA_C } else { ic::PLAY_C }, true);
        let pro = ico(u, x + 84.0, ic::QUADRO_PROX, false);
        u.txt(r(x + 130.0, y, 160.0, 34.0), &format!("{} / {}", tempo(pos, true), tempo(dur, true)), 12.5, 500, Cor(BR, 0.75), Al::E);
        let b1 = u.botao(r(x + 292.0, y + 1.0, 104.0, 32.0), "Começa aqui", 0, true);
        let b2 = u.botao(r(x + 404.0, y + 1.0, 104.0, 32.0), "Termina aqui", 0, true);
        let vs = ico(u, x + w - 176.0, if e.vol > 0.0 { ic::SOM } else { ic::SOM_M }, false);
        if let Some(v) = u.regua(id("clp_vol"), x + w - 128.0, y + 17.0, 118.0, e.vol * 100.0, 0.0, 100.0) { e.vol = v / 100.0; if let Some(t) = &e.t { t.volume(e.vol); } }
        if let Some(t) = &e.t {
            if vs { e.vol = if e.vol > 0.0 { 0.0 } else { 1.0 }; t.volume(e.vol); }
            if ant || pro { t.tocar(false); t.ir(pos + if ant { -1.0 } else { 1.0 } / 60.0); }
            if tc { t.tocar(!toca); }
            if b1 { e.a = pos.min(e.z - 0.2).max(0.0); t.trecho(e.a, e.z); }
            if b2 { e.z = pos.max(e.a + 0.2).min(dur); t.trecho(e.a, e.z); }
        }
        y += 50.0;
        // saida
        let inteiro = e.a < 0.02 && e.z > dur - 0.02;
        self.cartao(u, x, y, w, 118.0);
        u.txt(r(x + 16.0, y + 12.0, w * 0.6, 20.0), &format!("Trecho escolhido: {}", tempo(e.z - e.a, true)), 13.5, 600, Cor(BR, 0.95), Al::E);
        u.txt(r(x + 16.0, y + 33.0, w - 190.0, 18.0), "O corte não refaz o vídeo: sai na hora e com a mesma qualidade", 12.0, 400, Cor(BR, 0.55), Al::E);
        u.txt(r(x + w - 170.0, y + 14.0, 100.0, 27.0), "Com som", 12.5, 500, Cor(BR, 0.75), Al::D);
        if u.chave(id("clp_som"), x + w - 58.0, y + 14.0, e.som, true) { e.som = !e.som; }
        let livre_ = self.ocupado.is_none();
        let l = (w - 28.0 - 24.0) / 4.0;
        let bt = |u: &mut Ui, k: usize, s: &str, e: u8, p: bool| u.botao(r(x + 14.0 + (l + 8.0) * k as f32, y + 68.0, l, 36.0), s, e, p);
        let salvar = bt(u, 0, "Salvar corte", 1, livre_ && (!inteiro || !e.som));
        let subst = bt(u, 1, "Trocar o original", 0, livre_ && (!inteiro || !e.som));
        let disc = bt(u, 2, "Copiar p/ Discord", 0, livre_);
        let cop = bt(u, 3, "Copiar arquivo", 0, livre_);
        let (o, a, z, som) = (e.v.arq.clone(), e.a, e.z, e.som);
        if salvar { self.ocupado = Some("Cortando...".into()); self.cor.fundo(move |c| { let d = livre(o.parent().unwrap_or(Path::new(".")), &format!("{} (corte)", o.file_stem().unwrap_or_default().to_string_lossy())); let r = mp4::cortar(&o, &d, a, z, som); if r.is_err() { let _ = std::fs::remove_file(&d); } c.manda(Msg::Clipes(CMsg::Cortou(r.map(|_| d).map_err(|e| e.to_string())))); }); }
        else if disc {
            self.ocupado = Some("Preparando para o Discord...".into());
            self.cor.fundo(move |c| {
                // cabe do jeito que esta? so corta. Senao, refaz menor
                let tam = std::fs::metadata(&o).map_or(0, |m| m.len());
                let r = if inteiro && som && tam < 9_900_000 { Ok(o) } else { let c = c.clone(); menor(&o, a, z, som, 9.6, &move |p| c.manda(Msg::Baixando(format!("Preparando para o Discord... {p}%")))) };
                c.manda(Msg::Clipes(CMsg::Menor(r)));
            });
        }
        else if cop { let ok = captura::copiar_arquivo(crate::hwnd(), &o); self.dizer(if ok { "Copiado. Cole com Ctrl+V onde quiser".into() } else { "Não copiou. Tente de novo".into() }, ok); }
        if ps { crate::acoes::mostrar(&e.v.arq); }
        if ap { self.modal = Some(Modal { titulo: "Apagar este clipe?".into(), texto: "Ele vai para a Lixeira do Windows. Dá para recuperar de lá.".into(), itens: vec![e.v.nome.clone()], botao: "Apagar".into(), perigo: true, acao: Acao::ApagarClipe(e.v.arq.clone()) }); }
        if subst || renomear {
            // os dois mexem no arquivo aberto: solta, muda e abre de novo
            renomear &= !subst;
            let mut v = e.v.clone();
            drop(e);
            std::thread::sleep(std::time::Duration::from_millis(150));
            let pai = v.arq.parent().unwrap_or(Path::new(".")).to_path_buf();
            let r = if renomear { let d = livre(&pai, &limpo); insistir(|| std::fs::rename(&v.arq, &d)).map(|_| { let (a, b) = (v.arq.to_string_lossy().into_owned(), d.to_string_lossy().into_owned()); let mut f = favs(); if let Some(x) = f.iter_mut().find(|x| **x == a) { *x = b; let _ = std::fs::write(arq_fav(), json!(f).to_string()); } v.nome = d.file_stem().unwrap_or_default().to_string_lossy().into(); v.arq = d; }) }
                else { let t = pai.join(format!("{}.novo", v.nome)); let r = mp4::cortar(&v.arq, &t, a, z, som).and_then(|_| insistir(|| if para_lixeira(&v.arq) { Ok(()) } else { Err(std::io::Error::other("o arquivo está em uso")) })).and_then(|_| std::fs::rename(&t, &v.arq)); if r.is_err() && v.arq.exists() { let _ = std::fs::remove_file(&t); } r };
            match r { Ok(()) => self.dizer(if renomear { "Nome trocado".into() } else { "Cortado. O original foi para a Lixeira".into() }, true), Err(e) => self.dizer(format!("Não mudou: {e}"), false) }
            self.clp_ler();
            if v.arq.exists() { self.clp_abrir(v); }
        } else { self.clp.ed = Some(e); }
        if toca { u.animando = true; }
        y + 118.0
    }
    fn clp_ajustes(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let mut y = self.clp_estado(u, x, y, w);
        y = self.grupo_teclas(u, x, y, w, &["clipe", "faz:painel"]);
        y = self.segsp(u, x, y, w, &[("gr_quando", "Quando guardar", "Num jogo em janela, grava só a parte do jogo", &[("sempre", "Tela inteira"), ("jogos", "Só em jogos")])]);
        let res = resolucoes();
        let res: Vec<(i64, &str)> = res.iter().map(|x| (x.0, x.1.as_str())).collect();
        y = self.segsn(u, x, y, w, &[
            ("gr_seg", "Quanto tempo guardar", "O tamanho de cada clipe", 30, &[(15, "15 s"), (30, "30 s"), (60, "1 min"), (120, "2 min"), (300, "5 min")]),
            ("gr_alt", "Resolução", "Menor deixa o arquivo mais leve", 0, &res),
            ("gr_fps", "Quadros por segundo", "60 é o melhor equilíbrio", 60, &[(30, "30"), (60, "60"), (120, "120")]),
            ("gr_mbps", "Qualidade (Mbps)", "Mais alto deixa mais nítido e maior", 0, &[(0, "Auto"), (15, "15"), (30, "30"), (50, "50"), (80, "80")])]);
        let a = clipador::aj(&self.pcfg);
        let (sw, sh) = unsafe { (GetSystemMetrics(SM_CXSCREEN) as u32, GetSystemMetrics(SM_CYSCREEN) as u32) };
        let (cw, ch) = if a.alt == 0 || a.alt >= sh { (sw, sh) } else { (sw * a.alt / sh.max(1), a.alt) };
        let t = clipador::taxa(&a, cw, ch) as f64;
        let p = clipador::prova();
        let motor = if p["cpu"] == true { "Pelo processador: a placa de vídeo não respondeu. Reinicie o PC".to_string() } else if p["ok"] == true { format!("Gravando com: {}", p["texto"].as_str().unwrap_or("")) } else { String::new() };
        u.txt(r(x + 4.0, y - 10.0, w - 8.0, 18.0), &format!("{cw}x{ch} a {} fps, {:.0} Mbps. Cada clipe fica com até {} e usa isso de memória. {motor}", a.fps, t / 1e6, gb(((t + 192_000.0) * a.seg / 8.0) as u64)), 11.5, 400, Cor(BR, 0.5), Al::E);
        y += 20.0;
        y = self.nota_tela(u, x, y, w);
        y = self.aparelhos(u, x, y, w);
        y = self.chavesp(u, x, y, w, &[("gr_som", true, "Som do PC", ""), ("gr_mic", false, "Microfone", "Junta a sua voz ao clipe"), ("gr_cursor", true, "Mostrar o cursor", ""), ("gr_bip", true, "Som ao salvar", "Dois toques curtos, para saber sem tirar o olho do jogo")]);
        y = self.reguasp(u, x, y, w, &[("gr_vol", "Volume do PC no clipe", "", 100, 0.0, 200.0, "%"), ("gr_vol_mic", "Volume do microfone no clipe", "", 100, 0.0, 200.0, "%")]);
        self.pasta_linha(u, x, y, w, true)
    }
}
