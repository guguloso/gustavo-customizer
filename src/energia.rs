//! Planos de energia e nucleos, como QuickCPU e ParkControl.
use crate::ajustes::{guardar, guardados, tirar};
use serde_json::json;
use windows::core::GUID;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::System::Power::*;

pub const PROC: GUID = GUID::from_u128(0x54533251_82be_4824_96c1_47b60b740d00);
const VIDEO_USB: GUID = GUID::from_u128(0x2a737441_1930_4402_8d77_b2bebba308a3);
const PCIE: GUID = GUID::from_u128(0x501a4d13_42af_4429_9fd1_a8218c268e20);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Op { Parque, Minimo, Maximo, Turbo, Usb, Pcie }
impl Op {
    pub fn guid(self) -> (GUID, GUID) {
        match self {
            Op::Parque => (PROC, GUID::from_u128(0x0cc5b647_c1df_4637_891a_dec35c318583)),
            Op::Minimo => (PROC, GUID::from_u128(0x893dee8e_2bef_41e0_89c6_b55d0929964c)),
            Op::Maximo => (PROC, GUID::from_u128(0xbc5038f7_23e0_4960_96da_33abaf5935ec)),
            Op::Turbo => (PROC, GUID::from_u128(0xbe337238_0d82_4146_a960_4f3749d470c7)),
            Op::Usb => (VIDEO_USB, GUID::from_u128(0x48e6b7a6_50f5_4782_a5d4_53bb8f07e226)),
            Op::Pcie => (PCIE, GUID::from_u128(0xee12f906_d277_404b_b6da_e5fa1a576df5)),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Plano { pub id: GUID, pub nome: String }

pub fn ativo() -> Option<GUID> {
    unsafe {
        let mut p: *mut GUID = std::ptr::null_mut();
        if PowerGetActiveScheme(None, &mut p).is_err() || p.is_null() { return None; }
        let g = *p;
        LocalFree(Some(HLOCAL(p as *mut _)));
        Some(g)
    }
}

pub fn planos() -> Vec<Plano> {
    let mut out = vec![];
    for i in 0..24 {
        let (mut g, mut n) = (GUID::zeroed(), 16u32);
        if unsafe { PowerEnumerate(None, None, None, ACCESS_SCHEME, i, Some(&mut g as *mut _ as *mut u8), &mut n) }.is_err() { break; }
        let (mut b, mut n) = ([0u8; 512], 512u32);
        if unsafe { PowerReadFriendlyName(None, Some(&g), None, None, Some(b.as_mut_ptr()), &mut n) }.is_err() { continue; }
        let w: Vec<u16> = b[..n as usize].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
        out.push(Plano { id: g, nome: String::from_utf16_lossy(&w) });
    }
    out
}

fn erro(e: u32) -> Result<(), String> { match e { 0 => Ok(()), 5 => Err("precisa de administrador".into()), n => Err(format!("erro {n} do Windows")) } }

pub fn usar(g: GUID) -> Result<(), String> {
    if let Some(a) = ativo() { guardar("energia|plano", json!(format!("{:032x}", a.to_u128())))?; }
    erro(unsafe { PowerSetActiveScheme(None, Some(&g)) }.0)
}

/// Desempenho maximo vem escondido no Windows: cria uma copia dele e usa.
pub fn maximo() -> Result<(), String> {
    if let Some(p) = planos().iter().find(|p| p.nome.contains("máximo") || p.nome.contains("Ultimate")) { return usar(p.id); }
    let origem = GUID::from_u128(0xe9a42b02_d5df_448d_aa00_03f14749eb61);
    let mut p: *mut GUID = std::ptr::null_mut();
    erro(unsafe { PowerDuplicateScheme(None, &origem, &mut p) }.0).map_err(|_| "este Windows não tem esse plano".to_string())?;
    let g = unsafe { let g = *p; LocalFree(Some(HLOCAL(p as *mut _))); g };
    usar(g)
}

pub fn ler(o: Op) -> Option<u32> {
    let (s, i) = o.guid();
    let (g, mut v) = (ativo()?, 0u32);
    unsafe { PowerReadACValueIndex(None, Some(&g), Some(&s), Some(&i), &mut v) }.is_ok().then_some(v)
}

pub fn por(o: Op, v: u32) -> Result<(), String> {
    let g = ativo().ok_or("sem plano de energia")?;
    if let Some(a) = ler(o) { if a == v { return Ok(()); } guardar(&format!("energia|{:?}|{:032x}", o, g.to_u128()), json!(a))?; }
    gravar(g, o, v)
}
fn gravar(g: GUID, o: Op, v: u32) -> Result<(), String> {
    let (s, i) = o.guid();
    erro(unsafe { PowerWriteACValueIndex(None, &g, Some(&s), Some(&i), v) }.0)?;
    if ativo() == Some(g) { erro(unsafe { PowerSetActiveScheme(None, Some(&g)) }.0)?; }
    Ok(())
}

/// Devolve tudo que mudamos em energia.
pub fn desfazer() -> Result<(), String> {
    for (k, v) in guardados() {
        let c: Vec<&str> = k.split('|').collect();
        if c[0] != "energia" || c.len() != 3 { continue; }
        let o = match c[1] { "Parque" => Op::Parque, "Minimo" => Op::Minimo, "Maximo" => Op::Maximo, "Turbo" => Op::Turbo, "Usb" => Op::Usb, _ => Op::Pcie };
        if let (Ok(g), Some(v)) = (u128::from_str_radix(c[2], 16), v.as_u64()) { gravar(GUID::from_u128(g), o, v as u32)?; }
        tirar(&k);
    }
    if let Some(g) = guardados().get("energia|plano").and_then(|v| v.as_str()).and_then(|s| u128::from_str_radix(s, 16).ok()) {
        erro(unsafe { PowerSetActiveScheme(None, Some(&GUID::from_u128(g))) }.0)?;
        tirar("energia|plano");
    }
    Ok(())
}

#[link(name = "ntdll")]
extern "system" { fn NtQuerySystemInformation(c: u32, b: *mut u8, n: u32, r: *mut u32) -> i32; }

/// Uso de cada nucleo desde a ultima leitura.
#[derive(Default)]
pub struct Uso { antes: Vec<[i64; 2]>, pub nucleo: Vec<f32>, pub total: f32 }
impl Uso {
    pub fn medir(&mut self) {
        let mut b = [[0i64; 6]; 256];
        let mut r = 0u32;
        if unsafe { NtQuerySystemInformation(8, b.as_mut_ptr() as *mut u8, size_of_val(&b) as u32, &mut r) } < 0 { return; }
        let n = r as usize / 48;
        let agora: Vec<[i64; 2]> = b[..n].iter().map(|x| [x[0], x[1] + x[2]]).collect(); // parado, nucleo + usuario (nucleo ja inclui parado)
        if self.antes.len() == n {
            self.nucleo = agora.iter().zip(&self.antes).map(|(a, b)| { let t = (a[1] - b[1]).max(1) as f32; (1.0 - (a[0] - b[0]) as f32 / t).clamp(0.0, 1.0) }).collect();
            self.total = self.nucleo.iter().sum::<f32>() / n.max(1) as f32;
        }
        self.antes = agora;
    }
}

/// (MHz atual, MHz maximo) do nucleo mais rapido.
pub fn mhz(n: usize) -> (u32, u32) {
    let mut b = vec![[0u32; 6]; n.max(1)];
    let r = unsafe { CallNtPowerInformation(ProcessorInformation, None, 0, Some(b.as_mut_ptr() as *mut _), (b.len() * 24) as u32) };
    if r.0 != 0 { return (0, 0); }
    (b.iter().map(|x| x[2]).max().unwrap_or(0), b.iter().map(|x| x[1]).max().unwrap_or(0))
}
