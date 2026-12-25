//! Gerenciador de tarefas no visual da barra.
use crate::casca::*;
use crate::monitores::Uso;
use crate::topo::vel;
use crate::{acoes, ic, ui::*, win};
use std::collections::HashMap;
use std::sync::{atomic::{AtomicBool, Ordering::Relaxed}, Arc};
use std::time::{Duration, Instant};
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::*;
use windows::Win32::System::{ProcessStatus::*, Threading::*};
use windows::Win32::UI::WindowsAndMessaging::*;

// encerrar um destes derruba o Windows
const INTOCAVEIS: &[&str] = &["system", "[system process]", "registry", "memory compression", "smss", "csrss", "wininit", "winlogon", "services", "lsass", "lsaiso", "svchost", "dwm", "fontdrvhost", "secure system", "msmpeng", "sihost"];
#[derive(Clone, Default)] pub struct Gr { nome: String, rot: String, exe: String, cpu: f32, mem: u64, pids: Vec<u32> }
pub struct Lido { g: Vec<Gr>, uso: u64, total: u64, n: usize, io: f64 }
const LIN: f32 = 42.0; const TOPO: f32 = 262.0; const L: f32 = 780.0; const A: f32 = 640.0; const ALT: f32 = A - 12.0 - TOPO - 56.0;
pub struct Tarefas { pub f: Folha, g: Vec<Gr>, vis: Vec<usize>, ordem: u8, sel: Option<String>, hist: [Vec<f32>; 4], txt: [String; 4], info: Option<(u64, u64, usize)>, rol: Fis, tq: Toque, busca: String, no_campo: bool, pisca: Instant, visto: (bool, bool), arr: Option<(i32, i32)>, vivo: Arc<AtomicBool>, pngs: HashMap<String, String> }
fn gb(b: u64) -> String { if b >= 1 << 30 { format!("{:.1} GB", b as f64 / 1073741824.0).replace('.', ",") } else { format!("{:.0} MB", b as f64 / 1048576.0) } }
fn leitor(vivo: Arc<AtomicBool>) {
    let n = std::thread::available_parallelism().map_or(1, |n| n.get()) as f32;
    let mut antes: HashMap<u32, (u64, Instant)> = HashMap::new();
    let mut exes: HashMap<u32, String> = HashMap::new();
    let mut disco: Option<(u64, Instant)> = None;
    while vivo.load(Relaxed) {
        let (mut m, mut novos): (HashMap<String, Gr>, HashMap<_, _>) = Default::default();
        let (ps, mut io) = (crate::memoria::processos(), 0u64);
        for (pid, nome) in &ps {
            if *pid == 0 { continue; }
            let g = m.entry(nome.to_lowercase()).or_insert_with(|| Gr { nome: nome.clone(), ..Default::default() });
            g.pids.push(*pid);
            unsafe {
                let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, *pid) else { continue };
                let (mut a, mut b, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
                let v = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
                if GetProcessTimes(h, &mut a, &mut b, &mut k, &mut u).is_ok() { let t = v(k) + v(u); let ag = Instant::now(); if let Some((x, q)) = antes.get(pid) { g.cpu += t.saturating_sub(*x) as f32 / 1e7 / ag.duration_since(*q).as_secs_f32().max(0.05) * 100.0 / n; } novos.insert(*pid, (t, ag)); }
                let mut c = PROCESS_MEMORY_COUNTERS::default();
                if GetProcessMemoryInfo(h, &mut c, size_of_val(&c) as u32).is_ok() { g.mem += c.WorkingSetSize as u64; }
                let mut i = IO_COUNTERS::default();
                if GetProcessIoCounters(h, &mut i).is_ok() { io += i.ReadTransferCount + i.WriteTransferCount; }
                let _ = CloseHandle(h);
            }
            if g.exe.is_empty() { g.exe = exes.entry(*pid).or_insert_with(|| win::exe_pid(*pid)).clone(); }
        }
        antes = novos;
        exes.retain(|p, _| antes.contains_key(p));
        let mm = crate::memoria::ler();
        let d = disco.map_or(0.0, |(x, t)| io.saturating_sub(x) as f64 / t.elapsed().as_secs_f64().max(0.1));
        disco = Some((io, Instant::now()));
        let g = m.into_values().map(|mut g| { g.rot = if g.exe.is_empty() { g.nome.clone() } else { win::nome_app(&g.exe) }; g }).collect();
        avisar(Ev::Procs(Box::new(Lido { g, uso: mm.total - mm.livre, total: mm.total, n: ps.len(), io: d })));
        for _ in 0..20 { if !vivo.load(Relaxed) { return; } std::thread::sleep(Duration::from_millis(100)); }
    }
}
pub fn abrir(c: &mut Casca) {
    if let Some(t) = &c.tar { win::focar(t.f.h); return; }
    let mut f = Folha::nova("Tarefas", true);
    unsafe { SetWindowLongPtrW(f.h, GWL_EXSTYLE, (WS_EX_LAYERED | WS_EX_APPWINDOW).0 as isize); let _ = SetWindowPos(f.h, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
    let (e, a) = (f.esc(), win::area_util());
    let (w, h) = ((L * e) as i32, (A * e) as i32);
    f.por(a.left + (a.right - a.left - w) / 2, a.top + (a.bottom - a.top - h) / 2, w, h);
    f.mostrar(true);
    let vivo = Arc::new(AtomicBool::new(true));
    let v = vivo.clone();
    std::thread::spawn(move || leitor(v));
    c.tar = Some(Tarefas { f, g: vec![], vis: vec![], ordem: 2, sel: None, hist: std::array::from_fn(|_| vec![0.0; 60]), txt: Default::default(), info: None, rol: Fis::nova(0.0, 380.0, 36.0), tq: Toque::novo(0.92), busca: String::new(), no_campo: true, pisca: Instant::now(), visto: (false, false), arr: None, vivo, pngs: HashMap::new() });
    let u = c.uso;
    c.tar.as_mut().unwrap().uso(&u);
    quadro(c);
    win::focar(c.tar.as_ref().unwrap().f.h); // sem isto o Windows as vezes nao entrega o teclado
}
impl Drop for Tarefas { fn drop(&mut self) { self.vivo.store(false, Relaxed); } }
impl Tarefas {
    fn hist(&mut self, k: usize, v: f32, t: String) { self.hist[k].remove(0); self.hist[k].push(v); self.txt[k] = t; self.f.suja = true; }
    pub fn uso(&mut self, d: &Uso) { self.hist(0, d.cpu, format!("{:.0}%", d.cpu)); self.hist(1, d.ram, format!("{:.0}%", d.ram)); self.hist(3, (d.desce + d.sobe) as f32, vel(d.desce + d.sobe)); }
    pub fn chegou(&mut self, l: Lido) { self.info = Some((l.uso, l.total, l.n)); self.g = l.g; self.hist(2, l.io as f32, vel(l.io)); self.filtrar(); }
    fn filtrar(&mut self) {
        let q = self.busca.trim().to_lowercase();
        self.vis = (0..self.g.len()).filter(|k| self.g[*k].nome.to_lowercase().contains(&q) || self.g[*k].rot.to_lowercase().contains(&q)).collect();
        let g = &self.g;
        match self.ordem { 0 => self.vis.sort_by_key(|k| g[*k].rot.to_lowercase()), 1 => self.vis.sort_by(|a, b| g[*b].cpu.total_cmp(&g[*a].cpu)), _ => self.vis.sort_by_key(|k| std::cmp::Reverse(g[*k].mem)) }
        self.rol.alvo = self.rol.alvo.clamp(0.0, self.fim());
        self.f.suja = true;
    }
    fn fim(&self) -> f32 { (self.vis.len() as f32 * LIN - ALT).max(0.0) }
    fn encerrar(&mut self) {
        let Some(g) = self.g.iter().find(|g| Some(g.nome.to_lowercase()) == self.sel).cloned() else { return };
        let h = self.f.h.0 as isize;
        std::thread::spawn(move || unsafe {
            let h = HWND(h as *mut _);
            if INTOCAVEIS.contains(&g.nome.to_lowercase().as_str()) { MessageBoxW(Some(h), w!("O Windows precisa deste processo. Encerrar derrubaria o PC."), w!("Tarefas"), MB_ICONINFORMATION); return; }
            let t = format!("Encerrar {}{}?\nO que não estiver salvo nele será perdido.", g.rot, if g.pids.len() > 1 { format!(" ({} processos)", g.pids.len()) } else { String::new() });
            if MessageBoxW(Some(h), &HSTRING::from(t), w!("Encerrar"), MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2) != IDYES { return; }
            let vivos = crate::memoria::processos();
            let mut neg = 0;
            for p in &g.pids { if !vivos.iter().any(|v| v.0 == *p && v.1.eq_ignore_ascii_case(&g.nome)) { continue; } // o numero pode ter sido reaproveitado
                match OpenProcess(PROCESS_TERMINATE, false, *p) { Ok(k) => { if TerminateProcess(k, 1).is_err() { neg += 1; } let _ = CloseHandle(k); } Err(_) => neg += 1 } }
            if neg == g.pids.len() { MessageBoxW(Some(h), w!("O Windows não deixou encerrar este processo."), w!("Tarefas"), MB_ICONINFORMATION); }
        });
        self.sel = None;
    }
}
fn b_fim() -> R { r(L - 164.0, A - 58.0, 136.0, 32.0) }
fn b_win() -> R { r(28.0, A - 58.0, 190.0, 32.0) }
fn campo() -> R { r(L - 270.0, 25.0, 240.0, 32.0) }
fn limpa() -> R { let c = campo(); r(c.x + c.w - 26.0, c.y + 6.0, 20.0, 20.0) }
const COLS: [(f32, f32, &str); 3] = [(40.0, 300.0, "Programa"), (440.0, 90.0, "CPU"), (560.0, 110.0, "Memória")];
pub fn quadro(c: &mut Casca) -> bool {
    let Some(t) = &mut c.tar else { return false };
    let on = t.no_campo && win::frente() == t.f.h;
    let v = (on, on && t.pisca.elapsed().as_millis() % 1060 < 560);
    if v != t.visto { t.visto = v; t.f.suja = true; }
    if on { c.em_breve(180); } // o tracinho piscando
    let Some(t) = &mut c.tar else { return false };
    if !t.f.suja { return false; }
    let ini = (t.rol.v / LIN) as usize;
    for k in ini..(ini + (ALT / LIN) as usize + 2).min(t.vis.len()) { let g = &t.g[t.vis[k]]; let ch = g.nome.to_lowercase(); if !t.pngs.contains_key(&ch) { let p = c.tiles.icone(&mut c.ui, &c.cfg, if g.exe.is_empty() { &g.nome } else { &g.exe }, &g.rot, "", Some("iOS")).to_string_lossy().to_string(); t.pngs.insert(ch, p); } }
    let dt = t.f.dt();
    let vivo = t.rol.passo(dt, 0.2) | t.tq.f.passo(dt, 0.002);
    let fl: *mut Folha = &mut t.f;
    let t2 = &*t;
    unsafe { &mut *fl }.pintar(&mut c.ui, dt, |u, _, _| {
        let q = r(12.0, 12.0, L - 24.0, A - 24.0);
        for k in 0..12 { let k = k as f32; u.ret(r(q.x - k, q.y - k + 3.0, q.w + 2.0 * k, q.h + k + (k + 2.0).min(12.0) - 3.0), 13.0 + k, Cor(1, 0.024)); }
        painel(u, q, 13.0, Cor(0x1c1c1f, 1.0));
        u.bola(34.0, 34.0, 6.5, Cor(0xff5f57, 1.0)); u.ico(34.0, 34.0, 7.0, ic::XIS, Cor(0x5a0000, 0.67));
        u.txt(r(56.0, 24.0, 240.0, 32.0), "Tarefas", 18.0, 700, Cor(BR, 0.96), Al::E);
        let cp = campo();
        let on = t2.visto.0;
        u.ret(cp, 9.0, Cor(BR, if on { 0.1 } else if cp.tem(u.mouse) { 0.09 } else { 0.065 }));
        if on { u.borda(cp.dentro(-2.0), 11.0, Cor(acento(), 0.28), 2.5); u.borda(cp, 9.0, Cor(acento(), 0.95), 1.2); } else { u.borda(cp, 9.0, Cor(BR, 0.1), 1.0); }
        u.ico(cp.x + 17.0, cp.y + 16.0, 14.0, ic::LUPA, Cor(BR, if on { 0.85 } else { 0.5 }));
        let ar = r(cp.x + 32.0, cp.y, cp.w - 62.0, cp.h);
        let lt = u.larg(&t2.busca, 12.5, 500);
        if t2.busca.is_empty() { u.txt(ar, "Buscar processo", 12.5, 500, Cor(BR, 0.42), Al::E); } else {
            u.recortar(ar);
            let fora = (lt + 4.0 - ar.w).max(0.0); // texto comprido: mostra o fim, onde se digita
            u.txt(r(ar.x - fora, ar.y, lt + 20.0, ar.h), &t2.busca, 12.5, 500, Cor(BR, 0.96), Al::E);
            u.soltar();
            let k = limpa(); if k.tem(u.mouse) { u.bola(k.x + 10.0, k.y + 10.0, 9.0, Cor(BR, 0.14)); }
            u.ico(k.x + 10.0, k.y + 10.0, 10.0, ic::XIS, Cor(BR, 0.7));
        }
        if t2.visto.1 { u.ret(r(ar.x + lt.min(ar.w - 4.0) + 1.0, cp.y + 8.0, 1.6, 16.0), 0.8, Cor(acento(), 1.0)); }
        let l = (L - 86.0) / 4.0;
        for (k, (n, co)) in [("Processador", 0x0a84ff), ("Memória", 0x30d158), ("Disco", 0xff9f0a), ("Rede", 0xbf5af2)].into_iter().enumerate() { grafico(u, r(28.0 + k as f32 * (l + 10.0), 74.0, l, 128.0), n, &t2.txt[k], &t2.hist[k], k < 2, co); }
        for (k, (x, l, n)) in COLS.into_iter().enumerate() { let s = k as u8 == t2.ordem; u.txt(r(x, TOPO - 30.0, l, 24.0), n, 11.0, 600, if s { Cor(acento(), 1.0) } else { Cor(BR, 0.5) }, if k == 0 { Al::E } else { Al::D }); }
        u.txt(r(690.0, TOPO - 30.0, 50.0, 24.0), "Qtd.", 11.0, 600, Cor(BR, 0.5), Al::D);
        u.recortar(r(20.0, TOPO, L - 40.0, ALT));
        if t2.g.is_empty() { u.txt(r(28.0, TOPO, L - 56.0, 80.0), "Lendo os processos...", 13.0, 500, Cor(BR, 0.5), Al::C); } else if t2.vis.is_empty() { u.txt(r(28.0, TOPO, L - 56.0, 80.0), "Nenhum processo com esse nome", 13.0, 500, Cor(BR, 0.5), Al::C); }
        for k in ini..(ini + (ALT / LIN) as usize + 2).min(t2.vis.len()) {
            let g = &t2.g[t2.vis[k]];
            let y = TOPO + k as f32 * LIN - t2.rol.v;
            let (a, s) = (r(26.0, y + 1.0, L - 56.0, LIN - 2.0), Some(g.nome.to_lowercase()) == t2.sel);
            if s { u.ret(a, 9.0, Cor(acento(), 1.0)); } else if u.em(a) { u.ret(a, 9.0, Cor(BR, 0.055)); }
            if let Some(p) = t2.pngs.get(&g.nome.to_lowercase()) { u.foto(p, r(36.0, y + 7.0, 28.0, 28.0), 0.0); }
            let (c1, c2) = if s { (Cor(0xfffffe, 1.0), Cor(0xfffffe, 0.78)) } else { (Cor(BR, 0.93), Cor(BR, 0.67)) };
            u.txt(r(74.0, y, 330.0, LIN), &g.rot, 13.0, 500, c1, Al::E);
            u.txt(r(440.0, y, 90.0, LIN), &format!("{:.1}%", g.cpu).replace('.', ","), 12.0, 600, if g.cpu > 25.0 && !s { Cor(0xff9f0a, 1.0) } else { c2 }, Al::D);
            u.txt(r(560.0, y, 110.0, LIN), &gb(g.mem), 12.0, 600, c2, Al::D);
            u.txt(r(690.0, y, 50.0, LIN), &g.pids.len().to_string(), 12.0, 500, c2, Al::D);
        }
        u.soltar();
        let tot = t2.vis.len() as f32 * LIN;
        if tot > ALT { let h = (ALT * ALT / tot).max(30.0); u.ret(r(L - 23.0, TOPO + (ALT - h) * t2.rol.v / (tot - ALT), 4.0, h), 2.0, Cor(BR, 0.235)); }
        for (b, n, on, forte) in [(b_win(), "Abrir o do Windows", true, false), (b_fim(), "Encerrar", t2.sel.is_some(), true)] {
            let s = b.tem(u.mouse);
            if s { u.escala(b.x + b.w / 2.0, b.y + b.h / 2.0, t2.tq.f.v); }
            u.ret(b, 9.0, if forte && on { Cor(0xff453a, 1.0) } else { Cor(BR, if s && on { 0.13 } else { 0.08 }) });
            u.txt(b, n, 12.0, 600, if forte && on { Cor(0xfffffe, 1.0) } else { Cor(BR, if on { 0.9 } else { 0.35 }) }, Al::C);
            u.escala(0.0, 0.0, 1.0);
        }
        if let Some((a, b, n)) = t2.info { u.txt(r(230.0, A - 58.0, 370.0, 32.0), &format!("{n} processos   ·   {} de {}", gb(a), gb(b)), 11.0, 500, Cor(BR, 0.5), Al::C); }
    });
    t.f.suja = vivo;
    vivo
}
fn grafico(u: &mut Ui, c: R, nome: &str, txt: &str, h: &[f32], pct: bool, cor: u32) {
    use windows_numerics::Vector2 as P;
    use windows::Win32::Graphics::Direct2D::Common::*;
    u.ret(c, 13.0, Cor(BR, 0.05));
    u.txt(r(c.x + 14.0, c.y + 10.0, 110.0, 16.0), nome, 11.0, 600, Cor(BR, 0.55), Al::E);
    u.txt(r(c.x + 14.0, c.y + 27.0, c.w - 24.0, 26.0), txt, 19.0, 700, Cor(BR, 0.96), Al::E);
    let top = if pct { 100.0 } else { h.iter().fold(1048576f32, |a, b| a.max(*b)) };
    let a = r(c.x, c.y + 62.0, c.w, c.h - 62.0);
    let p: Vec<P> = h.iter().enumerate().map(|(k, v)| P { X: a.x + k as f32 * a.w / (h.len() - 1) as f32, Y: a.y + a.h - 6.0 - (a.h - 10.0) * (v / top).min(1.0) }).collect();
    let curva = |g: &windows::Win32::Graphics::Direct2D::ID2D1GeometrySink| unsafe { for w in p.windows(2) { let m = (w[0].X + w[1].X) / 2.0; g.AddBezier(&D2D1_BEZIER_SEGMENT { point1: P { X: m, Y: w[0].Y }, point2: P { X: m, Y: w[1].Y }, point3: w[1] }); } };
    let area = u.forma(|g| unsafe { g.BeginFigure(P { X: a.x, Y: a.y + a.h }, D2D1_FIGURE_BEGIN_FILLED); g.AddLine(p[0]); curva(g); g.AddLine(P { X: a.x + a.w, Y: a.y + a.h }); g.EndFigure(D2D1_FIGURE_END_CLOSED); });
    let lin = u.forma(|g| unsafe { g.BeginFigure(p[0], D2D1_FIGURE_BEGIN_HOLLOW); curva(g); g.EndFigure(D2D1_FIGURE_END_OPEN); });
    u.recortar(c.dentro(1.0));
    if let (Some(x), Some(y)) = (area, lin) { let b = u.tinta((0.0, a.y), (0.0, a.y + a.h), &[(0.0, Cor(cor, 0.35)), (1.0, Cor(cor, 0.03))], 1.0); u.encher_com(&x, b.as_ref()); u.tracar(&y, Cor(cor, 1.0), 1.8); }
    u.soltar();
}
pub fn entrada(c: &mut Casca, e: Ent, p: (f32, f32)) {
    let Some(t) = &mut c.tar else { return };
    let x = r(22.0, 22.0, 24.0, 24.0);
    match e {
        Ent::Move => if let Some(a) = t.arr { let q = cursor(); let (w, h) = (t.f.w, t.f.a); t.f.por(q.0 - a.0, q.1 - a.1, w, h); },
        Ent::Baixa(Bt::E) => { win::focar(t.f.h); t.no_campo = campo().tem(p); t.pisca = Instant::now(); t.f.suja = true; if t.no_campo { return; } if b_fim().tem(p) || b_win().tem(p) { t.tq.apertar(); } if p.1 < 70.0 && !x.tem(p) && p.0 < L - 270.0 { let q = cursor(); t.arr = Some((q.0 - t.f.x, q.1 - t.f.y)); } }
        Ent::Sobe(Bt::E) => {
            t.tq.soltar();
            if t.arr.take().is_some() { return; }
            if !t.busca.is_empty() && limpa().tem(p) { t.busca.clear(); t.rol.alvo = 0.0; t.filtrar(); return; }
            if x.tem(p) { c.tar = None; return; }
            if b_fim().tem(p) { t.encerrar(); } else if b_win().tem(p) { acoes::abrir("taskmgr.exe", ""); }
            else if p.1 >= TOPO - 30.0 && p.1 < TOPO { if let Some(k) = COLS.iter().position(|q| p.0 >= q.0 - 12.0 && p.0 < q.0 + q.1) { t.ordem = k as u8; t.filtrar(); } }
            else if p.1 >= TOPO && p.1 < TOPO + ALT { if let Some(k) = t.vis.get(((p.1 - TOPO + t.rol.v) / LIN) as usize) { let n = t.g[*k].nome.to_lowercase(); t.sel = if t.sel.as_ref() == Some(&n) { None } else { Some(n) }; } }
        }
        Ent::Roda(d) => { let f = t.fim(); t.rol.alvo = (t.rol.alvo - d * 108.0).clamp(0.0, f); }
        // digitar vale em qualquer lugar da janela: o texto vai para a busca
        Ent::Letra(x) => { match x { '\u{8}' => { t.busca.pop(); } '\u{7f}' => { let s = t.busca.trim_end(); t.busca = s.rfind(' ').map_or(String::new(), |k| s[..=k].to_string()); } x if !x.is_control() && t.busca.chars().count() < 60 => t.busca.push(x), _ => return } t.no_campo = true; t.pisca = Instant::now(); t.rol.alvo = 0.0; t.filtrar(); }
        Ent::Tecla(0x1b) if !t.busca.is_empty() => { t.busca.clear(); t.rol.alvo = 0.0; t.filtrar(); }
        Ent::Tecla(0x1b) | Ent::Fecha => c.tar = None,
        Ent::Tecla(0x2e) => t.encerrar(),
        _ => {}
    }
}
