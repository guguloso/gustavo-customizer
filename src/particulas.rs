//! Particulas das cenas: neve, poeira, brilhos, chuva. Simuladas aqui e desenhadas de uma vez.
use crate::cena::{mul, v3, Figura, Gpu, Mist, Vx, M4};
use crate::shader::nums;
use crate::we::Fm;
use serde_json::Value;
use std::rc::Rc;

struct Sorte(u32);
impl Sorte {
    fn f(&mut self) -> f32 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 17; self.0 ^= self.0 << 5; (self.0 >> 8) as f32 / 16777216.0 }
    fn entre(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.f() }
}
#[derive(Clone, Default)]
struct P { p: [f32; 3], v: [f32; 3], r: [f32; 3], w: [f32; 3], c: [f32; 3], t: f32, a: f32, idade: f32, vida: f32, s: [f32; 6], q: f32, n: u32 }
struct Fonte { caixa: bool, o: [f32; 3], dir: [f32; 3], sinal: [f32; 3], dmin: [f32; 3], dmax: [f32; 3], vmin: f32, vmax: f32, taxa: f32, uma: i32, dura: f32, atraso: f32, sobra: f32 }
pub struct Emissor { ps: Vec<P>, max: usize, fontes: Vec<Fonte>, ini: Vec<Value>, op: Vec<Value>, olhar: Vec<Olhar>, tipo: u8, comp: f32, compmax: f32, fig: Rc<Figura>, soma: bool, brilho: f32, aleatorio: bool, seq: f32, mundo: bool, o: Ajuste, pub filhos: Vec<Emissor>, pub desloca: [f32; 3], t: f32, comeco: f32, rnd: Sorte, total: u32, pc: Vec<[f32; 3]> }
#[derive(Clone, Copy)] struct Ajuste { alfa: f32, tam: f32, vida: f32, taxa: f32, conta: f32, vel: f32, cor: Option<[f32; 3]> }
fn n(v: &Value, d: f32) -> f32 { nums(v).first().copied().unwrap_or(d) }
/// Ruido suave para a turbulencia.
fn ruido(p: [f32; 3]) -> f32 {
    let h = |x: i32, y: i32, z: i32| { let mut n = (x.wrapping_mul(374761393)).wrapping_add(y.wrapping_mul(668265263)).wrapping_add(z.wrapping_mul(2147483647 / 3)); n = (n ^ (n >> 13)).wrapping_mul(1274126177); ((n ^ (n >> 16)) & 0xffff) as f32 / 32768.0 - 1.0 };
    let f = p.map(|v| v.floor()); let i = f.map(|v| v as i32);
    let u: [f32; 3] = std::array::from_fn(|k| { let x = p[k] - f[k]; x * x * (3.0 - 2.0 * x) });
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let g = |z: i32| l(l(h(i[0], i[1], z), h(i[0] + 1, i[1], z), u[0]), l(h(i[0], i[1] + 1, z), h(i[0] + 1, i[1] + 1, z), u[0]), u[1]);
    l(g(i[2]), g(i[2] + 1), u[2])
}
fn curva(p: [f32; 3]) -> [f32; 3] { [ruido(p), ruido([p[0] + 31.4, p[1] + 17.2, p[2]]), ruido([p[0] - 11.8, p[1] + 47.9, p[2] + 5.1])] }
/// O que muda o aspecto de cada particula, ja em numeros: antes o texto do autor era lido de novo por particula e por quadro.
enum Olhar { Some(f32, f32), Alfa(f32, f32, (f32, f32)), Tam(f32, f32, (f32, f32)), Cor([f32; 3], [f32; 3], (f32, f32)), Onda(u8, (f32, f32), (f32, f32), (f32, f32), [f32; 3]) }
fn olhar(op: &[Value]) -> Vec<Olhar> {
    op.iter().filter_map(|x| {
        let g = |k: &str, d: f32| n(&x[k], d);
        let q = (g("starttime", 0.0), g("endtime", 1.0));
        Some(match x["name"].as_str().unwrap_or("") {
            "alphafade" => Olhar::Some(g("fadeintime", 0.5), g("fadeouttime", 0.5)),
            "alphachange" => Olhar::Alfa(g("startvalue", 1.0), g("endvalue", 0.0), q),
            "sizechange" => Olhar::Tam(g("startvalue", 1.0), g("endvalue", 0.0), q),
            "colorchange" => Olhar::Cor(v3(&x["startvalue"], [1.0; 3]), v3(&x["endvalue"], [1.0; 3]), q),
            k @ ("oscillatealpha" | "oscillatesize" | "oscillateposition") => { let t = match k { "oscillatealpha" => 0, "oscillatesize" => 1, _ => 2 }; Olhar::Onda(t, (g("frequencymin", 0.0), g("frequencymax", if t == 2 { 5.0 } else { 10.0 })), (g("phasemin", 0.0), g("phasemax", std::f32::consts::TAU)), (g("scalemin", 0.0), g("scalemax", 1.0)), v3(&x["mask"], [1.0, 1.0, 0.0])) }
            _ => return None,
        })
    }).collect()
}
impl Emissor {
    pub fn novo(j: &Value, i: &Value, fig: Rc<Figura>, soma: bool, brilho: f32, filhos: Vec<Emissor>) -> Emissor {
        let fontes = j["emitter"].as_array().into_iter().flatten().map(|e| Fonte {
            caixa: e["name"].as_str() == Some("boxrandom"), o: v3(&e["origin"], [0.0; 3]), dir: v3(&e["directions"], [1.0, 1.0, 0.0]), sinal: v3(&e["sign"], [0.0; 3]),
            dmin: v3(&e["distancemin"], [0.0; 3]), dmax: v3(&e["distancemax"], [256.0; 3]), vmin: n(&e["speedmin"], 0.0), vmax: n(&e["speedmax"], 0.0),
            taxa: n(&e["rate"], 5.0), uma: n(&e["instantaneous"], 0.0) as i32, dura: n(&e["duration"], 0.0), atraso: n(&e["delay"], 0.0), sobra: 0.0 }).collect();
        let r = &j["renderer"][0];
        let tipo = match r["name"].as_str() { Some("spritetrail") => 1, Some("rope") | Some("ropetrail") => 2, _ => 0 };
        let o = Ajuste { alfa: n(&i["alpha"], 1.0), tam: n(&i["size"], 1.0), vida: n(&i["lifetime"], 1.0), taxa: n(&i["rate"], 1.0), conta: n(&i["count"], 1.0), vel: n(&i["speed"], 1.0), cor: if i["colorn"].is_null() { (!i["color"].is_null()).then(|| v3(&i["color"], [255.0; 3]).map(|c| c / 255.0)) } else { Some(v3(&i["colorn"], [1.0; 3])) } };
        let max = ((n(&j["maxcount"], 100.0) * o.conta) as usize).clamp(1, 20000);
        let pc = j["controlpoint"].as_array().into_iter().flatten().enumerate().map(|(k, c)| if i[format!("controlpoint{k}")].is_null() { v3(&c["offset"], [0.0; 3]) } else { v3(&i[format!("controlpoint{k}")], [0.0; 3]) }).collect();
        let sem = crate::ui::id(&j.to_string()) as u32 | 1;
        let op = j["operator"].as_array().cloned().unwrap_or_default();
        Emissor { olhar: olhar(&op), ps: vec![], max, fontes, ini: j["initializer"].as_array().cloned().unwrap_or_default(), op, tipo, comp: n(&r["length"], 0.05), compmax: n(&r["maxlength"], 10.0), fig, soma, brilho, aleatorio: j["animationmode"].as_str() == Some("randomframe"), seq: n(&j["sequencemultiplier"], 1.0).max(0.0), mundo: n(&j["flags"], 0.0) as i32 & 1 != 0, o, filhos, desloca: [0.0; 3], t: 0.0, comeco: n(&j["starttime"], 0.0).min(30.0), rnd: Sorte(sem), total: 0, pc }
    }
    fn nascer(&mut self, k: usize) {
        let r = &mut self.rnd;
        let f = &self.fontes[k];
        let mut p = P { c: [1.0; 3], t: 20.0, a: 1.0, vida: 1.0, s: std::array::from_fn(|_| r.f()), q: r.f(), n: self.total, ..Default::default() };
        self.total += 1;
        let sinal = |d: [f32; 3], s: [f32; 3]| -> [f32; 3] { std::array::from_fn(|i| if s[i] > 0.0 { d[i].abs() } else if s[i] < 0.0 { -d[i].abs() } else { d[i] }) };
        let d = if f.caixa { std::array::from_fn(|i| { let v = r.entre(f.dmin[i], f.dmax[i]); if r.f() < 0.5 { -v } else { v } }) } else {
            let mut d = [r.entre(-1.0, 1.0) * f.dir[0], r.entre(-1.0, 1.0) * f.dir[1], r.entre(-1.0, 1.0) * f.dir[2]];
            let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-4);
            let q = r.entre(f.dmin[0], f.dmax[0]);
            for i in 0..3 { d[i] *= q / l * if f.dir[i] == 0.0 { 0.0 } else { 1.0 }; }
            d };
        let d = sinal(d, f.sinal);
        let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-4);
        let v = r.entre(f.vmin, f.vmax);
        for i in 0..3 { p.p[i] = f.o[i] + d[i]; p.v[i] = d[i] / l * v; }
        let ve = |r: &mut Sorte, x: &Value, a: [f32; 3], b: [f32; 3]| -> [f32; 3] { let (a, b) = (v3(&x["min"], a), v3(&x["max"], b)); std::array::from_fn(|i| r.entre(a[i], b[i])) };
        let es = |r: &mut Sorte, x: &Value, a: f32, b: f32| { let e = n(&x["exponent"], 1.0).max(0.01); let u = r.f().powf(e); let (a, b) = (n(&x["min"], a), n(&x["max"], b)); a + (b - a) * u };
        for x in &self.ini {
            match x["name"].as_str().unwrap_or("") {
                "lifetimerandom" => p.vida = es(r, x, 0.0, 1.0),
                "sizerandom" => p.t = es(r, x, 0.0, 20.0),
                "alpharandom" => p.a = es(r, x, 0.05, 1.0),
                "colorrandom" => { let (a, b, u) = (v3(&x["min"], [0.0; 3]), v3(&x["max"], [255.0; 3]), r.f()); p.c = std::array::from_fn(|i| (a[i] + (b[i] - a[i]) * u) / 255.0); }
                "hsvcolorrandom" => { let h = r.entre(n(&x["huemin"], 0.0), n(&x["huemax"], 360.0)) / 60.0; let (s, v) = (r.entre(n(&x["saturationmin"], 0.5), n(&x["saturationmax"], 1.0)), r.entre(n(&x["valuemin"], 0.5), n(&x["valuemax"], 1.0))); p.c = std::array::from_fn(|i| { let k = ([5.0, 3.0, 1.0][i] + h) % 6.0; v - v * s * k.min(4.0 - k).clamp(0.0, 1.0) }); }
                "velocityrandom" => { let v = ve(r, x, [-32.0, -32.0, 0.0], [32.0, 32.0, 0.0]); for i in 0..3 { p.v[i] += v[i]; } }
                "rotationrandom" => p.r = ve(r, x, [0.0; 3], [0.0, 0.0, std::f32::consts::TAU]),
                "angularvelocityrandom" => p.w = ve(r, x, [0.0, 0.0, -5.0], [0.0, 0.0, 5.0]),
                "turbulentvelocityrandom" => {
                    let v = r.entre(n(&x["speedmin"], 100.0), n(&x["speedmax"], 250.0));
                    let c = curva([p.p[0] * 0.01 + r.f() * 3.0, p.p[1] * 0.01 + self.t * n(&x["timescale"], 1.0), n(&x["phasemax"], 0.1)]);
                    let a = c[0] * std::f32::consts::PI * n(&x["scale"], 1.0) + n(&x["offset"], 0.0);
                    let (fr, la) = (v3(&x["forward"], [0.0, 1.0, 0.0]), v3(&x["right"], [1.0, 0.0, 0.0]));
                    for i in 0..2 { p.v[i] += (fr[i] * a.cos() + la[i] * a.sin()) * v; }
                }
                "mapsequencebetweencontrolpoints" => { let q = n(&x["count"], 10.0).max(2.0); let (a, b) = (self.pc.first().copied().unwrap_or_default(), self.pc.get(1).copied().unwrap_or_default()); let mut u = (p.n as f32) % q / (q - 1.0); if x["limitbehavior"].as_str() == Some("mirror") && (p.n as f32 / q) as u32 % 2 == 1 { u = 1.0 - u; } for i in 0..3 { p.p[i] += a[i] + (b[i] - a[i]) * u; } }
                "positionoffsetrandom" => { let q = n(&x["distance"], 0.0); for i in 0..2 { p.p[i] += r.entre(-q, q); } }
                _ => {}
            }
        }
        p.vida = (p.vida * self.o.vida).max(0.001); p.t *= self.o.tam; p.a *= self.o.alfa;
        for v in &mut p.v { *v *= self.o.vel; }
        if let Some(c) = self.o.cor { p.c = std::array::from_fn(|i| p.c[i] * c[i]); }
        self.ps.push(p);
    }
    fn passo(&mut self, dt: f32) {
        self.t += dt;
        for k in 0..self.fontes.len() {
            let cheio = self.max;
            let f = &mut self.fontes[k];
            if self.t < f.atraso || (f.dura > 0.0 && self.t > f.atraso + f.dura) { continue; }
            let mut q = 0;
            if f.uma > 0 { q = f.uma; f.uma = 0; }
            f.sobra += f.taxa * self.o.taxa * dt;
            q += f.sobra as i32; f.sobra = f.sobra.fract();
            for _ in 0..q { if self.ps.len() >= cheio { break; } self.nascer(k); }
        }
        let t = self.t;
        for x in &self.op {
            match x["name"].as_str().unwrap_or("") {
                "movement" => { let (g, d) = (v3(&x["gravity"], [0.0; 3]), n(&x["drag"], 0.0)); for p in &mut self.ps { for i in 0..3 { p.v[i] += (g[i] - p.v[i] * d) * dt; p.p[i] += p.v[i] * dt; } } }
                "angularmovement" => { let (g, d) = (v3(&x["force"], [0.0; 3]), n(&x["drag"], 0.0)); for p in &mut self.ps { for i in 0..3 { p.w[i] += (g[i] - p.w[i] * d) * dt; p.r[i] += p.w[i] * dt; } } }
                "turbulence" => { let (es, ts, a, b, m, f0, f1) = (n(&x["scale"], 0.01), n(&x["timescale"], 1.0), n(&x["speedmin"], 500.0), n(&x["speedmax"], 1000.0), v3(&x["mask"], [1.0, 1.0, 0.0]), n(&x["phasemin"], 0.0), n(&x["phasemax"], 0.0)); for p in &mut self.ps { let fz = f0 + (f1 - f0) * p.s[5]; let c = curva([p.p[0] * es + fz, p.p[1] * es, t * ts * 0.1 + fz]); let v = a + (b - a) * p.s[4]; for i in 0..3 { p.v[i] += c[i] * v * m[i] * dt; } } }
                "controlpointattract" => { let c = self.pc.get(n(&x["controlpoint"], 0.0) as usize).copied().unwrap_or_default(); let o = v3(&x["origin"], [0.0; 3]); let (s, l) = (n(&x["scale"], 100.0), n(&x["threshold"], 512.0)); for p in &mut self.ps { let d: [f32; 3] = std::array::from_fn(|i| c[i] + o[i] - p.p[i]); let q = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt(); if q < l && q > 0.01 { for i in 0..3 { p.v[i] += d[i] / q * s * dt; } } } }
                "vortex" => { let (a, b, c) = (n(&x["speedinner"], 100.0), n(&x["speedouter"], 0.0), n(&x["distanceouter"], 650.0).max(1.0)); for p in &mut self.ps { let q = p.p[0].hypot(p.p[1]).max(0.01); let v = a + (b - a) * (q / c).min(1.0); p.v[0] += -p.p[1] / q * v * dt; p.v[1] += p.p[0] / q * v * dt; } }
                _ => {}
            }
        }
        for p in &mut self.ps { p.idade += dt; }
        if self.tipo == 2 { self.ps.retain(|p| p.idade < p.vida); } else { let mut i = 0; while i < self.ps.len() { if self.ps[i].idade >= self.ps[i].vida { self.ps.swap_remove(i); } else { i += 1; } } }
    }
    /// Tamanho, opacidade, cor e deslocamento de uma particula neste instante.
    fn aspecto(&self, p: &P) -> (f32, f32, [f32; 3], [f32; 3]) {
        let u = (p.idade / p.vida).clamp(0.0, 1.0);
        let (mut s, mut a, mut c, mut d) = (p.t, p.a, p.c, [0f32; 3]);
        let faixa = |f: &(f32, f32)| ((u - f.0) / (f.1 - f.0).max(1e-4)).clamp(0.0, 1.0);
        for x in &self.olhar {
            match x {
                Olhar::Some(i, o) => { if *i > 0.0 && u < *i { a *= u / i; } if u > *o && *o < 1.0 { a *= (1.0 - (u - o) / (1.0 - o)).max(0.0); } }
                Olhar::Alfa(i, f, q) => a *= i + (f - i) * faixa(q),
                Olhar::Tam(i, f, q) => s *= i + (f - i) * faixa(q),
                Olhar::Cor(i, f, q) => { let q = faixa(q); for k in 0..3 { c[k] *= i[k] + (f[k] - i[k]) * q; } }
                Olhar::Onda(k, f, h, e, m) => {
                    let w = p.idade * (f.0 + (f.1 - f.0) * p.s[0]) + h.0 + (h.1 - h.0) * p.s[1];
                    if *k == 2 { let e = e.0 + (e.1 - e.0) * p.s[2]; for i in 0..3 { d[i] += (w + i as f32 * 1.7).sin() * e * m[i]; } }
                    else { let v = e.0 + (e.1 - e.0) * (w.cos() * 0.5 + 0.5); if *k == 0 { a *= v; } else { s *= v; } }
                }
            }
        }
        (s, a, c, d)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn desenhar(&mut self, g: &Gpu, m: &M4, base: &M4, dt: f32, t: f32, cor: [f32; 4], persp: bool) {
        if self.comeco > 0.0 { let q = self.comeco; self.comeco = 0.0; let k = (q / 0.1) as i32; for _ in 0..k { self.passo(0.1); } }
        self.passo(dt);
        let mut m = *m;
        let d = self.desloca;
        for c in 0..3 { m[12 + c] += d[0] * m[c] + d[1] * m[4 + c] + d[2] * m[8 + c]; }
        let mvp = mul(&m, base);
        let _ = (self.mundo, persp, t);
        let f = &self.fig;
        let (mut v, mut ix): (Vec<Vx>, Vec<u32>) = (Vec::with_capacity(self.ps.len() * 4), Vec::with_capacity(self.ps.len() * 6));
        let prop = f.h / f.w.max(1.0);
        let uv = |p: &P| -> [f32; 4] { if let Some(a) = &f.anim { let n = a.1.len(); let k = if self.aleatorio { (p.q * n as f32) as usize } else { ((p.idade / p.vida * self.seq * n as f32) as usize) % n }; let q = &a.1[k.min(n - 1)]; [q.x / f.tw, q.y / f.th, (q.x + q.wx) / f.tw, (q.y + q.hy) / f.th] } else { [0.0, 0.0, f.w / f.tw, f.h / f.th] } };
        if self.tipo == 2 {
            // corda: uma fita que liga as particulas na ordem em que nasceram
            let mut l: Vec<&P> = self.ps.iter().collect();
            l.sort_by_key(|p| p.n);
            for (k, p) in l.iter().enumerate() {
                let (s, a, c, d) = self.aspecto(p);
                let (x, y) = (l[k.saturating_sub(1)].p, l[(k + 1).min(l.len() - 1)].p);
                let (dx, dy) = (y[0] - x[0], y[1] - x[1]);
                let q = dx.hypot(dy).max(1e-4);
                let (nx, ny) = (-dy / q * s * 0.5, dx / q * s * 0.5);
                let u = k as f32 / (l.len().max(2) - 1) as f32;
                let o = [p.p[0] + d[0], p.p[1] + d[1]];
                for (e, w) in [(1.0, 0.0), (-1.0, 1.0)] { v.push(Vx { p: [o[0] + nx * e, o[1] + ny * e, 0.0], uv: [w * f.w / f.tw, u * f.h / f.th], c: [c[0] * self.brilho, c[1] * self.brilho, c[2] * self.brilho, a] }); }
                if k > 0 { let b = (k as u32 - 1) * 2; ix.extend([b, b + 1, b + 2, b + 2, b + 1, b + 3]); }
            }
        } else {
            for p in &self.ps {
                let (s, a, c, d) = self.aspecto(p);
                if a <= 0.001 || s <= 0.0 { continue; }
                let (hx, hy) = (s * 0.5, s * 0.5 * if f.anim.is_some() { prop } else { 1.0 });
                let o = [p.p[0] + d[0], p.p[1] + d[1]];
                let (ax, ay) = if self.tipo == 1 {
                    let q = p.v[0].hypot(p.v[1]).max(1e-3);
                    let l = (q * self.comp).min(self.compmax * s.max(1.0)).max(s) * 0.5;
                    let (ux, uy) = (p.v[0] / q, p.v[1] / q);
                    ([uy * hx, -ux * hx], [ux * l, uy * l])
                } else {
                    let (sn, cs) = p.r[2].sin_cos();
                    let (cy, cx) = (p.r[1].cos(), p.r[0].cos());
                    ([cs * hx * cy, sn * hx * cy], [-sn * hy * cx, cs * hy * cx])
                };
                let q = uv(p);
                let k = [c[0] * self.brilho, c[1] * self.brilho, c[2] * self.brilho, a];
                let b = v.len() as u32;
                for (x, y, u, w) in [(-1.0, 1.0, q[0], q[1]), (1.0, 1.0, q[2], q[1]), (1.0, -1.0, q[2], q[3]), (-1.0, -1.0, q[0], q[3])] { v.push(Vx { p: [o[0] + ax[0] * x + ay[0] * y, o[1] + ax[1] * x + ay[1] * y, 0.0], uv: [u, w], c: k }); }
                ix.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
            }
        }
        g.por(&f.v, true);
        g.nosso("p", &mvp, cor, [1.0, 1.0, 0.0, 0.0], [match f.fm { Fm::Rg => 1.0, Fm::R => 2.0, _ => 0.0 }, 0.0, 0.0, 0.0], if self.soma { Mist::Soma } else { Mist::Alfa }, &v, &ix);
        for c in &mut self.filhos { c.desenhar(g, &m, base, dt, t, cor, persp); }
    }
}
