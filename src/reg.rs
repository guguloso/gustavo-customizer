//! Registro do Windows, sem susto: ler, gravar e apagar valores.
use windows::core::HSTRING;
use windows::Win32::System::Registry::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Raiz { U, M }

#[derive(Clone, PartialEq, Debug)]
/// `Ex` e um texto com variaveis do Windows, como `%SystemRoot%`.
pub enum Val { Dw(u32), Sz(String), Ex(String), Bin(Vec<u8>) }

fn hk(r: Raiz) -> HKEY { if r == Raiz::U { HKEY_CURRENT_USER } else { HKEY_LOCAL_MACHINE } }

struct Chave(HKEY);
impl Drop for Chave { fn drop(&mut self) { unsafe { let _ = RegCloseKey(self.0); } } }

fn abrir(r: Raiz, p: &str, a: REG_SAM_FLAGS) -> Option<Chave> {
    let mut k = HKEY::default();
    unsafe { RegOpenKeyExW(hk(r), &HSTRING::from(p), None, a, &mut k) }.is_ok().then_some(Chave(k))
}

pub fn existe(r: Raiz, p: &str) -> bool { abrir(r, p, KEY_READ).is_some() }

pub fn ler(r: Raiz, p: &str, n: &str) -> Option<Val> {
    let k = abrir(r, p, KEY_READ)?;
    let n = HSTRING::from(n);
    let (mut t, mut tam) = (REG_VALUE_TYPE::default(), 0u32);
    unsafe {
        if RegQueryValueExW(k.0, &n, None, Some(&mut t), None, Some(&mut tam)).is_err() { return None; }
        let mut b = vec![0u8; tam as usize + 2];
        if RegQueryValueExW(k.0, &n, None, Some(&mut t), Some(b.as_mut_ptr()), Some(&mut tam)).is_err() { return None; }
        b.truncate(tam as usize);
        Some(match t {
            REG_DWORD if b.len() >= 4 => Val::Dw(u32::from_le_bytes([b[0], b[1], b[2], b[3]])),
            REG_SZ | REG_EXPAND_SZ | REG_MULTI_SZ => {
                let w: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
                Val::Sz(String::from_utf16_lossy(&w))
            }
            _ => Val::Bin(b),
        })
    }
}

pub fn dw(r: Raiz, p: &str, n: &str) -> Option<u32> { if let Some(Val::Dw(v)) = ler(r, p, n) { Some(v) } else { None } }
pub fn sz(r: Raiz, p: &str, n: &str) -> Option<String> { if let Some(Val::Sz(v)) = ler(r, p, n) { Some(v) } else { None } }

/// None apaga o valor.
pub fn por(r: Raiz, p: &str, n: &str, v: Option<&Val>) -> Result<(), String> {
    let (cp, cn) = (HSTRING::from(p), HSTRING::from(n));
    let e = unsafe {
        match v {
            None => { let e = RegDeleteKeyValueW(hk(r), &cp, &cn); if e.0 == 2 { return Ok(()); } e }
            Some(Val::Dw(d)) => RegSetKeyValueW(hk(r), &cp, &cn, REG_DWORD.0, Some(d as *const u32 as *const _), 4),
            Some(Val::Sz(s)) => { let w: Vec<u16> = s.encode_utf16().chain([0]).collect(); RegSetKeyValueW(hk(r), &cp, &cn, REG_SZ.0, Some(w.as_ptr() as *const _), w.len() as u32 * 2) }
            Some(Val::Ex(s)) => { let w: Vec<u16> = s.encode_utf16().chain([0]).collect(); RegSetKeyValueW(hk(r), &cp, &cn, REG_EXPAND_SZ.0, Some(w.as_ptr() as *const _), w.len() as u32 * 2) }
            Some(Val::Bin(b)) => RegSetKeyValueW(hk(r), &cp, &cn, REG_BINARY.0, Some(b.as_ptr() as *const _), b.len() as u32),
        }
    };
    match e.0 { 0 => Ok(()), 5 => Err("precisa de administrador".into()), n => Err(format!("erro {n} do Windows")) }
}

pub fn subs(r: Raiz, p: &str) -> Vec<String> {
    let Some(k) = abrir(r, p, KEY_READ) else { return vec![] };
    let mut out = vec![];
    for i in 0.. {
        let (mut b, mut n) = ([0u16; 260], 260u32);
        if unsafe { RegEnumKeyExW(k.0, i, Some(windows::core::PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None) }.is_err() { break; }
        out.push(String::from_utf16_lossy(&b[..n as usize]));
    }
    out
}

pub fn nomes(r: Raiz, p: &str) -> Vec<String> {
    let Some(k) = abrir(r, p, KEY_READ) else { return vec![] };
    let mut out = vec![];
    for i in 0.. {
        let (mut b, mut n) = (vec![0u16; 4096], 4096u32);
        if unsafe { RegEnumValueW(k.0, i, Some(windows::core::PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None) }.is_err() { break; }
        out.push(String::from_utf16_lossy(&b[..n as usize]));
    }
    out
}

pub fn w(s: &str) -> HSTRING { HSTRING::from(s) }
