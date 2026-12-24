//! Memoria: quem usa e limpeza, como Mem Reduct e MemClean.
use std::collections::HashMap;
use windows::Win32::Foundation::*;
use windows::Win32::Security::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::*;

#[link(name = "ntdll")]
extern "system" { fn NtSetSystemInformation(c: u32, b: *const u32, n: u32) -> i32; }

#[derive(Default, Clone)]
pub struct Mem { pub total: u64, pub livre: u64, pub cache: u64 }

pub fn ler() -> Mem {
    unsafe {
        let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        let _ = GlobalMemoryStatusEx(&mut m);
        let mut p = PERFORMANCE_INFORMATION::default();
        let _ = GetPerformanceInfo(&mut p, size_of::<PERFORMANCE_INFORMATION>() as u32);
        Mem { total: m.ullTotalPhys, livre: m.ullAvailPhys, cache: (p.SystemCache * p.PageSize) as u64 }
    }
}

/// Programas que mais usam memoria, somando os processos de mesmo nome.
pub fn maiores(q: usize) -> Vec<(String, u64, u32)> {
    let mut m: HashMap<String, (u64, u32)> = HashMap::new();
    for (pid, nome) in processos() {
        let n = tamanho(pid);
        if n > 0 { let e = m.entry(nome).or_default(); e.0 += n; e.1 += 1; }
    }
    let mut v: Vec<_> = m.into_iter().map(|(n, (b, c))| (n, b, c)).collect();
    v.sort_by(|a, b| b.1.cmp(&a.1));
    v.truncate(q);
    v
}

pub fn processos() -> Vec<(u32, String)> {
    let mut out = vec![];
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(s, &mut e).is_ok();
        while ok {
            let n = String::from_utf16_lossy(&e.szExeFile[..e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0)]);
            out.push((e.th32ProcessID, n.trim_end_matches(".exe").to_string()));
            ok = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
    }
    out
}

fn tamanho(pid: u32) -> u64 {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return 0 };
        let mut c = PROCESS_MEMORY_COUNTERS_EX::default();
        let ok = GetProcessMemoryInfo(h, &mut c as *mut _ as *mut _, size_of_val(&c) as u32).is_ok();
        let _ = CloseHandle(h);
        if ok { c.WorkingSetSize as u64 } else { 0 }
    }
}

fn privilegio(n: &str) -> bool {
    unsafe {
        let mut t = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut t).is_err() { return false; }
        let mut p = TOKEN_PRIVILEGES { PrivilegeCount: 1, ..Default::default() };
        p.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
        let ok = LookupPrivilegeValueW(None, &crate::reg::w(n), &mut p.Privileges[0].Luid).is_ok() && AdjustTokenPrivileges(t, false, Some(&p), 0, None, None).is_ok() && GetLastError() == ERROR_SUCCESS;
        let _ = CloseHandle(t);
        ok
    }
}

/// Programas do Windows e os que travam tudo se perderem a memoria de repente.
const FICA: &[&str] = &["system", "registry", "memory compression", "smss", "csrss", "wininit", "winlogon", "services", "lsass", "svchost", "dwm", "explorer", "audiodg", "fontdrvhost", "sihost", "ctfmon", "taskhostw", "runtimebroker", "startmenuexperiencehost", "shellexperiencehost", "searchhost", "searchapp", "textinputhost", "msmpeng", "conhost", "gustavocustomizer", "raycast", "spotify", "obs64", "audiorelay", "voicemeeter", "nvcontainer", "amdrssrcext", "radeonsoftware"];
fn tempo(h: HANDLE) -> u64 { let (mut a, mut b, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default()); let v = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64; if unsafe { GetProcessTimes(h, &mut a, &mut b, &mut k, &mut u) }.is_ok() { v(k) + v(u) } else { 0 } }
/// Limpeza leve: encolhe so programa grande que esta parado no fundo, um de cada vez, e joga fora as copias menos usadas do disco.
/// Encolher tudo e esvaziar a reserva inteira, como antes, obriga o Windows a reler cada programa do disco: o PC trava e volta lento.
pub fn limpar() -> Result<u64, String> {
    let antes = ler().livre;
    privilegio("SeDebugPrivilege");
    let ps = processos();
    let nome = |p: u32| ps.iter().find(|x| x.0 == p).map(|x| x.1.to_lowercase()).unwrap_or_default();
    // o que esta na frente ou com janela aberta na tela nao se mexe
    let mut usa: std::collections::HashSet<String> = [crate::win::pid(crate::win::frente())].iter().map(|p| nome(*p)).collect();
    for h in crate::win::todas() { if crate::win::comum(h) && !crate::win::minimizada(h) && !crate::win::sumida(h) { usa.insert(nome(crate::win::pid(h))); } }
    let mut l = vec![];
    for (pid, n) in &ps {
        let n = n.to_lowercase();
        if *pid <= 4 || usa.contains(&n) || FICA.contains(&n.as_str()) || crate::sons::e_discord(&n) || tamanho(*pid) < 60 << 20 { continue; }
        if let Ok(h) = unsafe { OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_SET_QUOTA, false, *pid) } { l.push((h, tempo(h))); }
    }
    std::thread::sleep(std::time::Duration::from_millis(700));
    for (h, t) in l {
        if tempo(h).saturating_sub(t) < 100_000 { let _ = unsafe { EmptyWorkingSet(h) }; std::thread::sleep(std::time::Duration::from_millis(40)); } // menos de 10 ms de uso em 0,7 s: parado
        unsafe { let _ = CloseHandle(h); }
    }
    if privilegio("SeProfileSingleProcessPrivilege") { unsafe { NtSetSystemInformation(80, &5u32, 4); } } // so a reserva de prioridade mais baixa
    std::thread::sleep(std::time::Duration::from_millis(350));
    Ok(ler().livre.saturating_sub(antes))
}

pub fn admin() -> bool {
    unsafe {
        let mut t = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t).is_err() { return false; }
        let (mut e, mut n) = (TOKEN_ELEVATION::default(), 0);
        let ok = GetTokenInformation(t, TokenElevation, Some(&mut e as *mut _ as *mut _), size_of_val(&e) as u32, &mut n).is_ok();
        let _ = CloseHandle(t);
        ok && e.TokenIsElevated != 0
    }
}
