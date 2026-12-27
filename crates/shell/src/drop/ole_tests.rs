//! Drive the real OLE callbacks with in-memory data. No cursor movement or clipboard changes.
use super::*;
use smooth_core::rect;
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::System::Memory::*;

struct Ole;
impl Drop for Ole {
    fn drop(&mut self) {
        unsafe { OleUninitialize() }
    }
}

fn payload(cf: CLIPBOARD_FORMAT, value: &str) -> Result<IDataObject> {
    unsafe {
        let data: IDataObject = SHCreateDataObject(None, None, None)?;
        let words: Vec<_> = value.encode_utf16().chain([0, 0]).collect();
        let offset = if cf == CF_HDROP { size_of::<DROPFILES>() } else { 0 };
        let mem = GlobalAlloc(GMEM_MOVEABLE, offset + words.len() * 2)?;
        let p = GlobalLock(mem).cast::<u8>();
        assert!(!p.is_null());
        if offset > 0 {
            p.cast::<DROPFILES>().write_unaligned(DROPFILES { pFiles: offset as u32, fWide: true.into(), ..Default::default() });
        }
        std::ptr::copy_nonoverlapping(words.as_ptr(), p.add(offset).cast::<u16>(), words.len());
        let _ = GlobalUnlock(mem);
        let mut medium = STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: mem }, ..Default::default() };
        if let Err(e) = data.SetData(&format(cf), &medium, true) {
            ReleaseStgMedium(&mut medium);
            return Err(e);
        }
        Ok(data)
    }
}

#[test]
fn ole_pins_only_on_release_in_the_gap_and_never_moves_the_source() -> Result<()> {
    unsafe {
        OleInitialize(None)?;
        let _ole = Ole;
        let areas = Areas { origin: (-1920, 45), apps: Some(rect(100.0, 100.0, 136.0, 40.0)), scale: 1.0, visible: 1, expanded: Some(0), ..Default::default() };
        let target: IDropTarget = Target { win: 0, kind: Cell::new(None), areas: Rc::new(Cell::new(areas)), helper: None }.into();
        let url = CLIPBOARD_FORMAT(RegisterClipboardFormatW(CFSTR_INETURLW) as u16);
        let link = payload(url, "https://Example.invalid/KeepCase")?;
        let gap = POINTL { x: areas.origin.0 + 168, y: areas.origin.1 + 120 };
        let icon = POINTL { x: areas.origin.0 + 210, y: areas.origin.1 + 120 };
        let keys = MODIFIERKEYS_FLAGS(0);
        let events = || std::iter::from_fn(crate::win::next).collect::<Vec<_>>();
        let all = DROPEFFECT_LINK | DROPEFFECT_COPY | DROPEFFECT_MOVE;
        let mut effect = all;
        target.DragEnter(&link, keys, icon, &mut effect)?;
        effect = all;
        target.DragOver(keys, gap, &mut effect)?;
        assert_eq!(effect, DROPEFFECT_LINK);
        target.DragLeave()?;
        let canceled = events();
        assert_eq!(canceled.first(), Some(&Ev::Drag(0, Some(((icon.x, icon.y), Kind::Text)))));
        assert_eq!(canceled.last(), Some(&Ev::Drag(0, None)));
        assert!(canceled.iter().all(|e| matches!(e, Ev::Drag(..))));

        let text = payload(CF_UNICODETEXT, "https://Example.invalid/KeepCase")?;
        let exe = std::env::current_exe().unwrap().to_str().unwrap().to_owned();
        let file = payload(CF_HDROP, &exe)?;
        let normalized = "https://example.invalid/KeepCase";
        for (data, allowed, expected, pin) in [(&link, all, DROPEFFECT_LINK, normalized), (&text, DROPEFFECT_COPY, DROPEFFECT_COPY, normalized), (&file, all, DROPEFFECT_LINK, exe.as_str())] {
            effect = allowed;
            target.DragEnter(data, keys, gap, &mut effect)?;
            assert_eq!(effect, expected);
            assert!(events().iter().all(|e| matches!(e, Ev::Drag(..))));
            effect = allowed;
            target.Drop(data, keys, gap, &mut effect)?;
            assert_eq!(effect, expected, "pin {pin}");
            let drops: Vec<_> = events().into_iter().filter(|e| !matches!(e, Ev::Drag(..))).collect();
            assert_eq!(drops, [Ev::Pin(0, 0, vec![(pin.into(), None)])]);
        }
        let bad_link = payload(url, "file:///C:/not-a-web-pin.exe")?;
        let document = payload(CF_HDROP, r"C:\Test\Untitled.txt")?;
        for (data, at, allowed) in [(&file, icon, all), (&file, gap, DROPEFFECT_MOVE), (&bad_link, gap, all), (&document, gap, all)] {
            effect = all;
            target.DragEnter(data, keys, gap, &mut effect)?;
            effect = allowed;
            target.Drop(data, keys, at, &mut effect)?;
            assert_eq!(effect, DROPEFFECT_NONE);
            let rejected: Vec<_> = events().into_iter().filter(|e| !matches!(e, Ev::Drag(..))).collect();
            if at.x == gap.x && allowed == all {
                assert_eq!(rejected, [Ev::PinRejected(0)]);
            } else {
                assert!(rejected.is_empty());
            }
        }
        Ok(())
    }
}
