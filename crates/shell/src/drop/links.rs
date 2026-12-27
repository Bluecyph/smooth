//! Browser links, including virtual Internet shortcuts. Do not render a drag's contents until Drop.
use super::format;
use smooth_platform::apps::{shortcut_url, web_url};
use std::mem::{offset_of, size_of};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HGLOBAL, S_OK};
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::{ReleaseStgMedium, CF_UNICODETEXT, CLIPBOARD_FORMAT};
use windows::Win32::UI::Shell::*;

const LIMIT: usize = 64 * 1024;

#[derive(Clone, Copy)]
enum Flavor {
    Wide,
    Narrow,
    Mozilla,
    UriList,
    Descriptor { wide: bool },
}

fn registered(name: PCWSTR) -> Option<FORMATETC> {
    let id = unsafe { RegisterClipboardFormatW(name) };
    (id != 0).then(|| format(CLIPBOARD_FORMAT(id as u16)))
}

fn explicit(d: &IDataObject) -> Option<(Flavor, FORMATETC)> {
    [
        (CFSTR_INETURLW, Flavor::Wide),
        (CFSTR_INETURLA, Flavor::Narrow),
        (w!("text/x-moz-url"), Flavor::Mozilla),
        (w!("text/uri-list"), Flavor::UriList),
        (CFSTR_FILEDESCRIPTORW, Flavor::Descriptor { wide: true }),
        (CFSTR_FILEDESCRIPTORA, Flavor::Descriptor { wide: false }),
    ]
    .into_iter()
    .find_map(|(name, flavor)| {
        let fmt = registered(name)?;
        (unsafe { d.QueryGetData(&fmt) } == S_OK).then_some((flavor, fmt))
    })
}

pub(super) fn offered(d: &IDataObject) -> bool {
    explicit(d).is_some()
}

pub(super) fn read(d: &IDataObject) -> Option<String> {
    // Plain text can be the link's display label. Prefer the actual destination, even if invalid.
    let (flavor, fmt) = explicit(d).unwrap_or_else(|| (Flavor::Wide, format(CF_UNICODETEXT)));
    let bytes = data(d, &fmt)?;
    if let Flavor::Descriptor { wide } = flavor {
        let length = shortcut_descriptor(&bytes, wide)?;
        let mut contents = registered(CFSTR_FILECONTENTS)?;
        contents.lindex = 0;
        contents.tymed |= TYMED_ISTREAM.0 as u32;
        let bytes = data(d, &contents)?;
        return shortcut_url(bytes.get(..length.unwrap_or(bytes.len()))?);
    }
    address(flavor, &bytes)
}

fn wide_text(bytes: &[u8]) -> Option<String> {
    let (pairs, tail) = bytes.as_chunks::<2>();
    let units: Vec<_> = pairs.iter().copied().map(u16::from_le_bytes).take_while(|&c| c != 0).collect();
    if units.len() == pairs.len() && !tail.is_empty() {
        return None;
    }
    String::from_utf16(&units).ok()
}

fn address(flavor: Flavor, bytes: &[u8]) -> Option<String> {
    let wide;
    let text = match flavor {
        Flavor::Wide | Flavor::Mozilla => {
            wide = wide_text(bytes)?;
            wide.as_str()
        }
        Flavor::Narrow | Flavor::UriList => std::str::from_utf8(bytes.split(|&b| b == 0).next()?).ok()?,
        Flavor::Descriptor { .. } => return None,
    };
    let text = text.trim_start_matches('\u{feff}');
    match flavor {
        Flavor::Mozilla => web_url(text.lines().next()?), // The second line is the page title.
        Flavor::UriList => {
            let mut links = text.lines().map(str::trim).filter(|s| !s.is_empty() && !s.starts_with('#'));
            let first = links.next()?;
            if links.next().is_some() {
                return None;
            }
            web_url(first)
        }
        _ => web_url(text),
    }
}

/// The packed ANSI and Unicode descriptors have identical headers. Inspect just the suffix,
/// count and advertised size. Never write a file or use the supplied name as a path.
fn shortcut_descriptor(bytes: &[u8], wide: bool) -> Option<Option<usize>> {
    let field = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    let base = offset_of!(FILEGROUPDESCRIPTORW, fgd);
    if field(0)? != 1 {
        return None;
    }
    let end = if wide { size_of::<FILEGROUPDESCRIPTORW>() } else { size_of::<FILEGROUPDESCRIPTORA>() };
    let name = bytes.get(base + offset_of!(FILEDESCRIPTORW, cFileName)..end)?;
    let name = if wide { wide_text(name)? } else { String::from_utf8_lossy(name.split(|&b| b == 0).next()?).into_owned() };
    if !name.to_ascii_lowercase().ends_with(".url") {
        return None;
    }
    if field(base + offset_of!(FILEDESCRIPTORW, dwFlags))? & FD_FILESIZE.0 as u32 == 0 {
        return Some(None);
    }
    let size = field(base + offset_of!(FILEDESCRIPTORW, nFileSizeLow))? as usize;
    (field(base + offset_of!(FILEDESCRIPTORW, nFileSizeHigh))? == 0 && (1..=LIMIT).contains(&size)).then_some(Some(size))
}

fn data(d: &IDataObject, fmt: &FORMATETC) -> Option<Vec<u8>> {
    unsafe {
        let mut medium = d.GetData(fmt).ok()?;
        let bytes = if medium.tymed == TYMED_HGLOBAL.0 as u32 {
            global_data(medium.u.hGlobal)
        } else if medium.tymed == TYMED_ISTREAM.0 as u32 && fmt.tymed & medium.tymed != 0 {
            medium.u.pstm.as_ref().and_then(stream_data)
        } else {
            None
        };
        ReleaseStgMedium(&mut medium);
        bytes
    }
}

fn global_data(handle: HGLOBAL) -> Option<Vec<u8>> {
    unsafe {
        let size = GlobalSize(handle);
        if !(1..=LIMIT).contains(&size) {
            return None;
        }
        let ptr = GlobalLock(handle);
        if ptr.is_null() {
            return None;
        }
        let bytes = std::slice::from_raw_parts(ptr.cast::<u8>(), size).to_vec();
        let _ = GlobalUnlock(handle);
        Some(bytes)
    }
}

fn stream_data(stream: &IStream) -> Option<Vec<u8>> {
    // One extra byte distinguishes an exact fit from a truncated shortcut.
    let mut bytes = vec![0; LIMIT + 1];
    let mut count = 0;
    unsafe { stream.Read(bytes.as_mut_ptr().cast(), bytes.len() as u32, Some(&mut count)) }.ok().ok()?;
    if !(1..=LIMIT).contains(&(count as usize)) {
        return None;
    }
    bytes.truncate(count as usize);
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utf16(s: &str) -> Vec<u8> {
        s.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }

    #[test]
    fn browser_formats_preserve_the_destination_not_the_title() {
        let url = Some("https://example.org/Path");
        assert_eq!(address(Flavor::Wide, &utf16("https://Example.org/Path\0padding")).as_deref(), url);
        assert_eq!(address(Flavor::Narrow, b"https://example.org/Path\0").as_deref(), url);
        assert_eq!(address(Flavor::Mozilla, &utf16("https://example.org/Path\r\nAnother title")).as_deref(), url);
        assert_eq!(address(Flavor::UriList, b"# comment\r\nhttps://example.org/Path\r\n").as_deref(), url);
        assert!(address(Flavor::UriList, b"https://example.org/\nhttps://other.org/").is_none());
        assert!(address(Flavor::Mozilla, &utf16("javascript:alert(1)\nhttps://example.org/")).is_none());
        assert!(address(Flavor::Wide, &utf16("Title\nhttps://example.org/")).is_none());
        assert!(address(Flavor::Wide, &[0, 0xd8, 0]).is_none());
    }

    #[test]
    fn only_one_small_virtual_internet_shortcut_is_eligible() {
        let base = offset_of!(FILEGROUPDESCRIPTORW, fgd);
        let name = base + offset_of!(FILEDESCRIPTORW, cFileName);
        for wide in [true, false] {
            let mut bytes = vec![0; if wide { size_of::<FILEGROUPDESCRIPTORW>() } else { size_of::<FILEGROUPDESCRIPTORA>() }];
            bytes[0] = 1;
            let label = if wide { utf16("Test.URL") } else { b"Test.URL".to_vec() };
            bytes[name..name + label.len()].copy_from_slice(&label);
            assert_eq!(shortcut_descriptor(&bytes, wide), Some(None));
            assert_eq!(shortcut_descriptor(&bytes[..name], wide), None);
            bytes[0] = 2;
            assert_eq!(shortcut_descriptor(&bytes, wide), None);
            bytes[0] = 1;
            bytes[base] = FD_FILESIZE.0 as u8;
            let size = base + offset_of!(FILEDESCRIPTORW, nFileSizeLow);
            bytes[size] = 42;
            assert_eq!(shortcut_descriptor(&bytes, wide), Some(Some(42)));
            bytes[size + 2] = 1;
            assert_eq!(shortcut_descriptor(&bytes, wide), None);
            bytes[size + 2] = 0;
            bytes[name] = 0;
            assert_eq!(shortcut_descriptor(&bytes, wide), None);
        }
    }

    #[test]
    fn virtual_stream_read_is_bounded() {
        let stream = |bytes: &[u8]| unsafe { SHCreateMemStream(Some(bytes)).unwrap() };
        let link = b"[InternetShortcut]\r\nURL=https://example.org/\r\n";
        assert_eq!(shortcut_url(&stream_data(&stream(link)).unwrap()).as_deref(), Some("https://example.org/"));
        assert!(stream_data(&stream(&vec![0; LIMIT + 1])).is_none());
    }
}
