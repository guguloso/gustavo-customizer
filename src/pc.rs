//! Descobre o que este PC e: disso saem as recomendacoes.
use crate::reg::{subs, sz, Raiz::*};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Power::*;
use windows::Win32::System::SystemInformation::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Marca { Nvidia, Amd, Intel, Outra }

#[derive(Clone, Debug)]
pub struct Pc {
    pub cpu: String, pub nucleos: u32, pub threads: u32, pub hibrida: bool,
    pub gpu: String, pub marca: Marca, pub vram: u64, pub driver: String,
    pub ram: u64, pub ram_mhz: u32, pub ram_max: u32, pub pentes: u32,
    pub ssd: Option<bool>, pub disco: String, pub livre: u64, pub total: u64,
    pub larg: u32, pub alt: u32, pub hz: u32, pub hz_max: u32,
    pub notebook: bool, pub windows: String, pub build: u32, pub placa: String,
}

const VER: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";

pub fn monitor() -> (u32, u32, u32, u32) {
    unsafe {
        let mut m = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
        if !EnumDisplaySettingsW(None, ENUM_CURRENT_SETTINGS, &mut m).as_bool() { return (0, 0, 0, 0); }
        let (l, a, h) = (m.dmPelsWidth, m.dmPelsHeight, m.dmDisplayFrequency);
        let mut max = h;
        for i in 0.. {
            let mut n = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
            if !EnumDisplaySettingsW(None, ENUM_DISPLAY_SETTINGS_MODE(i), &mut n).as_bool() { break; }
            if n.dmPelsWidth == l && n.dmPelsHeight == a && n.dmBitsPerPel == m.dmBitsPerPel { max = max.max(n.dmDisplayFrequency); }
        }
        (l, a, h, max)
    }
}

/// Troca a taxa do monitor principal. Testa antes: o Windows recusa se o monitor nao aceitar.
pub fn por_hz(hz: u32) -> Result<(), String> {
    unsafe {
        let mut m = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
        let _ = EnumDisplaySettingsW(None, ENUM_CURRENT_SETTINGS, &mut m);
        m.dmDisplayFrequency = hz;
        m.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY;
        if ChangeDisplaySettingsExW(None, Some(&m), None, CDS_TEST, None) != DISP_CHANGE_SUCCESSFUL { return Err("o monitor não aceitou".into()); }
        if ChangeDisplaySettingsExW(None, Some(&m), None, CDS_UPDATEREGISTRY, None) != DISP_CHANGE_SUCCESSFUL { return Err("o Windows recusou".into()); }
    }
    Ok(())
}

fn nucleos() -> (u32, u32, bool) {
    unsafe {
        let mut n = 0u32;
        let _ = GetLogicalProcessorInformationEx(RelationProcessorCore, None, &mut n);
        let mut b = vec![0u8; n as usize + 8];
        if GetLogicalProcessorInformationEx(RelationProcessorCore, Some(b.as_mut_ptr() as *mut _), &mut n).is_err() { return (0, 0, false); }
        let (mut o, mut c, mut t, mut classes) = (0usize, 0, 0, vec![]);
        while o + 8 <= n as usize {
            let e = &*(b.as_ptr().add(o) as *const SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX);
            if e.Size == 0 { break; }
            let p = &e.Anonymous.Processor;
            c += 1;
            t += (0..p.GroupCount as usize).map(|i| (*p.GroupMask.as_ptr().add(i)).Mask.count_ones()).sum::<u32>();
            if !classes.contains(&p.EfficiencyClass) { classes.push(p.EfficiencyClass); }
            o += e.Size as usize;
        }
        (c, t, classes.len() > 1)
    }
}

/// Velocidade atual e nominal da RAM e quantos pentes, direto da tabela SMBIOS.
fn memoria() -> (u32, u32, u32) {
    let b = unsafe {
        let n = GetSystemFirmwareTable(RSMB, 0, None);
        if n < 9 { return (0, 0, 0); }
        let mut b = vec![0u8; n as usize];
        GetSystemFirmwareTable(RSMB, 0, Some(&mut b));
        b
    };
    let (mut i, mut atual, mut max, mut q) = (8usize, 0, 0, 0);
    let u = |o: usize| b.get(o).copied().unwrap_or(0) as u32 | (b.get(o + 1).copied().unwrap_or(0) as u32) << 8;
    while i + 4 < b.len() {
        let (t, l) = (b[i], b[i + 1] as usize);
        if l < 4 || t == 127 { break; }
        if t == 17 && l > 0x16 && u(i + 0x0C) != 0 {
            q += 1;
            max = max.max(u(i + 0x15));
            atual = atual.max(if l > 0x21 && u(i + 0x20) != 0 { u(i + 0x20) } else { u(i + 0x15) });
        }
        i += l;
        while i + 1 < b.len() && !(b[i] == 0 && b[i + 1] == 0) { i += 1; }
        i += 2;
    }
    (atual, max, q)
}

fn gpu() -> (String, Marca, u64, String) {
    let base = r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
    let mut melhor = (String::new(), Marca::Outra, 0u64, String::new());
    for s in subs(M, base) {
        let p = format!(r"{base}\{s}");
        let Some(nome) = sz(M, &p, "DriverDesc") else { continue };
        let v = match crate::reg::ler(M, &p, "HardwareInformation.qwMemorySize") {
            Some(crate::reg::Val::Bin(b)) if b.len() >= 8 => u64::from_le_bytes(b[..8].try_into().unwrap()),
            _ => 0,
        };
        let n = nome.to_lowercase();
        if n.contains("parsec") || n.contains("virtual") || n.contains("basic") || n.contains("idd") { continue; }
        let m = if n.contains("nvidia") || n.contains("geforce") { Marca::Nvidia } else if n.contains("amd") || n.contains("radeon") { Marca::Amd } else if n.contains("intel") { Marca::Intel } else { Marca::Outra };
        if melhor.0.is_empty() || v > melhor.2 { melhor = (nome, m, v, sz(M, &p, "DriverVersion").unwrap_or_default()); }
    }
    melhor
}

fn disco() -> (Option<bool>, String) {
    use windows::Win32::{Foundation::*, Storage::FileSystem::*, System::{Ioctl::*, IO::DeviceIoControl}};
    unsafe {
        let Ok(h) = CreateFileW(&crate::reg::w(r"\\.\C:"), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None) else { return (None, String::new()) };
        let q = STORAGE_PROPERTY_QUERY { PropertyId: StorageDeviceSeekPenaltyProperty, QueryType: PropertyStandardQuery, ..Default::default() };
        let (mut d, mut n) = (DEVICE_SEEK_PENALTY_DESCRIPTOR::default(), 0u32);
        let ok = DeviceIoControl(h, IOCTL_STORAGE_QUERY_PROPERTY, Some(&q as *const _ as *const _), size_of_val(&q) as u32, Some(&mut d as *mut _ as *mut _), size_of_val(&d) as u32, Some(&mut n), None).is_ok();
        let q = STORAGE_PROPERTY_QUERY { PropertyId: StorageDeviceProperty, QueryType: PropertyStandardQuery, ..Default::default() };
        let mut b = [0u8; 1024];
        let mut nome = String::new();
        if DeviceIoControl(h, IOCTL_STORAGE_QUERY_PROPERTY, Some(&q as *const _ as *const _), size_of_val(&q) as u32, Some(b.as_mut_ptr() as *mut _), 1024, Some(&mut n), None).is_ok() {
            let o = u32::from_le_bytes([b[16], b[17], b[18], b[19]]) as usize; // ProductIdOffset
            if o > 0 && o < 1000 { nome = b[o..].iter().take_while(|c| **c != 0).map(|c| *c as char).collect::<String>().trim().to_string(); }
        }
        let _ = CloseHandle(h);
        (ok.then_some(!d.IncursSeekPenalty), nome)
    }
}

impl Pc {
    pub fn ler() -> Pc {
        let (nucleos, threads, hibrida) = nucleos();
        let (ram_mhz, ram_max, pentes) = memoria();
        let (gpu, marca, vram, driver) = gpu();
        let (ssd, disco) = disco();
        let (larg, alt, hz, hz_max) = monitor();
        let (mut m, mut b) = (MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() }, SYSTEM_POWER_STATUS::default());
        let (mut livre, mut total) = (0, 0);
        unsafe {
            let _ = GlobalMemoryStatusEx(&mut m);
            let _ = GetSystemPowerStatus(&mut b);
            let _ = windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(&crate::reg::w(r"C:\"), None, Some(&mut total), Some(&mut livre));
        }
        let build = sz(M, VER, "CurrentBuildNumber").and_then(|s| s.parse().ok()).unwrap_or(0);
        let mut windows = sz(M, VER, "ProductName").unwrap_or_else(|| "Windows".into());
        if build >= 22000 { windows = windows.replace("Windows 10", "Windows 11"); }
        if let Some(v) = sz(M, VER, "DisplayVersion") { windows += &format!(" {v}"); }
        let bios = r"HARDWARE\DESCRIPTION\System\BIOS";
        Pc {
            cpu: limpa(&sz(M, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString").unwrap_or_default()),
            nucleos, threads, hibrida, gpu: limpa(&gpu), marca, vram, driver, ram: m.ullTotalPhys, ram_mhz, ram_max, pentes,
            ssd, disco, livre, total, larg, alt, hz, hz_max, notebook: b.BatteryFlag & 128 == 0 && b.BatteryFlag != 255, windows, build,
            placa: sz(M, bios, "BaseBoardProduct").unwrap_or_default(),
        }
    }
    pub fn ram_gb(&self) -> u32 { ((self.ram as f64) / 1073741824.0).ceil() as u32 }

    /// A placa tem agendamento por hardware? GTX 10 em diante e RX 5600 em diante.
    pub fn tem_hags(&self) -> bool {
        let n = self.gpu.to_uppercase();
        let num = |depois: &str| n.split(depois).nth(1).map(|s| s.trim().chars().take_while(|c| c.is_ascii_digit()).collect::<String>()).and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
        self.build >= 19041 && match self.marca {
            Marca::Nvidia => n.contains("RTX") || num("GTX") >= 1000,
            Marca::Amd => { let x = num("RX"); (5600..10000).contains(&x) }
            _ => false,
        }
    }
}

fn limpa(s: &str) -> String {
    let mut s = s.to_string();
    for t in ["(R)", "(TM)", "(tm)", " CPU", " Processor", "NVIDIA ", " Six-Core", " Eight-Core", " Quad-Core", " 12-Core", " 16-Core"] { s = s.replace(t, ""); }
    s.split(" @").next().unwrap_or("").split(" with Radeon").next().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ")
}

