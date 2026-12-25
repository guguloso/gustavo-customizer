// O seletor de cor do app: roda de cores, brilho, codigo e cores prontas.
pub struct Cores { id: u64, h: f32, s: f32, v: f32, antes: u32, hexa: String, novo: bool, roda: Option<windows::Win32::Graphics::Direct2D::ID2D1Bitmap> }
const PRONTAS: [u32; 10] = [0xff453a, 0xff9f0a, 0xffd60a, 0x30d158, 0x64d2ff, 0x0a84ff, 0x5e5ce6, 0xbf5af2, 0xff4f8b, 0xffffff];
const RODA: f32 = 208.0;
pub fn de_hsv(h: f32, s: f32, v: f32) -> u32 { let f = |n: f32| { let k = (n + h * 6.0) % 6.0; ((v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u32 }; f(5.0) << 16 | f(3.0) << 8 | f(1.0) }
pub fn para_hsv(c: u32) -> (f32, f32, f32) {
    let [r, g, b] = [16, 8, 0].map(|k| (c >> k & 255) as f32 / 255.0);
    let (a, i) = (r.max(g).max(b), r.min(g).min(b));
    let d = a - i;
    let h = if d < 1e-5 { 0.0 } else if a == r { ((g - b) / d).rem_euclid(6.0) } else if a == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 } / 6.0;
    (h, if a > 0.0 { d / a } else { 0.0 }, a)
}
/// Matiz em volta, mais forte longe do meio. BGRA ja multiplicado, com a borda lisa.
fn pontos(n: usize) -> Vec<u8> {
    let m = n as f32 / 2.0;
    let mut o = vec![0u8; n * n * 4];
    for y in 0..n { for x in 0..n {
        let (a, b) = (x as f32 + 0.5 - m, y as f32 + 0.5 - m);
        let d = (a * a + b * b).sqrt();
        let al = (m - d).clamp(0.0, 1.0);
        if al <= 0.0 { continue; }
        let c = de_hsv((b.atan2(a) / std::f32::consts::TAU).rem_euclid(1.0), (d / (m - 1.0)).min(1.0), 1.0);
        let k = (y * n + x) * 4;
        for (j, s) in [0, 8, 16].into_iter().enumerate() { o[k + j] = ((c >> s & 255) as f32 * al) as u8; }
        o[k + 3] = (255.0 * al) as u8;
    } }
    o
}
impl App {
    /// Abre a roda para quem pediu; a cor chega depois em `cor_nova` com o mesmo nome.
    pub fn pedir_cor(&mut self, quem: &str, c: u32) { let (h, s, v) = para_hsv(c); self.feita = None; self.cores = Some(Cores { id: id(quem), h, s, v, antes: c, hexa: format!("{c:06X}"), novo: true, roda: None }); self.outra = true; }
    pub fn cor_nova(&mut self, quem: &str) -> Option<u32> { if self.feita.is_some_and(|f| f.0 == id(quem)) { return self.feita.take().map(|f| f.1); } None }
    fn usar_cor(&mut self) { if let Some(c) = self.cores.take() { self.feita = Some((c.id, de_hsv(c.h, c.s, c.v))); self.outra = true; } }
    fn roda_de_cor(&mut self, u: &mut Ui, w: f32, h: f32) {
        let Some(mut c) = self.cores.take() else { return };
        let novo = std::mem::take(&mut c.novo);
        if novo { u.clique = false; u.foco = None; u.preso = None; self.outra = true; } // o clique que abriu nao vale aqui dentro
        let en = u.mola(id("cores") ^ c.id, 1.0, 420.0, 32.0).clamp(0.0, 1.0);
        u.ret(r(0.0, 0.0, w, h), 0.0, Cor(1, 0.5 * en));
        let (l, a) = (300.0, 420.0);
        let q = r((w - l) / 2.0, (h - a) / 2.0 + 10.0 * (1.0 - en), l, a);
        for k in 0..10 { let k = k as f32 * 2.0; u.ret(r(q.x - k, q.y - k + 6.0, q.w + 2.0 * k, q.h + 2.0 * k), 20.0 + k, Cor(1, 0.022)); }
        u.ret(q, 20.0, Cor(if claro() { 0xf6f6f8 } else { 0x1d1e21 }, 1.0));
        u.borda(q, 20.0, Cor(BR, 0.1), 1.0);
        u.fixo = true;
        // roda
        if c.roda.is_none() { let n = (RODA * 2.0) as usize; c.roda = u.pronto(&pontos(n), n as u32, n as u32); }
        let (mx, my, ra) = (q.x + l / 2.0, q.y + 22.0 + RODA / 2.0, RODA / 2.0);
        if let Some(b) = &c.roda { u.bmp2(b, r(mx - ra, my - ra, RODA, RODA), None, 1.0); }
        u.bola(mx, my, ra + 0.3, Cor(1, (1.0 - c.v) * 0.94));
        let (dx, dy) = (u.mouse.0 - mx, u.mouse.1 - my);
        let d = (dx * dx + dy * dy).sqrt();
        let i = id("cor_roda");
        if d <= ra + 2.0 { u.mao = true; if u.baixo && u.preso.is_none() && !novo { u.preso = Some(i); } }
        let mut mudou = false;
        if u.preso == Some(i) { c.h = (dy.atan2(dx) / std::f32::consts::TAU).rem_euclid(1.0); c.s = (d / ra).min(1.0); if c.v < 0.05 { c.v = 1.0; } mudou = true; }
        let at = de_hsv(c.h, c.s, c.v);
        let t = c.h * std::f32::consts::TAU;
        let (px, py) = (mx + t.cos() * c.s * (ra - 1.0), my + t.sin() * c.s * (ra - 1.0));
        let g = u.mola(i ^ 5, if u.preso == Some(i) { 14.0 } else { 10.0 }, 600.0, 32.0);
        u.bola(px, py + 1.0, g + 3.0, Cor(1, 0.2)); u.bola(px, py, g + 2.2, Cor(0xfffffe, 1.0)); u.bola(px, py, g, Cor(at, 1.0));
        // brilho
        let b = r(q.x + 24.0, q.y + 250.0, l - 48.0, 14.0);
        u.degrade(b, 7.0, Cor(0x050505, 1.0), Cor(de_hsv(c.h, c.s, 1.0), 1.0), false);
        u.borda(b, 7.0, Cor(BR, 0.12), 1.0);
        let i = id("cor_brilho");
        if u.em(b.dentro(-5.0)) { u.mao = true; if u.baixo && u.preso.is_none() && !novo { u.preso = Some(i); } }
        if u.preso == Some(i) { c.v = ((u.mouse.0 - b.x - 7.0) / (b.w - 14.0)).clamp(0.0, 1.0); mudou = true; }
        let bx = b.x + 7.0 + (b.w - 14.0) * c.v;
        u.bola(bx, b.y + 7.8, 11.0, Cor(1, 0.2)); u.bola(bx, b.y + 7.0, 10.0, Cor(0xfffffe, 1.0)); u.bola(bx, b.y + 7.0, 7.5, Cor(de_hsv(c.h, c.s, c.v), 1.0));
        // prontas
        let p = (l - 48.0 - 20.0) / (PRONTAS.len() - 1) as f32;
        for (k, x) in PRONTAS.into_iter().enumerate() {
            let (cx, cy) = (q.x + 34.0 + p * k as f32, q.y + 292.0);
            let z = r(cx - 12.0, cy - 12.0, 24.0, 24.0);
            let (s, cl) = u.area(z);
            u.bola(cx, cy, if s { 10.5 } else { 9.0 }, Cor(if x == 0xffffff { 0xfffffe } else { x }, 1.0));
            if at == x { u.borda(z, 12.0, Cor(BR, 0.9), 1.5); } else if x == 0xffffff && claro() { u.borda(z.dentro(3.0), 9.0, Cor(BR, 0.3), 1.0); }
            if cl { (c.h, c.s, c.v) = para_hsv(x); mudou = true; }
        }
        // antes, agora e o codigo
        let y = q.y + 318.0;
        let z = r(q.x + 24.0, y, 60.0, 32.0);
        u.ret(z, 9.0, Cor(c.antes, 1.0));
        u.recortar(r(z.x + 30.0, z.y, 30.0, 32.0)); u.ret(z, 9.0, Cor(de_hsv(c.h, c.s, c.v), 1.0)); u.soltar();
        u.borda(r(q.x + 24.0, y, 60.0, 32.0), 9.0, Cor(BR, 0.14), 1.0);
        u.fixo = false;
        if mudou { c.hexa = format!("{:06X}", de_hsv(c.h, c.s, c.v)); if u.foco == Some(id("cor_hex")) { u.foco = None; } }
        u.txt(r(q.x + 98.0, y, 16.0, 32.0), "#", 13.0, 600, Cor(BR, 0.5), Al::E);
        let e = u.campo(id("cor_hex"), r(q.x + 112.0, y, l - 136.0, 32.0), &mut c.hexa, "FF4F8B", None);
        if e.is_some() { let s = c.hexa.trim().trim_start_matches('#').to_string(); if s.len() == 6 { if let Ok(x) = u32::from_str_radix(&s, 16) { (c.h, c.s, c.v) = para_hsv(x); } } }
        let m = (l - 58.0) / 2.0;
        let nao = u.botao(r(q.x + 24.0, q.y + a - 54.0, m, 34.0), "Cancelar", 0, true) || u.clique && !q.tem(u.mouse) && u.preso.is_none();
        let sim = u.botao(r(q.x + 34.0 + m, q.y + a - 54.0, m, 34.0), "Usar", 1, true) || e == Some(true);
        self.cores = Some(c);
        if sim { self.usar_cor(); } else if nao { self.cores = None; }
        if sim || nao { u.clique = false; u.foco = None; self.outra = true; }
    }
}
