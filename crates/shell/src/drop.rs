//! Files and text dragged onto the bar from other programs.
use crate::views::bar::{APP_PAD, SLOT};
use crate::win::{push, Ev};
use smooth_core::Rect;
use smooth_platform::util::hwnd;
use smooth_platform::{apps, clipboard};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::atomic::Ordering::Relaxed;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::*;

mod links;
#[cfg(test)]
mod ole_tests;

/// File drags may switch windows without transferring the file to Smooth.
/// OLE asks synchronously. Keep the last layout in monitor pixels. The input
/// window only covers part of the monitor and can move during the drag.
#[derive(Clone, Copy, Default)]
pub struct Areas {
    pub origin: (i32, i32),
    pub apps: Option<Rect>,
    pub edge: Option<Rect>,
    pub previews: Option<Rect>,
    pub scale: f32,
    pub visible: usize,
    pub expanded: Option<usize>,
    pub covers: [Option<Rect>; 3],
}

impl Areas {
    fn point(self, pt: &POINTL) -> (i32, i32) {
        (pt.x - self.origin.0, pt.y - self.origin.1)
    }
    pub fn on_strip(self, (x, y): (i32, i32)) -> bool {
        let hit = |r: Rect| r.contains(x as f32, y as f32);
        (self.apps.is_some_and(hit) || self.edge.is_some_and(hit)) && !self.previews.is_some_and(hit) && !self.covers.into_iter().flatten().any(hit)
    }

    /// Start drags always pin. Even over another app, choose the nearest
    /// insertion point. Count the opened slot only once when crossing it.
    pub fn start_gap(self, at: (i32, i32)) -> Option<usize> {
        if !self.on_strip(at) || self.scale <= 0.0 {
            return None;
        }
        let x = (at.0 as f32 - self.apps?.x) / self.scale - APP_PAD - SLOT;
        let mut i = (x / SLOT).round().max(0.0) as usize;
        if self.expanded.is_some_and(|gap| i > gap) {
            i -= 1;
        }
        Some(i.min(self.visible))
    }

    /// Use the same geometry for the preview and OLE, including a release before the next frame.
    pub fn gap(self, at: (i32, i32)) -> Option<usize> {
        if !self.on_strip(at) || self.scale <= 0.0 {
            return None;
        }
        let mut x = (at.0 as f32 - self.apps?.x) / self.scale - APP_PAD - SLOT;
        // Leave the icon centre available to restore its window. Make the narrow
        // seams easy to acquire, then accept across the entire opened slot.
        const SEAM: f32 = 6.0;
        if let Some(i) = self.expanded {
            let left = i as f32 * SLOT;
            if (left - SEAM..=left + SLOT + SEAM).contains(&x) {
                return Some(i);
            }
            if x > left {
                x -= SLOT;
            }
        }
        let i = (x / SLOT).round().max(0.0) as usize;
        (i <= self.visible && (x - i as f32 * SLOT).abs() <= SEAM).then_some(i)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Files,
    Text,
    StashFiles,
}

impl Kind {
    fn effect(self, areas: Areas, at: (i32, i32), allowed: DROPEFFECT) -> DROPEFFECT {
        if self == Self::StashFiles {
            return DROPEFFECT_NONE;
        }
        if areas.gap(at).is_some() {
            if allowed.contains(DROPEFFECT_LINK) {
                return DROPEFFECT_LINK;
            }
        } else if areas.on_strip(at) || areas.previews.is_some_and(|r| r.contains(at.0 as f32, at.1 as f32)) {
            return DROPEFFECT_NONE;
        }
        if allowed.contains(DROPEFFECT_COPY) {
            DROPEFFECT_COPY
        } else {
            DROPEFFECT_NONE
        }
    }
}

#[implement(IDropTarget)]
struct Target {
    win: isize,
    kind: Cell<Option<Kind>>,
    areas: Rc<Cell<Areas>>,
    /// Draws the dragged picture under the pointer, as Explorer does.
    helper: Option<IDropTargetHelper>,
}

fn format(cf: CLIPBOARD_FORMAT) -> FORMATETC {
    FORMATETC { cfFormat: cf.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 }
}
fn files(d: &IDataObject) -> Vec<String> {
    unsafe {
        let Ok(mut m) = d.GetData(&format(CF_HDROP)) else { return vec![] };
        let v = if m.tymed == TYMED_HGLOBAL.0 as u32 { clipboard::dropped(HDROP(m.u.hGlobal.0)) } else { vec![] };
        ReleaseStgMedium(&mut m);
        v
    }
}
fn text(d: &IDataObject) -> Option<String> {
    unsafe {
        let mut m = d.GetData(&format(CF_UNICODETEXT)).ok()?;
        let s = if m.tymed == TYMED_HGLOBAL.0 as u32 { clipboard::text_in(m.u.hGlobal) } else { None };
        ReleaseStgMedium(&mut m);
        s
    }
}

impl Target {
    fn hover(&self, pt: &POINTL, allowed: DROPEFFECT) -> DROPEFFECT {
        let Some(kind) = self.kind.get() else { return DROPEFFECT_NONE };
        let areas = self.areas.get();
        push(Ev::Drag(self.win, Some(((pt.x, pt.y), kind))));
        kind.effect(areas, areas.point(pt), allowed)
    }
}
impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(&self, d: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, pt: &POINTL, out: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            let ours = crate::take::OURS.load(Relaxed);
            self.kind.set(d.as_ref().and_then(|d| {
                // Shell data objects return S_FALSE for missing formats.
                if d.QueryGetData(&format(CF_HDROP)) == S_OK {
                    Some(if ours { Kind::StashFiles } else { Kind::Files })
                } else if !ours && (d.QueryGetData(&format(CF_UNICODETEXT)) == S_OK || links::offered(d)) {
                    Some(Kind::Text)
                } else {
                    None
                }
            }));
            *out = self.hover(pt, *out);
            if let (Some(h), Some(d)) = (&self.helper, d.as_ref()) {
                let _ = h.DragEnter(hwnd(self.win), d, &POINT { x: pt.x, y: pt.y }, *out);
            }
        }
        Ok(())
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, pt: &POINTL, out: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            *out = self.hover(pt, *out);
            if let Some(h) = &self.helper {
                let _ = h.DragOver(&POINT { x: pt.x, y: pt.y }, *out);
            }
        }
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        if let Some(h) = &self.helper {
            unsafe {
                let _ = h.DragLeave();
            }
        }
        if self.kind.take().is_some() {
            push(Ev::Drag(self.win, None));
        }
        Ok(())
    }
    fn Drop(&self, d: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, pt: &POINTL, out: *mut DROPEFFECT) -> Result<()> {
        let kind = self.kind.take();
        let areas = self.areas.get();
        let at = areas.point(pt);
        let mut effect = kind.map_or(DROPEFFECT_NONE, |k| k.effect(areas, at, unsafe { *out }));
        // Only materialize data on an accepted drop. Launching is a separate,
        // explicit click, and the source never receives a MOVE result.
        let event = d.as_ref().filter(|_| effect != DROPEFFECT_NONE).and_then(|d| {
            let f = if kind == Some(Kind::Files) { files(d) } else { vec![] };
            if let Some(i) = areas.gap(at) {
                let targets: Vec<_> = if f.is_empty() { links::read(d).map(|url| (url, None)).into_iter().collect() } else { f.iter().filter_map(|p| apps::pin_file_with_icon(p)).collect() };
                return (!targets.is_empty()).then_some(Ev::Pin(self.win, i, targets));
            }
            let t = if f.is_empty() { text(d).or_else(|| links::read(d)) } else { None };
            (!f.is_empty() || t.is_some()).then_some(Ev::Drop(self.win, f, t))
        });
        let rejected = event.is_none() && effect != DROPEFFECT_NONE && areas.gap(at).is_some();
        if event.is_none() {
            effect = DROPEFFECT_NONE;
        }
        unsafe { *out = effect };
        if let (Some(d), Some(event)) = (d.as_ref(), event) {
            if let Some(h) = &self.helper {
                unsafe {
                    let _ = h.Drop(d, &POINT { x: pt.x, y: pt.y }, effect);
                }
            }
            push(event);
        } else {
            if let Some(h) = &self.helper {
                unsafe {
                    let _ = h.DragLeave();
                }
            }
            if rejected {
                push(Ev::PinRejected(self.win));
            } else if kind.is_some() {
                push(Ev::Drag(self.win, None));
            }
        }
        Ok(())
    }
}

/// Let things be dropped on a window.
pub fn accept(win: isize) -> Rc<Cell<Areas>> {
    let areas = Rc::new(Cell::new(Areas::default()));
    unsafe {
        let helper = CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER).ok();
        let t: IDropTarget = Target { win, kind: Cell::new(None), areas: areas.clone(), helper }.into();
        let _ = RegisterDragDrop(hwnd(win), &t);
    }
    areas
}
pub fn refuse(win: isize) {
    unsafe {
        let _ = RevokeDragDrop(hwnd(win));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::rect;

    #[test]
    fn app_icons_and_previews_never_capture_drops() {
        let areas = Areas {
            apps: Some(rect(200.0, 740.0, 500.0, 40.0)),
            edge: Some(rect(200.0, 760.0, 500.0, 40.0)),
            previews: Some(rect(350.0, 500.0, 240.0, 180.0)),
            scale: 1.0,
            visible: 10,
            ..Default::default()
        };
        for at in [(226, 750), (268, 799), (400, 570)] {
            assert_eq!(Kind::Files.effect(areas, at, DROPEFFECT_COPY), DROPEFFECT_NONE);
            assert_eq!(Kind::Text.effect(areas, at, DROPEFFECT_COPY), DROPEFFECT_NONE);
        }
        let pill = (140, 760);
        assert_eq!(Kind::Files.effect(areas, pill, DROPEFFECT_COPY), DROPEFFECT_COPY);
        assert_eq!(Kind::StashFiles.effect(areas, pill, DROPEFFECT_COPY), DROPEFFECT_NONE);
    }

    #[test]
    fn start_drags_use_the_whole_row_and_keep_the_gap_stable() {
        for k in [1.0, 1.14, 1.5, 2.0] {
            let row = |expanded: Option<usize>| {
                let w = (2.0 * APP_PAD + SLOT * if expanded.is_some() { 5.0 } else { 4.0 }) * k;
                let x = 800.0 - w / 2.0;
                Areas { apps: Some(rect(x, 8.0, w, 40.0 * k)), edge: Some(rect(x, 0.0, w, 30.0 * k)), visible: 3, scale: k, expanded, ..Default::default() }
            };
            let closed = row(None);
            for i in 0..=3 {
                let seam = closed.apps.unwrap().x + (APP_PAD + SLOT * (1 + i) as f32) * k;
                let wide = row(Some(i));
                for dx in [-17.0, 0.0, 17.0] {
                    let x = (seam + dx * k).round() as i32;
                    // The final seam has just the end padding beyond it until it opens.
                    let inside = i < 3 || dx <= APP_PAD;
                    assert_eq!(closed.start_gap((x, 25)), inside.then_some(i));
                    assert_eq!(wide.start_gap((x, 0)), Some(i));
                    if dx != 0.0 {
                        assert_eq!(closed.gap((x, 25)), None);
                    }
                }
                for j in 0..=3 {
                    let distance = j as f32 - i as f32;
                    let x = (seam + distance * SLOT * k + distance.clamp(-1.0, 1.0) * 2.0).round() as i32;
                    assert_eq!(wide.start_gap((x, 25)), Some(j));
                }
            }
        }
    }

    #[test]
    fn start_drags_accept_empty_rows_but_never_covers_or_other_pills() {
        let mut row = Areas { apps: Some(rect(150.0, 500.0, 52.0, 40.0)), scale: 1.0, ..Default::default() };
        assert_eq!(row.start_gap((175, 520)), Some(0));
        assert_eq!(row.start_gap((149, 520)), None);
        assert_eq!(row.start_gap((175, 499)), None);
        row.covers[0] = row.apps;
        assert_eq!(row.start_gap((175, 520)), None);
        assert_eq!(Areas::default().start_gap((175, 520)), None);
    }

    #[test]
    fn pin_gaps_follow_the_row_when_it_grows_and_respect_scale_and_popups() {
        for k in [1.0, 1.25, 1.5, 2.0] {
            let make = |expanded: Option<usize>| {
                let w = (178.0 + if expanded.is_some() { SLOT } else { 0.0 }) * k;
                let x = 800.0 - w / 2.0;
                Areas { apps: Some(rect(x, 8.0, w, 40.0 * k)), edge: Some(rect(x, 0.0, w, 30.0 * k)), visible: 3, scale: k, expanded, ..Default::default() }
            };
            let row = make(None);
            for i in 0..=3 {
                let x = (row.apps.unwrap().x + (47.0 + SLOT * i as f32) * k).round() as i32;
                let mut wide = make(Some(i));
                for y in [0, 26] {
                    assert_eq!(row.gap((x, y)), Some(i));
                    assert_eq!(wide.gap((x, y)), Some(i));
                    assert_eq!(wide.gap((x - (SLOT * k) as i32, y)), None);
                    assert_eq!(Kind::StashFiles.effect(row, (x, y), DROPEFFECT_LINK), DROPEFFECT_NONE);
                }
                wide.covers[0] = wide.apps;
                assert_eq!(wide.gap((x, 26)), None);
            }
        }
    }
}
