//! Avisos do Windows lidos do banco local deles, so para leitura, com o SQLite que ja vem no Windows. O leitor oficial (wpnapps.dll) cai sozinho de poucos em poucos minutos em alguns PCs.
use crate::{reg, win};
use std::ffi::{c_char, c_int, c_void, CString};
use windows::core::{s, w, HSTRING};
use windows::Win32::System::LibraryLoader::*;

type Ab = unsafe extern "system" fn(*const c_char, *mut *mut c_void, c_int, *const c_char) -> c_int;
type Pr = unsafe extern "system" fn(*mut c_void, *const c_char, c_int, *mut *mut c_void, *mut *const c_char) -> c_int;
type Um = unsafe extern "system" fn(*mut c_void) -> c_int;
type Co = unsafe extern "system" fn(*mut c_void, c_int) -> *const u8;
type Ci = unsafe extern "system" fn(*mut c_void, c_int) -> i64;
type Cn = unsafe extern "system" fn(*mut c_void, c_int) -> c_int;
type Bi = unsafe extern "system" fn(*mut c_void, c_int, i64) -> c_int;
type Bu = unsafe extern "system" fn(*mut c_void, c_int) -> c_int;
pub struct Banco { db: *mut c_void, pr: Pr, st: Um, fi: Um, fe: Um, bl: Co, it: Ci, nb: Cn, bi: Bi, ver: i64, ult: i64 }
pub struct Aviso { pub id: String, pub app: String, pub titulo: String, pub texto: String }
impl Banco {
    pub fn abrir() -> Result<Banco, String> {
        unsafe {
            let m = sq_teste().and_then(|p| LoadLibraryW(&HSTRING::from(p)).ok()).map_or_else(|| LoadLibraryExW(w!("winsqlite3.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32), Ok).map_err(|e| format!("sem winsqlite3: {}", e.message()))?;
            macro_rules! f { ($n:literal) => { std::mem::transmute(GetProcAddress(m, s!($n)).ok_or(concat!("falta ", $n))?) } }
            let ab: Ab = f!("sqlite3_open_v2");
            let bu: Bu = f!("sqlite3_busy_timeout");
            let mut b = Banco { db: std::ptr::null_mut(), pr: f!("sqlite3_prepare_v2"), st: f!("sqlite3_step"), fi: f!("sqlite3_finalize"), fe: f!("sqlite3_close"), bl: f!("sqlite3_column_blob"), it: f!("sqlite3_column_int64"), nb: f!("sqlite3_column_bytes"), bi: f!("sqlite3_bind_int64"), ver: -1, ult: 0 };
            let p = format!(r"{}\Microsoft\Windows\Notifications\wpndatabase.db", std::env::var("LOCALAPPDATA").unwrap_or_default());
            if !std::path::Path::new(&p).is_file() { return Err("o banco nao existe".into()); }
            let c = ab(CString::new(p).map_err(|e| e.to_string())?.as_ptr(), &mut b.db, 1, std::ptr::null()); // 1: so leitura
            if c != 0 { return Err(format!("nao abriu ({c})")); }
            bu(b.db, 400);
            b.ult = b.um("SELECT COALESCE(MAX(rowid), 0) FROM Notification")?;
            b.consulta("SELECT n.rowid, h.PrimaryId, n.Payload FROM Notification n JOIN NotificationHandler h ON h.RecordId = n.HandlerId WHERE n.Type = 'toast' LIMIT 1", 0, &mut |_, _, _| {})?;
            Ok(b)
        }
    }
    fn preparar(&self, q: &str) -> Result<*mut c_void, String> { let mut s = std::ptr::null_mut(); let t = CString::new(q).unwrap(); let c = unsafe { (self.pr)(self.db, t.as_ptr(), -1, &mut s, std::ptr::null_mut()) }; if c != 0 { Err(format!("consulta ({c})")) } else { Ok(s) } }
    fn um(&self, q: &str) -> Result<i64, String> { unsafe { let s = self.preparar(q)?; let c = (self.st)(s); let v = if c == 100 { Ok((self.it)(s, 0)) } else { Err(format!("leitura ({c})")) }; (self.fi)(s); v } }
    fn consulta(&self, q: &str, de: i64, f: &mut dyn FnMut(i64, String, String)) -> Result<(), String> {
        unsafe {
            let s = self.preparar(q)?;
            if q.contains("?1") { (self.bi)(s, 1, de); }
            let t = |i: c_int| { let p = (self.bl)(s, i); let n = (self.nb)(s, i); if p.is_null() || n <= 0 { return String::new(); } let b = std::slice::from_raw_parts(p, n as usize); if b.len() > 3 && b[1] == 0 { String::from_utf16_lossy(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()) } else { String::from_utf8_lossy(b).into_owned() } };
            let mut c = (self.st)(s);
            while c == 100 { f((self.it)(s, 0), t(1), t(2)); c = (self.st)(s); }
            (self.fi)(s);
            if c == 101 { Ok(()) } else { Err(format!("leitura ({c})")) }
        }
    }
    /// So o que chegou desde a ultima vez. Se nada mudou no banco, nem consulta.
    pub fn novos(&mut self) -> Result<Vec<Aviso>, String> {
        let v = self.um("PRAGMA data_version")?;
        if v == self.ver { return Ok(vec![]); }
        let mut l = vec![];
        let mut ult = self.ult;
        self.consulta("SELECT n.rowid, h.PrimaryId, n.Payload FROM Notification n JOIN NotificationHandler h ON h.RecordId = n.HandlerId WHERE n.Type = 'toast' AND n.rowid > ?1 ORDER BY n.rowid LIMIT 20", self.ult, &mut |i, id, x| { ult = ult.max(i); l.push((id, x)); })?;
        self.ver = v; self.ult = ult;
        Ok(l.into_iter().filter_map(|(id, x)| { let t = textos(&x); let titulo = t.first().cloned().unwrap_or_default(); (!titulo.is_empty()).then(|| Aviso { app: nome(&id), id, titulo, texto: t.get(1).cloned().unwrap_or_default() }) }).collect())
    }
}
impl Drop for Banco { fn drop(&mut self) { if !self.db.is_null() { unsafe { (self.fe)(self.db); } } } }
/// Os textos de um aviso, na ordem, sem a assinatura.
fn textos(x: &str) -> Vec<String> {
    let mut o = vec![];
    let mut r = x;
    while let Some(i) = r.find("<text") {
        r = &r[i + 5..];
        if !r.starts_with([' ', '>', '/', '\t', '\r', '\n']) { continue; }
        let Some(f) = r.find('>') else { break };
        let at = &r[..f];
        r = &r[f + 1..];
        if at.ends_with('/') { continue; }
        let Some(f) = r.find("</text>") else { break };
        let t = r[..f].trim();
        let t = t.strip_prefix("<![CDATA[").and_then(|t| t.strip_suffix("]]>")).map_or_else(|| solto(t), |t| t.to_string());
        r = &r[f + 7..];
        if !at.contains("attribution") && !t.trim().is_empty() { o.push(t.trim().to_string()); }
    }
    o
}
fn solto(s: &str) -> String {
    let mut o = String::new();
    let mut r = s;
    while let Some(i) = r.find('&') {
        o.push_str(&r[..i]); r = &r[i..];
        let Some(f) = r.find(';').filter(|f| *f < 12) else { o.push('&'); r = &r[1..]; continue };
        let e = &r[1..f];
        match e { "amp" => o.push('&'), "lt" => o.push('<'), "gt" => o.push('>'), "quot" => o.push('"'), "apos" => o.push('\''), e => if let Some(c) = e.strip_prefix("#x").and_then(|h| u32::from_str_radix(h, 16).ok()).or_else(|| e.strip_prefix('#').and_then(|d| d.parse().ok())).and_then(char::from_u32) { o.push(c); } else { o.push_str(&r[..=f]); } }
        r = &r[f + 1..];
    }
    o.push_str(r);
    o
}
/// O nome bonito do programa que avisou.
fn nome(id: &str) -> String {
    use windows::Win32::UI::Shell::*;
    for (r, p) in [(reg::Raiz::U, r"Software\Classes\AppUserModelId"), (reg::Raiz::M, r"SOFTWARE\Classes\AppUserModelId")] { if let Some(n) = reg::sz(r, &format!(r"{p}\{id}"), "DisplayName").filter(|n| !n.is_empty() && !n.starts_with('@') && !n.starts_with("ms-resource")) { return n; } }
    unsafe { if let Ok(i) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(format!(r"shell:AppsFolder\{id}")), None) { if let Ok(p) = i.GetDisplayName(SIGDN_NORMALDISPLAY) { let n = p.to_string().unwrap_or_default(); windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _)); if !n.is_empty() { return n; } } } }
    if id.to_lowercase().ends_with(".exe") { return win::nome_app(id); }
    id.split('!').next().unwrap_or(id).split('_').next().unwrap_or(id).rsplit('.').next().unwrap_or(id).to_string()
}
#[cfg(feature = "teste")] fn sq_teste() -> Option<String> { std::env::var("GC_SQLITE").ok() }
#[cfg(not(feature = "teste"))] fn sq_teste() -> Option<String> { None }
