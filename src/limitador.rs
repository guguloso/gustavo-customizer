//! Limitador com antecedencia: segura so os picos, sem estourar nem chiar.
use std::collections::VecDeque;
pub struct Limite { atraso: VecDeque<[f32; 2]>, min: VecDeque<(usize, f32)>, t: usize, n: usize, g: f32, ataca: f32, solta: f32 }
const TETO: f32 = 0.95;
impl Limite {
    pub fn novo(taxa: f32) -> Limite { let n = (taxa * 0.005) as usize; Limite { atraso: vec![[0.0; 2]; n].into(), min: VecDeque::new(), t: 0, n, g: 1.0, ataca: 1.0 - (-5.0 / n as f32).exp(), solta: 1.0 - (-1.0 / (taxa * 0.18)).exp() } }
    pub fn passo(&mut self, x: [f32; 2]) -> [f32; 2] {
        let x = x.map(|v| if v.is_finite() { v } else { 0.0 });
        let pico = x[0].abs().max(x[1].abs());
        let quer = if pico > TETO { TETO / pico } else { 1.0 };
        while self.min.back().is_some_and(|m| m.1 >= quer) { self.min.pop_back(); }
        self.min.push_back((self.t, quer));
        while self.min.front().is_some_and(|m| m.0 + self.n < self.t) { self.min.pop_front(); }
        self.t += 1;
        let alvo = self.min.front().map_or(1.0, |m| m.1);
        self.g += (alvo - self.g) * if alvo < self.g { self.ataca } else { self.solta };
        self.atraso.push_back(x);
        let y = self.atraso.pop_front().unwrap();
        y.map(|v| (v * self.g).clamp(-0.99, 0.99))
    }
}

// equalizador -----------------------------------------------------------------
pub const FAIXAS: usize = 8;
pub const FREQ: [f32; FAIXAS] = [60.0, 150.0, 400.0, 1000.0, 2400.0, 6000.0, 10000.0, 15000.0];
/// Filtros de segunda ordem (formulas do "Audio EQ Cookbook", de R. Bristow-Johnson): prateleira nas pontas, sino no meio.
pub struct Eq { taxa: f32, db: [f32; FAIXAS], c: [[f32; 5]; FAIXAS], z: [[[f32; 2]; 2]; FAIXAS], pre: f32 }
impl Eq {
    pub fn novo(taxa: f32) -> Eq { Eq { taxa, db: [0.0; FAIXAS], c: [[1.0, 0.0, 0.0, 0.0, 0.0]; FAIXAS], z: [[[0.0; 2]; 2]; FAIXAS], pre: 1.0 } }
    /// Chega aos poucos no que foi pedido (ate 1,5 dB por vez), para nao dar estalo.
    pub fn para(&mut self, alvo: &[f32; FAIXAS]) {
        let mut mudou = false;
        for k in 0..FAIXAS { let d = alvo[k] - self.db[k]; if d.abs() > 0.01 { self.db[k] += d.clamp(-1.5, 1.5); self.c[k] = self.conta(k); mudou = true; } }
        if mudou { let m = self.db.iter().fold(0f32, |a, b| a.max(*b)); self.pre = 10f32.powf(-m * 0.3 / 20.0); } // abre espaco para o que subiu
    }
    pub fn reto(&self) -> bool { self.db.iter().all(|d| d.abs() < 0.02) }
    fn conta(&self, k: usize) -> [f32; 5] {
        let a = 10f32.powf(self.db[k] / 40.0);
        let (s, c) = (std::f32::consts::TAU * (match k { 0 => 95.0, x if x == FAIXAS - 1 => 11_500.0, _ => FREQ[k] }) / self.taxa).sin_cos(); // a prateleira so chega inteira um pouco depois do canto dela
        let (b0, b1, b2, a0, a1, a2);
        if k == 0 || k == FAIXAS - 1 {
            let (al, sg) = (s / 2.0 * std::f32::consts::SQRT_2, if k == 0 { 1.0 } else { -1.0 });
            let q = 2.0 * a.sqrt() * al;
            b0 = a * ((a + 1.0) - sg * (a - 1.0) * c + q); b1 = sg * 2.0 * a * ((a - 1.0) - sg * (a + 1.0) * c); b2 = a * ((a + 1.0) - sg * (a - 1.0) * c - q);
            a0 = (a + 1.0) + sg * (a - 1.0) * c + q; a1 = -sg * 2.0 * ((a - 1.0) + sg * (a + 1.0) * c); a2 = (a + 1.0) + sg * (a - 1.0) * c - q;
        } else {
            let al = s / (2.0 * 1.1);
            b0 = 1.0 + al * a; b1 = -2.0 * c; b2 = 1.0 - al * a; a0 = 1.0 + al / a; a1 = -2.0 * c; a2 = 1.0 - al / a;
        }
        [b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0]
    }
    pub fn passo(&mut self, x: [f32; 2]) -> [f32; 2] {
        let mut o = x;
        for (c, z) in self.c.iter().zip(self.z.iter_mut()) { for (v, z) in o.iter_mut().zip(z.iter_mut()) { let e = *v; let y = c[0] * e + z[0]; z[0] = c[1] * e - c[3] * y + z[1]; z[1] = c[2] * e - c[4] * y; *v = y; } }
        o.map(|v| if v.is_finite() { v * self.pre } else { 0.0 })
    }
}
