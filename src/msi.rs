//! Interrupcoes por mensagem (MSI), como o MSI Utility. So aparece placa que esta ligada e cujo driver declara o recurso.
use crate::ajustes::mudar;
use crate::reg::{dw, existe, subs, sz, Raiz::*, Val};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;

#[derive(Clone, Debug)]
pub struct Disp { pub nome: String, pub tipo: &'static str, pub chave: String, pub ligado: bool, pub seguro: bool }

pub fn listar() -> Vec<Disp> {
    let base = r"SYSTEM\CurrentControlSet\Enum\PCI";
    let mut out: Vec<Disp> = vec![];
    for a in subs(M, base) {
        for b in subs(M, &format!(r"{base}\{a}")) {
            let p = format!(r"{base}\{a}\{b}");
            let mut n = 0u32;
            let id = crate::reg::w(&format!(r"PCI\{a}\{b}"));
            if unsafe { CM_Locate_DevNodeW(&mut n, &id, CM_LOCATE_DEVNODE_NORMAL) } != CR_SUCCESS { continue; } // nao esta conectada agora
            let ch = format!(r"{p}\Device Parameters\Interrupt Management\MessageSignaledInterruptProperties");
            if !existe(M, &ch) { continue; }
            let classe = sz(M, &p, "ClassGUID").unwrap_or_default().to_lowercase();
            let (tipo, seguro) = match classe.get(1..9).unwrap_or("") {
                "4d36e968" => ("Placa de vídeo", true), "4d36e972" => ("Rede", true), "4d36e96c" => ("Som", true),
                "36fc9e60" => ("USB", true), "4d36e97b" | "4d36e96a" => ("Armazenamento", false), _ => continue,
            };
            let nome = sz(M, &p, "FriendlyName").or(sz(M, &p, "DeviceDesc")).unwrap_or_default();
            out.push(Disp { nome: nome.rsplit(';').next().unwrap_or("").to_string(), tipo, ligado: dw(M, &ch, "MSISupported") == Some(1), chave: ch, seguro });
        }
    }
    let ord = |t: &str| ["Placa de vídeo", "Rede", "Som", "USB", "Armazenamento"].iter().position(|x| *x == t).unwrap_or(9);
    out.sort_by_key(|d| ord(d.tipo));
    out
}

pub fn por(d: &Disp, on: bool) -> Result<(), String> {
    if !d.seguro { return Err("mexer no armazenamento pode impedir o Windows de iniciar".into()); }
    mudar(M, &d.chave, "MSISupported", Some(Val::Dw(on as u32)))
}
