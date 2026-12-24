//! Motor de cenas: le uma cena do Wallpaper Engine e desenha com Direct3D 11, sem abrir o programa deles.
use crate::particulas::Emissor;
use crate::shader::{self, nums, Combos, Prog, Uni};
use crate::we::{self, Fm, Fonte, Mdl, Tex};
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use windows::core::{s, Interface, PCSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Direct3D::*, Direct3D11::*, Dxgi::{Common::*, *}};

type R<T> = windows::core::Result<T>;
pub type M4 = [f32; 16];
pub const I4: M4 = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];
/// Vetor em linha: primeiro a, depois b.
pub fn mul(a: &M4, b: &M4) -> M4 { std::array::from_fn(|i| { let (l, c) = (i / 4, i % 4); (0..4).map(|k| a[l * 4 + k] * b[k * 4 + c]).sum() }) }
pub fn trs(p: [f32; 3], a: [f32; 3], s: [f32; 3]) -> M4 {
    let (cx, sx, cy, sy, cz, sz) = (a[0].cos(), a[0].sin(), a[1].cos(), a[1].sin(), a[2].cos(), a[2].sin());
    let rx = [1., 0., 0., 0., 0., cx, sx, 0., 0., -sx, cx, 0., 0., 0., 0., 1.];
    let ry = [cy, 0., -sy, 0., 0., 1., 0., 0., sy, 0., cy, 0., 0., 0., 0., 1.];
    let rz = [cz, sz, 0., 0., -sz, cz, 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];
    let e = [s[0], 0., 0., 0., 0., s[1], 0., 0., 0., 0., s[2], 0., 0., 0., 0., 1.];
    let mut m = mul(&mul(&mul(&e, &rx), &ry), &rz);
    m[12] = p[0]; m[13] = p[1]; m[14] = p[2];
    m
}
pub fn inversa(m: &M4) -> M4 {
    let mut a = [[0f64; 8]; 4];
    for l in 0..4 { for c in 0..4 { a[l][c] = m[l * 4 + c] as f64; } a[l][4 + l] = 1.0; }
    for c in 0..4 {
        let p = (c..4).max_by(|x, y| a[*x][c].abs().total_cmp(&a[*y][c].abs())).unwrap();
        if a[p][c].abs() < 1e-12 { return I4; }
        a.swap(c, p);
        let d = a[c][c];
        for k in 0..8 { a[c][k] /= d; }
        for l in 0..4 { if l != c { let f = a[l][c]; for k in 0..8 { a[l][k] -= f * a[c][k]; } } }
    }
    std::array::from_fn(|i| a[i / 4][4 + i % 4] as f32)
}
pub fn v3(v: &Value, d: [f32; 3]) -> [f32; 3] { let n = nums(v); if n.is_empty() { d } else if n.len() == 1 { [n[0]; 3] } else { [n[0], n[1], *n.get(2).unwrap_or(&d[2])] } }
fn num(v: &Value, d: f32) -> f32 { nums(v).first().copied().unwrap_or(d) }

#[repr(C)] #[derive(Clone, Copy)] pub struct Vx { pub p: [f32; 3], pub uv: [f32; 2], pub c: [f32; 4] }
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)] pub enum Mist { Troca, Alfa, Soma, Mult }
pub struct Figura { pub v: ID3D11ShaderResourceView, pub w: f32, pub h: f32, pub tw: f32, pub th: f32, pub fm: Fm, pub fixa: bool, pub pontos: bool, pub anim: Option<Rc<(Vec<ID3D11ShaderResourceView>, Vec<we::Quadrinho>, f32)>>, pub video: Option<PathBuf> }
pub struct Alvo { t: ID3D11Texture2D, pub v: ID3D11ShaderResourceView, r: ID3D11RenderTargetView, pub w: u32, pub h: u32 }

const PROPRIO: &str = r#"
cbuffer C : register(b0) { row_major float4x4 mvp; float4 cor; float4 uvs; float4 op; };
Texture2D t0 : register(t0); SamplerState s0 : register(s0); Texture2D t1 : register(t1); SamplerState s1 : register(s1);
struct E { float3 p : POSITION; float2 uv : TEXCOORD0; float4 c : COLOR0; };
struct S { float4 pos : SV_Position; float2 uv : TEXCOORD0; float4 c : COLOR0; float4 q : TEXCOORD1; };
S v(E e) { S o; o.pos = mul(float4(e.p, 1), mvp); o.uv = e.uv * uvs.xy + uvs.zw; o.c = e.c * cor; o.q = o.pos; return o; }
float4 ler(float2 uv) { float4 c = t0.Sample(s0, uv); if (op.x > 1.5) c = float4(1, 1, 1, c.r); else if (op.x > 0.5) c = float4(c.rrr, c.g); return c; }
float4 p(S i) : SV_Target { return ler(i.uv) * i.c; }
float3 mistura(int m, float3 a, float3 b) {
 if (m == 1) return min(a, b); if (m == 2) return a * b; if (m == 3) return b <= 0 ? b : max(1 - (1 - a) / b, 0); if (m == 4) return max(a + b - 1, 0);
 if (m == 5) return min(a, b); if (m == 6 || m == 10) return max(a, b); if (m == 7) return 1 - (1 - a) * (1 - b); if (m == 8) return b >= 1 ? b : min(a / (1 - b), 1); if (m == 9) return min(a + b, 1);
 if (m == 11) return a < 0.5 ? 2 * a * b : 1 - 2 * (1 - a) * (1 - b); if (m == 12) return b < 0.5 ? 2 * a * b + a * a * (1 - 2 * b) : sqrt(a) * (2 * b - 1) + 2 * a * (1 - b); if (m == 13) return b < 0.5 ? 2 * a * b : 1 - 2 * (1 - a) * (1 - b);
 if (m == 18) return abs(a - b); if (m == 19) return a + b - 2 * a * b; if (m == 20) return max(a - b, 0); if (m == 24) return (a + b) / 2; if (m == 31) return a + b; if (m == 32) return a + a * b; return b; }
float4 pm(S i) : SV_Target { float4 c = ler(i.uv) * i.c; float2 u = i.q.xy / i.q.w * float2(0.5, -0.5) + 0.5; float3 f = t1.Sample(s1, u).rgb; return float4(lerp(f, mistura((int)op.y, f, c.rgb), c.a), 1); }
float4 pt(S i) : SV_Target { float2 u = i.q.xy / i.q.w * float2(0.5, -0.5) + 0.5; return float4(t0.Sample(s0, u).rgb, 1) * i.c; }
float4 brilho(S i) : SV_Target { float4 c = 0; for (int x = 0; x < 4; x++) for (int y = 0; y < 4; y++) c += t0.Sample(s0, i.uv + (float2(x, y) - 1.5) * op.zw); c /= 16; float l = max(c.r, max(c.g, c.b)); return float4(c.rgb * max(l - op.y, 0) / max(l, 0.001) * op.x, 1); }
float4 borra(S i) : SV_Target { static const float g[7] = {0.1964, 0.1745, 0.1210, 0.0656, 0.0278, 0.0092, 0.0024}; float3 c = t0.Sample(s0, i.uv).rgb * g[0]; for (int k = 1; k < 7; k++) c += (t0.Sample(s0, i.uv + op.zw * k * 1.4).rgb + t0.Sample(s0, i.uv - op.zw * k * 1.4).rgb) * g[k]; return float4(c, 1); }
"#;

pub struct Gpu { pub d: ID3D11Device, pub c: ID3D11DeviceContext, il: ID3D11InputLayout, vs: ID3D11VertexShader, ps: HashMap<&'static str, ID3D11PixelShader>, cb: RefCell<HashMap<(u8, usize), ID3D11Buffer>>, vb: RefCell<Option<(ID3D11Buffer, usize)>>, ib: RefCell<Option<(ID3D11Buffer, usize)>>, mist: HashMap<Mist, ID3D11BlendState>, sam: [ID3D11SamplerState; 4] }
impl Gpu {
    pub fn nova(d: ID3D11Device, c: ID3D11DeviceContext) -> Result<Gpu, String> {
        let er = |e: windows::core::Error| e.message();
        unsafe {
            let comp = |f: PCSTR, a: PCSTR| -> Result<Vec<u8>, String> {
                use windows::Win32::Graphics::Direct3D::Fxc::*;
                let (mut b, mut e) = (None, None);
                D3DCompile(PROPRIO.as_ptr() as *const _, PROPRIO.len(), None, None, None, f, a, 0, 0, &mut b, Some(&mut e)).map_err(|x| e.map_or(x.message(), |e: ID3DBlob| String::from_utf8_lossy(std::slice::from_raw_parts(e.GetBufferPointer() as *const u8, e.GetBufferSize())).into()))?;
                let b: ID3DBlob = b.unwrap();
                Ok(std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()).to_vec())
            };
            let bv = comp(s!("v"), s!("vs_4_0"))?;
            let mut vs = None; d.CreateVertexShader(&bv, None, Some(&mut vs)).map_err(er)?;
            let mut ps = HashMap::new();
            for (n, f) in [("p", s!("p")), ("pm", s!("pm")), ("pt", s!("pt")), ("brilho", s!("brilho")), ("borra", s!("borra"))] { let b = comp(f, s!("ps_4_0"))?; let mut o = None; d.CreatePixelShader(&b, None, Some(&mut o)).map_err(er)?; ps.insert(n, o.unwrap()); }
            let el = |n: PCSTR, f, o| D3D11_INPUT_ELEMENT_DESC { SemanticName: n, SemanticIndex: 0, Format: f, InputSlot: 0, AlignedByteOffset: o, InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA, InstanceDataStepRate: 0 };
            let mut il = None;
            d.CreateInputLayout(&[el(s!("POSITION"), DXGI_FORMAT_R32G32B32_FLOAT, 0), el(s!("TEXCOORD"), DXGI_FORMAT_R32G32_FLOAT, 12), el(s!("COLOR"), DXGI_FORMAT_R32G32B32A32_FLOAT, 20)], &bv, Some(&mut il)).map_err(er)?;
            let mut mist = HashMap::new();
            for (m, on, a, b) in [(Mist::Troca, false, D3D11_BLEND_ONE, D3D11_BLEND_ZERO), (Mist::Alfa, true, D3D11_BLEND_SRC_ALPHA, D3D11_BLEND_INV_SRC_ALPHA), (Mist::Soma, true, D3D11_BLEND_SRC_ALPHA, D3D11_BLEND_ONE), (Mist::Mult, true, D3D11_BLEND_DEST_COLOR, D3D11_BLEND_ZERO)] {
                let mut x = D3D11_BLEND_DESC::default();
                x.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC { BlendEnable: on.into(), SrcBlend: a, DestBlend: b, BlendOp: D3D11_BLEND_OP_ADD, SrcBlendAlpha: D3D11_BLEND_ONE, DestBlendAlpha: if on { D3D11_BLEND_INV_SRC_ALPHA } else { D3D11_BLEND_ZERO }, BlendOpAlpha: D3D11_BLEND_OP_ADD, RenderTargetWriteMask: 15 };
                let mut o = None; d.CreateBlendState(&x, Some(&mut o)).map_err(er)?; mist.insert(m, o.unwrap());
            }
            let sam = |pontos: bool, fixa: bool| -> Result<ID3D11SamplerState, String> { let a = if fixa { D3D11_TEXTURE_ADDRESS_CLAMP } else { D3D11_TEXTURE_ADDRESS_WRAP }; let mut o = None; d.CreateSamplerState(&D3D11_SAMPLER_DESC { Filter: if pontos { D3D11_FILTER_MIN_MAG_MIP_POINT } else { D3D11_FILTER_MIN_MAG_MIP_LINEAR }, AddressU: a, AddressV: a, AddressW: a, MaxLOD: f32::MAX, MaxAnisotropy: 1, ComparisonFunc: D3D11_COMPARISON_NEVER, ..Default::default() }, Some(&mut o)).map_err(er)?; Ok(o.unwrap()) };
            let sam = [sam(false, false)?, sam(false, true)?, sam(true, false)?, sam(true, true)?];
            let mut rs = None;
            d.CreateRasterizerState(&D3D11_RASTERIZER_DESC { FillMode: D3D11_FILL_SOLID, CullMode: D3D11_CULL_NONE, DepthClipEnable: false.into(), ..Default::default() }, Some(&mut rs)).map_err(er)?;
            c.RSSetState(rs.as_ref());
            let mut ds = None;
            d.CreateDepthStencilState(&D3D11_DEPTH_STENCIL_DESC { DepthEnable: false.into(), ..Default::default() }, Some(&mut ds)).map_err(er)?;
            c.OMSetDepthStencilState(ds.as_ref(), 0);
            Ok(Gpu { d, c, il: il.unwrap(), vs: vs.unwrap(), ps, cb: RefCell::default(), vb: RefCell::new(None), ib: RefCell::new(None), mist, sam })
        }
    }
    pub fn textura(&self, w: u32, h: u32, fm: Fm, mips: &[we::Mip]) -> R<ID3D11ShaderResourceView> {
        unsafe {
            let (f, bpp) = match fm { Fm::Rgba => (DXGI_FORMAT_R8G8B8A8_UNORM, 4), Fm::Bc1 => (DXGI_FORMAT_BC1_UNORM, 0), Fm::Bc2 => (DXGI_FORMAT_BC2_UNORM, 0), Fm::Bc3 => (DXGI_FORMAT_BC3_UNORM, 0), Fm::Bc7 => (DXGI_FORMAT_BC7_UNORM, 0), Fm::Rg => (DXGI_FORMAT_R8G8_UNORM, 2), Fm::R => (DXGI_FORMAT_R8_UNORM, 1) };
            let linha = |w: u32| if bpp > 0 { w * bpp } else { w.div_ceil(4).max(1) * if fm == Fm::Bc1 { 8 } else { 16 } };
            let alt = |h: u32| if bpp > 0 { h } else { h.div_ceil(4).max(1) };
            // so os niveis que tem o tamanho certo
            let ok: Vec<&we::Mip> = mips.iter().enumerate().take_while(|(k, m)| m.w == (w >> k).max(1) && m.h == (h >> k).max(1) && m.b.len() >= (linha(m.w) * alt(m.h)) as usize && (bpp > 0 || (*k > 0 || w % 4 == 0 && h % 4 == 0))).map(|x| x.1).collect();
            if ok.is_empty() { return Err(E_INVALIDARG.into()); }
            let ini: Vec<_> = ok.iter().map(|m| D3D11_SUBRESOURCE_DATA { pSysMem: m.b.as_ptr() as *const _, SysMemPitch: linha(m.w), SysMemSlicePitch: 0 }).collect();
            let mut t = None;
            self.d.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: ok.len() as u32, ArraySize: 1, Format: f, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_IMMUTABLE, BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32, CPUAccessFlags: 0, MiscFlags: 0 }, Some(ini.as_ptr()), Some(&mut t))?;
            let mut v = None;
            self.d.CreateShaderResourceView(&t.unwrap(), None, Some(&mut v))?;
            Ok(v.unwrap())
        }
    }
    pub fn alvo(&self, w: u32, h: u32) -> R<Alvo> {
        unsafe {
            let (w, h) = (w.clamp(1, 8192), h.clamp(1, 8192));
            let (mut t, mut v, mut r) = (None, None, None);
            self.d.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_R8G8B8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32, CPUAccessFlags: 0, MiscFlags: 0 }, None, Some(&mut t))?;
            let t = t.unwrap();
            self.d.CreateShaderResourceView(&t, None, Some(&mut v))?;
            self.d.CreateRenderTargetView(&t, None, Some(&mut r))?;
            Ok(Alvo { t, v: v.unwrap(), r: r.unwrap(), w, h })
        }
    }
    fn mirar(&self, r: &ID3D11RenderTargetView, w: u32, h: u32, limpa: Option<[f32; 4]>) {
        unsafe {
            self.c.PSSetShaderResources(0, Some(&[const { None }; 10]));
            self.c.OMSetRenderTargets(Some(&[Some(r.clone())]), None);
            self.c.RSSetViewports(Some(&[D3D11_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: w as f32, Height: h as f32, MinDepth: 0.0, MaxDepth: 1.0 }]));
            if let Some(c) = limpa { self.c.ClearRenderTargetView(r, &c); }
        }
    }
    fn dados(&self, est: u8, b: &[f32]) {
        unsafe {
            let n = b.len().div_ceil(4).max(1) * 16;
            let mut m = self.cb.borrow_mut();
            let q = m.entry((est, n)).or_insert_with(|| { let mut o = None; let _ = self.d.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: n as u32, Usage: D3D11_USAGE_DYNAMIC, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32, ..Default::default() }, None, Some(&mut o)); o.expect("sem memoria de video") });
            let mut x = D3D11_MAPPED_SUBRESOURCE::default();
            if self.c.Map(&*q, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut x)).is_ok() { std::ptr::copy_nonoverlapping(b.as_ptr(), x.pData as *mut f32, b.len()); self.c.Unmap(&*q, 0); }
            let a = [Some(q.clone())];
            if est == 0 { self.c.VSSetConstantBuffers(0, Some(&a)); } else { self.c.PSSetConstantBuffers(0, Some(&a)); }
        }
    }
    /// Sobe os vertices (e indices) e desenha.
    fn malha(&self, v: &[Vx], i: &[u32]) {
        unsafe {
            let sobe = |slot: &RefCell<Option<(ID3D11Buffer, usize)>>, p: *const u8, n: usize, bind: u32| -> Option<ID3D11Buffer> {
                let mut s = slot.borrow_mut();
                if s.as_ref().is_none_or(|x| x.1 < n) { let cap = n.next_power_of_two().max(4096); let mut o = None; self.d.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: cap as u32, Usage: D3D11_USAGE_DYNAMIC, BindFlags: bind, CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32, ..Default::default() }, None, Some(&mut o)).ok()?; *s = Some((o?, cap)); }
                let b = &s.as_ref()?.0;
                let mut x = D3D11_MAPPED_SUBRESOURCE::default();
                self.c.Map(b, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut x)).ok()?;
                std::ptr::copy_nonoverlapping(p, x.pData as *mut u8, n);
                self.c.Unmap(b, 0);
                Some(b.clone())
            };
            if v.is_empty() || i.is_empty() { return; }
            let (Some(b), Some(x)) = (sobe(&self.vb, v.as_ptr() as *const u8, size_of_val(v), D3D11_BIND_VERTEX_BUFFER.0 as u32), sobe(&self.ib, i.as_ptr() as *const u8, size_of_val(i), D3D11_BIND_INDEX_BUFFER.0 as u32)) else { return };
            self.c.IASetInputLayout(&self.il);
            self.c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            self.c.IASetVertexBuffers(0, 1, Some(&Some(b)), Some(&(size_of::<Vx>() as u32)), Some(&0));
            self.c.IASetIndexBuffer(&x, DXGI_FORMAT_R32_UINT, 0);
            self.c.DrawIndexed(i.len() as u32, 0, 0);
        }
    }
    fn misturar(&self, m: Mist) { unsafe { self.c.OMSetBlendState(&self.mist[&m], None, u32::MAX); } }
    fn por_tex(&self, i: u32, v: &ID3D11ShaderResourceView, fixa: bool, pontos: bool) { unsafe { let (v, s) = ([Some(v.clone())], [Some(self.sam[fixa as usize + 2 * pontos as usize].clone())]); self.c.PSSetShaderResources(i, Some(&v)); self.c.PSSetSamplers(i, Some(&s)); self.c.VSSetShaderResources(i, Some(&v)); self.c.VSSetSamplers(i, Some(&s)); } }
    pub fn por(&self, v: &ID3D11ShaderResourceView, fixa: bool) { self.por_tex(0, v, fixa, false); }
    /// Desenha com um dos nossos shaders.
    #[allow(clippy::too_many_arguments)]
    pub fn nosso(&self, ps: &'static str, mvp: &M4, cor: [f32; 4], uvs: [f32; 4], op: [f32; 4], m: Mist, v: &[Vx], i: &[u32]) {
        let mut d = mvp.to_vec(); d.extend(cor); d.extend(uvs); d.extend(op);
        self.dados(0, &d); self.dados(1, &d);
        unsafe { self.c.VSSetShader(&self.vs, None); self.c.PSSetShader(&self.ps[ps], None); }
        self.misturar(m);
        self.malha(v, i);
    }
}
pub fn quad(w: f32, h: f32) -> [Vx; 4] { let (x, y) = (w / 2.0, h / 2.0); let v = |a: f32, b: f32, u: f32, t: f32| Vx { p: [a, b, 0.0], uv: [u, t], c: [1.0; 4] }; [v(-x, y, 0., 0.), v(x, y, 1., 0.), v(x, -y, 1., 1.), v(-x, -y, 0., 1.)] }
pub const QI: [u32; 6] = [0, 1, 2, 0, 2, 3];
fn orto(w: f32, h: f32) -> M4 { [2.0 / w, 0., 0., 0., 0., 2.0 / h, 0., 0., 0., 0., 0., 0., 0., 0., 0.5, 1.] }

// cena -----------------------------------------------------------------------
struct Passo { prog: Rc<(ID3D11VertexShader, ID3D11PixelShader, Prog)>, tx: Vec<(usize, Entrada)>, cons: HashMap<String, Value>, alvo: Option<String> }
#[derive(Clone)] enum Entrada { Antes, Nome(String), Fig(Rc<Figura>) }
struct Efeito { ps: Vec<Passo>, fbos: Vec<(String, f32)>, ver: Value }
impl Efeito {
    /// O resultado e sempre o mesmo para a mesma imagem? Nada de tempo, mouse, som, posicao na tela ou quadro anterior.
    fn imovel(&self) -> bool {
        let mut feitos: HashSet<&str> = HashSet::new();
        self.ps.iter().all(|p| {
            let u = p.prog.2.vs.unis.iter().chain(&p.prog.2.ps.unis).all(|u| if !u.mat.is_empty() { p.cons.get(&u.mat.to_lowercase()).is_none_or(|v| v.get("script").is_none() && v.get("animation").is_none()) } else { !["g_Time", "g_Daytime", "g_Pointer", "g_Parallax", "g_Frametime", "g_Audio", "g_Effect"].iter().any(|n| u.nome.starts_with(n)) });
            let t = p.tx.iter().all(|x| if let Entrada::Nome(n) = &x.1 { feitos.contains(n.as_str()) } else { true });
            if let Some(n) = &p.alvo { feitos.insert(n); }
            u && t
        })
    }
}
struct Camada { proprio: Option<Passo>, img: Option<Rc<Figura>>, passa: bool, cheia: bool, solida: bool, tam: [f32; 2], efs: Vec<Efeito>, mist: Mist, cbm: i32, a: RefCell<Option<Alvo>>, b: RefCell<Option<Alvo>>, fb: RefCell<HashMap<String, Alvo>>, mdl: Option<Mdl>, pose: RefCell<(f64, Vec<M4>, Vec<M4>)>, imovel: bool, fator: Cell<f32>, pronta: RefCell<Option<[f32; 4]>>, video: RefCell<Option<Filme>> }
struct Filme { l: crate::video::Leitor, t0: f64, tex: Option<ID3D11Texture2D>, prox: Option<(f64, windows::Win32::Media::MediaFoundation::IMFSample)> }
enum Que { Nada, Img(Box<Camada>), Part(RefCell<Emissor>), Txt(RefCell<Letreiro>) }
struct Letreiro { ult: String, fig: Option<Rc<Figura>> }
struct Obj { id: i64, j: Value, pai: Option<usize>, q: Que }
pub struct Cena { pub g: Rc<Gpu>, f: Fonte, objs: Vec<Obj>, props: HashMap<String, Value>, w: f32, h: f32, geral: Value, tela: Option<Alvo>, copia: Option<Alvo>, br: Option<(Alvo, Alvo)>, progs: HashMap<String, Option<Rc<(ID3D11VertexShader, ID3D11PixelShader, Prog)>>>, figs: HashMap<String, Option<Rc<Figura>>>, pub erros: Vec<String>, usados: HashSet<i64>, pub som: Vec<(PathBuf, f32, i64)>, js: Option<crate::script::Motor>, sobre: RefCell<HashMap<String, Value>>, lugares: RefCell<Vec<Option<(M4, bool, [f32; 2])>>>, bt: bool, fases: RefCell<HashMap<(i64, usize), (f64, f32)>>, quer_giro: Vec<i64>, giros: RefCell<HashMap<i64, Vec<f32>>>, pub quer_midia: bool, pub botao: bool, par: [f32; 2], pub rato: [f32; 2], rato_ant: [f32; 2], pub espectro: Vec<f32>, t_ant: f64, persp: bool, som_pc: bool }

fn decodifica(b: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::*;
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let s = f.CreateStream().ok()?;
        s.InitializeFromMemory(b).ok()?;
        let q = f.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?.GetFrame(0).ok()?;
        let c = f.CreateFormatConverter().ok()?;
        c.Initialize(&q, &GUID_WICPixelFormat32bppRGBA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
        let (mut w, mut h) = (0, 0);
        c.GetSize(&mut w, &mut h).ok()?;
        let mut p = vec![0u8; (w * h * 4) as usize];
        c.CopyPixels(std::ptr::null(), w * 4, &mut p).ok()?;
        Some((w, h, p))
    }
}
/// Propriedades que a pessoa pode mudar nesta cena, com os valores escolhidos.
pub fn propriedades(dir: &Path, minhas: &Value) -> HashMap<String, Value> {
    let mut m = HashMap::new();
    if let Some(j) = std::fs::read_to_string(dir.join("project.json")).ok().and_then(|s| serde_json::from_str::<Value>(s.trim_start_matches('\u{feff}')).ok()) {
        if let Some(o) = j["general"]["properties"].as_object() { for (k, v) in o { m.insert(k.clone(), v["value"].clone()); } }
    }
    if let Some(o) = minhas.as_object() { for (k, v) in o { m.insert(k.clone(), v.clone()); } }
    m
}
impl Cena {
    pub fn abrir(g: Rc<Gpu>, dir: &Path, comuns: Option<&Path>, minhas: &Value) -> Result<Cena, String> {
        let f = Fonte::abrir(dir, comuns)?;
        let pj = std::fs::read_to_string(dir.join("project.json")).ok().and_then(|s| serde_json::from_str::<Value>(s.trim_start_matches('\u{feff}')).ok()).unwrap_or(Value::Null);
        let arq = pj["file"].as_str().filter(|a| a.ends_with(".json")).unwrap_or("scene.json").to_string();
        let s = f.json(&arq).or_else(|| f.json("scene.json")).or_else(|| f.json("gifscene.json")).ok_or("não achei a cena dentro do pacote")?;
        let ge = s["general"].clone();
        let o = &ge["orthogonalprojection"];
        let persp = o.is_null();
        let mut c = Cena { g, f, objs: vec![], props: propriedades(dir, minhas), w: 1920.0, h: 1080.0, geral: ge.clone(), tela: None, copia: None, br: None, progs: HashMap::new(), figs: HashMap::new(), erros: vec![], usados: HashSet::new(), som: vec![], js: None, sobre: RefCell::default(), lugares: RefCell::default(), bt: false, fases: RefCell::default(), quer_giro: vec![], giros: RefCell::default(), quer_midia: false, botao: false, par: [0.0; 2], rato: [0.5; 2], rato_ant: [0.5; 2], espectro: vec![0.0; 128], t_ant: -1.0, persp, som_pc: false };
        if let (Some(w), Some(h)) = (o["width"].as_f64(), o["height"].as_f64()) { c.w = w.max(1.0) as f32; c.h = h.max(1.0) as f32; }
        let l = s["objects"].as_array().cloned().unwrap_or_default();
        let ids: Vec<i64> = l.iter().map(|o| o["id"].as_i64().unwrap_or(-1)).collect();
        let bruto = s.to_string();
        for k in &ids { if bruto.contains(&format!("_rt_imageLayerComposite_{k}_")) { c.usados.insert(*k); } }
        for o in l {
            let q = if o["image"].is_string() { match c.camada(&o) { Ok(x) => Que::Img(Box::new(x)), Err(e) => { c.erros.push(format!("{}: {e}", o["name"].as_str().unwrap_or("?"))); Que::Nada } } }
                else if let Some(p) = o["particle"].as_str() { match c.f.json(p) { Some(j) => match c.emissor(&j, &o, 0) { Some(e) => Que::Part(RefCell::new(e)), None => Que::Nada }, None => { c.erros.push(format!("sem {p}")); Que::Nada } } }
                else if !o["text"].is_null() { Que::Txt(RefCell::new(Letreiro { ult: "\0".into(), fig: None })) }
                else { if let Some(a) = o["sound"].as_array() { if c.vale(&o["visible"], true) { for a in a { if let Some(b) = a.as_str().and_then(|a| c.f.ler(a)) { let p = std::env::temp_dir().join(format!("gc-som-{:x}.{}", crate::ui::id(&format!("{}{a}", dir.display())), a.as_str().unwrap().rsplit('.').next().unwrap_or("mp3"))); if p.exists() || std::fs::write(&p, &b[..]).is_ok() { c.som.push((p, if o["startsilent"] == true { 0.0 } else { num(&c.val(&o["volume"]), 1.0) }, o["id"].as_i64().unwrap_or(-1))); } } } } } Que::Nada };
            let pai = o["parent"].as_i64().and_then(|p| ids.iter().position(|i| *i == p));
            c.objs.push(Obj { id: o["id"].as_i64().unwrap_or(-1), j: o, pai, q });
        }
        c.som_pc = bruto.contains("registerAudioBuffers") || c.progs.values().flatten().any(|p| p.2.vs.unis.iter().chain(&p.2.ps.unis).any(|u| u.nome.starts_with("g_AudioSpectrum")));
        if bruto.contains("\"script\"") {
            c.js = crate::script::Motor::novo(c.w, c.h);
            c.quer_midia = bruto.contains("mediaP") || bruto.contains("mediaT");
            let l: Vec<Value> = c.objs.iter().map(|o| {
                let v = |k: &str, d: f32| { let n = nums(&c.val(&o.j[k])); match n.len() { 0 => [d; 3], 1 => [n[0]; 3], 2 => [n[0], n[1], 0.0], _ => [n[0], n[1], n[2]] } };
                let (tam, ossos, an) = match &o.q { Que::Img(l) => (l.tam, l.mdl.as_ref().map_or(0, |b| b.ossos.len()), o.j["animationlayers"].as_array().into_iter().flatten().map(|a| { let q = l.mdl.as_ref().and_then(|b| b.anims.iter().find(|x| Some(x.id as i64) == a["animation"].as_i64())); json!({"name": a["name"].as_str().unwrap_or(""), "rate": num(&c.val(&a["rate"]), 1.0), "blend": num(&c.val(&a["blend"]), 1.0), "visible": c.vale(&a["visible"], true), "fps": q.map_or(30.0, |q| q.fps), "n": q.map_or(1, |q| q.n)}) }).collect::<Vec<_>>()), _ => ([1.0, 1.0], 0, vec![]) };
                json!({"id": o.id, "name": o.j["name"].as_str().unwrap_or(""), "visible": c.vale(&o.j["visible"], true), "alpha": num(&c.val(&o.j["alpha"]), 1.0), "origin": v("origin", 0.0), "scale": v("scale", 1.0), "angles": v("angles", 0.0), "color": v("color", 1.0), "text": c.val(&o.j["text"]).as_str().unwrap_or(""), "volume": num(&c.val(&o.j["volume"]), 0.0), "size": tam, "ossos": ossos, "anims": an, "pai": o.j["parent"], "mudo": o.j["startsilent"] == true})
            }).collect();
            if let Some(j) = &c.js { j.chamar("_montar", &Value::Array(l)); }
        }
        Ok(c)
    }
    /// Valor de uma opcao da cena: fixo, ligado a uma propriedade ou animado.
    fn val(&self, v: &Value) -> Value {
        if let Some(o) = v.as_object() {
            if let Some(u) = o.get("user") {
                let (n, cond) = match u { Value::String(s) => (s.as_str(), None), u => (u["name"].as_str().unwrap_or(""), u["condition"].as_str()) };
                if let Some(p) = self.props.get(n) {
                    if let Some(c) = cond { return json!(p.as_str().map(|s| s.to_string()).unwrap_or(p.to_string()) == c); }
                    if !p.is_null() { return p.clone(); }
                }
            }
            return o.get("value").cloned().unwrap_or(Value::Null);
        }
        v.clone()
    }
    fn vale(&self, v: &Value, d: bool) -> bool { match self.val(v) { Value::Bool(b) => b, Value::Null => d, Value::Number(n) => n.as_f64() != Some(0.0), Value::String(s) => !matches!(s.as_str(), "0" | "false" | ""), _ => d } }
    /// Numeros de uma opcao neste instante, com animacao de quadros-chave ou script.
    fn agora(&self, v: &Value, t: f64, chave: &str) -> Vec<f32> {
        let mut b = nums(&self.val(v));
        if let Some(a) = v.get("animation") {
            let (fps, n) = (num(&a["options"]["fps"], 30.0).max(1.0), num(&a["options"]["length"], 60.0).max(1.0));
            let modo = a["options"]["mode"].as_str().unwrap_or("loop");
            let q = t as f32 * fps;
            let q = match modo { "mirror" => { let m = q % (2.0 * n); if m > n { 2.0 * n - m } else { m } } "single" => q.min(n), _ => q % n };
            let rel = a["relative"] == true;
            for k in 0..3 {
                let Some(l) = a[format!("c{k}")].as_array().filter(|l| !l.is_empty()) else { continue };
                let fr = |i: usize| (num(&l[i]["frame"], 0.0), num(&l[i]["value"], 0.0));
                let i = (0..l.len()).rev().find(|i| fr(*i).0 <= q).unwrap_or(0);
                let (a, b0) = (fr(i), fr((i + 1).min(l.len() - 1)));
                let x = if b0.0 > a.0 { ((q - a.0) / (b0.0 - a.0)).clamp(0.0, 1.0) } else { 0.0 };
                let x = x * x * (3.0 - 2.0 * x);
                let y = a.1 + (b0.1 - a.1) * x;
                while b.len() <= k { b.push(0.0); }
                b[k] = if rel { b[k] + y } else { y };
            }
        }
        if let Some(o) = self.sobre.borrow().get(chave) { let n = nums(o); if !n.is_empty() { b = n; } }
        if let (Some(s), Some(j)) = (v.get("script").and_then(|s| s.as_str()), &self.js) { if let Some(r) = self.script(j, chave, s, &v["scriptproperties"], &json!(b), t, &self.props, &self.espectro, self.rato) { let r = nums(&r); if !r.is_empty() { b = r; } } }
        b
    }
    fn a3(&self, v: &Value, d: [f32; 3], t: f64, k: &str) -> [f32; 3] { let n = self.agora(v, t, k); match n.len() { 0 => d, 1 => [n[0]; 3], 2 => [n[0], n[1], d[2]], _ => [n[0], n[1], n[2]] } }

    pub fn figura(&mut self, n: &str) -> Option<Rc<Figura>> {
        if let Some(f) = self.figs.get(n) { return f.clone(); }
        let r = self.f.ler(&format!("materials/{n}.tex")).map(|b| b.into_owned()).and_then(|b| we::tex(&b, &decodifica)).or_else(|| crate::basicos::textura(n)).and_then(|t| self.subir(n, t));
        if r.is_none() { self.erros.push(format!("textura {n}")); }
        self.figs.insert(n.into(), r.clone());
        r
    }
    fn subir(&self, n: &str, t: Tex) -> Option<Rc<Figura>> {
        let (fixa, pontos) = (t.flags & 2 != 0, t.flags & 1 != 0);
        let (w, h) = (t.w.max(1) as f32, t.h.max(1) as f32);
        if t.video {
            let p = std::env::temp_dir().join(format!("gc-video-{:x}.mp4", crate::ui::id(&format!("{n}{}", t.imgs[0][0].b.len()))));
            if !p.exists() { std::fs::write(&p, &t.imgs[0][0].b).ok()?; }
            let v = self.g.textura(1, 1, Fm::Rgba, &[we::Mip { w: 1, h: 1, b: vec![0, 0, 0, 255] }]).ok()?;
            return Some(Rc::new(Figura { v, w, h, tw: w, th: h, fm: Fm::Rgba, fixa: true, pontos: false, anim: None, video: Some(p) }));
        }
        let mut vs = vec![];
        for i in &t.imgs { let m = i.first()?; let mips = if t.fm == Fm::Rgba && i.len() == 1 && !pontos { reduzir(m) } else { vec![] }; vs.push(self.g.textura(m.w, m.h, t.fm, if mips.is_empty() { i } else { &mips }).ok()?); }
        let m = &t.imgs.first()?[0];
        let (tw, th) = (m.w as f32, m.h as f32);
        let v = vs.first()?.clone();
        let (w, h) = if t.seq.is_empty() { (w.min(tw), h.min(th)) } else { let q = t.seq[0]; ((q.wx.hypot(q.wy)).max(1.0), (q.hx.hypot(q.hy)).max(1.0)) };
        let tot = t.seq.iter().map(|q| q.t).sum::<f32>().max(0.01);
        let anim = (!t.seq.is_empty()).then(|| Rc::new((vs, t.seq, tot)));
        Some(Rc::new(Figura { v, w, h, tw, th, fm: t.fm, fixa, pontos, anim, video: None }))
    }
    fn camada(&mut self, o: &Value) -> Result<Camada, String> {
        let m = self.f.json(o["image"].as_str().unwrap()).ok_or("sem o modelo")?;
        let (passa, cheia, solida) = (m["passthrough"] == true, m["fullscreen"] == true, m["solidlayer"] == true);
        let mat = m["material"].as_str().and_then(|p| self.f.json(p)).unwrap_or(Value::Null);
        let p0 = &mat["passes"][0];
        let img = if passa || solida { None } else { p0["textures"][0].as_str().filter(|t| !t.starts_with("_rt")).and_then(|t| self.figura(t)) };
        if !passa && !solida && img.is_none() { return Err("sem a imagem".into()); }
        let s = nums(&self.val(&o["size"]));
        let tam = if cheia { [self.w, self.h] } else if s.len() >= 2 && s[0] > 0.0 { [s[0], s[1]] } else if let Some(i) = &img { [i.w, i.h] } else { [self.w, self.h] };
        let mist = match p0["blending"].as_str() { Some("additive") => Mist::Soma, Some("multiply") => Mist::Mult, _ => Mist::Alfa };
        // o autor pode pintar a imagem com um shader dele; os de fabrica nos ja sabemos desenhar
        let sh = p0["shader"].as_str().unwrap_or("");
        let proprio = if passa || solida || sh.is_empty() || sh.starts_with("generic") || sh.starts_with("solid") || sh.contains("composelayer") || sh.contains("fullscreenlayer") || self.f.ler(&format!("shaders/{sh}.frag")).is_none() { None } else {
            let mut tx: Vec<(usize, Entrada)> = vec![];
            for (i, t) in p0["textures"].as_array().into_iter().flatten().enumerate().skip(1) { if let Some(t) = t.as_str() { if t.starts_with("_rt_") || t.starts_with("_alias") { tx.push((i, Entrada::Nome(t.into()))); } else if let Some(f) = self.figura(t) { tx.push((i, Entrada::Fig(f))); } } }
            let mut cs = Combos::new();
            if let Some(o) = p0["combos"].as_object() { for (k, v) in o { cs.insert(k.to_uppercase(), num(&self.val(v), 0.0) as i64); } }
            let tem: Vec<usize> = tx.iter().map(|x| x.0).collect();
            match self.programa(sh, &cs, &tem) { Ok(prog) => {
                for a in &prog.2.ams { if a.i > 0 && !tem.contains(&a.i) && !a.pad.is_empty() { if a.pad.starts_with("_rt") { tx.push((a.i, Entrada::Nome(a.pad.clone()))); } else if let Some(f) = self.figura(&a.pad) { tx.push((a.i, Entrada::Fig(f))); } } }
                Some(Passo { prog, tx, cons: p0["constantshadervalues"].as_object().map(|o| o.iter().map(|(k, v)| (k.to_lowercase(), v.clone())).collect()).unwrap_or_default(), alvo: None })
            } Err(e) => { self.erros.push(e); None } }
        };
        let mdl = m["puppet"].as_str().and_then(|p| self.f.ler(p)).and_then(|b| we::mdl(&b));
        let mut efs = vec![];
        for e in o["effects"].as_array().cloned().unwrap_or_default() {
            if !e["visible"].is_object() && !self.vale(&e["visible"], true) { continue; }
            let n = e["file"].as_str().unwrap_or("").to_string();
            match self.efeito(&n, &e) { Ok(x) => efs.push(x), Err(x) => self.erros.push(x) }
        }
        let imovel = !passa && img.as_ref().is_none_or(|i| i.anim.is_none() && i.video.is_none()) && efs.iter().all(Efeito::imovel);
        let video = img.as_ref().and_then(|i| i.video.clone()).and_then(|p| crate::video::Leitor::novo(&p).ok()).map(|l| Filme { l, t0: -1.0, tex: None, prox: None });
        Ok(Camada { proprio, img, passa, cheia, solida, tam, efs, mist, cbm: nums(&o["colorBlendMode"]).first().map_or(0, |v| *v as i32), a: RefCell::new(None), b: RefCell::new(None), fb: RefCell::default(), mdl, pose: RefCell::new((-1.0, vec![], vec![])), imovel, fator: Cell::new(0.0), pronta: RefCell::new(None), video: RefCell::new(video) })
    }
    fn efeito(&mut self, n: &str, e: &Value) -> Result<Efeito, String> {
        let j = self.f.json(n).ok_or(format!("sem {n}"))?;
        let fbos = j["fbos"].as_array().map(|a| a.iter().map(|f| (f["name"].as_str().unwrap_or("").to_string(), num(&f["scale"], 1.0).max(1.0))).collect()).unwrap_or_default();
        let mut ps = vec![];
        for (k, p) in j["passes"].as_array().cloned().unwrap_or_default().iter().enumerate() {
            let alvo = p["target"].as_str().map(|s| s.to_string());
            if let Some("copy") = p["command"].as_str() { ps.push(Passo { prog: self.programa("effects/__copia", &Combos::new(), &[])?, tx: vec![(0, match p["source"].as_str() { None | Some("previous") => Entrada::Antes, Some(s) => Entrada::Nome(s.into()) })], cons: HashMap::new(), alvo }); continue; }
            let m = p["material"].as_str().and_then(|m| self.f.json(m)).ok_or(format!("{n}: sem o material"))?;
            let q = m["passes"][0].clone();
            let c = &e["passes"][k]; // o que a cena mudou neste passo
            let mut cs = Combos::new();
            for o in [&q["combos"], &c["combos"]] { if let Some(o) = o.as_object() { for (k, v) in o { cs.insert(k.to_uppercase(), num(&self.val(v), 0.0) as i64); } } }
            let mut tx: HashMap<usize, Entrada> = HashMap::new();
            for l in [&q["textures"], &c["textures"], &c["usertextures"]] { if let Some(l) = l.as_array() { for (i, t) in l.iter().enumerate() { if let Some(t) = t.as_str() { if t.starts_with("_rt_") || t.starts_with("_alias") { tx.insert(i, Entrada::Nome(t.into())); } else if let Some(f) = self.figura(t) { tx.insert(i, Entrada::Fig(f)); } } } } }
            for b in p["bind"].as_array().into_iter().flatten() { let i = b["index"].as_u64().unwrap_or(0) as usize; let n = b["name"].as_str().unwrap_or("previous"); tx.insert(i, if n == "previous" { Entrada::Antes } else { Entrada::Nome(n.into()) }); }
            tx.entry(0).or_insert(Entrada::Antes);
            let mut cons = HashMap::new();
            for o in [&q["constantshadervalues"], &c["constantshadervalues"]] { if let Some(o) = o.as_object() { for (k, v) in o { cons.insert(k.to_lowercase(), v.clone()); } } }
            let tem: Vec<usize> = tx.keys().copied().filter(|i| *i > 0).collect();
            let prog = self.programa(q["shader"].as_str().unwrap_or(""), &cs, &tem)?;
            for a in &prog.2.ams { if !tx.contains_key(&a.i) && !a.pad.is_empty() { if a.pad.starts_with("_rt") { tx.insert(a.i, Entrada::Nome(a.pad.clone())); } else if let Some(f) = self.figura(&a.pad) { tx.insert(a.i, Entrada::Fig(f)); } } }
            ps.push(Passo { prog, tx: tx.into_iter().collect(), cons, alvo });
        }
        Ok(Efeito { ps, fbos, ver: e["visible"].clone() })
    }
    fn programa(&mut self, n: &str, cs: &Combos, tem: &[usize]) -> Result<Rc<(ID3D11VertexShader, ID3D11PixelShader, Prog)>, String> {
        let mut t = tem.to_vec(); t.sort();
        let k = format!("{n}|{cs:?}|{t:?}");
        if let Some(p) = self.progs.get(&k) { return p.clone().ok_or(format!("{n}: não compilou")); }
        let r = shader::montar(&self.f, n, cs, &|i| t.contains(&i)).and_then(|p| unsafe {
            let (mut v, mut x) = (None, None);
            self.g.d.CreateVertexShader(&p.vs.blob, None, Some(&mut v)).map_err(|e| e.message())?;
            self.g.d.CreatePixelShader(&p.ps.blob, None, Some(&mut x)).map_err(|e| e.message())?;
            Ok(Rc::new((v.unwrap(), x.unwrap(), p)))
        });
        self.progs.insert(k, r.as_ref().ok().cloned());
        r
    }
    fn emissor(&mut self, j: &Value, o: &Value, fundo: u32) -> Option<Emissor> {
        let m = j["material"].as_str().and_then(|m| self.f.json(m))?;
        let p = &m["passes"][0];
        if p["combos"]["REFRACT"].as_i64().unwrap_or(0) != 0 { return None; } // agua distorcendo o fundo: ainda nao
        let fig = p["textures"][0].as_str().and_then(|t| self.figura(t))?;
        let soma = p["blending"].as_str() == Some("additive");
        let brilho = p["constantshadervalues"].as_object().and_then(|c| c.iter().find(|(k, _)| k.to_lowercase().contains("overbright")).map(|(_, v)| num(v, 1.0))).unwrap_or(1.0);
        let i = &o["instanceoverride"];
        let mut i2 = json!({});
        if let Some(x) = i.as_object() { for (k, v) in x { i2[k] = self.val(v); } }
        let filhos = if fundo < 3 { j["children"].as_array().cloned().unwrap_or_default().iter().filter_map(|c| { let f = self.f.json(c["name"].as_str()?)?; let mut e = self.emissor(&f, &Value::Null, fundo + 1)?; e.desloca = v3(&c["origin"], [0.0; 3]); Some(e) }).collect() } else { vec![] };
        Some(Emissor::novo(j, &i2, fig, soma, brilho, filhos))
    }
    /// Lugar e visibilidade, uma conta por quadro: antes cada filho refazia (e rodava os scripts de) todos os pais.
    fn mundo(&self, i: usize, t: f64) -> (M4, bool, [f32; 2]) {
        if let Some(Some(x)) = self.lugares.borrow().get(i) { return *x; }
        let x = self.mundo2(i, t);
        let mut l = self.lugares.borrow_mut();
        if l.len() < self.objs.len() { l.resize(self.objs.len(), None); }
        l[i] = Some(x);
        x
    }
    fn mundo2(&self, i: usize, t: f64) -> (M4, bool, [f32; 2]) {
        let o = &self.objs[i];
        let k = |n: &str| format!("{}.{n}", o.id);
        let m = trs(self.a3(&o.j["origin"], [0.0; 3], t, &k("origin")), self.a3(&o.j["angles"], [0.0; 3], t, &k("angles")), self.a3(&o.j["scale"], [1.0; 3], t, &k("scale")));
        let mut v = self.vale(&o.j["visible"], true);
        if let Some(x) = self.sobre.borrow().get(&k("visible")) { v = x.as_bool().unwrap_or(v); }
        if let (Some(s), Some(j)) = (o.j["visible"]["script"].as_str(), &self.js) { if let Some(r) = self.script(j, &k("visible"), s, &o.j["visible"]["scriptproperties"], &json!(v), t, &self.props, &self.espectro, self.rato) { v = r.as_bool().unwrap_or(v); } }
        let pr = nums(&self.val(&o.j["parallaxDepth"]));
        let p = [pr.first().copied().unwrap_or(0.0), pr.get(1).copied().unwrap_or(pr.first().copied().unwrap_or(0.0))];
        match o.pai { Some(q) if q != i => { let (pm, pv, _) = self.mundo(q, t); let m = self.encaixe(q, o.j["attachment"].as_str(), t).map_or(m, |e| mul(&m, &e)); (mul(&m, &pm), v && pv, p) } _ => (m, v, p) }
    }
    #[allow(clippy::too_many_arguments)]
    fn script(&self, j: &crate::script::Motor, k: &str, s: &str, ps: &Value, v: &Value, t: f64, pr: &HashMap<String, Value>, au: &[f32], rato: [f32; 2]) -> Option<Value> {
        let r = j.rodar(k, s, ps, v, t, pr, au, rato);
        let mut sj = j.sujo.borrow_mut();
        if !sj.is_empty() {
            let mut o = self.sobre.borrow_mut();
            for (k, v) in sj.drain(..) { if let Some(f) = k.strip_suffix(".frame") { let mut p = f.split(".anim."); if let (Some(Ok(i)), Some(Ok(n))) = (p.next().map(|x| x.parse()), p.next().map(|x| x.parse())) { self.fases.borrow_mut().insert((i, n), (t, num(&v, 0.0))); } } else { o.insert(k, v); } }
        }
        r
    }
    /// O volume que o script pediu para este som, se pediu.
    pub fn volume(&self, id: i64) -> Option<f32> { self.sobre.borrow().get(&format!("{id}.volume")).map(|v| num(v, 0.0)) }
    pub fn midia(&self, v: &Value) { if let Some(j) = &self.js { j.chamar("_midia", v); } }
    /// Onde fica, neste instante, o ponto do boneco em que outra camada esta presa.
    fn encaixe(&self, q: usize, n: Option<&str>, t: f64) -> Option<M4> {
        let Que::Img(l) = &self.objs[q].q else { return None };
        let b = l.mdl.as_ref()?;
        let (_, i, m) = b.pontos.iter().find(|p| Some(p.0.as_str()) == n)?;
        self.posar(q, l, b, t);
        Some(mul(m, l.pose.borrow().1.get(*i)?))
    }
    fn posar(&self, i: usize, l: &Camada, b: &Mdl, t: f64) {
        if l.pose.borrow().0 == t { return; }
        let id = self.objs[i].id;
        let mut cs = self.objs[i].j["animationlayers"].clone();
        let mut giro: HashMap<usize, f32> = HashMap::new();
        {
            let (o, mut fs) = (self.sobre.borrow(), self.fases.borrow_mut());
            let mexe = !o.is_empty();
            for (k, c) in cs.as_array_mut().into_iter().flatten().enumerate() {
                if !mexe { break; }
                for n in ["rate", "blend", "visible"] { if let Some(v) = o.get(&format!("{id}.anim.{k}.{n}")) { c[n] = v.clone(); } }
                // velocidade que muda no meio: soma os pedacos em vez de multiplicar o tempo todo
                let v = if c["rate"].is_null() { 1.0 } else { num(&self.val(&c["rate"]), 1.0) };
                let fps = b.anims.iter().find(|a| Some(a.id as i64) == c["animation"].as_i64()).map_or(30.0, |a| a.fps);
                let f = fs.entry((id, k)).or_insert((t, t as f32 * fps * v));
                f.1 += (t - f.0).max(0.0) as f32 * fps * v; f.0 = t;
                c["_f"] = json!(f.1);
            }
            if mexe { for n in 0..b.ossos.len() { if let Some(v) = o.get(&format!("{id}.osso.{n}")) { giro.insert(n, num(v, 0.0)); } } }
        }
        let mut lidos = vec![];
        let (f, s) = pose(b, &cs, t, &|v| num(&self.val(v), 1.0), &|v| self.vale(v, true), &giro, &mut lidos);
        if self.quer_giro.contains(&id) { self.giros.borrow_mut().insert(id, lidos); }
        *l.pose.borrow_mut() = (t, f, s);
    }
    /// Preenche os dados de um shader deles.
    #[allow(clippy::too_many_arguments)]
    fn encher(&self, us: &[Uni], regs: usize, cons: &HashMap<String, Value>, res: &HashMap<usize, [f32; 4]>, cx: &Contexto, chave: &str) -> Vec<f32> {
        let mut b = vec![0f32; regs * 4];
                for u in us {
            let mut po = |k: usize, v: &[f32]| { let i = (u.reg + k) * 4; for (j, x) in v.iter().enumerate() { if i + j < b.len() { b[i + j] = *x; } } };
            let mat = |m: &M4, po: &mut dyn FnMut(usize, &[f32])| match u.tipo.as_str() { "mat3" | "mat3x3" => for l in 0..3 { po(l, &m[l * 4..l * 4 + 3]); }, _ => for l in 0..4 { po(l, &m[l * 4..l * 4 + 4]); } };
            if !u.mat.is_empty() {
                let v = cons.get(&u.mat.to_lowercase()).map(|v| self.agora(v, cx.t, &format!("{chave}.{}", u.mat))).filter(|v| !v.is_empty()).unwrap_or_else(|| u.pad.clone());
                let n = match u.tipo.as_str() { "vec2" => 2, "vec3" => 3, "vec4" => 4, _ => 1 };
                let v = if v.len() == 1 && n > 1 { vec![v[0]; n] } else { v };
                po(0, &v[..v.len().min(4)]);
                continue;
            }
            match u.nome.as_str() {
                "g_ModelViewProjectionMatrix" => mat(&cx.mvp, &mut po),
                "g_ModelViewProjectionMatrixInverse" => mat(&inversa(&cx.mvp), &mut po),
                "g_EffectModelViewProjectionMatrix" => mat(&cx.fora, &mut po),
                "g_EffectModelViewProjectionMatrixInverse" => mat(&inversa(&cx.fora), &mut po),
                "g_EffectTextureProjectionMatrix" => mat(&cx.fora, &mut po),
                "g_EffectTextureProjectionMatrixInverse" => mat(&inversa(&cx.fora), &mut po),
                "g_ModelMatrix" | "g_ViewProjectionMatrix" | "g_NormalModelMatrix" | "g_ModelMatrixInverse" => mat(&I4, &mut po),
                "g_Time" => po(0, &[cx.t as f32]),
                "g_Daytime" => { let h = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }; po(0, &[(h.wHour as f32 * 3600.0 + h.wMinute as f32 * 60.0 + h.wSecond as f32) / 86400.0]); }
                "g_PointerPosition" => po(0, &self.rato), "g_PointerPositionLast" => po(0, &self.rato_ant),
                "g_ParallaxPosition" => po(0, &[self.par[0] + 0.5, self.par[1] + 0.5]),
                "g_TexelSize" => po(0, &[1.0 / cx.w, 1.0 / cx.h]), "g_TexelSizeHalf" => po(0, &[0.5 / cx.w, 0.5 / cx.h]),
                "g_Screen" => po(0, &[self.w, self.h, self.w / self.h]),
                "g_Brightness" => po(0, &[1.0]), "g_UserAlpha" | "g_Alpha" => po(0, &[cx.cor[3]]), "g_Color" | "g_Color4" | "g_CompositeColor" => po(0, &cx.cor),
                "g_LightAmbientColor" => po(0, &v3(&self.geral["ambientcolor"], [0.3; 3])), "g_LightSkylightColor" => po(0, &v3(&self.geral["skylightcolor"], [0.3; 3])),
                "g_EyePosition" => po(0, &[self.w / 2.0, self.h / 2.0, 1000.0]),
                "g_Frametime" => po(0, &[cx.dt]),
                n if n.starts_with("g_AudioSpectrum") => { let q = u.n.max(1); let d = n.ends_with("Right"); for k in 0..q { let p = 64 / q; let v = (0..p).map(|x| self.espectro[k * p + x + if d { 64 } else { 0 }]).fold(0.0, f32::max); po(k, &[v]); } }
                n if n.starts_with("g_Texture") => { let i = n[9..].chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse::<usize>().unwrap_or(99); let r = res.get(&i).copied().unwrap_or([1.0; 4]); if n.ends_with("Resolution") { po(0, &r); } else if n.ends_with("Rotation") { po(0, &[1.0, 0.0, 0.0, 1.0]); } else if n.ends_with("Texel") { po(0, &[1.0 / r[0], 1.0 / r[1]]); } }
                _ => { if !u.pad.is_empty() { po(0, &u.pad); } }
            }
        }
        b
    }
    /// Roda a imagem de uma camada pelos efeitos. Devolve a figura final.
    fn preparar(&self, i: usize, l: &Camada, t: f64, dt: f32, fora: &M4, tinta: [f32; 4]) { if self.preparar2(i, l, t, dt, fora, tinta) { l.a.swap(&l.b); } } // o resultado ficou na outra: troca em vez de copiar
    fn preparar2(&self, i: usize, l: &Camada, t: f64, dt: f32, fora: &M4, tinta: [f32; 4]) -> bool {
        // so trabalha no tamanho em que a camada aparece na tela: imagem 4K numa tela 1080p custava quatro vezes mais
        let teto = if l.tam[0].max(l.tam[1]) <= 3840.0 && l.efs.len() <= 6 { 1.0 } else { (2048.0 / l.tam[0].max(l.tam[1])).min(1.0).max(if l.efs.len() > 6 { 0.0 } else { 0.5 }) };
        let quer = match &self.tela { Some(te) if !self.usados.contains(&self.objs[i].id) && !self.persp => (fora[0] * te.w as f32 / 2.0).hypot(fora[1] * te.h as f32 / 2.0).max((fora[4] * te.w as f32 / 2.0).hypot(fora[5] * te.h as f32 / 2.0)), _ => 1.0 };
        if l.fator.get() == 0.0 || quer > l.fator.get() * 1.02 && l.fator.get() < teto {
            let f = [0.25, 0.375, 0.5, 0.625, 0.75, 0.875].into_iter().find(|f| *f >= quer).unwrap_or(1.0f32).min(teto);
            if f != l.fator.get() { l.fator.set(f); *l.a.borrow_mut() = None; *l.b.borrow_mut() = None; l.fb.borrow_mut().clear(); *l.pronta.borrow_mut() = None; }
        }
        if l.imovel && *l.pronta.borrow() == Some(tinta) { return false; }
        let g = &self.g;
        let esc = l.fator.get();
        // os shaders contam em pontos da imagem: para eles o tamanho continua o de sempre
        let rel = esc / teto;
        let (w, h) = ((l.tam[0] * esc).round().max(1.0) as u32, (l.tam[1] * esc).round().max(1.0) as u32);
        for q in [&l.a, &l.b] { if q.borrow().is_none() { *q.borrow_mut() = g.alvo(w, h).ok(); } }
        let (Some(a), Some(b)) = (&*l.a.borrow(), &*l.b.borrow()) else { return false };
        let (w, h) = (a.w, a.h);
        let (wf, hf) = if rel == 1.0 { (w as f32, h as f32) } else { ((l.tam[0] * teto).round(), (l.tam[1] * teto).round()) };
        let q = quad(1.0, 1.0);
        let m1 = orto(1.0, 1.0);
        g.mirar(&a.r, w, h, Some([0.0; 4]));
        if l.passa {
            // o que ja esta desenhado atras desta camada
            if let (Some(c), Some(te)) = (&self.copia, &self.tela) {
                unsafe { g.c.OMSetRenderTargets(Some(&[None]), None); g.c.CopyResource(&c.t, &te.t); }
                g.mirar(&a.r, w, h, None);
                g.por_tex(0, &c.v, true, false);
                let mut v = quad(l.tam[0], l.tam[1]);
                for (k, x) in v.iter_mut().enumerate() { let p = x.p; let s = |c: usize| p[0] * fora[c] + p[1] * fora[4 + c] + fora[12 + c]; let wq = s(3); x.uv = [(s(0) / wq) * 0.5 + 0.5, 0.5 - (s(1) / wq) * 0.5]; x.p = q[k].p; }
                g.nosso("p", &m1, [1.0; 4], [1.0, 1.0, 0.0, 0.0], [0.0; 4], Mist::Troca, &v, &QI);
            }
        } else if l.solida { g.mirar(&a.r, w, h, Some(tinta)); }
        else if let Some(f) = &l.img {
            let mut uv = [f.w / f.tw, f.h / f.th, 0.0, 0.0];
            let mut fv = f.v.clone();
            if let Some(an) = &f.anim { let mut r = (t as f32) % an.2; let qd = an.1.iter().find(|q| { r -= q.t; r < 0.0 }).unwrap_or(&an.1[0]); fv = an.0.get(qd.img).unwrap_or(&an.0[0]).clone(); uv = [qd.wx.abs() / f.tw, qd.hy.abs() / f.th, qd.x / f.tw, qd.y / f.th]; }
            if let Some(v) = l.video.borrow_mut().as_mut() { if let Some(x) = self.filme(v, t) { fv = x; uv = [1.0, 1.0, 0.0, 0.0]; } }
            g.por_tex(0, &fv, true, f.pontos);
            g.nosso("p", &m1, tinta, uv, [match f.fm { Fm::Rg => 1.0, Fm::R => 2.0, _ => 0.0 }, 0.0, 0.0, 0.0], Mist::Troca, &q, &QI);
        }
        let (mut de, mut para) = (a, b);
        let mut trocas = 0;
        let mvp = orto(l.tam[0], l.tam[1]);
        let (cheio, ndc) = (quad(l.tam[0], l.tam[1]), quad(2.0, 2.0));
        for (ie, e) in l.efs.iter().enumerate() {
            if !self.vale(&e.ver, true) { continue; }
            { let mut fb = l.fb.borrow_mut(); for (n, s) in &e.fbos { let (fw, fh) = ((w as f32 / s) as u32, (h as f32 / s) as u32); let k = format!("{ie}{n}"); if !fb.contains_key(&k) { if let Ok(x) = g.alvo(fw, fh) { g.mirar(&x.r, x.w, x.h, Some([0.0; 4])); fb.insert(k, x); } } } }
            let fb = l.fb.borrow();
            for (ip, p) in e.ps.iter().enumerate() {
                let nome = p.alvo.as_ref().map(|n| format!("{ie}{n}"));
                let dest = nome.as_ref().and_then(|n| fb.get(n)).unwrap_or(para);
                g.mirar(&dest.r, dest.w, dest.h, None);
                let mut res = HashMap::new();
                for (k, x) in &p.tx {
                    let (v, r, fixa, pt) = match x {
                        Entrada::Antes => (de.v.clone(), [wf, hf, wf, hf], true, false),
                        Entrada::Fig(f) => (f.v.clone(), [f.tw, f.th, f.w, f.h], f.fixa, f.pontos),
                        Entrada::Nome(n) => if let Some(q) = fb.get(&format!("{ie}{n}")) { let (a, b) = ((q.w as f32 / rel).round(), (q.h as f32 / rel).round()); (q.v.clone(), [a, b, a, b], true, false) }
                            else if let Some(c) = n.strip_prefix("_rt_imageLayerComposite_").and_then(|s| s.split('_').next()?.parse::<i64>().ok()).and_then(|id| self.objs.iter().find(|o| o.id == id)).and_then(|o| if let Que::Img(c) = &o.q { Some(c) } else { None }) { let c = c.a.borrow(); let Some(q) = c.as_ref() else { continue }; (q.v.clone(), [q.w as f32, q.h as f32, q.w as f32, q.h as f32], true, false) }
                            else if let Some(c) = &self.copia { (c.v.clone(), [c.w as f32, c.h as f32, c.w as f32, c.h as f32], true, false) } else { continue },
                    };
                    g.por_tex(*k as u32, &v, fixa, pt);
                    res.insert(*k, r);
                }
                let cx = Contexto { cor: [1.0; 4], t, dt, mvp, fora: *fora, w: wf, h: hf };
                let ch = format!("{}.{ie}.{ip}", self.objs[i].id);
                g.dados(0, &self.encher(&p.prog.2.vs.unis, p.prog.2.vs.regs, &p.cons, &res, &cx, &ch));
                g.dados(1, &self.encher(&p.prog.2.ps.unis, p.prog.2.ps.regs, &p.cons, &res, &cx, &ch));
                unsafe { g.c.VSSetShader(&p.prog.0, None); g.c.PSSetShader(&p.prog.1, None); }
                g.misturar(Mist::Troca);
                // sem a matriz, o shader espera o quadro ja em coordenadas de tela
                if p.prog.2.mvp { g.malha(&cheio, &QI); } else { g.malha(&ndc, &QI); }
                if nome.as_ref().is_none_or(|n| !fb.contains_key(n)) { std::mem::swap(&mut de, &mut para); trocas += 1; }
            }
        }
        *l.pronta.borrow_mut() = Some(tinta);
        trocas % 2 == 1
    }
    fn filme(&self, f: &mut Filme, t: f64) -> Option<ID3D11ShaderResourceView> {
        unsafe {
            if f.t0 < 0.0 { f.t0 = t; }
            let mut q = None;
            loop {
                if f.prox.is_none() { f.prox = f.l.proximo(); if f.prox.is_none() { f.l.ir(0.0); f.t0 = t; f.prox = f.l.proximo(); } }
                let Some((ts, _)) = &f.prox else { break };
                if *ts <= t - f.t0 { q = f.prox.take(); } else { break; }
            }
            if let Some((_, s)) = q { let k = f.l.quadro(&s, f.l.w, f.l.h)?;
                if f.tex.is_none() { let mut x = None; self.g.d.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: k.w as u32, Height: k.h as u32, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32, CPUAccessFlags: 0, MiscFlags: 0 }, None, Some(&mut x)).ok()?; f.tex = x; }
                self.g.c.UpdateSubresource(f.tex.as_ref()?, 0, None, k.px.as_ptr() as *const _, k.w as u32 * 4, 0);
            }
            let mut v = None;
            self.g.d.CreateShaderResourceView(f.tex.as_ref()?, None, Some(&mut v)).ok()?;
            v
        }
    }
    /// Usa o som do PC em algum efeito?
    pub fn quer_som(&self) -> bool { self.som_pc }
    pub fn trocar_props(&mut self, dir: &Path, minhas: &Value) { self.props = propriedades(dir, minhas); if let Some(j) = &self.js { j.novas.set(true); } for o in &self.objs { if let Que::Img(l) = &o.q { *l.pronta.borrow_mut() = None; } } }
    /// Leva o ultimo quadro para uma tela, preenchendo e cortando as sobras.
    pub fn mostrar(&self, r: &ID3D11RenderTargetView, w: u32, h: u32) {
        let Some(te) = &self.tela else { return };
        let (a, b) = (w as f32 / h as f32, te.w as f32 / te.h as f32);
        let (u, v) = if b > a { (a / b, 1.0) } else { (1.0, b / a) };
        self.g.mirar(r, w, h, None);
        self.g.por_tex(0, &te.v, true, te.w == w && te.h == h);
        self.g.nosso("p", &orto(1.0, 1.0), [1.0; 4], [u, v, (1.0 - u) / 2.0, (1.0 - v) / 2.0], [0.0; 4], Mist::Troca, &quad(1.0, 1.0), &QI);
    }
    pub fn copia_da_tela(&self) -> Option<(u32, u32, Vec<u8>)> { let a = self.tela.as_ref()?; Some((a.w, a.h, self.g.ler(a).ok()?)) }
    /// Desenha um quadro de w x h. `modo`: cobrir, caber ou esticar.
    pub fn quadro(&mut self, w: u32, h: u32, t: f64, modo: &str) -> Result<(), String> {
        let g = self.g.clone();
        if self.tela.as_ref().is_none_or(|a| a.w != w || a.h != h) { self.tela = Some(g.alvo(w, h).map_err(|e| e.message())?); self.copia = Some(g.alvo(w, h).map_err(|e| e.message())?); self.br = None; for o in &self.objs { if let Que::Img(l) = &o.q { *l.pronta.borrow_mut() = None; l.fator.set(0.0); } } }
        let dt = if self.t_ant < 0.0 { 0.016 } else { (t - self.t_ant).clamp(0.0, 0.25) as f32 };
        self.t_ant = t;
        // camera: encaixe na tela, paralaxe com o mouse e tremor
        let (ex, ey) = (w as f32 / self.w, h as f32 / self.h);
        let (sx, sy) = match modo { "esticar" => (ex, ey), "caber" => (ex.min(ey), ex.min(ey)), _ => (ex.max(ey), ex.max(ey)) };
        let zoom = num(&self.val(&self.geral["zoom"]), 1.0).max(0.01);
        let base: M4 = [2.0 * sx * zoom / w as f32, 0., 0., 0., 0., 2.0 * sy * zoom / h as f32, 0., 0., 0., 0., 0., 0., -self.w * sx * zoom / w as f32, -self.h * sy * zoom / h as f32, 0.5, 1.];
        let ge = |k: &str, d: f32| num(&self.val(&self.geral[k]), d);
        let par = self.vale(&self.geral["cameraparallax"], false);
        let mut novo = self.par;
        if par { let k = (dt / ge("cameraparallaxdelay", 0.1).max(0.001) * 0.35).min(1.0); let al = [self.rato[0] - 0.5, 0.5 - self.rato[1]]; let m = ge("cameraparallaxmouseinfluence", 0.5); for i in 0..2 { novo[i] += (al[i] * m - novo[i]) * k; } }
        let am = ge("cameraparallaxamount", 0.5);
        let mut treme = [0f32; 2];
        if self.vale(&self.geral["camerashake"], false) { let (a, v) = (ge("camerashakeamplitude", 0.5), ge("camerashakespeed", 3.0)); let q = t as f32 * v; treme = [(q * 1.1).sin() * a * self.w * 0.004, (q * 1.37 + 1.0).cos() * a * self.h * 0.004]; }
        self.par = novo;
        let fundo = v3(&self.val(&self.geral["clearcolor"]), [0.0; 3]);
        let te = self.tela.take().unwrap();
        g.mirar(&te.r, w, h, Some([fundo[0], fundo[1], fundo[2], 1.0]));
        self.tela = Some(te);
        if let Some(j) = &self.js {
            if !self.quer_giro.is_empty() { let g = self.giros.borrow(); if !g.is_empty() { j.chamar("_giros", &json!(g.iter().map(|(k, v)| (k.to_string(), v)).collect::<HashMap<_, _>>())); } }
            if self.botao != self.bt { j.chamar("_botao", &json!(self.botao)); }
        }
        self.bt = self.botao;
        self.lugares.borrow_mut().clear();
        for i in 0..self.objs.len() {
            let (m, ver, pr) = self.mundo(i, t);
            let usado = self.usados.contains(&self.objs[i].id);
            if !ver && !usado { continue; }
            let mut m = m;
            m[12] += treme[0]; m[13] += treme[1];
            if par { m[12] += self.par[0] * am * pr[0] * self.w * 0.5; m[13] += self.par[1] * am * pr[1] * self.h * 0.5; }
            let mvp = mul(&m, &base);
            let k = self.objs[i].id;
            let alfa = self.agora(&self.objs[i].j["alpha"], t, &format!("{k}.alpha")).first().copied().unwrap_or(1.0);
            let br = self.agora(&self.objs[i].j["brightness"], t, &format!("{k}.brightness")).first().copied().unwrap_or(1.0);
            let c = self.a3(&self.objs[i].j["color"], [1.0; 3], t, &format!("{k}.color"));
            let cor = [c[0] * br, c[1] * br, c[2] * br, alfa];
            let te = |s: &Cena| { let a = s.tela.as_ref().unwrap(); g.mirar(&a.r, a.w, a.h, None); };
            match &self.objs[i].q {
                Que::Img(l) => {
                    let mvp = if l.cheia { orto(self.w, self.h) } else { mvp };
                    if !usado && l.proprio.is_none() && l.cbm == 0 && l.mist != Mist::Mult && alfa <= 0.002 { continue; }
                    if !usado && !self.persp && !l.cheia && l.mdl.is_none() && self.objs[i].j["alignment"].as_str().is_none_or(|a| a == "center") { // toda fora da tela
                        let (x, y) = (l.tam[0] / 2.0, l.tam[1] / 2.0);
                        let c = [(-x, -y), (x, -y), (x, y), (-x, y)].map(|p| [p.0 * mvp[0] + p.1 * mvp[4] + mvp[12], p.0 * mvp[1] + p.1 * mvp[5] + mvp[13]]);
                        if (0..2).any(|k| c.iter().all(|p| p[k] < -1.0) || c.iter().all(|p| p[k] > 1.0)) { continue; }
                    }
                    // a cor entra antes dos efeitos, que podem trocar a imagem inteira
                    let ef = !l.efs.is_empty() || l.passa;
                    self.preparar(i, l, t, dt, &mvp, if ef { [cor[0], cor[1], cor[2], 1.0] } else { [1.0; 4] });
                    let cor = if ef { [1.0, 1.0, 1.0, cor[3]] } else { cor };
                    if !ver { continue; }
                    let mut ps = "p";
                    if l.cbm != 0 { if let (Some(c), Some(a)) = (&self.copia, &self.tela) { unsafe { g.c.OMSetRenderTargets(Some(&[None]), None); g.c.CopyResource(&c.t, &a.t); } ps = "pm"; } }
                    te(self);
                    let a = l.a.borrow();
                    let Some(a) = a.as_ref() else { continue };
                    g.por_tex(0, &a.v, true, false);
                    if ps == "pm" { g.por_tex(1, &self.copia.as_ref().unwrap().v, true, false); }
                    if let Some(p) = &l.proprio {
                        let img = l.img.as_ref().map_or([a.w as f32, a.h as f32], |i| [i.w, i.h]);
                        let mut res: HashMap<usize, [f32; 4]> = HashMap::from([(0, [img[0], img[1], img[0], img[1]])]);
                        for (k, x) in &p.tx { match x { Entrada::Fig(f) => { g.por_tex(*k as u32, &f.v, f.fixa, f.pontos); res.insert(*k, [f.tw, f.th, f.w, f.h]); } _ => if let Some(c) = &self.copia { g.por_tex(*k as u32, &c.v, true, false); res.insert(*k, [c.w as f32, c.h as f32, c.w as f32, c.h as f32]); } } }
                        let cx = Contexto { cor, t, dt, mvp, fora: mvp, w: w as f32, h: h as f32 };
                        let ch = format!("{k}.m");
                        g.dados(0, &self.encher(&p.prog.2.vs.unis, p.prog.2.vs.regs, &p.cons, &res, &cx, &ch));
                        g.dados(1, &self.encher(&p.prog.2.ps.unis, p.prog.2.ps.regs, &p.cons, &res, &cx, &ch));
                        unsafe { g.c.VSSetShader(&p.prog.0, None); g.c.PSSetShader(&p.prog.1, None); }
                        g.misturar(l.mist);
                        if let Some(b) = &l.mdl { self.posar(i, l, b, t); let v = boneco(b, &l.pose.borrow().2); let ix: Vec<u32> = b.is.iter().map(|i| *i as u32).collect(); g.malha(&v, &ix); } else { g.malha(&quad(l.tam[0], l.tam[1]), &QI); }
                        continue;
                    }
                    let ms = if l.passa && l.cbm == 0 { Mist::Alfa } else if ps == "pm" { Mist::Troca } else { l.mist };
                    if let Some(b) = &l.mdl { self.posar(i, l, b, t); let v = boneco(b, &l.pose.borrow().2); let ix: Vec<u32> = b.is.iter().map(|i| *i as u32).collect(); g.nosso(ps, &mvp, cor, [1.0, 1.0, 0.0, 0.0], [0.0, l.cbm as f32, 0.0, 0.0], ms, &v, &ix); }
                    else { let mut v = quad(l.tam[0], l.tam[1]); if let Some(al) = self.objs[i].j["alignment"].as_str() { let (dx, dy) = (if al.contains("left") { 0.5 } else if al.contains("right") { -0.5 } else { 0.0 }, if al.contains("top") { -0.5 } else if al.contains("bottom") { 0.5 } else { 0.0 }); for x in &mut v { x.p[0] += dx * l.tam[0]; x.p[1] += dy * l.tam[1]; } } g.nosso(ps, &mvp, cor, [1.0, 1.0, 0.0, 0.0], [0.0, l.cbm as f32, 0.0, 0.0], ms, &v, &QI); }
                }
                Que::Part(e) => { te(self); e.borrow_mut().desenhar(&g, &m, &base, dt, t as f32, cor, self.persp); }
                Que::Txt(q) => {
                    let o = &self.objs[i].j;
                    let mut s = match self.val(&o["text"]) { Value::String(s) => s, v => v.as_str().unwrap_or("").into() };
                    if let Some(x) = self.sobre.borrow().get(&format!("{k}.text")) { s = x.as_str().map(|s| s.to_string()).unwrap_or_else(|| x.to_string()); }
                    if let (Some(x), Some(j)) = (o["text"]["script"].as_str(), &self.js) { if let Some(r) = self.script(j, &format!("{k}.text"), x, &o["text"]["scriptproperties"], &json!(s), t, &self.props, &self.espectro, self.rato) { s = r.as_str().map(|s| s.to_string()).unwrap_or_else(|| if r.is_null() { s } else { r.to_string() }); } }
                    let mut q = q.borrow_mut();
                    let pt = num(&self.val(&o["pointsize"]), 16.0);
                    if q.ult != s { let fo = o["font"].as_str().unwrap_or(""); let fb = (!fo.starts_with("systemfont")).then(|| self.f.ler(fo)).flatten(); q.fig = crate::texto::figura(&g, &s, fb.as_deref(), fo.trim_start_matches("systemfont_"), pt * 4.0 * 1.3333 * 0.25 * 4.0, o["horizontalalign"].as_str().unwrap_or("center"), if o["limitwidth"] == true { num(&o["maxwidth"], 0.0) } else { 0.0 }).map(Rc::new); q.ult = s; }
                    te(self);
                    if let Some(f) = &q.fig {
                        let mut v = quad(f.w, f.h);
                        let (dx, dy) = (match o["horizontalalign"].as_str() { Some("left") => 0.5, Some("right") => -0.5, _ => 0.0 }, match o["verticalalign"].as_str() { Some("top") => -0.5, Some("bottom") => 0.5, _ => 0.0 });
                        for x in &mut v { x.p[0] += dx * f.w; x.p[1] += dy * f.h; }
                        g.por_tex(0, &f.v, true, false);
                        g.nosso("p", &mvp, cor, [1.0, 1.0, 0.0, 0.0], [0.0; 4], Mist::Alfa, &v, &QI);
                    }
                }
                Que::Nada => {}
            }
        }
        // brilho em volta das partes claras
        if self.vale(&self.geral["bloom"], false) {
            if self.br.is_none() { if let (Ok(a), Ok(b)) = (g.alvo(w / 4, h / 4), g.alvo(w / 4, h / 4)) { self.br = Some((a, b)); } }
            if let (Some((a, b)), Some(te)) = (&self.br, &self.tela) {
                let (q, m) = (quad(1.0, 1.0), orto(1.0, 1.0));
                let (st, li) = (num(&self.val(&self.geral["bloomstrength"]), 2.0), num(&self.val(&self.geral["bloomthreshold"]), 0.65));
                g.mirar(&a.r, a.w, a.h, None); g.por_tex(0, &te.v, true, false);
                g.nosso("brilho", &m, [1.0; 4], [1.0, 1.0, 0.0, 0.0], [st, li, 1.0 / w as f32, 1.0 / h as f32], Mist::Troca, &q, &QI);
                g.mirar(&b.r, b.w, b.h, None); g.por_tex(0, &a.v, true, false);
                g.nosso("borra", &m, [1.0; 4], [1.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0 / a.w as f32, 0.0], Mist::Troca, &q, &QI);
                g.mirar(&a.r, a.w, a.h, None); g.por_tex(0, &b.v, true, false);
                g.nosso("borra", &m, [1.0; 4], [1.0, 1.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0 / a.h as f32], Mist::Troca, &q, &QI);
                g.mirar(&te.r, w, h, None); g.por_tex(0, &a.v, true, false);
                g.nosso("p", &m, [1.0; 4], [1.0, 1.0, 0.0, 0.0], [0.0; 4], Mist::Soma, &q, &QI);
            }
        }
        if self.quer_giro.is_empty() { if let Some(j) = &self.js { self.quer_giro = j.quer_ossos(); } }
        self.rato_ant = self.rato;
        Ok(())
    }
}
struct Contexto { cor: [f32; 4], t: f64, dt: f32, mvp: M4, fora: M4, w: f32, h: f32 }
/// Niveis menores por media, para nao serrilhar.
fn reduzir(m: &we::Mip) -> Vec<we::Mip> {
    let mut v = vec![we::Mip { w: m.w, h: m.h, b: m.b.clone() }];
    while v.last().unwrap().w > 1 && v.last().unwrap().h > 1 && v.len() < 6 {
        let a = v.last().unwrap();
        let (w, h) = (a.w / 2, a.h / 2);
        let mut b = vec![0u8; (w * h * 4) as usize];
        for y in 0..h as usize { for x in 0..w as usize { for c in 0..4 { let p = |i: usize, j: usize| a.b[((y * 2 + j) * a.w as usize + x * 2 + i) * 4 + c] as u32; b[(y * w as usize + x) * 4 + c] = ((p(0, 0) + p(1, 0) + p(0, 1) + p(1, 1) + 2) / 4) as u8; } } }
        v.push(we::Mip { w, h, b });
    }
    v
}
/// Posicao de cada osso agora, e o quanto ele se mexeu desde o repouso.
fn pose(b: &Mdl, camadas: &Value, t: f64, n: &dyn Fn(&Value) -> f32, vale: &dyn Fn(&Value) -> bool, giro: &HashMap<usize, f32>, lidos: &mut Vec<f32>) -> (Vec<M4>, Vec<M4>) {
    let nb = b.ossos.len();
    let vazio = vec![];
    let cs = camadas.as_array().unwrap_or(&vazio);
    // pose local: comeca na de repouso e recebe a diferenca de cada animacao
    let mut fim = vec![I4; nb];
    let mut rep = vec![I4; nb];
    for i in 0..nb {
        let o = &b.ossos[i];
        let mut l = o.m;
        for c in cs {
            if !vale(&c["visible"]) { continue; }
            let Some(a) = b.anims.iter().find(|a| Some(a.id as i64) == c["animation"].as_i64()) else { continue };
            let Some(q) = a.ossos.get(i).filter(|q| !q.is_empty()) else { continue };
            let peso = if c["blend"].is_null() { 1.0 } else { n(&c["blend"]) }.clamp(0.0, 1.0);
            let f = c["_f"].as_f64().map(|x| x as f32).unwrap_or_else(|| t as f32 * a.fps * if c["rate"].is_null() { 1.0 } else { n(&c["rate"]) });
            let nq = a.n as f32;
            let f = match a.modo.as_str() { "mirror" => { let m = f.rem_euclid(2.0 * nq); if m > nq { 2.0 * nq - m } else { m } } "single" => f.min(nq), _ => f.rem_euclid(nq) };
            let (i0, x) = (f.floor() as usize, f.fract());
            let (p, r) = (&q[i0.min(q.len() - 1)], &q[(i0 + 1).min(q.len() - 1)]);
            let le = |a: [f32; 3], b: [f32; 3]| -> [f32; 3] { std::array::from_fn(|k| a[k] + (b[k] - a[k]) * x) };
            let ang: [f32; 3] = std::array::from_fn(|k| { let mut d = r.a[k] - p.a[k]; while d > std::f32::consts::PI { d -= std::f32::consts::TAU; } while d < -std::f32::consts::PI { d += std::f32::consts::TAU; } p.a[k] + d * x });
            let mut m = trs(le(p.p, r.p), ang, le(p.s, r.s));
            if c["additive"] == true { m = mul(&mul(&m, &inversa(&o.m)), &l); }
            for k in 0..16 { l[k] += (m[k] - l[k]) * peso; }
        }
        let z = l[1].atan2(l[0]);
        lidos.push(z);
        if let Some(g) = giro.get(&i) { let (s, c) = (g - z).sin_cos(); for r in 0..3 { let (x, y) = (l[r * 4], l[r * 4 + 1]); l[r * 4] = x * c - y * s; l[r * 4 + 1] = x * s + y * c; } }
        let pai = o.pai;
        if pai >= 0 && (pai as usize) < i { fim[i] = mul(&l, &fim[pai as usize]); rep[i] = mul(&o.m, &rep[pai as usize]); } else { fim[i] = l; rep[i] = o.m; }
    }
    let sk = (0..nb).map(|i| mul(&inversa(&rep[i]), &fim[i])).collect();
    (fim, sk)
}
/// Malha do boneco com os ossos nestas posicoes.
fn boneco(b: &Mdl, sk: &[M4]) -> Vec<Vx> {
    let nb = sk.len();
    b.vs.iter().map(|v| {
        let mut p = [0f32; 3];
        let mut tot = 0.0;
        for k in 0..4 { let (i, w) = (v.i[k] as usize, v.w[k]); if w <= 0.0 || i >= nb { continue; } let m = &sk[i]; for c in 0..3 { p[c] += w * (v.p[0] * m[c] + v.p[1] * m[4 + c] + v.p[2] * m[8 + c] + m[12 + c]); } tot += w; }
        if tot < 0.01 { p = v.p; } else { for c in &mut p { *c /= tot; } }
        Vx { p: [p[0], p[1], 0.0], uv: v.uv, c: [1.0; 4] }
    }).collect()
}
/// Da para desenhar aqui? As cenas em 3D de verdade ainda ficam com o Wallpaper Engine.
pub fn serve(dir: &Path) -> bool {
    let Ok(f) = Fonte::abrir(dir, None) else { return false };
    f.json("scene.json").or_else(|| f.json("gifscene.json")).is_some_and(|s| !s["general"]["orthogonalprojection"].is_null() && !s["objects"].as_array().is_some_and(|o| o.iter().any(|o| o["model"].is_string())))
}
/// Cria a placa de video: a de verdade ou, sem ela, a simulada pelo Windows.
pub fn placa() -> Result<Rc<Gpu>, String> {
    unsafe {
        for t in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
            let (mut d, mut c) = (None, None);
            if D3D11CreateDevice(None, t, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c)).is_ok() { return Gpu::nova(d.unwrap(), c.unwrap()).map(Rc::new); }
        }
        Err("a placa de vídeo não respondeu".into())
    }
}
/// Teste e previa: desenha a cena num arquivo.
#[cfg(feature = "teste")]
/// Mede: n quadros seguidos. Devolve ms por quadro (desenho todo) e ms de processador desta linha.
pub fn medir(dir: &Path, comuns: Option<&Path>, w: u32, h: u32, n: u32) -> Result<String, String> {
    let g = placa()?;
    let mut c = Cena::abrir(g.clone(), dir, comuns, &Value::Null)?;
    let cpu = || unsafe { use windows::Win32::{Foundation::FILETIME, System::Threading::*}; let (mut a, mut b, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default()); let _ = GetThreadTimes(GetCurrentThread(), &mut a, &mut b, &mut k, &mut u); (((k.dwHighDateTime as u64) << 32 | k.dwLowDateTime as u64) + ((u.dwHighDateTime as u64) << 32 | u.dwLowDateTime as u64)) as f64 / 1e4 };
    for k in 0..5 { c.quadro(w, h, k as f64 / 60.0, "cobrir")?; } c.copia_da_tela();
    let (t0, c0) = (crate::som::agora(), cpu());
    for k in 5..5 + n { c.quadro(w, h, k as f64 / 60.0, "cobrir")?; if k % 4 == 0 { c.copia_da_tela(); } }
    c.copia_da_tela();
    Ok(format!("{:.1} {:.1}", (crate::som::agora() - t0) * 1000.0 / n as f64, (cpu() - c0) / n as f64))
}
pub fn foto(dir: &Path, comuns: Option<&Path>, w: u32, h: u32, ts: &[f64]) -> Result<(Vec<Vec<u8>>, Vec<String>, f64), String> {
    let g = placa()?;
    let mut c = Cena::abrir(g.clone(), dir, comuns, &Value::Null)?;
    let mut o = vec![];
    let t0 = crate::som::agora();
    for t in ts { let mut x = (t - 1.0).max(0.0); while x < *t { c.quadro(w, h, x, "cobrir")?; x += 0.1; } c.quadro(w, h, *t, "cobrir")?; o.push(c.copia_da_tela().ok_or("sem imagem")?.2); }
    Ok((o, c.erros.clone(), crate::som::agora() - t0))
}
impl Gpu {
    pub fn ler(&self, a: &Alvo) -> Result<Vec<u8>, String> {
        unsafe {
            let mut d = D3D11_TEXTURE2D_DESC::default();
            a.t.GetDesc(&mut d);
            d.Usage = D3D11_USAGE_STAGING; d.BindFlags = 0; d.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            let mut t = None;
            self.d.CreateTexture2D(&d, None, Some(&mut t)).map_err(|e| e.message())?;
            let t = t.unwrap();
            self.c.CopyResource(&t, &a.t);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            self.c.Map(&t, 0, D3D11_MAP_READ, 0, Some(&mut m)).map_err(|e| e.message())?;
            let mut o = Vec::with_capacity((a.w * a.h * 4) as usize);
            for y in 0..a.h { for p in std::slice::from_raw_parts((m.pData as *const u8).add((y * m.RowPitch) as usize), a.w as usize * 4).chunks_exact(4) { o.extend([p[2], p[1], p[0], 255]); } }
            self.c.Unmap(&t, 0);
            Ok(o)
        }
    }
    pub fn vista(&self, t: &ID3D11Texture2D) -> R<ID3D11RenderTargetView> { let mut r = None; unsafe { self.d.CreateRenderTargetView(t, None, Some(&mut r))?; } Ok(r.unwrap()) }
}
#[allow(dead_code)] fn _q(x: IDXGIDevice) -> R<ID3D11Device> { x.cast() }
