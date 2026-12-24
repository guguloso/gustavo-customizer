//! Pecas de apoio que as cenas esperam encontrar, escritas do zero: contas dos efeitos e texturas simples geradas aqui.
//! Com elas o motor funciona sem nada do Wallpaper Engine instalado. Se ele existir no PC, os arquivos de la tem preferencia.
use crate::we::{Fm, Mip, Tex};

const COMUM: &str = r#"
#define M_PI 3.14159265359
#define M_PI_HALF 1.57079632679
#define M_PI_2 6.28318530718
#define SQRT_2 1.41421356237
#define SQRT_3 1.73205080757
vec2 rotateVec2(vec2 v, float r) { float c = cos(r); float s = sin(r); return vec2(v.x * c - v.y * s, v.x * s + v.y * c); }
float greyscale(vec3 c) { return dot(c, vec3(0.299, 0.587, 0.114)); }
vec3 rgb2hsv(vec3 c) {
 float hi = max(c.r, max(c.g, c.b)); float lo = min(c.r, min(c.g, c.b)); float d = hi - lo; float h = 0.0;
 if (d > 0.00001) { if (hi == c.r) h = (c.g - c.b) / d; else if (hi == c.g) h = 2.0 + (c.b - c.r) / d; else h = 4.0 + (c.r - c.g) / d; h = h / 6.0; if (h < 0.0) h += 1.0; }
 return vec3(h, hi > 0.0 ? d / hi : 0.0, hi);
}
vec3 hsv2rgb(vec3 c) {
 float h = (c.x - floor(c.x)) * 6.0;
 vec3 k = saturate(vec3(abs(h - 3.0) - 1.0, 2.0 - abs(h - 2.0), 2.0 - abs(h - 4.0)));
 return c.z * (vec3(1.0, 1.0, 1.0) * (1.0 - c.y) + k * c.y);
}
"#;
const MISTURA: &str = r#"
#include "common.h"
vec3 gc_1(float v) { return vec3(v, v, v); }
float gc_lum(vec3 c) { return dot(c, vec3(0.3, 0.59, 0.11)); }
vec3 gc_cabe(vec3 c) {
 float l = gc_lum(c); float a = min(c.r, min(c.g, c.b)); float b = max(c.r, max(c.g, c.b));
 if (a < 0.0) c = gc_1(l) + (c - gc_1(l)) * l / max(l - a, 0.0001);
 if (b > 1.0) c = gc_1(l) + (c - gc_1(l)) * (1.0 - l) / max(b - l, 0.0001);
 return c;
}
vec3 gc_porlum(vec3 c, float l) { return gc_cabe(c + gc_1(l - gc_lum(c))); }
float gc_sat(vec3 c) { return max(c.r, max(c.g, c.b)) - min(c.r, min(c.g, c.b)); }
vec3 gc_porsat(vec3 c, float s) { float a = min(c.r, min(c.g, c.b)); float d = gc_sat(c); return d > 0.0001 ? (c - gc_1(a)) * s / d : gc_1(0.0); }
vec3 RGBToHSL(vec3 c) {
 float b = max(c.r, max(c.g, c.b)); float a = min(c.r, min(c.g, c.b)); float d = b - a; float l = (a + b) * 0.5;
 if (d < 0.00001) return vec3(0.0, 0.0, l);
 return vec3(rgb2hsv(c).x, d / max(1.0 - abs(2.0 * l - 1.0), 0.00001), l);
}
vec3 HSLToRGB(vec3 c) { float d = (1.0 - abs(2.0 * c.z - 1.0)) * c.y; return hsv2rgb(vec3(c.x, 1.0, 1.0)) * d + gc_1(c.z - d * 0.5); }
vec4 Desaturate(vec3 c, float q) { float g = gc_lum(c); return vec4(mix(c, gc_1(g), q), 1.0); }
vec3 ContrastSaturationBrightness(vec3 c, float brilho, float sat, float con) { vec3 b = c * brilho; vec3 s = mix(gc_1(dot(b, vec3(0.2125, 0.7154, 0.0721))), b, sat); return mix(gc_1(0.5), s, con); }
float BlendLinearDodgef(float a, float b) { return a + b; }
float BlendLinearBurnf(float a, float b) { return max(a + b - 1.0, 0.0); }
float BlendLightenf(float a, float b) { return max(a, b); }
float BlendDarkenf(float a, float b) { return min(a, b); }
float BlendScreenf(float a, float b) { return 1.0 - (1.0 - a) * (1.0 - b); }
float BlendOverlayf(float a, float b) { return a < 0.5 ? 2.0 * a * b : 1.0 - 2.0 * (1.0 - a) * (1.0 - b); }
float BlendSoftLightf(float a, float b) { return b < 0.5 ? 2.0 * a * b + a * a * (1.0 - 2.0 * b) : sqrt(abs(a)) * (2.0 * b - 1.0) + 2.0 * a * (1.0 - b); }
float BlendColorDodgef(float a, float b) { return b >= 1.0 ? b : min(a / (1.0 - b), 1.0); }
float BlendColorBurnf(float a, float b) { return b <= 0.0 ? b : max(1.0 - (1.0 - a) / b, 0.0); }
float BlendLinearLightf(float a, float b) { return b < 0.5 ? BlendLinearBurnf(a, 2.0 * b) : BlendLinearDodgef(a, 2.0 * (b - 0.5)); }
float BlendVividLightf(float a, float b) { return b < 0.5 ? BlendColorBurnf(a, 2.0 * b) : BlendColorDodgef(a, 2.0 * (b - 0.5)); }
float BlendPinLightf(float a, float b) { return b < 0.5 ? min(a, 2.0 * b) : max(a, 2.0 * (b - 0.5)); }
float BlendHardMixf(float a, float b) { return BlendVividLightf(a, b) < 0.5 ? 0.0 : 1.0; }
float BlendReflectf(float a, float b) { return b >= 1.0 ? b : min(a * a / (1.0 - b), 1.0); }
#define GC_3(f, xx, yy) vec3(f((xx).r, (yy).r), f((xx).g, (yy).g), f((xx).b, (yy).b))
vec3 BlendNormal(vec3 a, vec3 b) { return b; }
vec3 BlendLighten(vec3 a, vec3 b) { return max(a, b); }
vec3 BlendDarken(vec3 a, vec3 b) { return min(a, b); }
vec3 BlendMultiply(vec3 a, vec3 b) { return a * b; }
vec3 BlendAverage(vec3 a, vec3 b) { return (a + b) * 0.5; }
vec3 BlendAdd(vec3 a, vec3 b) { return min(a + b, gc_1(1.0)); }
vec3 BlendLinearDodge(vec3 a, vec3 b) { return min(a + b, gc_1(1.0)); }
vec3 BlendSubstract(vec3 a, vec3 b) { return max(a + b - gc_1(1.0), gc_1(0.0)); }
vec3 BlendLinearBurn(vec3 a, vec3 b) { return max(a + b - gc_1(1.0), gc_1(0.0)); }
vec3 BlendDifference(vec3 a, vec3 b) { return abs(a - b); }
vec3 BlendNegation(vec3 a, vec3 b) { return gc_1(1.0) - abs(gc_1(1.0) - a - b); }
vec3 BlendExclusion(vec3 a, vec3 b) { return a + b - 2.0 * a * b; }
vec3 BlendScreen(vec3 a, vec3 b) { return GC_3(BlendScreenf, a, b); }
vec3 BlendOverlay(vec3 a, vec3 b) { return GC_3(BlendOverlayf, a, b); }
vec3 BlendSoftLight(vec3 a, vec3 b) { return GC_3(BlendSoftLightf, a, b); }
vec3 BlendHardLight(vec3 a, vec3 b) { return GC_3(BlendOverlayf, b, a); }
vec3 BlendColorDodge(vec3 a, vec3 b) { return GC_3(BlendColorDodgef, a, b); }
vec3 BlendColorBurn(vec3 a, vec3 b) { return GC_3(BlendColorBurnf, a, b); }
vec3 BlendLinearLight(vec3 a, vec3 b) { return GC_3(BlendLinearLightf, a, b); }
vec3 BlendVividLight(vec3 a, vec3 b) { return GC_3(BlendVividLightf, a, b); }
vec3 BlendPinLight(vec3 a, vec3 b) { return GC_3(BlendPinLightf, a, b); }
vec3 BlendHardMix(vec3 a, vec3 b) { return GC_3(BlendHardMixf, a, b); }
vec3 BlendReflect(vec3 a, vec3 b) { return GC_3(BlendReflectf, a, b); }
vec3 BlendGlow(vec3 a, vec3 b) { return GC_3(BlendReflectf, b, a); }
vec3 BlendPhoenix(vec3 a, vec3 b) { return min(a, b) - max(a, b) + gc_1(1.0); }
vec3 BlendTint(vec3 a, vec3 b) { return gc_1(max(a.r, max(a.g, a.b))) * b; }
vec3 BlendHue(vec3 a, vec3 b) { return gc_porlum(gc_porsat(b, gc_sat(a)), gc_lum(a)); }
vec3 BlendSaturation(vec3 a, vec3 b) { return gc_porlum(gc_porsat(a, gc_sat(b)), gc_lum(a)); }
vec3 BlendColor(vec3 a, vec3 b) { return gc_porlum(b, gc_lum(a)); }
vec3 BlendLuminosity(vec3 a, vec3 b) { return gc_porlum(a, gc_lum(b)); }
#define BlendOpacity(xx, yy, ff, qq) mix(xx, ff(xx, yy), qq)
vec3 gc_modo(int m, vec3 a, vec3 b) {
 if (m == 1) return BlendDarken(a, b); if (m == 2) return BlendMultiply(a, b); if (m == 3) return BlendColorBurn(a, b); if (m == 4) return BlendSubstract(a, b); if (m == 5) return gc_lum(a) < gc_lum(b) ? a : b;
 if (m == 6) return BlendLighten(a, b); if (m == 7) return BlendScreen(a, b); if (m == 8) return BlendColorDodge(a, b); if (m == 9) return BlendAdd(a, b); if (m == 10) return gc_lum(a) > gc_lum(b) ? a : b;
 if (m == 11) return BlendOverlay(a, b); if (m == 12) return BlendSoftLight(a, b); if (m == 13) return BlendHardLight(a, b); if (m == 14) return BlendVividLight(a, b); if (m == 15) return BlendLinearLight(a, b);
 if (m == 16) return BlendPinLight(a, b); if (m == 17) return BlendHardMix(a, b); if (m == 18) return BlendDifference(a, b); if (m == 19) return BlendExclusion(a, b); if (m == 20) return BlendSubstract(a, b);
 if (m == 21) return BlendReflect(a, b); if (m == 22) return BlendGlow(a, b); if (m == 23) return BlendPhoenix(a, b); if (m == 24) return BlendAverage(a, b); if (m == 25) return BlendNegation(a, b);
 if (m == 26) return BlendHue(a, b); if (m == 27) return BlendSaturation(a, b); if (m == 28) return BlendColor(a, b); if (m == 29) return BlendLuminosity(a, b); if (m == 30) return BlendTint(a, b);
 return b;
}
vec3 ApplyBlending(int m, vec3 a, vec3 b, float q) { if (m == 31) return a + b * q; return mix(a, gc_modo(m, a, b), q); }
"#;
const PERSPECTIVA: &str = r#"
mat3 squareToQuad(vec2 p0, vec2 p1, vec2 p2, vec2 p3) {
 vec2 a = p1 - p2; vec2 b = p3 - p2; vec2 s = p0 - p1 + p2 - p3;
 float d = a.x * b.y - b.x * a.y; if (abs(d) < 0.0000001) d = 0.0000001;
 float g = (s.x * b.y - b.x * s.y) / d; float h = (a.x * s.y - s.x * a.y) / d;
 return mat3(p1.x - p0.x + g * p1.x, p1.y - p0.y + g * p1.y, g, p3.x - p0.x + h * p3.x, p3.y - p0.y + h * p3.y, h, p0.x, p0.y, 1.0);
}
mat3 inverse(mat3 m) {
 vec3 a = m[0]; vec3 b = m[1]; vec3 c = m[2];
 vec3 x = cross(b, c); vec3 y = cross(c, a); vec3 z = cross(a, b); float d = dot(a, x); if (abs(d) < 0.0000001) d = 0.0000001;
 return mat3(x.x, y.x, z.x, x.y, y.y, z.y, x.z, y.z, z.z) / d;
}
"#;
const BORRAO: &str = r#"
vec4 gc_borra(vec2 u, vec2 d, int n, float s) {
 vec4 t = vec4(0.0, 0.0, 0.0, 0.0); float w = 0.0;
 for (int k = -n; k <= n; k++) { float g = exp(-0.5 * float(k * k) / (s * s)); t += texSample2D(g_Texture0, u + d * float(k)) * g; w += g; }
 return t / w;
}
vec4 blur13a(vec2 u, vec2 d) { return gc_borra(u, d, 6, 2.0); }
vec4 blur7a(vec2 u, vec2 d) { return gc_borra(u, d, 3, 1.4); }
vec4 blur3a(vec2 u, vec2 d) { return gc_borra(u, d, 1, 0.85); }
vec3 blur13(vec2 u, vec2 d) { return blur13a(u, d).rgb; }
vec3 blur7(vec2 u, vec2 d) { return blur7a(u, d).rgb; }
vec3 blur3(vec2 u, vec2 d) { return blur3a(u, d).rgb; }
vec2 blurRotateVec2(vec2 v, float r) { float c = cos(r); float s = sin(r); return vec2(v.x * c - v.y * s, v.x * s + v.y * c); }
vec4 gc_gira(vec2 u, vec2 c, float q, int n, float s) {
 vec4 t = vec4(0.0, 0.0, 0.0, 0.0); float w = 0.0;
 for (int k = -n; k <= n; k++) { float g = exp(-0.5 * float(k * k) / (s * s)); t += texSample2D(g_Texture0, c + blurRotateVec2(u - c, q * float(k) / float(n))) * g; w += g; }
 return t / w;
}
vec4 blurRadial13a(vec2 u, vec2 c, float q) { return gc_gira(u, c, q, 6, 2.0); }
vec4 blurRadial7a(vec2 u, vec2 c, float q) { return gc_gira(u, c, q, 3, 1.4); }
vec4 blurRadial3a(vec2 u, vec2 c, float q) { return gc_gira(u, c, q, 1, 0.85); }
"#;
const COMPOR: &str = r#"
vec2 ApplyCompositeOffset(vec2 u, vec2 t) { return u; }
vec4 ApplyComposite(vec4 a, vec4 b) { return b; }
"#;
const FORMATO: &str = "#define FORMAT_RG88 8\n#define FORMAT_R8 9\n";

/// Um arquivo de texto de apoio, se existir versao nossa.
pub fn arquivo(p: &str) -> Option<&'static [u8]> {
    let s = match p {
        "shaders/common.h" => COMUM, "shaders/common_blending.h" => MISTURA, "shaders/common_perspective.h" => PERSPECTIVA, "shaders/common_blur.h" => BORRAO,
        "shaders/common_composite.h" => COMPOR, "shaders/common_normal.h" | "shaders/common_fragment.h" => FORMATO,
        "models/util/fullscreenlayer.json" => r#"{"fullscreen":true,"passthrough":true}"#,
        "models/util/composelayer.json" => r#"{"passthrough":true}"#,
        "models/util/projectlayer.json" => r#"{"passthrough":true,"autosize":true}"#,
        "models/util/solidlayer.json" => r#"{"solidlayer":true}"#,
        _ => return None,
    };
    Some(s.as_bytes())
}

// texturas -------------------------------------------------------------------
fn sorte(x: i32, y: i32, s: u32) -> f32 { let mut h = (x as u32).wrapping_mul(0x9E3779B1) ^ (y as u32).wrapping_mul(0x85EBCA77) ^ s.wrapping_mul(0xC2B2AE3D); h = (h ^ (h >> 15)).wrapping_mul(0x2C1B3C6D); h = (h ^ (h >> 12)).wrapping_mul(0x297A2D39); (h ^ (h >> 15)) as f32 / u32::MAX as f32 }
/// Ruido suave que emenda nas bordas, com `n` celulas por lado.
fn suave(x: f32, y: f32, n: i32, s: u32) -> f32 {
    let (px, py) = (x * n as f32, y * n as f32);
    let (ix, iy) = (px.floor() as i32, py.floor() as i32);
    let f = |t: f32| t * t * (3.0 - 2.0 * t);
    let (fx, fy) = (f(px - ix as f32), f(py - iy as f32));
    let v = |a: i32, b: i32| sorte((ix + a).rem_euclid(n), (iy + b).rem_euclid(n), s);
    let (a, b) = (v(0, 0) + (v(1, 0) - v(0, 0)) * fx, v(0, 1) + (v(1, 1) - v(0, 1)) * fx);
    a + (b - a) * fy
}
fn nuvem(x: f32, y: f32, n: i32, oit: u32, s: u32) -> f32 { let (mut t, mut w, mut a) = (0.0, 0.0, 1.0); for k in 0..oit { t += suave(x, y, n << k, s + k * 7) * a; w += a; a *= 0.55; } t / w }
/// Textura simples para um nome conhecido. Particulas sem nome conhecido viram um ponto macio.
pub fn textura(n: &str) -> Option<Tex> {
    let n = n.to_lowercase();
    let parte = n.starts_with("particle/");
    if !(parte || n.starts_with("util/") || n.starts_with("gradient/")) { return None; }
    let tem = |l: &[&str]| l.iter().any(|x| n.contains(x));
    let semente = crate::ui::id(&n) as u32;
    let (mut w, mut h) = (128u32, 128u32);
    if tem(&["white", "black", "noflow"]) { (w, h) = (4, 4); } else if tem(&["noise", "perlin", "clouds", "fog", "smoke", "steam"]) { (w, h) = (256, 256); } else if tem(&["shaft", "beam"]) { (w, h) = (128, 256); } else if tem(&["drop", "rain"]) { (w, h) = (32, 128); } else if n.starts_with("gradient/") { (w, h) = (128, 2); }
    let pinta = |x: f32, y: f32, px: i32, py: i32| -> [f32; 4] {
        let (cx, cy) = (x * 2.0 - 1.0, y * 2.0 - 1.0);
        let r = cx.hypot(cy);
        let branco = |a: f32| [1.0, 1.0, 1.0, a.clamp(0.0, 1.0)];
        let corte = |v: f32, a: f32, b: f32| { let t = ((v - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
        if n.contains("white") { return [1.0; 4]; }
        if n.contains("black") { return [0.0, 0.0, 0.0, 1.0]; }
        if n.contains("noflow") { return [0.498, 0.498, 0.498, 1.0]; }
        if n.ends_with("_normal") { return [0.5, 0.5, 1.0, 1.0]; }
        if n.starts_with("gradient/") {
            if n.contains("fire") { return [corte(x, 0.0, 0.45), corte(x, 0.3, 0.8), corte(x, 0.7, 1.0), 1.0]; }
            if n.contains("irid") { let c = |d: f32| 0.5 + 0.5 * ((x + d) * std::f32::consts::TAU).cos(); return [c(0.0), c(0.33), c(0.67), 1.0]; }
            return [x, x, x, 1.0];
        }
        if n.contains("perlin") { return std::array::from_fn(|k| nuvem(x, y, 8, 4, 11 + k as u32 * 31)); }
        if n.contains("clouds") { let v = corte(nuvem(x, y, 4, 5, 5), 0.05, 0.95); return [v, v, v, 1.0]; }
        if !parte { return [sorte(px, py, 1), sorte(px, py, 2), sorte(px, py, 3), 1.0]; }
        if tem(&["fog", "smoke", "steam", "cloud"]) { return branco(corte(nuvem(x, y, 3, 5, semente), 0.3, 0.8) * corte(1.0 - r, 0.0, 0.9) * 0.6); }
        if tem(&["shaft", "beam"]) { return branco(corte(nuvem(x, 0.0, 5, 3, semente), 0.35, 0.85) * corte(1.0 - cx.abs(), 0.0, 0.5) * corte(1.0 - cy.abs(), 0.0, 0.7) * 0.6); }
        if tem(&["star", "flare", "spark"]) { let p = (-r * r * 40.0).exp() + (-cx.abs() * 28.0 - cy.abs() * 3.5).exp() * 0.8 + (-cy.abs() * 28.0 - cx.abs() * 3.5).exp() * 0.8; return branco(p * corte(1.0 - r, 0.0, 0.3)); }
        if tem(&["leaves", "leaf", "petal", "feather"]) { let (a, b) = ((cx + cy) * 0.707, (cy - cx) * 0.707); let l = 0.42 * (1.0 - a * a).max(0.0) * (1.0 - 0.25 * a); let v = 0.78 + 0.22 * (1.0 - corte(b.abs(), 0.0, 0.05)); return [v, v, v, corte(l - b.abs(), 0.0, 0.05)]; }
        if tem(&["drop", "rain"]) { return branco(corte(1.0 - cx.abs() * 1.6, 0.0, 0.9) * corte(y, 0.0, 0.75) * corte(1.0 - y, 0.0, 0.12)); }
        if tem(&["debris", "dust", "dirt", "ash"]) { let b = 0.2 + 0.26 * suave(x, y, 5, semente); return branco(corte(b - r, 0.0, 0.18)); }
        if tem(&["halo", "glow", "light"]) { return branco((-r * r * 5.0).exp() * corte(1.0 - r, 0.0, 0.5)); }
        if n.contains("chromatic") { let c = |d: f32| corte(1.0 - (cx - d).hypot(cy) * 1.25, 0.0, 0.12); let (a, b, d) = (c(-0.08), c(0.0), c(0.08)); return [a, b, d, a.max(b).max(d)]; }
        branco(corte(1.0 - r, 0.0, 0.6))
    };
    let mut b = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h { for x in 0..w { for v in pinta((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32, x as i32, y as i32) { b.push((v.clamp(0.0, 1.0) * 255.0).round() as u8); } } }
    Some(Tex { fm: Fm::Rgba, flags: if parte || n.starts_with("gradient/") { 2 } else { 0 }, w, h, imgs: vec![vec![Mip { w, h, b }]], seq: vec![], video: false })
}
