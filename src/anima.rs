//! Animacoes de janela: as prontas e as que a pessoa cria. So contas: quem desenha e `janelas` (de verdade) e a pagina Animacoes (previa).
use crate::barra::Cfg;
use serde_json::{json, Value};
use std::sync::Mutex;

pub type Q = (f32, f32, f32, f32); // x, y, largura, altura
#[derive(Clone, Debug, PartialEq)]
pub struct Anim { pub id: String, pub nome: String, pub genio: bool, /** Quanto vai ate o icone do dock (0 a 1). */ pub icone: f32, /** Tamanho no fim. */ pub ex: f32, pub ey: f32, /** Deslocamento no fim, em partes da janela. */ pub dx: f32, pub dy: f32, pub incl: f32, pub onda: f32, pub op: f32, pub ms: f32, pub c: [f32; 4] }
const SUAVE: [f32; 4] = [0.4, 0.0, 0.2, 1.0];
const SAI: [f32; 4] = [0.2, 0.7, 0.2, 1.0];
#[allow(clippy::too_many_arguments)]
fn a(id: &str, nome: &str, icone: f32, ex: f32, ey: f32, dx: f32, dy: f32, incl: f32, onda: f32, op: f32, ms: f32, c: [f32; 4]) -> Anim { Anim { id: id.into(), nome: nome.into(), genio: id == "genio", icone, ex, ey, dx, dy, incl, onda, op, ms, c } }
pub const IDS: &[&str] = &["genio", "escala", "surgir", "zoom", "subir", "cair", "elastico", "gelatina", "onda", "fita", "porta", "deslizar", "voar", "dissolver", "nenhuma"];
pub fn prontas() -> Vec<Anim> { vec![
    a("genio", "Gênio", 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 430.0, [0.0, 0.0, 1.0, 1.0]),
    a("escala", "Escala", 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 300.0, SUAVE),
    a("surgir", "Surgir", 0.0, 0.92, 0.92, 0.0, 0.0, 0.0, 0.0, 0.0, 200.0, SAI),
    a("zoom", "Zoom", 0.0, 1.14, 1.14, 0.0, 0.0, 0.0, 0.0, 0.0, 240.0, SAI),
    a("subir", "Subir", 0.0, 0.97, 0.97, 0.0, 0.12, 0.0, 0.0, 0.0, 260.0, SAI),
    a("cair", "Cair", 0.0, 0.96, 0.96, 0.05, 0.42, 0.16, 0.0, 0.0, 380.0, [0.5, 0.0, 0.9, 0.6]),
    a("elastico", "Elástico", 0.0, 0.7, 0.7, 0.0, 0.0, 0.0, 0.0, 0.0, 420.0, [0.3, 1.7, 0.5, 1.0]),
    a("gelatina", "Gelatina", 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.07, 0.0, 480.0, SUAVE),
    a("onda", "Onda", 0.0, 0.94, 0.94, 0.0, 0.05, 0.0, 0.045, 0.0, 420.0, SUAVE),
    a("fita", "Fita", 0.0, 1.0, 0.01, 0.0, 0.0, 0.0, 0.0, 0.5, 240.0, SUAVE),
    a("porta", "Porta", 0.0, 0.01, 1.0, 0.0, 0.0, 0.0, 0.0, 0.5, 240.0, SUAVE),
    a("deslizar", "Deslizar", 0.0, 1.0, 1.0, -0.22, 0.0, 0.0, 0.0, 0.0, 280.0, SAI),
    a("voar", "Voar", 1.0, 1.0, 1.0, 0.0, 0.0, 0.55, 0.0, 0.0, 380.0, [0.45, 0.05, 0.3, 1.0]),
    a("dissolver", "Dissolver", 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 220.0, SUAVE),
    a("nenhuma", "Sem animação", 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, SUAVE),
] }
impl Anim {
    pub fn de(v: &Value) -> Option<Anim> {
        let n = |k: &str, d: f32, a: f32, b: f32| (v[k].as_f64().unwrap_or(d as f64) as f32).clamp(a, b);
        let c = |k: usize, d: f32| v["curva"][k].as_f64().unwrap_or(d as f64) as f32;
        let nome: String = v["nome"].as_str()?.chars().take(30).collect();
        Some(Anim { id: format!("minha:{nome}"), nome, genio: false, icone: n("icone", 0.0, 0.0, 1.0), ex: n("largura", 0.9, 0.01, 1.6), ey: n("altura", 0.9, 0.01, 1.6), dx: n("lado", 0.0, -1.0, 1.0), dy: n("cima", 0.0, -1.0, 1.0), incl: n("inclina", 0.0, -1.0, 1.0), onda: n("onda", 0.0, 0.0, 0.2), op: n("opacidade", 0.0, 0.0, 1.0), ms: n("tempo", 300.0, 60.0, 1200.0), c: [c(0, 0.4).clamp(0.0, 1.0), c(1, 0.0).clamp(-1.0, 2.0), c(2, 0.2).clamp(0.0, 1.0), c(3, 1.0).clamp(-1.0, 2.0)] })
    }
    pub fn json(&self) -> Value { let f = |v: f32| (v as f64 * 1000.0).round() / 1000.0; json!({"nome": self.nome, "icone": f(self.icone), "largura": f(self.ex), "altura": f(self.ey), "lado": f(self.dx), "cima": f(self.dy), "inclina": f(self.incl), "onda": f(self.onda), "opacidade": f(self.op), "tempo": f(self.ms), "curva": self.c.map(f)}) }
}
/// Curva de Bezier como a do CSS: do tempo (0 a 1) para o quanto ja andou.
pub fn curva(c: &[f32; 4], t: f32) -> f32 {
    if t <= 0.0 { return 0.0; } if t >= 1.0 { return 1.0; }
    let b = |a: f32, b: f32, s: f32| 3.0 * (1.0 - s) * (1.0 - s) * s * a + 3.0 * (1.0 - s) * s * s * b + s * s * s;
    let (mut i, mut f) = (0.0, 1.0);
    for _ in 0..18 { let m = (i + f) / 2.0; if b(c[0], c[2], m) < t { i = m; } else { f = m; } }
    b(c[1], c[3], (i + f) / 2.0)
}
fn suave(t: f32) -> f32 { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
/// Um instante da animacao: onde cada linha da janela vai parar.
pub struct Cena<'a> { a: &'a Anim, j: Q, i: Q, e: f32, q: f32, pub y: f32, pub h: f32, pub op: f32, x: f32, w: f32, af: f32, curso: f32 }
/// `t`: 0 a 1. `volta`: ao contrario (a janela esta aparecendo).
pub fn cena<'a>(a: &'a Anim, t: f32, volta: bool, j: Q, i: Q) -> Cena<'a> {
    let q = if volta { 1.0 - t } else { t };
    if a.genio { // primeiro a base se estica e afina ate o icone; depois tudo escorre por esse funil
        let (af, es) = (suave(q / 0.45), suave((q - 0.22) / 0.78).powf(1.15));
        let fundo = i.1 + i.3 * 0.75;
        let topo = j.1 + (fundo - j.1) * es;
        let base = j.1 + j.3 + (fundo - j.1 - j.3) * af;
        return Cena { a, j, i, e: es, q, y: topo, h: (base - topo).max(1.0), op: (1.0 - ((q - 0.86) / 0.14).max(0.0)).clamp(0.0, 1.0), x: 0.0, w: 0.0, af, curso: (i.1 - j.1).max(1.0) };
    }
    let e = if volta { 1.0 - curva(&a.c, t) } else { curva(&a.c, t) };
    let (w, h) = (j.2 * a.ex, j.3 * a.ey);
    let f = (j.0 + (j.2 - w) / 2.0 + a.dx * j.2, j.1 + (j.3 - h) / 2.0 + a.dy * j.3, w, h);
    let m = |a: f32, b: f32, k: f32| a + (b - a) * k;
    let f = (m(f.0, i.0, a.icone), m(f.1, i.1, a.icone), m(f.2, i.2, a.icone), m(f.3, i.3, a.icone));
    let ap = suave(if a.icone > 0.5 { ((q - 0.55) / 0.45).max(0.0) } else { q });
    Cena { a, j, i, e, q, x: m(j.0, f.0, e), y: m(j.1, f.1, e), w: m(j.2, f.2, e).max(1.0), h: m(j.3, f.3, e).max(1.0), op: (1.0 - (1.0 - a.op) * ap).clamp(0.0, 1.0), af: 0.0, curso: 1.0 }
}
impl Cena<'_> {
    /// Para a linha `y` da tela: de que altura da janela ela vem (0 a 1), onde comeca e que largura tem.
    pub fn linha(&self, y: f32) -> (f32, f32, f32) {
        let v = (y - self.y) / self.h;
        if self.a.genio { let c = suave((y - self.j.1) / self.curso) * self.af; return (v, self.j.0 + (self.i.0 + self.i.2 * 0.1 - self.j.0) * c, self.j.2 + (self.i.2 * 0.8 - self.j.2) * c); }
        let meio = (std::f32::consts::PI * self.q).sin();
        (v, self.x + self.a.incl * self.w * (0.5 - v) * if self.a.icone > 0.5 { meio } else { self.e } + self.a.onda * self.w * (v * 9.0 + self.q * 10.0).sin() * meio, self.w)
    }
}
/// Retangulo que cobre a animacao inteira.
pub fn area(a: &Anim, j: Q, i: Q) -> Q {
    if a.genio { let (x, y) = (j.0.min(i.0) - 4.0, j.1.min(i.1)); return (x, y, (j.0 + j.2).max(i.0 + i.2) + 4.0 - x, (j.1 + j.3).max(i.1 + i.3) + 4.0 - y); }
    let mut o = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for k in 0..=24 { let c = cena(a, k as f32 / 24.0, false, j, i); o.1 = o.1.min(c.y); o.3 = o.3.max(c.y + c.h); for n in 0..=6 { let (_, x, w) = c.linha(c.y + c.h * n as f32 / 6.0); o.0 = o.0.min(x); o.2 = o.2.max(x + w); } }
    let f = 6.0 + a.onda * j.2;
    (o.0 - f, o.1 - 6.0, o.2 - o.0 + 2.0 * f, o.3 - o.1 + 12.0)
}

// as que valem agora -----------------------------------------------------------
pub fn minhas(c: &Cfg) -> Vec<Anim> { c.g("animacoes").and_then(|v| v.as_array()).into_iter().flatten().filter_map(Anim::de).take(60).collect() }
/// (opcao no config, a que vale se nada foi escolhido)
pub const VEZES: [(&str, &str); 3] = [("anim_estilo", "genio"), ("anim_abre", "escala"), ("anim_fecha", "surgir")];
pub fn achar(c: &Cfg, k: usize) -> Anim {
    let (ch, pad) = VEZES[k];
    let n = c.s(ch, pad);
    let p = prontas();
    minhas(c).into_iter().find(|a| a.id == n).or_else(|| p.iter().find(|a| a.id == n).cloned()).unwrap_or_else(|| p.into_iter().find(|a| a.id == pad).unwrap())
}
static AGORA: Mutex<Option<[Anim; 3]>> = Mutex::new(None);
pub fn carregar(c: &Cfg) { let f = 100.0 / c.n("anim_ritmo", 100).clamp(40, 250) as f32; let lado = c.s("dock_lado", "baixo") != "baixo"; *AGORA.lock().unwrap() = Some([0, 1, 2].map(|k| { let mut a = achar(c, k); if a.genio && lado { a = prontas().swap_remove(1); } a.ms *= f; a })); } // o genio escorre para baixo: com o dock de lado vira escala
/// 0 minimizar e restaurar, 1 abrir, 2 fechar.
pub fn vale(k: usize) -> Anim { AGORA.lock().unwrap().as_ref().map(|a| a[k].clone()).unwrap_or_else(|| prontas().swap_remove(k)) }
