//! Arquivo arrastado por cima do dock: parar num programa traz a janela dele, soltar no icone abre com ele, soltar na lixeira joga fora.
use crate::casca::{empurra, Ent};
use std::cell::Cell;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use windows::core::{implement, Ref, Result};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::{IDataObject, CoCreateInstance, CLSCTX_INPROC_SERVER, DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL};
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::{HiDpi::GetDpiForWindow, Shell::{CLSID_DragDropHelper, DragQueryFileW, IDropTargetHelper, HDROP}, WindowsAndMessaging::GetWindowRect};

/// O que o dock faria se soltasse agora. 0: nada, 1: abrir com o programa, 2: lixeira.
pub static ACEITA: AtomicU8 = AtomicU8::new(0);
#[implement(IDropTarget)]
struct Alvo { h: HWND, ajuda: Option<IDropTargetHelper>, tem: Cell<bool> }
fn formato() -> FORMATETC { FORMATETC { cfFormat: CF_HDROP.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 } }
fn arquivos(d: &IDataObject) -> Vec<String> {
    unsafe {
        let Ok(mut m) = d.GetData(&formato()) else { return vec![] };
        let h = HDROP(m.u.hGlobal.0);
        let l = (0..DragQueryFileW(h, u32::MAX, None).min(200)).map(|k| { let mut b = vec![0u16; DragQueryFileW(h, k, None) as usize + 1]; let n = DragQueryFileW(h, k, Some(&mut b)) as usize; String::from_utf16_lossy(&b[..n]) }).filter(|s| !s.is_empty()).collect();
        ReleaseStgMedium(&mut m);
        l
    }
}
impl Alvo {
    fn lugar(&self, p: &POINTL) -> (f32, f32) { unsafe { let mut r = RECT::default(); let _ = GetWindowRect(self.h, &mut r); let e = GetDpiForWindow(self.h).max(96) as f32 / 96.0; ((p.x - r.left) as f32 / e, (p.y - r.top) as f32 / e) } }
    fn efeito(&self, pode: DROPEFFECT) -> DROPEFFECT {
        let serve = |l: [DROPEFFECT; 3]| l.into_iter().find(|x| x.0 & pode.0 != 0).unwrap_or(DROPEFFECT_NONE);
        if !self.tem.get() { return DROPEFFECT_NONE; }
        match ACEITA.load(Relaxed) { 1 => serve([DROPEFFECT_LINK, DROPEFFECT_COPY, DROPEFFECT_MOVE]), 2 => serve([DROPEFFECT_MOVE, DROPEFFECT_LINK, DROPEFFECT_COPY]), _ => DROPEFFECT_NONE }
    }
}
impl IDropTarget_Impl for Alvo_Impl {
    fn DragEnter(&self, d: Ref<'_, IDataObject>, _: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        ACEITA.store(0, Relaxed);
        self.tem.set(d.as_ref().is_some_and(|d| unsafe { d.QueryGetData(&formato()) }.is_ok()));
        empurra(self.h, Ent::Arrasta, self.lugar(p)); // texto e imagem tambem: so para trazer a janela
        unsafe { *e = self.efeito(*e); if let (Some(a), Some(d)) = (&self.ajuda, d.as_ref()) { let _ = a.DragEnter(self.h, d, &POINT { x: p.x, y: p.y }, *e); } }
        Ok(())
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        empurra(self.h, Ent::Arrasta, self.lugar(p));
        unsafe { *e = self.efeito(*e); if let Some(a) = &self.ajuda { let _ = a.DragOver(&POINT { x: p.x, y: p.y }, *e); } }
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> { empurra(self.h, Ent::Sai, (-1.0, -1.0)); if let Some(a) = &self.ajuda { unsafe { let _ = a.DragLeave(); } } Ok(()) }
    fn Drop(&self, d: Ref<'_, IDataObject>, _: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            let f = self.efeito(*e);
            if let (Some(a), Some(d)) = (&self.ajuda, d.as_ref()) { let _ = a.Drop(d, &POINT { x: p.x, y: p.y }, f); }
            let l = if f == DROPEFFECT_NONE { vec![] } else { d.as_ref().map(arquivos).unwrap_or_default() };
            empurra(self.h, Ent::Solta(l), self.lugar(p));
            // "mover" faria a origem apagar o arquivo: quem cuida dele daqui em diante e o dock
            *e = if f == DROPEFFECT_MOVE { DROPEFFECT_NONE } else { f };
        }
        Ok(())
    }
}
pub fn ligar(h: HWND) {
    unsafe {
        let _ = OleInitialize(None);
        let a: IDropTarget = Alvo { h, ajuda: CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER).ok(), tem: Cell::new(false) }.into();
        if let Err(e) = RegisterDragDrop(h, &a) { crate::casca::log(&format!("arrastar para o dock: {} ({:#x})", e.message(), e.code().0)); }
    }
}
