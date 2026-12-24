//! Quando o programa cai por um erro que o Rust nao ve (codigo do Windows, da placa de video, falta de memoria), anota onde foi.
use std::alloc::{GlobalAlloc, Layout, System};
use windows::Win32::Foundation::*;
use windows::Win32::System::Diagnostics::Debug::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Threading::*;

pub struct Contado;
unsafe impl GlobalAlloc for Contado {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { let p = System.alloc(l); if p.is_null() { faltou(l.size()); } p }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 { let p = System.alloc_zeroed(l); if p.is_null() { faltou(l.size()); } p }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 { let q = System.realloc(p, l, n); if q.is_null() { faltou(n); } q }
}
fn faltou(n: usize) { static JA: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false); if !JA.swap(true, std::sync::atomic::Ordering::Relaxed) { crate::casca::log(&format!("faltou memoria: pedi {} KB", n / 1024)); } }
/// "modulo+0x123" de um endereco.
unsafe fn onde(a: usize) -> Option<String> {
    let mut m = HMODULE::default();
    GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, windows::core::PCWSTR(a as *const u16), &mut m).ok()?;
    let mut b = [0u16; 260];
    let n = GetModuleFileNameW(Some(m), &mut b) as usize;
    let s = String::from_utf16_lossy(&b[..n]);
    Some(format!("{}+{:#x}", s.rsplit('\\').next().unwrap_or(""), a - m.0 as usize))
}
unsafe extern "system" fn caiu(e: *const EXCEPTION_POINTERS) -> i32 {
    let (r, c) = (&*(*e).ExceptionRecord, &*(*e).ContextRecord);
    let mut s = format!("QUEDA {:#x} em {}", r.ExceptionCode.0, onde(r.ExceptionAddress as usize).unwrap_or("?".into()));
    if r.NumberParameters > 1 { s += &format!(" ({} {:#x})", if r.ExceptionInformation[0] == 0 { "lendo" } else { "escrevendo" }, r.ExceptionInformation[1]); }
    let q = std::thread::current();
    s += &format!(" linha {:?} {}", GetCurrentThreadId(), q.name().unwrap_or("-"));
    // quem chamou: os enderecos de codigo que estao na pilha
    let (mut p, mut n) = (c.Rsp as *const usize, 0);
    for _ in 0..600 { let mut v = 0usize; let mut l = 0; if ReadProcessMemory(GetCurrentProcess(), p as *const _, &mut v as *mut _ as *mut _, 8, Some(&mut l)).is_err() { break; } p = p.add(1); if v > 0x10000 { if let Some(o) = onde(v) { s += &format!("\n    {o}"); n += 1; if n > 26 { break; } } } }
    crate::casca::log(&s);
    1 // encerra; a vigia abre de novo
}
pub fn ligar() { unsafe { let mut n = 60_000u32; let _ = SetThreadStackGuarantee(&mut n); SetUnhandledExceptionFilter(Some(caiu)); } }
/// Para processos auxiliares: se cair, some sem janela de erro; quem abriu e que anota.
pub fn calado() { unsafe extern "system" fn f(_: *const EXCEPTION_POINTERS) -> i32 { 1 } unsafe { SetUnhandledExceptionFilter(Some(f)); } }
/// Memoria e objetos que este programa segura, para achar vazamento.
pub fn peso() -> String {
    use windows::Win32::System::ProcessStatus::*;
    unsafe {
        let mut c = PROCESS_MEMORY_COUNTERS_EX::default();
        let _ = GetProcessMemoryInfo(GetCurrentProcess(), &mut c as *mut _ as *mut _, size_of_val(&c) as u32);
        let mut h = 0u32; let _ = GetProcessHandleCount(GetCurrentProcess(), &mut h);
        format!("{} MB, {} MB reservados, {h} alcas, {} gdi, {} janelas", c.WorkingSetSize >> 20, c.PrivateUsage >> 20, windows::Win32::System::Threading::GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS), windows::Win32::System::Threading::GetGuiResources(GetCurrentProcess(), GR_USEROBJECTS))
    }
}
/// O codigo com que um processo terminou.
pub fn codigo(p: HANDLE) -> u32 { let mut c = 0; unsafe { let _ = GetExitCodeProcess(p, &mut c); } c }
