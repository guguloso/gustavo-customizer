//! Traduz os shaders do Wallpaper Engine (um GLSL proprio deles) para HLSL e compila.
use crate::we::Fonte;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use windows::core::PCSTR;
use windows::Win32::Graphics::Direct3D::Fxc::*;
use windows::Win32::Graphics::Direct3D::ID3DBlob;

#[derive(Clone, Debug)]
pub struct Uni { pub nome: String, pub tipo: String, pub n: usize, pub reg: usize, pub mat: String, pub pad: Vec<f32> }
#[derive(Clone, Debug)]
pub struct Amostra { pub i: usize, pub pad: String, pub combo: String }
pub struct Metade { pub blob: Vec<u8>, pub unis: Vec<Uni>, pub regs: usize }
pub struct Prog { pub mvp: bool, pub vs: Metade, pub ps: Metade, pub ams: Vec<Amostra> }
pub type Combos = BTreeMap<String, i64>;

/// Le os numeros de "1 2 3", 1.5, true, ou {"value": ...}.
pub fn nums(v: &Value) -> Vec<f32> {
    match v { Value::String(s) => s.split_whitespace().filter_map(|x| x.parse().ok()).collect(), Value::Number(n) => vec![n.as_f64().unwrap_or(0.0) as f32], Value::Bool(b) => vec![*b as u8 as f32], Value::Array(a) => a.iter().flat_map(nums).collect(), Value::Object(o) => o.get("value").map(nums).unwrap_or_default(), _ => vec![] }
}
fn incluir(f: &Fonte, s: &str, ja: &mut HashSet<String>, fundo: u32) -> String {
    let mut o = String::with_capacity(s.len());
    for l in s.lines() {
        if let Some(r) = l.trim_start().strip_prefix("#include") {
            let n = r.trim().trim_matches(|c| c == '"' || c == '<' || c == '>').to_string();
            if fundo < 12 && ja.insert(n.clone()) { if let Some(t) = f.txt(&format!("shaders/{n}")) { o += &incluir(f, &t, ja, fundo + 1); } }
            o.push('\n');
        } else { o += l; o.push('\n'); }
    }
    o
}
// pequeno pre-processador, so para saber quais declaracoes valem ------------
struct Exp<'a> { t: Vec<String>, p: usize, d: &'a HashMap<String, String> }
impl Exp<'_> {
    fn ver(&self) -> &str { self.t.get(self.p).map_or("", |s| s) }
    fn come(&mut self, s: &str) -> bool { if self.ver() == s { self.p += 1; true } else { false } }
    fn valor(&self, n: &str, k: u32) -> i64 { if let Ok(v) = n.trim_end_matches(['u', 'U', 'l', 'L', 'f']).parse::<f64>() { return v as i64; } match self.d.get(n) { Some(v) if k < 8 => self.valor(v.trim().trim_matches(['(', ')']), k + 1), _ => 0 } }
    fn atomo(&mut self) -> i64 {
        if self.come("(") { let v = self.nivel(0); self.come(")"); return v; }
        if self.come("!") { return (self.atomo() == 0) as i64; }
        if self.come("-") { return -self.atomo(); }
        if self.come("defined") { let p = self.come("("); let n = self.ver().to_string(); self.p += 1; if p { self.come(")"); } return self.d.contains_key(&n) as i64; }
        let n = self.ver().to_string(); self.p += 1; self.valor(&n, 0)
    }
    fn nivel(&mut self, n: usize) -> i64 {
        const O: [&[&str]; 7] = [&["||"], &["&&"], &["==", "!="], &["<=", ">=", "<", ">"], &["+", "-"], &["*", "/", "%"], &[]];
        if n == 6 { return self.atomo(); }
        let mut a = self.nivel(n + 1);
        while let Some(o) = O[n].iter().find(|o| **o == self.ver()).copied() {
            self.p += 1;
            let b = self.nivel(n + 1);
            a = match o { "||" => (a != 0 || b != 0) as i64, "&&" => (a != 0 && b != 0) as i64, "==" => (a == b) as i64, "!=" => (a != b) as i64, "<=" => (a <= b) as i64, ">=" => (a >= b) as i64, "<" => (a < b) as i64, ">" => (a > b) as i64, "+" => a + b, "-" => a - b, "*" => a * b, "/" => if b == 0 { 0 } else { a / b }, _ => if b == 0 { 0 } else { a % b } };
        }
        a
    }
}
fn fichas(s: &str) -> Vec<String> {
    let c: Vec<char> = s.chars().collect();
    let (mut o, mut i) = (vec![], 0);
    while i < c.len() {
        if c[i].is_whitespace() { i += 1; } else if c[i].is_alphanumeric() || c[i] == '_' || c[i] == '.' { let a = i; while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_' || c[i] == '.') { i += 1; } o.push(c[a..i].iter().collect()); }
        else { let d: String = c[i..(i + 2).min(c.len())].iter().collect(); if ["||", "&&", "==", "!=", "<=", ">="].contains(&d.as_str()) { o.push(d); i += 2; } else { o.push(c[i].to_string()); i += 1; } }
    }
    o
}
/// Mantem so as linhas que valem para estes combos.
fn filtrar(s: &str, cs: &Combos) -> String {
    let mut d: HashMap<String, String> = cs.iter().map(|(k, v)| (k.clone(), v.to_string())).collect();
    let (mut o, mut pilha) = (String::with_capacity(s.len()), Vec::<(bool, bool)>::new()); // (vale, ja teve um que valeu)
    let s = s.replace("\\\r\n", " ").replace("\\\n", " ");
    for l in s.lines() {
        let t = l.trim_start();
        let vale = pilha.iter().all(|p| p.0);
        if let Some(r) = t.strip_prefix('#') {
            let r = r.trim_start();
            let (k, a) = r.split_at(r.find(|c: char| !c.is_alphabetic()).unwrap_or(r.len()));
            let a = a.split("//").next().unwrap_or("").trim();
            let conta = |d: &HashMap<String, String>| Exp { t: fichas(a), p: 0, d }.nivel(0) != 0;
            match k {
                "if" => { let v = vale && conta(&d); pilha.push((v, v || !vale)); }
                "ifdef" => { let v = vale && d.contains_key(a); pilha.push((v, v || !vale)); }
                "ifndef" => { let v = vale && !d.contains_key(a); pilha.push((v, v || !vale)); }
                "elif" => if let Some((_, teve)) = pilha.pop() { let v = !teve && pilha.iter().all(|p| p.0) && conta(&d); pilha.push((v, teve || v)); },
                "else" => if let Some((_, teve)) = pilha.pop() { pilha.push((!teve, true)); },
                "endif" => { pilha.pop(); }
                "define" if vale => { let mut p = a.splitn(2, char::is_whitespace); let n = p.next().unwrap_or(""); if !n.contains('(') { d.insert(n.into(), p.next().unwrap_or("").into()); } o += l; }
                "undef" if vale => { d.remove(a); o += l; }
                _ => {}
            }
            o.push('\n');
        } else { if vale { o += l; } o.push('\n'); }
    }
    o
}
fn regs(t: &str) -> usize { match t { "mat4" | "mat4x4" => 4, "mat3" | "mat4x3" | "mat3x3" => if t == "mat4x3" { 4 } else { 3 }, "mat2" => 2, _ => 1 } }

/// Combos padrao anotados no proprio shader. Devolve tambem os que dependem de textura.
fn anotados(s: &str, cs: &mut Combos) {
    for l in s.lines() { if let Some(i) = l.find("[COMBO]") { if let Ok(j) = serde_json::from_str::<Value>(l[i + 7..].trim()) { if let Some(c) = j["combo"].as_str() { cs.entry(c.to_uppercase()).or_insert(j["default"].as_i64().unwrap_or(0)); } } } }
}
fn amostras(s: &str) -> Vec<Amostra> {
    s.lines().filter_map(|l| { let t = l.trim(); let r = t.strip_prefix("uniform")?.trim_start(); let r = r.strip_prefix("sampler2D")?; let n = r.trim_start().trim_start_matches("Comparison").trim(); let i = n.strip_prefix("g_Texture")?.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().ok()?;
        let j: Value = t.find("//").and_then(|k| serde_json::from_str(t[k + 2..].trim()).ok()).unwrap_or(Value::Null);
        Some(Amostra { i, pad: j["default"].as_str().unwrap_or("").into(), combo: j["combo"].as_str().unwrap_or("").to_uppercase() }) }).collect()
}
struct Lido { corpo: String, unis: Vec<Uni>, regs: usize, var: Vec<(String, String, String)>, atr: Vec<(String, String)>, ams: Vec<usize> }
fn separar(s: &str) -> Lido {
    let mut l = Lido { corpo: String::new(), unis: vec![], regs: 0, var: vec![], atr: vec![], ams: vec![] };
    for li in s.lines() {
        let t = li.trim_start();
        let w = t.split_whitespace().next().unwrap_or("");
        if !matches!(w, "uniform" | "varying" | "attribute" | "in" | "out") || !t.contains(';') { if !t.starts_with("precision") { l.corpo += li; } l.corpo.push('\n'); continue; }
        let (dec, com) = t.split_once(';').unwrap();
        let mut p = dec[w.len()..].trim().splitn(2, char::is_whitespace);
        let (mut tipo, mut nomes) = (p.next().unwrap_or("").to_string(), p.next().unwrap_or("").to_string());
        if ["lowp", "mediump", "highp", "centroid", "flat"].contains(&tipo.as_str()) { let n = nomes.clone(); let mut p = n.trim().splitn(2, char::is_whitespace); tipo = p.next().unwrap_or("").into(); nomes = p.next().unwrap_or("").into(); }
        let j: Value = com.find("//").and_then(|k| serde_json::from_str(com[k + 2..].trim()).ok()).unwrap_or(Value::Null);
        for n in nomes.split(',') {
            let n = n.trim();
            if tipo.starts_with("sampler2D") { if let Some(i) = n.strip_prefix("g_Texture").and_then(|x| x.parse().ok()) { l.ams.push(i); } continue; }
            match w {
                "uniform" => {
                    let (n, q) = match n.split_once('[') { Some((a, b)) => (a.trim(), b.trim_end_matches(']').trim().parse().unwrap_or(64)), None => (n, 0usize) };
                    let mut pad = nums(&j["default"]);
                    if tipo == "vec3" && j["type"] == "color" && pad.len() == 1 { pad = vec![pad[0]; 3]; }
                    if l.unis.iter().any(|u| u.nome == n) { continue; }
                    l.unis.push(Uni { nome: n.into(), tipo: tipo.clone(), n: q, reg: l.regs, mat: j["material"].as_str().unwrap_or("").into(), pad });
                    l.regs += regs(&tipo) * q.max(1);
                }
                "attribute" => l.atr.push((n.into(), tipo.clone())),
                _ => { let (n, q) = match n.split_once('[') { Some((a, b)) => (a.trim(), format!("[{b}")), None => (n, String::new()) }; if !l.var.iter().any(|v| v.0 == n) { l.var.push((n.into(), tipo.clone(), q)); } }
            }
        }
        l.corpo.push('\n');
    }
    l
}
const BASE: &str = r#"#pragma warning(disable: 3206 3571 3557 3570 4000 4008 3578)
#define vec2 float2
#define vec3 float3
#define vec4 float4
#define ivec2 int2
#define ivec3 int3
#define ivec4 int4
#define uvec4 uint4
#define mat2 float2x2
#define mat3 float3x3
#define mat4 float4x4
#define mat4x3 float4x3
#define mix lerp
#define fract frac
#define inversesqrt rsqrt
#define dFdx ddx
#define dFdy ddy
#define mod(x,y) ((x)-(y)*floor((x)/(y)))
#define CAST2(x) ((float2)(x))
#define CAST3(x) ((float3)(x))
#define CAST4(x) ((float4)(x))
#define CAST3X3(x) ((float3x3)(x))
float atan_(float y){return atan(y);} float atan_(float y,float x){return atan2(y,x);} float2 atan_(float2 y){return atan(y);} float2 atan_(float2 y,float2 x){return atan2(y,x);}
#define atan atan_
"#;
fn declarar(l: &Lido, est: u8) -> String {
    let mut o = String::new();
    o += &format!("cbuffer Dados{est} : register(b0) {{\n");
    for u in &l.unis { let m = u.tipo.starts_with("mat"); o += &format!("{}{} {}{} : packoffset(c{});\n", if m { "row_major " } else { "" }, u.tipo, u.nome, if u.n > 0 { format!("[{}]", u.n) } else { String::new() }, u.reg); }
    o += "};\n";
    for i in &l.ams { o += &format!("Texture2D g_Texture{i} : register(t{i}); SamplerState g_Texture{i}SamplerState : register(s{i});\n"); }
    o
}
/// Constantes de fora das funcoes que dependem das opcoes: o HLSL nao aceita, entao viram um atalho de texto.
fn soltar(s: &str) -> String {
    let (mut o, mut n) = (String::new(), 0i32);
    for l in s.lines() {
        let t = l.trim();
        let d = if n == 0 { t.strip_prefix("const ").and_then(|r| r.split("//").next()?.trim().strip_suffix(';')).and_then(|r| r.split_once('=')) } else { None };
        match d.and_then(|(a, v)| a.trim().rsplit_once(' ').map(|(t, k)| (t, k, v))) { Some((t, k, v)) if !k.contains('[') => o += &format!("#define {k} (({}){})\n", t.trim(), format!("({})", v.trim())), _ => { o += l; o.push('\n'); } }
        n += l.matches('{').count() as i32 - l.matches('}').count() as i32;
    }
    o
}
fn compilar(src: &str, alvo: PCSTR) -> Result<Vec<u8>, String> {
    let h = format!("{:016x}{:016x}", crate::ui::id(src), src.len());
    let cache = crate::ajustes::dados().join("shaders").join(h);
    if let Ok(b) = std::fs::read(&cache) { return Ok(b); }
    unsafe {
        let (mut b, mut e): (Option<ID3DBlob>, Option<ID3DBlob>) = (None, None);
        let r = D3DCompile(src.as_ptr() as *const _, src.len(), None, None, None, windows::core::s!("principal"), alvo, D3DCOMPILE_ENABLE_BACKWARDS_COMPATIBILITY | D3DCOMPILE_OPTIMIZATION_LEVEL1, 0, &mut b, Some(&mut e));
        let ler = |b: &ID3DBlob| std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()).to_vec();
        if r.is_err() || b.is_none() { return Err(e.map_or("falhou".into(), |e| String::from_utf8_lossy(&ler(&e)).lines().filter(|l| l.contains("error")).take(3).collect::<Vec<_>>().join(" | "))); }
        let b = ler(&b.unwrap());
        let _ = std::fs::create_dir_all(cache.parent().unwrap());
        let _ = std::fs::write(cache, &b);
        Ok(b)
    }
}
/// `tem(i)` diz se a textura i foi dada pela cena (liga os combos ligados a ela).
pub fn montar(f: &Fonte, nome: &str, dados: &Combos, tem: &dyn Fn(usize) -> bool) -> Result<Prog, String> {
    if nome == "effects/__copia" {
        let v = "uniform mat4 g_ModelViewProjectionMatrix;\nattribute vec3 a_Position;\nattribute vec2 a_TexCoord;\nvarying vec2 v_TexCoord;\nvoid main() {\ngl_Position = mul(vec4(a_Position, 1.0), g_ModelViewProjectionMatrix);\nv_TexCoord = a_TexCoord;\n}\n";
        let p = "varying vec2 v_TexCoord;\nuniform sampler2D g_Texture0;\nvoid main() {\ngl_FragColor = texSample2D(g_Texture0, v_TexCoord);\n}\n";
        return juntar(nome, v.into(), p.into(), dados, tem);
    }
    let le = |e: &str| f.txt(&format!("shaders/{nome}.{e}")).map(|s| incluir(f, &s, &mut HashSet::new(), 0)).ok_or(format!("sem o shader {nome}"));
    juntar(nome, le("vert")?, le("frag")?, dados, tem)
}
fn juntar(nome: &str, v: String, p: String, dados: &Combos, tem: &dyn Fn(usize) -> bool) -> Result<Prog, String> {
    let mut cs = dados.clone();
    let ams = amostras(&p);
    for a in &ams { if !a.combo.is_empty() && tem(a.i) { cs.entry(a.combo.clone()).or_insert(1); } }
    anotados(&v, &mut cs); anotados(&p, &mut cs);
    for (k, n) in [("HLSL", 1), ("HLSL_SM50", 1), ("SHADERVERSION", 50), ("SCENE_ORTHO", 1), ("PLATFORM_WINDOWS", 1), ("DIRECTX", 1)] { cs.insert(k.into(), n); }
    let (lv, lp) = (separar(&filtrar(&v, &cs)), separar(&filtrar(&p, &cs)));
    let defs: String = cs.iter().map(|(k, v)| format!("#define {k} {v}\n")).collect();
    let am = |vs: bool| if vs { "#define texSample2D(t,u) t.SampleLevel(t##SamplerState,(u).xy,0)\n#define texSample2DLod(t,u,l) t.SampleLevel(t##SamplerState,(u).xy,l)\n#define texture2D texSample2D\n" } else { "#define texSample2D(t,u) t.Sample(t##SamplerState,(u).xy)\n#define texSample2DLod(t,u,l) t.SampleLevel(t##SamplerState,(u).xy,l)\n#define texSample2DBias(t,u,b) t.SampleBias(t##SamplerState,(u).xy,b)\n#define texture2D texSample2D\n#define texture2DLod texSample2DLod\n" };
    // as duas metades usam a mesma lista de saidas, na mesma ordem
    let mut var = lv.var.clone();
    for x in &lp.var { if !var.iter().any(|y| y.0 == x.0) { var.push(x.clone()); } }
    // listas viram vec4 no caminho entre as metades: o compilador exige que todas tenham a mesma forma
    let qtd = |a: &str| a.trim_matches(['[', ']', ' ']).parse::<usize>().unwrap_or(0);
    let comp = |t: &str| match t { "vec2" => ".xy", "vec3" => ".xyz", "vec4" => "", _ => ".x" };
    let liga: String = var.iter().map(|(n, t, a)| format!("{} {n}{a} : V_{};\n", if a.is_empty() { t.as_str() } else { "vec4" }, n.to_uppercase().trim_start_matches("V_").replace(|c: char| c.is_ascii_digit(), "N") + &n.chars().filter(|c| c.is_ascii_digit()).map(|c| (b'A' + c as u8 - b'0') as char).collect::<String>())).collect();
    let mut sv = format!("{defs}{BASE}{}{}static float4 gl_Position;\n", am(true), declarar(&lv, 0));
    for (n, t) in &lv.atr { sv += &format!("static {t} {n};\n"); }
    for (n, t, a) in &var { sv += &format!("static {t} {n}{a};\n"); }
    sv += &format!("{}\nstruct Ent {{ float3 p : POSITION; float2 uv : TEXCOORD0; }};\nstruct Sai {{ float4 pos : SV_Position;\n{liga}}};\nSai principal(Ent e) {{ Sai o = (Sai)0;\n", lv.corpo.replace("void main()", "void main_()").replace("void main( )", "void main_()").replace("void main(void)", "void main_()"));
    for (n, t) in &lv.atr { sv += &match n.as_str() { "a_Position" => format!("{n} = ({t})e.p;\n"), "a_PositionVec4" => format!("{n} = float4(e.p, 1);\n"), "a_TexCoord" | "a_TexCoordC1" | "a_TexCoordC2" | "a_TexCoordC3" => if t == "vec2" { format!("{n} = e.uv;\n") } else if t == "vec4" { format!("{n} = float4(e.uv, e.uv);\n") } else { format!("{n} = ({t})0;\n") }, "a_Color" => format!("{n} = ({t})1;\n"), _ => format!("{n} = ({t})0;\n") }; }
    sv += "main_(); o.pos = gl_Position;\n";
    for (n, t, a) in &var { if a.is_empty() { sv += &format!("o.{n} = {n};\n"); } else { for k in 0..qtd(a) { sv += &format!("o.{n}[{k}]{} = {n}[{k}];\n", comp(t)); } } }
    sv += "return o; }\n";
    let mut sp = format!("{defs}{BASE}{}{}static float4 gl_FragColor; static float4 gl_FragCoord; static float4 gl_Position;\n", am(false), declarar(&lp, 1));
    // o frag pode declarar o mesmo nome com menos componentes
    for (n, t, a) in &var { let t = lp.var.iter().find(|x| x.0 == *n).map_or(t, |x| &x.1); sp += &format!("static {t} {n}{a};\n"); }
    sp += &format!("{}\nstruct Sai {{ float4 pos : SV_Position;\n{liga}}};\nfloat4 principal(Sai i) : SV_Target {{ gl_FragCoord = i.pos; gl_Position = i.pos;\n", lp.corpo.replace("void main()", "void main_()").replace("void main( )", "void main_()").replace("void main(void)", "void main_()"));
    for (n, t, a) in &var { if !a.is_empty() { for k in 0..qtd(a) { sp += &format!("{n}[{k}] = i.{n}[{k}]{};\n", comp(t)); } continue; } let tp = lp.var.iter().find(|x| x.0 == *n).map_or(t, |x| &x.1); sp += &if tp == t { format!("{n} = i.{n};\n") } else { { let g = |t: &str| match t { "vec4" => 4, "vec3" => 3, "vec2" => 2, _ => 1 }; if g(tp) > g(t) { format!("{n} = ({tp})0; {n}.{} = i.{n};\n", &"xyzw"[..g(t)]) } else { format!("{n} = ({tp})i.{n};\n") } } }; }
    sp += "main_(); return gl_FragColor; }\n";
    let e = |q: &str, s: &str, e: String| { if std::env::args().any(|a| a == "--foto") { let _ = std::fs::write(format!("{}.{q}.hlsl", nome.replace('/', "_")), s); } format!("{nome} ({q}): {e}") };
    let compilar = |s: &str, a: PCSTR| compilar(s, a).or_else(|e| if e.contains("X3011") { compilar(&soltar(s), a).map_err(|_| e) } else { Err(e) });
    let bv = compilar(&sv, windows::core::s!("vs_5_0")).map_err(|x| e("vert", &sv, x))?;
    let bp = compilar(&sp, windows::core::s!("ps_5_0")).map_err(|x| e("frag", &sp, x))?;
    Ok(Prog { mvp: lv.corpo.contains("g_ModelViewProjectionMatrix"), vs: Metade { blob: bv, unis: lv.unis, regs: lv.regs }, ps: Metade { blob: bp, unis: lp.unis, regs: lp.regs }, ams })
}
