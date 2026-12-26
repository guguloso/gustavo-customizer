//! Painel de captura por cima do jogo (replay, gravacao, clipe, print) e o aviso de clipe salvo. Processo proprio: a barra fica parada em tela cheia, ele nao.
use crate::{ajustes::dados, casca::*, clipador, fundo, ic, regras, ui::*, win::{self, Foto}};
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::{Foundation::*, Graphics::Dwm::DwmFlush, System::{Com::*, Threading::*}, UI::{HiDpi::*, WindowsAndMessaging::*}};

const L: f32 = 226.0; // lado dos quadrados grandes
const V: f32 = 4.0;
const Z: f32 = 8.0; // canto
const TOPO: f32 = 60.0;
const VERM: u32 = 0xff3b4e;
const FUNDO: u32 = 0x101014;
fn comecar() { unsafe { let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); let _ = windows::Win32::Media::timeBeginPeriod(1); } registrar(); aparencia(crate::paginas::cor_atual(), false); }
/// Deixa a tela respirar entre um quadro e outro e recolhe o que aconteceu nas janelas.
fn volta(anda: bool, ms: u32) -> Vec<(isize, Ent, (f32, f32))> {
    unsafe {
        if anda { let q = Instant::now(); let _ = DwmFlush(); if q.elapsed().as_millis() < 2 { std::thread::sleep(Duration::from_millis(6)); } } else { let _ = MsgWaitForMultipleObjects(None, false, ms, QS_ALLINPUT); }
        let mut m = MSG::default();
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
    }
    recolher()
}
fn fora_do_video(h: HWND) { unsafe { let _ = SetWindowDisplayAffinity(h, WDA_EXCLUDEFROMCAPTURE); } }
pub fn gravando() -> Option<f64> { if !unsafe { FindWindowW(w!("VisualCleanGrava"), None) }.is_ok_and(|h| !h.is_invalid()) { return None; } Some(std::fs::read_to_string(dados().join("gravando.txt")).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0.0)) }

#[derive(Clone, Copy, PartialEq, Debug)] enum B { Replay, Gravar, Clipe, Galeria, Print, Ajustes, Seg(i64), Quando(bool), Mb(i64), Mic, Som, Qual(crate::aparelhos::Que), Pausa, Mais, X }
const MBS: [i64; 5] = [0, 15, 30, 50, 80];
const SEGS: [(i64, &str); 5] = [(15, "15 s"), (30, "30 s"), (60, "1 min"), (120, "2 min"), (300, "5 min")];
struct P { ui: Ui, f: Folha, c: Value, ab: Fis, op: Fis, ap: Option<B>, est: Value, rec: Option<f64>, pausa: bool, rodando: bool, leu: Instant, fecha: Option<B>, t: f32, so: Option<B>, mudou: bool, visto: f32, pronto: bool, passo: Instant, tique: bool }
fn tecla(c: &Value, k: &str) -> String { let t = fundo::tecla(c, k); if t.1 == 0 || c["atalhos"] == false { String::new() } else { fundo::nome(t) } }
/// Seta em volta de um play: o replay. `v` e quanto desta volta ja passou; `cheio`: a volta anterior continua guardada.
fn des_replay(u: &Ui, x: f32, y: f32, t: f32, v: Option<f32>, cheio: bool, c: Cor) {
    let (ra, l) = (t * 0.42, t * 0.105);
    // o anel comeca depois da ponta da seta
    u.girar(x, y, 40.0);
    let ponta = |f: f32| { let a = f * std::f32::consts::TAU; (x + ra * a.sin(), y - ra * a.cos()) };
    if let Some(v) = v {
        let f = Cor(if cheio { mistura(FUNDO, c.0, 0.34) } else { 0x3a3a40 }, 1.0);
        let q = ponta(0.86); u.arco(x, y, ra, l, 0.86, f); u.bola(q.0, q.1, l / 2.0, f);
        let v = 0.86 * v.clamp(0.0, 1.0);
        if v > 0.004 { u.arco(x, y, ra, l, v, c); }
        let q = ponta(v); u.bola(q.0, q.1, l / 2.0, c); // ponta redonda: anda lisa, sem degrau
    } else { u.arco(x, y, ra, l, 0.86, c); let q = ponta(0.86); u.bola(q.0, q.1, l / 2.0, c); }
    if let Some(g) = u.forma(|s| poli(s, &[(x - l * 1.9, y - ra), (x + l * 0.7, y - ra - l * 1.5), (x + l * 0.7, y - ra + l * 1.5)])) { u.encher(&g, c); u.tracar(&g, c, 1.6); }
    u.escala(0.0, 0.0, 1.0);
    let k = t * 0.17;
    if let Some(g) = u.forma(|s| poli(s, &[(x - k * 0.75, y - k * 1.1), (x + k * 1.15, y), (x - k * 0.75, y + k * 1.1)])) { u.encher(&g, c); u.tracar(&g, c, k * 0.3); }
}
fn poli(s: &windows::Win32::Graphics::Direct2D::ID2D1GeometrySink, p: &[(f32, f32)]) {
    use windows::Win32::Graphics::Direct2D::Common::*;
    let v = |p: (f32, f32)| windows_numerics::Vector2 { X: p.0, Y: p.1 };
    unsafe { s.BeginFigure(v(p[0]), D2D1_FIGURE_BEGIN_FILLED); for q in &p[1..] { s.AddLine(v(*q)); } s.EndFigure(D2D1_FIGURE_END_CLOSED); }
}
fn hms(s: f64) -> String { let s = s as u64; format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) }
impl P {
    /// O contador do replay esta na tela e andando?
    fn gira(&self) -> bool { self.ab.alvo > 0.5 && self.c["gr_on"] == true && self.rodando && self.est["grava"] == true && self.est["erro"].is_null() }
    fn ler(&mut self) {
        self.leu = Instant::now();
        let n = (regras::ler(), clipador::estado(), gravando(), clipador::rodando(), dados().join(crate::gravador::PAUSADA).exists());
        if n != (self.c.clone(), self.est.clone(), self.rec, self.rodando, self.pausa) { self.mudou = true; }
        (self.c, self.est, self.rec, self.rodando, self.pausa) = n;
    }
    /// Onde comecam os quadrados: um pouco acima do meio, e mais para cima com os ajustes abertos.
    fn canto(&self, w: f32, h: f32) -> (f32, f32) { let g = (L - 2.0 * V) / 3.0; ((w - 3.0 * L - 3.0 * V - g) / 2.0, ((h - L) * 0.42 - self.op.v * 90.0).max(TOPO + 56.0)) }
    /// Tudo que da para clicar, no lugar certo da tela.
    fn botoes(&self, w: f32, h: f32) -> Vec<(R, B)> {
        let g = (L - 2.0 * V) / 3.0;
        let (x, y) = self.canto(w, h);
        let mut v = vec![(r(w - 54.0, 12.0, 36.0, 36.0), B::X), (r(x, y, L, L), B::Replay), (r(x + L + V, y, L, L), B::Gravar), (r(x + 2.0 * (L + V), y, L, L), B::Clipe)];
        for (k, b) in [B::Galeria, B::Print, B::Ajustes].into_iter().enumerate() { v.push((r(x + 3.0 * (L + V), y + k as f32 * (g + V), g, g), b)); }
        if self.rec.is_some() { v.push((r(x + L + V + L / 2.0 + 66.0, y - 44.0, 32.0, 32.0), B::Pausa)); }
        if self.op.alvo > 0.5 {
            let q = self.caixa(w, h);
            let d = q.x + q.w - 14.0;
            let mut a = d - 5.0 * 66.0;
            for (s, _) in SEGS { v.push((r(a, q.y + 9.0, 64.0, 34.0), B::Seg(s))); a += 66.0; }
            v.push((r(d - 238.0, q.y + 61.0, 118.0, 34.0), B::Quando(false))); v.push((r(d - 118.0, q.y + 61.0, 118.0, 34.0), B::Quando(true)));
            let mut a = d - 5.0 * 66.0;
            for m in MBS { v.push((r(a, q.y + 113.0, 64.0, 34.0), B::Mb(m))); a += 66.0; }
            use crate::aparelhos::Que;
            v.push((r(q.x + q.w - 400.0, q.y + 165.0, 326.0, 34.0), B::Qual(Que::Som))); v.push((r(q.x + q.w - 400.0, q.y + 217.0, 326.0, 34.0), B::Qual(Que::Mic)));
            v.push((r(q.x, q.y + 156.0, q.w, 52.0), B::Som)); v.push((r(q.x, q.y + 208.0, q.w, 52.0), B::Mic)); v.push((r(q.x, q.y + 260.0, q.w, 52.0), B::Mais));
        }
        v
    }
    fn caixa(&self, w: f32, h: f32) -> R { let g = (L - 2.0 * V) / 3.0; let (x, y) = self.canto(w, h); r(x, y + L + V, 3.0 * L + 3.0 * V + g, 312.0) }
    fn agir(&mut self, b: B) {
        let p = |k: &str, v: Value| regras::por(k, v);
        match b {
            B::Replay => { let on = self.c["gr_on"] == true; p("gr_on", json!(!on)); fundo::reler(); if !on { clipador::ligar(); } }
            B::Seg(s) => p("gr_seg", json!(s)),
            B::Qual(q) => { let l = crate::aparelhos::lista(q); let at = self.c[q.chave()].as_str().unwrap_or("").to_string(); let k = l.iter().position(|a| a.0 == at).map_or(0, |k| (k + 1) % l.len()); p(q.chave(), json!(l[k].0)); }
            B::Mb(m) => { p("gr_mbps", json!(m)); p("video_mbps", json!(m)); }
            B::Quando(j) => p("gr_quando", json!(if j { "jogos" } else { "sempre" })),
            B::Som => { let v = self.c["gr_som"] != false; p("gr_som", json!(!v)); p("video_som", json!(!v)); }
            B::Mic => { let v = self.c["gr_mic"] == true; p("gr_mic", json!(!v)); p("video_mic", json!(!v)); }
            B::Pausa => crate::gravador::pausar_aberta(),
            B::Ajustes => self.op.alvo = if self.op.alvo > 0.5 { 0.0 } else { 1.0 },
            B::X => self.ab.alvo = 0.0,
            b => { self.fecha = Some(b); self.ab.alvo = 0.0; }
        }
        self.ler();
        self.mudou = true;
    }
    fn pintar(&mut self, dt: f32) -> bool {
        let e = self.f.esc();
        let (w, h) = (self.f.w as f32 / e, self.f.a as f32 / e);
        let abre = self.ab.passo(dt, 0.004);
        let mexe = self.op.passo(dt, 0.004);
        let k = self.ab.v.clamp(0.0, 1.0);
        self.f.op = k;
        let bs = self.botoes(w, h);
        let so = bs.iter().find(|b| b.0.tem(self.f.mouse)).map(|b| b.1);
        let muda = std::mem::take(&mut self.mudou) | mexe | (so != self.so);
        let so_anel = std::mem::take(&mut self.tique) && !muda; // so o contador andou
        let muda = muda || so_anel;
        self.so = so;
        self.t += dt;
        if self.f.op != self.visto { self.visto = self.f.op; if !muda { self.f.andar(0, 0); } }
        if !muda { return abre; } // nada mudou: a imagem que esta la serve
        let (c, est, rec, rod, ap, op, pausa) = (self.c.clone(), self.est.clone(), self.rec, self.rodando, self.ap, self.op.v.clamp(0.0, 1.0), self.pausa);
        let on = c["gr_on"] == true;
        let a = clipador::aj(&c);
        let (seg, grava) = (est["seg"].as_f64().unwrap_or(0.0), est["grava"] == true && rod);
        let corre = est["desde"].as_f64().filter(|d| *d > 0.0).map_or(seg, |d| (crate::som::agora() - d).max(0.0));
        let ruim = est["erro"].as_str().map(|s| s.to_string());
        let jogo = est["nome"].as_str().filter(|_| est["jogo"] == true).map(|s| s.to_string());
        let cx = self.caixa(w, h);
        // com a tela ja aberta, so o miolo muda: nao redesenha os cantos
        let miolo = (!mexe && self.pronto).then(|| { let g = self.canto(w, h); r(g.0 - 40.0, g.1 - 60.0, cx.w + 260.0, L + 120.0 + if op > 0.0 { 332.0 } else { 0.0 }) }).filter(|_| so != Some(B::X) && ap != Some(B::X));
        let miolo = if so_anel && miolo.is_some() { bs.iter().find(|b| b.1 == B::Replay).map(|b| b.0) } else { miolo };
        self.f.pintar_parte(&mut self.ui, dt, miolo, |u, w, h| {
            u.fixo = true;
            u.ret(r(0.0, 0.0, w, h), 0.0, Cor(0x050507, 0.64)); // transparente de verdade: o jogo ou o video continua andando atras
            let m = u.mouse;
            let br = |a: f32| Cor(0xffffff, a);
            // cabecalho
            u.ret(r(0.0, 0.0, w, TOPO), 0.0, Cor(FUNDO, 0.8));
            u.ret(r(0.0, TOPO - 2.0, w, 2.0), 0.0, Cor(acento(), 0.9));
            u.ico(34.0, TOPO / 2.0, 22.0, ic::FILMADORA, br(0.95));
            u.txt(r(56.0, 0.0, 300.0, TOPO), "Gustavo Customizer", 14.0, 600, br(0.7), Al::E);
            u.txt(r(0.0, 0.0, w, TOPO), "Captura", 19.0, 700, br(0.98), Al::C);
            for (q, b) in &bs {
                let q = *q;
                let s = q.tem(m);
                let ligado = match b { B::Replay => on, B::Gravar => rec.is_some(), B::Ajustes => op > 0.5, _ => false };
                let cor = if *b == B::Gravar { VERM } else { acento() };
                match b {
                    B::X => { if s { u.ret(q, Z, br(0.14)); } let (x, y, t) = (q.x + 18.0, q.y + 18.0, 7.0); u.risco((x - t, y - t), (x + t, y + t), br(0.95), 2.4); u.risco((x + t, y - t), (x - t, y + t), br(0.95), 2.4); }
                    B::Replay | B::Gravar | B::Clipe | B::Galeria | B::Print | B::Ajustes => {
                        u.ret(q, Z, Cor(FUNDO, if ap == Some(*b) { 0.96 } else { 0.86 }));
                        if s { u.ret(q, Z, br(0.07)); }
                        if ligado { u.borda(q, Z, Cor(cor, 1.0), 2.0); } else if s { u.borda(q, Z, br(0.5), 1.5); }
                    }
                    _ => {}
                }
                match b {
                    B::Replay | B::Gravar | B::Clipe => {
                        let (n, d, tc) = match b {
                            B::Replay => ("Replay", if let (Some(_), true) = (&ruim, on) { "Não conseguiu gravar".to_string() } else if !on { "Desligado".into() } else if grava { let n = (corre % a.seg.max(1.0)) as u64 + 1; if n >= 60 { format!("{}:{:02}", n / 60, n % 60) } else { format!("{n} s") } } else if a.jogos { "Esperando um jogo".into() } else { "Começando...".into() }, ""),
                            B::Gravar => ("Gravar", if rec.is_some() { if pausa { "Pausado" } else { "Gravando" }.to_string() } else { "Parado".into() }, "gravar"),
                            _ => ("Salvar clipe", if on { format!("Últimos {}", SEGS.iter().find(|s| s.0 == a.seg as i64).map_or(format!("{:.0} s", a.seg), |s| s.1.to_string())) } else { "Ligue o replay antes".into() }, "clipe"),
                        };
                        u.txt(r(q.x, q.y + 14.0, q.w, 26.0), n, 17.0, 700, br(0.98), Al::C);
                        let (x, y, t) = (q.x + q.w / 2.0, q.y + q.h / 2.0 + 1.0, 92.0);
                        match b {
                            B::Replay => des_replay(u, x, y, t, if on { Some(if grava { ((corre % a.seg.max(1.0)) / a.seg.max(1.0)) as f32 } else { 0.0 }) } else { None }, grava && corre >= a.seg, if on { Cor(acento(), 1.0) } else { Cor(0xf2f2f2, 1.0) }),
                            B::Gravar => { let c = if rec.is_some() { Cor(VERM, 1.0) } else { br(0.95) }; u.arco(x, y, t * 0.42, t * 0.105, 1.0, c); if rec.is_some() { u.ret(r(x - 15.0, y - 15.0, 30.0, 30.0), 5.0, c); } else { u.bola(x, y, t * 0.23, c); } }
                            _ => u.ico(x, y, 88.0, ic::TESOURA, br(if on { 0.95 } else { 0.32 })),
                        }
                        u.txt(r(q.x + 8.0, q.y + q.h - 44.0, q.w - 16.0, 20.0), &d, 13.0, 600, if ligado { Cor(cor, 1.0) } else { br(0.5) }, Al::C);
                        let tc = if let (B::Replay, true, true, Some(j)) = (b, grava, on, &jogo) { j.clone() } else if tc.is_empty() { String::new() } else { tecla(&c, tc) };
                        if !tc.is_empty() { u.txt(r(q.x + 8.0, q.y + q.h - 25.0, q.w - 16.0, 16.0), &tc, 11.0, 500, br(0.34), Al::C); }
                    }
                    B::Galeria | B::Print | B::Ajustes => u.ico(q.x + q.w / 2.0, q.y + q.h / 2.0, 36.0, match b { B::Galeria => ic::PASTA, B::Print => ic::IMAGEM, _ => ic::GEAR }, if ligado { Cor(acento(), 1.0) } else { br(0.95) }),
                    B::Pausa => { u.ret(q, Z, Cor(FUNDO, 0.85)); if s { u.ret(q, Z, br(0.1)); } u.ico(q.x + 16.0, q.y + 16.0, 16.0, if pausa { ic::PLAY } else { ic::PAUSE }, br(0.95)); }
                    _ => {}
                }
            }
            if let Some(s) = rec { let g = bs.iter().find(|b| b.1 == B::Gravar).unwrap().0; let z = r(g.x + g.w / 2.0 - 60.0, g.y - 44.0, 120.0, 32.0); u.ret(z, Z, Cor(FUNDO, 0.85)); u.bola(z.x + 16.0, z.y + 16.0, 4.5, Cor(VERM, if pausa { 0.4 } else { 1.0 })); u.txt(r(z.x + 28.0, z.y, 88.0, 32.0), &hms(s), 16.0, 700, br(0.98), Al::E); }
            // nome do botao pequeno em que o mouse esta
            if let Some((q, b)) = bs.iter().find(|b| matches!(b.1, B::Galeria | B::Print | B::Ajustes) && b.0.tem(m)) { let n = match b { B::Galeria => "Meus clipes", B::Print => "Print de uma área", _ => "Ajustes" }; let l = u.larg(n, 13.0, 600) + 22.0; let z = r(q.x + q.w + 8.0, q.y + q.h / 2.0 - 15.0, l, 30.0); u.ret(z, Z, Cor(FUNDO, 0.9)); u.txt(z, n, 13.0, 600, br(0.95), Al::C); }
            // ajustes rapidos
            if op > 0.01 { u.camada(None, op, |u| {
                let q = cx;
                u.ret(q, Z, Cor(FUNDO, 0.84));
                let lin = |u: &mut Ui, k: f32, t: &str| { if k > 0.0 { u.ret(r(q.x + 18.0, q.y + k * 52.0, q.w - 36.0, 1.0), 0.0, br(0.07)); } u.txt(r(q.x + 18.0, q.y + k * 52.0, 320.0, 52.0), t, 14.0, 600, br(0.92), Al::E); };
                lin(u, 0.0, "Duração do clipe"); lin(u, 1.0, "O que o replay grava"); lin(u, 2.0, "Qualidade em Mbps"); lin(u, 3.0, "Som do PC"); lin(u, 4.0, "Microfone"); lin(u, 5.0, "Mais ajustes");
                for (b, k) in bs.iter().filter(|b| matches!(b.1, B::Som | B::Mic | B::Mais)).chain(bs.iter().filter(|b| !matches!(b.1, B::Som | B::Mic | B::Mais))) { let s = b.tem(m) && so == Some(*k); let pil = |u: &mut Ui, on: bool, t: &str| { u.ret(*b, 6.0, if on { br(0.95) } else { br(if s { 0.12 } else { 0.0 }) }); u.txt(*b, t, 13.0, 600, if on { Cor(0x111114, 1.0) } else { br(0.62) }, Al::C); }; match k {
                    B::Seg(n) => pil(u, a.seg as i64 == *n, SEGS.iter().find(|s| s.0 == *n).unwrap().1),
                    B::Qual(q) => { let l = crate::aparelhos::lista(*q); let at = c[q.chave()].as_str().unwrap_or(""); let n = l.iter().find(|a| a.0 == at).map_or("Padrão do Windows", |a| &a.1); u.ret(*b, 6.0, br(if s { 0.12 } else { 0.05 })); u.txt(r(b.x + 12.0, b.y, b.w - 38.0, b.h), n, 12.5, 600, br(0.82), Al::D); u.divisa(b.x + b.w - 14.0, b.y + 17.0, 3.8, 0, br(0.6)); }
                    B::Mb(m) => pil(u, a.mbps as i64 == *m, &if *m == 0 { "Auto".to_string() } else { m.to_string() }),
                    B::Quando(j) => pil(u, a.jogos == *j, if *j { "Só em jogos" } else { "Tela inteira" }),
                    B::Som | B::Mic => { if s { u.ret(*b, 0.0, br(0.04)); } let v = if *k == B::Som { a.som } else { a.mic }; let z = r(b.x + b.w - 58.0, b.y + 15.0, 40.0, 22.0); u.ret(z, 11.0, if v { Cor(VERDE, 1.0) } else { br(0.18) }); u.bola(z.x + if v { 29.0 } else { 11.0 }, z.y + 11.0, 8.6, br(1.0)); }
                    B::Mais => { if s { u.ret(*b, 0.0, br(0.04)); } u.divisa(b.x + b.w - 26.0, b.y + 26.0, 5.0, 0, br(0.6)); }
                    _ => {}
                } }
            }); }
            if let (Some(e), true) = (&ruim, on) { let y = bs.iter().find(|b| b.1 == B::Replay).unwrap().0; u.txt(r(0.0, if op > 0.5 { cx.y + cx.h + 14.0 } else { y.y + y.h + 16.0 }, w, 20.0), &format!("O codificador recusou: {e}"), 12.5, 500, Cor(0xff8a80, 0.95), Al::C); }
            u.mao = so.is_some();
            u.fixo = false;
        });
        self.pronto = true;
        abre || mexe
    }
}
/// `--painel`: abre; se ja estava aberto, fecha.
pub fn abrir() {
    unsafe {
        if let Ok(h) = FindWindowW(w!("VisualCleanCasca"), w!("PainelCaptura")) { if !h.is_invalid() { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); return; } }
        let _m = CreateMutexW(None, false, w!("VisualClean_painel"));
        if GetLastError() == ERROR_ALREADY_EXISTS { return; }
        comecar();
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let antes = win::frente();
        let q = if antes.is_invalid() || win::da_mesa(antes) { crate::captura::monitor_do_rato() } else { let q = win::retangulo(antes); let mut mi = windows::Win32::Graphics::Gdi::MONITORINFO { cbSize: size_of::<windows::Win32::Graphics::Gdi::MONITORINFO>() as u32, ..Default::default() }; let _ = windows::Win32::Graphics::Gdi::GetMonitorInfoW(windows::Win32::Graphics::Gdi::MonitorFromPoint(POINT { x: (q.left + q.right) / 2, y: (q.top + q.bottom) / 2 }, windows::Win32::Graphics::Gdi::MONITOR_DEFAULTTONEAREST), &mut mi); mi.rcMonitor };
        let Ok(ui) = Ui::novo() else { return };
        let mut f = Folha::nova("PainelCaptura", true);
        f.por(q.left, q.top, q.right - q.left, q.bottom - q.top);
        fora_do_video(f.h);
        let mut s = P { ui, f, c: regras::ler(), ab: Fis::nova(0.0, 620.0, 46.0), op: Fis::nova(0.0, 520.0, 42.0), ap: None, est: Value::Null, rec: None, pausa: false, rodando: false, leu: Instant::now(), fecha: None, t: 0.0, so: None, mudou: true, visto: -1.0, pronto: false, passo: Instant::now(), tique: false };
        s.ler();
        s.ab.alvo = 1.0;
        s.f.op = 0.0;
        s.f.mostrar(true);
        s.pintar(0.0);
        win::no_topo(s.f.h);
        win::focar(s.f.h);
        crate::espera::mostrou("painel");
        let nasceu = Instant::now();
        let mut anda = true;
        loop {
            for (h, e, p) in volta(anda, if s.gira() { 33 } else { 200 }) {
                if h != s.f.h.0 as isize { continue; }
                anda = true;
                match e { Ent::Move | Ent::Baixa(_) | Ent::Sobe(_) => s.f.mouse = p, Ent::Sai => s.f.mouse = (-1.0, -1.0), _ => {} }
                let z = s.f.esc();
                let (w, h) = (s.f.w as f32 / z, s.f.a as f32 / z);
                let em = s.botoes(w, h).into_iter().find(|b| b.0.tem(p)).map(|b| b.1);
                let dentro = s.op.alvo > 0.5 && s.caixa(w, h).tem(p);
                if matches!(e, Ent::Baixa(_) | Ent::Sobe(_)) { s.mudou = true; }
                match e {
                    Ent::Baixa(Bt::E) => s.ap = em,
                    Ent::Sobe(Bt::E) => { let a = s.ap.take(); if a.is_some() && a == em { s.agir(a.unwrap()); } else if a.is_none() && em.is_none() && !dentro { s.ab.alvo = 0.0; } }
                    Ent::Tecla(0x1b) | Ent::Fecha => s.ab.alvo = 0.0,
                    Ent::Perdeu if nasceu.elapsed().as_millis() > 500 => s.ab.alvo = 0.0,
                    _ => {}
                }
            }
            if s.leu.elapsed().as_millis() > 450 { s.ler(); anda = true; win::no_topo(s.f.h); }
            if s.ab.alvo < 0.5 && s.ab.v < 0.04 { break; }
            if s.gira() && s.passo.elapsed().as_millis() >= 30 { s.passo = Instant::now(); s.tique = true; anda = true; }
            if anda { let dt = s.f.dt(); anda = s.pintar(dt); }
        }
        s.f.mostrar(false);
        if win::existe(antes) && !win::da_mesa(antes) { win::trazer(antes); } // devolve a vez para o jogo
        std::thread::sleep(Duration::from_millis(90)); // o painel nao pode sair no print
        match s.fecha { Some(B::Gravar) => crate::fundo::eu(&["--gravar"]), Some(B::Clipe) => clipador::clipar(), Some(B::Print) => crate::fundo::eu(&["--print", "area"]), Some(B::Galeria) => crate::fundo::eu(&["--pagina", "galeria"]), Some(B::Mais) => crate::fundo::eu(&["--pagina", "galeria_ajustes"]), _ => {} }
    }
}
/// `--clipe-aviso bom|ruim|grava texto [video]`: um aviso curto no canto, por cima do jogo.
pub fn aviso(tipo: &str, t: &str, video: Option<&str>) {
    let (a, b) = t.split_once('\n').unwrap_or((t, ""));
    let (cor, i) = match tipo { "bom" => (crate::paginas::cor_atual(), ic::FILME), "grava" => (crate::paginas::cor_atual(), REPLAY), _ => (0xff9f0a, ic::WARNING) };
    let foto = video.and_then(|v| crate::captura::quadro_do(std::path::Path::new(v)));
    cartao(Cartao { cor, ico: i, titulo: a.into(), texto: b.into(), foto, arq: video.map(|v| v.into()), amostra: None, seg: if tipo == "grava" { 2.8 } else { 3.6 } });
}
/// Em vez de um icone da fonte, o desenho do replay.
pub const REPLAY: char = '\0';
pub struct Cartao { pub cor: u32, pub ico: char, pub titulo: String, pub texto: String, pub foto: Option<Foto>, pub arq: Option<String>, pub amostra: Option<u32>, pub seg: f32 }
/// Tempos da entrada e da saida, em segundos: a faixa de cor corre na frente, o painel escuro cobre ela e o texto acende.
const COR_ENTRA: (f32, f32) = (0.0, 0.30);
const PAINEL_ENTRA: (f32, f32) = (0.17, 0.42);
const TEXTO_ENTRA: (f32, f32) = (0.40, 0.28);
const TEXTO_SAI: (f32, f32) = (0.0, 0.14);
const PAINEL_SAI: (f32, f32) = (0.08, 0.28);
const COR_SAI: (f32, f32) = (0.24, 0.26);
const FIM_ENTRA: f32 = 0.70;
const FIM_SAI: f32 = 0.52;
fn trecho(t: f32, q: (f32, f32)) -> f32 { ((t - q.0) / q.1).clamp(0.0, 1.0) }
fn chega(v: f32) -> f32 { 1.0 - (1.0 - v).powi(4) }
fn parte(v: f32) -> f32 { v * v * v }
/// Encostado na borda direita da tela. Clicar abre o arquivo; o botao direito mostra na pasta.
pub fn cartao(k: Cartao) {
    unsafe {
        // um por vez: o que esta na tela sai antes de o novo entrar
        if let Ok(h) = FindWindowW(w!("VisualCleanCasca"), w!("AvisoCaptura")) { if !h.is_invalid() { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); std::thread::sleep(Duration::from_millis(330)); } }
        comecar();
        let Ok(mut ui) = Ui::novo() else { return };
        let mut f = Folha::nova("AvisoCaptura", false);
        const A: f32 = 84.0;
        const FITA: f32 = 5.0;
        let mini = k.foto.is_some() || k.amostra.is_some();
        let lado = FITA + if mini { 132.0 } else { 78.0 };
        let l = (ui.larg(&k.titulo, 15.0, 600).max(ui.larg(&k.texto, 12.5, 500)).clamp(120.0, 340.0) + lado + 34.0).max(300.0).ceil();
        let e = f.esc();
        let q = crate::captura::monitor_do_rato();
        let (pw, ph) = ((l * e) as i32, (A * e) as i32);
        fora_do_video(f.h);
        f.por(q.right - pw, q.top + (62.0 * e) as i32, pw, ph);
        f.op = 1.0; f.vis = true;
        let (tem, mut bf) = (k.arq.is_some(), None);
        // `t`: relogio da entrada; `s`: o da saida, quando ja comecou
        let (mut t, mut s, mut parado, mut sobre, mut antes, mut pintou) = (0.0f32, None::<f32>, 0.0f32, false, false, false);
        let mut ini = Instant::now();
        loop {
            let quieto = pintou && t >= FIM_ENTRA && s.is_none() && sobre == antes;
            for (h, e, _) in volta(!quieto, 60) { if h != f.h.0 as isize { continue; } match e {
                Ent::Move => sobre = true, Ent::Sai => sobre = false, Ent::Fecha => { s.get_or_insert(0.0); }
                Ent::Sobe(b) if s.is_none() => { if let Some(a) = &k.arq { if b == Bt::E { crate::acoes::abrir(a, ""); } else { crate::acoes::mostrar(std::path::Path::new(a)); } } s = Some(0.0); }
                _ => {}
            } }
            let passou = ini.elapsed().as_secs_f32(); ini = Instant::now();
            let dt = passou.min(0.034); // um engasgo do jogo atrasa a animacao, nao pula ela
            if let Some(v) = &mut s { *v += dt; if *v >= FIM_SAI { break; } }
            else if t < FIM_ENTRA { if pintou { t += dt; } }
            else if !sobre { parado += passou; if parado > k.seg { s = Some(0.0); } } // com o mouse em cima ele espera
            if quieto && s.is_none() && sobre == antes { continue; }
            antes = sobre;
            let sai = s.unwrap_or(-1.0);
            let onde = |en, sa| (1.0 - chega(trecho(t, en))).max(parte(trecho(sai, sa)));
            let xc = (l * onde(COR_ENTRA, COR_SAI) * e).round() / e;
            let xp = ((FITA + (l - FITA) * onde(PAINEL_ENTRA, PAINEL_SAI)) * e).round() / e;
            let luz = chega(trecho(t, TEXTO_ENTRA)) * (1.0 - trecho(sai, TEXTO_SAI));
            f.pintar(&mut ui, dt, |u, _, _| {
                u.fixo = true;
                let br = |a: f32| Cor(0xffffff, a * luz);
                if xp > xc { u.ret(r(xc, 0.0, xp - xc, A), 0.0, Cor(k.cor, 1.0)); }
                if xp < l { u.ret(r(xp, 0.0, l - xp, A), 0.0, Cor(if sobre && tem { 0x17171a } else { 0x060607 }, 0.9)); }
                if luz > 0.004 {
                    let dx = (1.0 - chega(trecho(t, TEXTO_ENTRA))) * 14.0; // o texto assenta junto com o painel
                    u.recortar(r(xp, 0.0, (l - xp).max(0.0), A));
                    if mini {
                        let m = r(FITA + 13.0 + dx, 12.0, 106.0, 60.0);
                        if let Some(c) = k.amostra { u.ret(m, 2.0, Cor(if c == 0xffffff { 0xfffffe } else { c }, luz)); }
                        if let Some(p) = &k.foto {
                            if bf.is_none() { bf = u.de_pontos(&p.px, p.w, p.h); }
                            if let Some(b) = &bf { let s = (m.w / p.w as f32).max(m.h / p.h as f32); let (w, h) = (p.w as f32 * s, p.h as f32 * s); let t = u.tinta_foto(b, r(m.x + (m.w - w) / 2.0, m.y + (m.h - h) / 2.0, w, h), luz); u.ret_com(m, 2.0, t.as_ref()); }
                        }
                        u.borda(m, 2.0, br(0.14), 1.0);
                    } else if k.ico == REPLAY { des_replay(u, FITA + 39.0 + dx, A / 2.0, 36.0, None, false, Cor(k.cor, luz)); }
                    else { u.ico(FITA + 39.0 + dx, A / 2.0, 28.0, k.ico, Cor(k.cor, luz)); }
                    let (tx, lt) = (lado + dx, l - lado - 14.0);
                    if k.texto.is_empty() { u.txt(r(tx, 0.0, lt, A), &k.titulo, 15.0, 600, br(0.98), Al::E); } else { u.txt(r(tx, 20.0, lt, 22.0), &k.titulo, 15.0, 600, br(0.98), Al::E); u.txt(r(tx, 43.0, lt, 20.0), &k.texto, 12.5, 500, br(0.62), Al::E); }
                    u.soltar();
                }
                u.mao = tem;
                u.fixo = false;
            });
            pintou = true;
        }
    }
}
