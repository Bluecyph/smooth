//! Installed apps, their icons, and what is pinned to the Windows taskbar.
use crate::image::{self, Pixels};
use crate::util::{reg_bytes, reg_keys, reg_text, reg_u32, take};
use crate::Post;
use smooth_core::removal::{self, Entries, Entry, Remove};
use smooth_core::tasks::Shortcut;
use std::path::{Path, PathBuf};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::DeleteObject;
use windows::Win32::Storage::EnhancedStorage::*;
use windows::Win32::Storage::FileSystem::{FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification, FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME};
use windows::Win32::Storage::Packaging::Appx::{GetStagedPackageOrigin, PackageOrigin, PackageOrigin_Inbox};
use windows::Win32::System::Com::*;
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::System::Registry::{RegCloseKey, RegNotifyChangeKeyValue, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_NOTIFY, KEY_READ, REG_NOTIFY_CHANGE_NAME};
use windows::Win32::System::Threading::{CreateEventW, WaitForMultipleObjects, INFINITE};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct App {
    /// The name Windows knows it by, valid under `shell:AppsFolder`; a `steam:` link for games.
    pub id: String,
    pub name: String,
    /// The program behind the shortcut, if there is one.
    pub target: String,
    /// The folder of a package or a game.
    pub place: String,
    pub remove: Remove,
}

fn prop(i: &IShellItem2, k: &PROPERTYKEY) -> String {
    unsafe { i.GetString(k).map(take).unwrap_or_default() }
}

/// Known to Windows by these names, but not to the bindings.
const fn package(pid: u32) -> PROPERTYKEY {
    PROPERTYKEY { fmtid: GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3), pid }
}
const PACKAGE_PLACE: PROPERTYKEY = package(15);
const PACKAGE_NAME: PROPERTYKEY = package(21);

/// Shortcuts that hand something to a common program, such as a prepared command prompt, must
/// not claim every window of that program. The flag says whether the shortcut has arguments.
fn own_targets(v: Vec<(App, bool)>) -> Vec<App> {
    let windows = std::env::var("SystemRoot").unwrap_or_default().to_lowercase();
    let plain: std::collections::HashSet<String> = v.iter().filter(|a| !a.1).map(|a| a.0.target.to_lowercase()).collect();
    v.into_iter()
        .map(|(mut a, args)| {
            let t = a.target.to_lowercase();
            if args && (t.starts_with(&windows) || plain.contains(&t)) {
                a.target.clear();
            }
            a
        })
        .collect()
}

/// Everything in the Start menu's app list.
pub fn installed() -> Vec<App> {
    let read = || -> Result<Vec<(App, bool)>> {
        unsafe {
            let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
            let list: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
            let mut out = vec![];
            loop {
                let mut one = [None];
                let mut n = 0;
                if list.Next(&mut one, Some(&mut n)).is_err() || n == 0 {
                    break;
                }
                let Some(i) = one[0].take() else { break };
                let Ok(id) = i.GetDisplayName(SIGDN_PARENTRELATIVEPARSING) else { continue };
                let Ok(name) = i.GetDisplayName(SIGDN_NORMALDISPLAY) else { continue };
                let i = i.cast::<IShellItem2>().ok();
                let get = |k| i.as_ref().map(|i| prop(i, k)).unwrap_or_default();
                let mut a = App { id: take(id), name: take(name), target: get(&PKEY_Link_TargetParsingPath), ..Default::default() };
                if a.id.contains('!') {
                    a.place = get(&PACKAGE_PLACE);
                    a.remove = removable(get(&PACKAGE_NAME));
                }
                out.push((a, !get(&PKEY_Link_Arguments).is_empty()));
            }
            Ok(out)
        }
    };
    let mut v = own_targets(read().unwrap_or_default());
    // Manuals and web links next to programs only get in the way.
    v.retain(|a| {
        let t = a.target.to_lowercase();
        !(t.starts_with("http") || a.id.starts_with("http") || [".url", ".chm", ".txt", ".pdf", ".html", ".htm", ".rtf"].iter().any(|e| t.ends_with(e)))
    });
    let entries = Entries::new(entries());
    let windows = std::env::var("SystemRoot").unwrap_or_default().to_lowercase() + "\\";
    for a in v.iter_mut().filter(|a| !a.id.contains('!')) {
        // What only starts a part of Windows can still have been installed.
        let own = a.target.get(1..3) == Some(":\\") && !a.target.to_lowercase().starts_with(&windows);
        a.remove = match (a.id.strip_prefix(STEAM), entries.find(&a.name, if own { &a.target } else { "" })) {
            (Some(n), _) => Remove::Steam(n.into()),
            (_, Some(e)) => Remove::Entry(e.clone()),
            _ if own => Remove::List,
            _ => Remove::No,
        };
    }
    v
}
fn removable(full: String) -> Remove {
    // Windows says no to these, although they come from the Store.
    let needed = ["Microsoft.SecHealthUI_", "Microsoft.DesktopAppInstaller_"].iter().any(|n| full.starts_with(n));
    let mut from = PackageOrigin::default();
    let known = !full.is_empty() && unsafe { GetStagedPackageOrigin(&HSTRING::from(&full), &mut from) }.is_ok();
    if known && !needed && from != PackageOrigin_Inbox {
        Remove::Package(full)
    } else {
        Remove::No
    }
}

const LISTS: [(HKEY, &str); 3] = [
    (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
    (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
    (HKEY_CURRENT_USER, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
];
/// What "Installed apps" in the settings of Windows lists, except packages.
fn entries() -> Vec<Entry> {
    let mut out = vec![];
    for (n, (root, list)) in LISTS.into_iter().enumerate() {
        for k in reg_keys(root, list) {
            let at = format!("{list}\\{k}");
            let text = |v| reg_text(root, &at, v).unwrap_or_default();
            let on = |v| reg_u32(root, &at, v) == Some(1);
            let name = text("DisplayName");
            if name.is_empty() || on("SystemComponent") || on("NoRemove") || !text("ParentKeyName").is_empty() {
                continue;
            }
            let mut command = removal::msi(&text("UninstallString"));
            if command.is_empty() && on("WindowsInstaller") {
                command = format!("MsiExec.exe /X{k}");
            }
            if !command.is_empty() {
                out.push(Entry { key: format!("{n}{k}"), name, place: text("InstallLocation"), icon: text("DisplayIcon"), command });
            }
        }
    }
    out
}
/// Whether an entry is still in the list.
pub fn listed(e: &Entry) -> bool {
    let list = e.key.get(..1).and_then(|n| LISTS.get(n.parse::<usize>().ok()?));
    list.is_some_and(|(root, list)| reg_text(*root, &format!("{list}\\{}", &e.key[1..]), "DisplayName").is_some())
}

/// Start whatever removes an app. `Ok(false)`: somebody has thought better of it.
/// A package is gone when this returns; everything else asks its own questions and takes its time.
pub fn uninstall(r: &Remove) -> std::result::Result<bool, String> {
    let (program, args) = match r {
        Remove::No | Remove::List => return Ok(false),
        Remove::Package(full) => {
            use windows::Management::Deployment::PackageManager;
            let gone = PackageManager::new().and_then(|m| m.RemovePackageAsync(&HSTRING::from(full))).and_then(|o| o.join());
            let error = gone.and_then(|d| Ok((d.ExtendedErrorCode()?, d.ErrorText()?))).map_err(|e| e.message())?;
            return if error.0.is_ok() { Ok(true) } else { Err(Error::from(error.0).message()) };
        }
        Remove::Steam(n) => (format!("steam://uninstall/{n}"), String::new()),
        Remove::Entry(e) => removal::split(&e.command, |p| Path::new(p).is_file()),
    };
    if crate::util::run(&program, &args, false) {
        return Ok(true);
    }
    let e = Error::from_thread();
    if e.code() == ERROR_CANCELLED.to_hresult() {
        Ok(false)
    } else {
        Err(e.message())
    }
}

const STEAM: &str = "steam://rungameid/";
fn steam_libs() -> Vec<PathBuf> {
    use smooth_core::feeds::vdf;
    let Some(root) = reg_text(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath") else { return vec![] };
    let mut libs = vec![PathBuf::from(&root)];
    if let Ok(t) = std::fs::read_to_string(PathBuf::from(&root).join("steamapps/libraryfolders.vdf")) {
        libs.extend(vdf(&t, "path").into_iter().map(|p| PathBuf::from(p.replace("\\\\", "\\"))));
    }
    let mut seen = std::collections::HashSet::new();
    libs.retain(|p| seen.insert(p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase()));
    libs
}
/// Installed Steam games.
pub fn steam() -> Vec<App> {
    use smooth_core::feeds::vdf;
    let mut out: Vec<App> = vec![];
    for l in steam_libs() {
        for f in std::fs::read_dir(l.join("steamapps")).into_iter().flatten().flatten() {
            let n = f.file_name().to_string_lossy().into_owned();
            if !(n.starts_with("appmanifest_") && n.ends_with(".acf")) {
                continue;
            }
            let Ok(t) = std::fs::read_to_string(f.path()) else { continue };
            if let (Some(id), Some(name)) = (vdf(&t, "appid").first(), vdf(&t, "name").first()) {
                let place = vdf(&t, "installdir").first().map(|d| l.join("steamapps/common").join(d).to_string_lossy().replace('/', "\\")).unwrap_or_default();
                let remove = Remove::Steam(id.to_string());
                let id = format!("{STEAM}{id}");
                if !name.starts_with("Steamworks") && !out.iter().any(|a| a.id == id) {
                    out.push(App { id, name: name.to_string(), place, remove, ..Default::default() });
                }
            }
        }
    }
    out
}

fn item(id: &str) -> Result<IShellItem> {
    unsafe {
        let direct = id.contains(":\\") || id.starts_with("\\\\") || id.starts_with("::");
        let p = if direct { id.to_string() } else { format!("shell:AppsFolder\\{id}") };
        SHCreateItemFromParsingName(&HSTRING::from(p), None)
    }
}

/// The program behind a shortcut, and the arguments it is started with.
fn behind(id: &str) -> (String, String) {
    let Some(i) = item(id).ok().and_then(|i| i.cast::<IShellItem2>().ok()) else { return Default::default() };
    // Windows fills in `%windir%` and the like for a shortcut, but not for a program.
    let mut args = vec![0u16; 32_768];
    unsafe { ExpandEnvironmentStringsW(&HSTRING::from(prop(&i, &PKEY_Link_Arguments)), Some(&mut args)) };
    (prop(&i, &PKEY_Link_TargetParsingPath), crate::util::text(&args))
}

/// The icon of an app id or of any file. `px` is the wanted size in pixels.
pub fn icon(id: &str, px: i32) -> Option<Pixels> {
    if website_name(id).is_some() {
        return None;
    }
    if let Some(app) = id.strip_prefix(STEAM) {
        return steam_icon(app, px);
    }
    if id.contains(['\\', '/']) && extension(id, "lnk") {
        return shortcut_icon(id, px);
    }
    unsafe {
        let it = item(id).ok()?;
        if let Some(p) = drawn(&it, px) {
            return Some(image::trim(p));
        }
        let f: IShellItemImageFactory = it.cast().ok()?;
        let b = f.GetImage(SIZE { cx: px, cy: px }, SIIGBF_ICONONLY).ok()?;
        let p = image::from_hbitmap(b);
        let _ = DeleteObject(b.into());
        p.map(image::trim)
    }
}
/// Is there an icon in this program? Some only give one to their windows.
pub fn has_icon(exe: &str) -> bool {
    unsafe { ExtractIconExW(&HSTRING::from(exe), -1, None, None, 0) > 0 }
}
/// The icon straight from the file it is in. The usual way leaves every icon it has touched in a
/// list of the shell's, at 256×256 and for as long as the process lives: 48 MB for all apps here.
fn drawn(it: &IShellItem, px: i32) -> Option<Pixels> {
    unsafe {
        let x: IExtractIconW = it.BindToHandler(None, &BHID_SFUIObject).ok()?;
        let (mut path, mut index, mut flags) = ([0u16; 1024], 0, 0);
        x.GetIconLocation(GIL_FORSHELL, &mut path, &mut index, &mut flags).ok()?;
        if flags & GIL_NOTFILENAME == 0 {
            return file_icon(&path, index, px);
        }
        let mut h = HICON::default();
        x.Extract(PCWSTR(path.as_ptr()), index as u32, Some(&mut h), None, px as u32).ok()?;
        take_icon(h)
    }
}
fn file_icon(path: &[u16], index: i32, px: i32) -> Option<Pixels> {
    if !path.contains(&0) {
        return None;
    }
    unsafe {
        let mut h = HICON::default();
        SHDefExtractIconW(PCWSTR(path.as_ptr()), index, 0, Some(&mut h), None, px as u32).ok().ok()?;
        take_icon(h)
    }
}
fn take_icon(h: HICON) -> Option<Pixels> {
    if h.is_invalid() {
        return None;
    }
    let p = image::from_hicon(h);
    let _ = unsafe { DestroyIcon(h) };
    p
}
/// A small preview of a file: the picture itself, a page, a video frame, or else its icon.
pub fn preview(path: &str, px: i32) -> Option<Pixels> {
    unsafe {
        let f: IShellItemImageFactory = item(path).ok()?.cast().ok()?;
        let b = f.GetImage(SIZE { cx: px, cy: px }, SIIGBF_RESIZETOFIT).ok()?;
        let p = image::from_hbitmap(b);
        let _ = DeleteObject(b.into());
        p
    }
}
/// Open a file the way "Open with" does, in the program whose name has `part` in it. Newer versions of the Snipping
/// Tool take files in no other way.
fn open_with(path: &str, part: &str) -> bool {
    let (path, part) = (path.to_string(), part.to_string());
    // The handlers refuse to work on a thread that shares its objects with others.
    let own = std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let done = invoke(&path, &part).is_ok();
        if done {
            // Leaving at once would take the request along.
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
        CoUninitialize();
        done
    });
    own.join().unwrap_or(false)
}
fn invoke(path: &str, part: &str) -> Result<()> {
    unsafe {
        let ext = path.rfind('.').map(|i| &path[i..]).unwrap_or_default();
        let all: IEnumAssocHandlers = SHAssocEnumHandlers(&HSTRING::from(ext), ASSOC_FILTER_NONE)?;
        loop {
            let (mut one, mut n) = ([None], 0);
            if all.Next(&mut one, Some(&mut n)).is_err() || n == 0 {
                return Err(E_FAIL.into());
            }
            let Some(h) = one[0].take() else { continue };
            if h.GetName().map(take).is_ok_and(|name| name.to_lowercase().contains(part)) {
                let data: IDataObject = item(path)?.BindToHandler(None, &BHID_DataObject)?;
                return h.Invoke(&data);
            }
        }
    }
}
/// Open a picture where it can be drawn on: in the Snipping Tool, or in whatever edits pictures here.
pub fn draw_on(path: &str) -> bool {
    unsafe {
        let snip = || -> Result<u32> {
            let m: IApplicationActivationManager = CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_ALL)?;
            let one: IShellItemArray = SHCreateShellItemArrayFromShellItem(&item(path)?)?;
            m.ActivateForFile(w!("Microsoft.ScreenSketch_8wekyb3d8bbwe!App"), &one, w!("open"))
        };
        // `ActivateForFile` comes second: with some versions it reports success and nothing opens.
        open_with(path, "screensketch") || snip().is_ok() || crate::util::edit(path)
    }
}
/// What a program that sends notifications calls itself; empty if nobody knows.
pub fn sender_name(id: &str) -> String {
    let key = format!(r"Software\Classes\AppUserModelId\{id}");
    let own = [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().find_map(|root| reg_text(root, &key, "DisplayName"));
    own.filter(|n| !n.is_empty() && !n.starts_with("ms-resource:") && !n.starts_with('@')).or_else(|| unsafe { item(id).ok()?.GetDisplayName(SIGDN_NORMALDISPLAY).ok().map(take) }).unwrap_or_default()
}
/// The picture a program registered for its notifications, when it is no app Windows knows.
pub fn sender_icon(id: &str) -> Option<Pixels> {
    let key = format!(r"Software\Classes\AppUserModelId\{id}");
    let path = [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().find_map(|root| reg_text(root, &key, "IconUri"))?;
    image::load(&path, 128).ok()
}
fn steam_icon(app: &str, px: i32) -> Option<Pixels> {
    let root = PathBuf::from(reg_text(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath")?);
    let dir = root.join("appcache/librarycache").join(app);
    // Newer Steam keeps the square icon under a hashed name.
    let hashed = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|f| f.path()).find(|p| p.extension().is_some_and(|e| e == "jpg") && p.file_stem().is_some_and(|s| s.len() == 40));
    let old = root.join(format!("appcache/librarycache/{app}_icon.jpg"));
    let file = hashed.or(old.exists().then_some(old));
    match file {
        Some(f) => image::load(&f.to_string_lossy(), px as u32).ok(),
        None => icon(&root.join("steam.exe").to_string_lossy().replace('/', "\\"), px),
    }
}

/// Only a single web address is eligible when the source offers text. In particular,
/// a path or a command dragged out of a web page is never treated as a file drop.
pub fn web_url(text: &str) -> Option<String> {
    let text = text.trim();
    let (scheme, host, tail) = web_parts(text)?;
    let slash = if tail.starts_with('/') { "" } else { "/" };
    let id = format!("{}://{}{slash}{tail}", scheme.to_ascii_lowercase(), host.to_lowercase());
    (id.len() <= 8192).then_some(id)
}

/// A local label for a web pin. Keep query strings out of labels.
pub fn website_name(id: &str) -> Option<&str> {
    let (_, host, _) = web_parts(id)?;
    Some(host.strip_prefix("www.").unwrap_or(host))
}

fn web_parts(url: &str) -> Option<(&str, &str, &str)> {
    let (scheme, rest) = url.split_once("://")?;
    if !(scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http"))
        || url.len() > 8192
        || rest.contains(['\\', '"', '<', '>'])
        || rest.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return None;
    }
    let (authority, tail) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    let port = if let Some(addr) = authority.strip_prefix('[') {
        let (addr, suffix) = addr.split_once(']')?;
        addr.parse::<std::net::Ipv6Addr>().ok()?;
        if suffix.is_empty() {
            None
        } else {
            Some(suffix.strip_prefix(':')?)
        }
    } else {
        let (host, port) = authority.split_once(':').map_or((authority, None), |(h, p)| (h, Some(p)));
        // Reject userinfo, empty labels and encoded or ambiguous separators.
        let name = host.strip_suffix('.').unwrap_or(host);
        if name.split('.').any(|s| s.is_empty() || !s.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))) {
            return None;
        }
        port
    };
    if let Some(p) = port {
        if !p.bytes().all(|b| b.is_ascii_digit()) || p.parse::<u16>().ok()? == 0 {
            return None;
        }
    }
    Some((scheme, authority, tail))
}

const SHORTCUT_LIMIT: usize = 64 * 1024;

/// Only the address is used for virtual Internet shortcuts from drag sources.
pub fn shortcut_url(bytes: &[u8]) -> Option<String> {
    Some(internet_shortcut(bytes)?.0)
}

/// Parse the two fields as text only. Never let the shell resolve an IconFile
/// supplied by a website. Local file drops check the icon path separately.
fn internet_shortcut(bytes: &[u8]) -> Option<(String, Option<String>)> {
    if bytes.len() > SHORTCUT_LIMIT {
        return None;
    }
    let wide;
    let text = if let Some(b) = bytes.strip_prefix(&[0xff, 0xfe]) {
        if b.len() % 2 != 0 {
            return None;
        }
        wide = String::from_utf16(&b.chunks_exact(2).map(|p| u16::from_le_bytes([p[0], p[1]])).collect::<Vec<_>>()).ok()?;
        wide.as_str()
    } else {
        std::str::from_utf8(bytes).ok()?.trim_start_matches('\u{feff}')
    };
    let mut shortcut = false;
    let (mut url, mut icon) = (None, None);
    for line in text.trim_end_matches('\0').lines().map(str::trim) {
        if line.starts_with('[') {
            if shortcut && url.is_some() {
                break;
            }
            icon = None;
            shortcut = line.eq_ignore_ascii_case("[InternetShortcut]");
        } else if shortcut {
            if let Some((key, value)) = line.split_once('=') {
                if url.is_none() && key.trim().eq_ignore_ascii_case("URL") {
                    url = Some(web_url(value)?);
                } else if icon.is_none() && key.trim().eq_ignore_ascii_case("IconFile") {
                    icon = Some(value.trim().to_string());
                }
            }
        }
    }
    Some((url?, icon))
}

/// A dragged path must already name a local file. Leave UNC, device paths, alternate
/// streams, mapped network drives and cloud-only files alone.
fn local_file(path: &str) -> bool {
    use std::os::windows::fs::MetadataExt;
    use windows::Win32::Storage::FileSystem::{GetDriveTypeW, FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN};
    if path.get(1..3) != Some(":\\") || !path.as_bytes()[0].is_ascii_alphabetic() || path[3..].contains(':') || path.chars().any(char::is_control) {
        return false;
    }
    // Only removable, fixed, optical or RAM disks.
    let drive = unsafe { GetDriveTypeW(&HSTRING::from(&path[..3])) };
    if !matches!(drive, 2 | 3 | 5 | 6) {
        return false;
    }
    let offline = FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS | FILE_ATTRIBUTE_RECALL_ON_OPEN;
    // Walk from the drive down so a directory symlink cannot redirect an icon lookup
    // to a network share before we check the file itself.
    let mut at = PathBuf::new();
    for part in Path::new(path).components() {
        at.push(part);
        if matches!(part, std::path::Component::Normal(_)) {
            let Ok(m) = std::fs::symlink_metadata(&at) else { return false };
            if m.is_symlink() || m.file_attributes() & offline.0 != 0 {
                return false;
            }
            if m.is_file() {
                return at == Path::new(path);
            }
        }
    }
    false
}

fn extension(path: &str, ext: &str) -> bool {
    Path::new(path).extension().is_some_and(|e| e.eq_ignore_ascii_case(ext))
}

/// Read only the stored path and arguments. Resolving a moved shortcut could prompt
/// or search the network. Keep the link itself for profiles and other launch options.
fn read_shortcut(path: &str) -> Option<IShellLinkW> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        link.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(path), STGM_READ).ok()?;
        Some(link)
    }
}

/// Shell links commonly use a leading variable such as %SystemRoot%.
/// The expanded path must still pass local_file before we use it.
fn expand_path(path: &str) -> Option<String> {
    if let Some(prefix) = path.strip_prefix('%') {
        let (variable, suffix) = prefix.split_once('%')?;
        if variable.is_empty() || variable.contains(['=', '\0']) {
            return None;
        }
        Some(format!("{}{suffix}", std::env::var(variable).ok()?))
    } else {
        Some(path.to_string())
    }
}

fn shortcut_program(link: &IShellLinkW) -> Option<(String, String)> {
    unsafe {
        let mut buf = vec![0u16; 32768];
        link.GetPath(&mut buf, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32).ok()?;
        let exe = expand_path(&crate::util::text(&buf))?;
        if !extension(&exe, "exe") || !local_file(&exe) {
            return None;
        }
        buf[0] = 0;
        link.GetArguments(&mut buf).ok()?;
        Some((exe, crate::util::text(&buf)))
    }
}

fn local_icon_path(raw: &str, extensions: &[&str]) -> Option<String> {
    let raw = raw.trim();
    let path = expand_path(raw.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(raw))?;
    (extensions.iter().any(|e| extension(&path, e)) && local_file(&path)).then_some(path)
}

fn icon_location(link: &IShellLinkW) -> Option<(String, i32)> {
    unsafe {
        let mut buf = vec![0u16; 32768];
        let mut index = 0;
        link.GetIconLocation(&mut buf, &mut index).ok()?;
        Some((local_icon_path(&crate::util::text(&buf), &["ico", "dll", "exe"])?, index))
    }
}

fn assigned_icon(path: &str, index: i32, px: i32) -> Option<Pixels> {
    let wide: Vec<_> = path.encode_utf16().chain([0]).collect();
    let visible = |p: &Pixels| p.bgra.as_chunks::<4>().0.iter().any(|p| p[3] > 12);
    let ico = || if extension(path, "ico") { image::load(path, px as u32).ok().filter(visible) } else { None };
    file_icon(&wide, index, px).filter(visible).or_else(ico).map(image::trim)
}

/// Asking the shell for the link's icon can follow a network path set by the author.
/// Extract a local icon directly or fall back to the local program's own icon.
fn shortcut_icon(path: &str, px: i32) -> Option<Pixels> {
    if !local_file(path) {
        return None;
    }
    let link = read_shortcut(path)?;
    icon_location(&link).and_then(|(file, index)| assigned_icon(&file, index, px)).or_else(|| icon(&shortcut_program(&link)?.0, px))
}

/// Only take a single web destination in a recognized browser command.
/// Never infer a site from arbitrary program arguments, files or search terms.
fn browser_site(exe: &str, args: &str) -> Option<String> {
    let browser = Path::new(exe).file_name()?.to_str()?.to_ascii_lowercase();
    if !matches!(
        browser.as_str(),
        "chrome.exe"
            | "chrome_proxy.exe"
            | "chromium.exe"
            | "msedge.exe"
            | "msedge_proxy.exe"
            | "brave.exe"
            | "brave_proxy.exe"
            | "firefox.exe"
            | "vivaldi.exe"
            | "opera.exe"
            | "librewolf.exe"
            | "zen.exe"
    ) || args.trim().is_empty()
        || args.contains(['\r', '\n', '\0'])
        || !args.matches('"').count().is_multiple_of(2)
    {
        return None;
    }
    // The first argument uses different quoting rules. Supply an inert name
    // so Windows parses quoted URLs and --app="..." as program arguments.
    let words = unsafe {
        let mut count = 0;
        let ptr = CommandLineToArgvW(&HSTRING::from(format!("browser {args}")), &mut count);
        if ptr.is_null() {
            return None;
        }
        let result = std::slice::from_raw_parts(ptr, count as usize).iter().skip(1).map(|p| p.to_string().ok()).collect::<Option<Vec<_>>>();
        let _ = LocalFree(Some(HLOCAL(ptr.cast())));
        result?
    };
    let mut site = None;
    for word in words {
        if word.starts_with("--profile-directory=") || matches!(word.as_str(), "--new-window" | "-new-window" | "-new-tab" | "-url") {
            continue;
        }
        if site.is_some() {
            return None;
        }
        let (scheme, host, _) = web_parts(word.strip_prefix("--app=").unwrap_or(&word))?;
        site = Some(web_url(&format!("{scheme}://{host}/"))?);
    }
    site
}

/// Return only the origin for favicon lookup. The original link, including
/// its browser profile and URL, remains the launch target. A usable explicit
/// local icon takes precedence over the site and the browser's default icon.
pub fn shortcut_website(id: &str) -> Option<String> {
    if !extension(id, "lnk") || !local_file(id) {
        return None;
    }
    let link = read_shortcut(id)?;
    let (exe, args) = shortcut_program(&link)?;
    let site = browser_site(&exe, &args)?;
    if let Some((file, index)) = icon_location(&link) {
        if (index != 0 || !file.eq_ignore_ascii_case(&exe)) && assigned_icon(&file, index, 64).is_some() {
            return None;
        }
    }
    Some(site)
}

/// Convert an Explorer file drop to an ordinary pin. No execution or shell verb on drop.
pub fn pin_file(path: &str) -> Option<String> {
    Some(pin_file_with_icon(path)?.0)
}

/// Keep the launch target separate from an explicitly chosen local icon.
/// The icon worker can read a .lnk later without changing app grouping here.
pub fn pin_file_with_icon(path: &str) -> Option<(String, Option<String>)> {
    use std::io::Read;
    if !["exe", "lnk", "url"].iter().any(|ext| extension(path, ext)) || !local_file(path) {
        return None;
    }
    if extension(path, "url") {
        let mut bytes = Vec::new();
        std::fs::File::open(path).ok()?.take(SHORTCUT_LIMIT as u64 + 1).read_to_end(&mut bytes).ok()?;
        let (url, icon) = internet_shortcut(&bytes)?;
        Some((url, icon.and_then(|raw| local_icon_path(&raw, &["ico"]))))
    } else if extension(path, "lnk") {
        let link = read_shortcut(path)?;
        let (exe, args) = shortcut_program(&link)?;
        if !args.is_empty() {
            return Some((path.to_owned(), None));
        }
        let custom = icon_location(&link).is_some_and(|(file, index)| index != 0 || !file.eq_ignore_ascii_case(&exe));
        Some((exe, custom.then(|| path.to_owned())))
    } else {
        Some((path.to_owned(), None))
    }
}

pub fn launch(id: &str, admin: bool) -> bool {
    if website_name(id).is_some() || id.starts_with("steam:") {
        return crate::util::open(id);
    }
    let direct = id.contains(":\\");
    if admin && !direct {
        // Only a real program can be started as administrator.
        let (target, args) = behind(id);
        if !target.is_empty() {
            return crate::util::run(&target, &args, true);
        }
        return crate::util::run(&format!("shell:AppsFolder\\{id}"), "", true);
    }
    crate::util::run(&if direct { id.to_string() } else { format!("shell:AppsFolder\\{id}") }, "", admin)
}

/// What is pinned to the Windows taskbar, in its order.
pub fn taskbar_pins() -> Vec<Shortcut> {
    let blob = reg_bytes(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Taskband", "Favorites").unwrap_or_default();
    let mut out: Vec<Shortcut> = vec![];
    let mut at = 0;
    // Records of: one byte, a length, an item id list. 0xFF ends them.
    while at + 5 <= blob.len() && blob[at] != 0xFF {
        let n = u32::from_le_bytes(blob[at + 1..at + 5].try_into().unwrap()) as usize;
        let Some(list) = blob.get(at + 5..at + 5 + n) else { break };
        if let Some(p) = pin(list) {
            if !out.iter().any(|o| o.id == p.id) {
                out.push(p);
            }
        }
        at += 5 + n;
    }
    out
}
fn pin(list: &[u8]) -> Option<Shortcut> {
    use windows::Win32::UI::Shell::Common::ITEMIDLIST;
    // Check the chain of lengths before letting the shell walk it.
    let mut at = 0;
    loop {
        let n = u16::from_le_bytes(list.get(at..at + 2)?.try_into().ok()?) as usize;
        if n == 0 {
            break;
        }
        if n < 2 {
            return None;
        }
        at += n;
    }
    unsafe {
        let i: IShellItem2 = SHCreateItemFromIDList(list.as_ptr() as *const ITEMIDLIST).ok()?;
        let target = prop(&i, &PKEY_Link_TargetParsingPath);
        let mut id = prop(&i, &PKEY_AppUserModel_ID);
        if id.is_empty() {
            id = target.clone();
        }
        let file = i.GetDisplayName(SIGDN_FILESYSPATH).map(take).unwrap_or_default();
        if id.is_empty() {
            id = file.clone();
        }
        let plain = prop(&i, &PKEY_Link_Arguments).is_empty();
        (!id.is_empty()).then_some(Shortcut { id, program: if plain { target } else { String::new() }, file })
    }
}

/// Recently used documents, newest first: name and full path.
pub fn recent(max: usize) -> Vec<(String, String)> {
    let Some(dir) = std::env::var_os("APPDATA") else { return vec![] };
    let dir = PathBuf::from(dir).join(r"Microsoft\Windows\Recent");
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|f| f.path().extension().is_some_and(|e| e == "lnk"))
        .filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path())))
        .collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.0));
    let mut out: Vec<(String, String)> = vec![];
    for (_, p) in v.into_iter().take(max * 4) {
        if let Some(t) = link_target(&p.to_string_lossy()) {
            let path = Path::new(&t);
            // Do not wake a sleeping network share just to list it.
            if !t.starts_with("\\\\") && path.is_file() && !out.iter().any(|o| o.1 == t) {
                out.push((path.file_name().unwrap_or_default().to_string_lossy().into_owned(), t));
            }
        }
        if out.len() == max {
            break;
        }
    }
    out
}
fn link_target(lnk: &str) -> Option<String> {
    unsafe {
        let i: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(lnk), None).ok()?;
        Some(prop(&i, &PKEY_Link_TargetParsingPath)).filter(|t| !t.is_empty())
    }
}

/// Put a shortcut to a program in a folder.
pub fn write_link(at: &Path, exe: &str, args: &str, about: &str) -> Result<()> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.SetPath(&HSTRING::from(exe))?;
        l.SetArguments(&HSTRING::from(args))?;
        l.SetDescription(&HSTRING::from(about))?;
        l.cast::<IPersistFile>()?.Save(&HSTRING::from(at.as_os_str()), true)
    }
}

enum Source {
    Dir(HANDLE),
    Reg(HKEY, HANDLE),
}
impl Source {
    fn dir(path: &Path, subtree: bool) -> Option<Source> {
        let h = unsafe { FindFirstChangeNotificationW(&HSTRING::from(path.as_os_str()), subtree, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME) }.ok()?;
        (!h.is_invalid()).then_some(Source::Dir(h))
    }
    fn reg(root: HKEY, path: &str) -> Option<Source> {
        unsafe {
            let mut key = HKEY::default();
            RegOpenKeyExW(root, &HSTRING::from(path), None, KEY_NOTIFY | KEY_READ, &mut key).ok().ok()?;
            let Ok(event) = CreateEventW(None, false, false, None) else {
                let _ = RegCloseKey(key);
                return None;
            };
            let s = Source::Reg(key, event);
            s.arm().then_some(s)
        }
    }
    fn handle(&self) -> HANDLE {
        match *self {
            Source::Dir(h) | Source::Reg(_, h) => h,
        }
    }
    fn arm(&self) -> bool {
        unsafe {
            match *self {
                Source::Dir(h) => FindNextChangeNotification(h).is_ok(),
                Source::Reg(key, event) => RegNotifyChangeKeyValue(key, false, REG_NOTIFY_CHANGE_NAME, Some(event), true).is_ok(),
            }
        }
    }
}
impl Drop for Source {
    fn drop(&mut self) {
        unsafe {
            match *self {
                Source::Dir(h) => {
                    let _ = FindCloseChangeNotification(h);
                }
                Source::Reg(key, event) => {
                    // Cancel any pending notification on the key before closing its event handle.
                    let _ = RegCloseKey(key);
                    let _ = CloseHandle(event);
                }
            }
        }
    }
}

fn known_dir(id: &GUID) -> Option<PathBuf> {
    unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok().map(take).filter(|p| !p.is_empty()).map(PathBuf::from) }
}
fn steam_dirs() -> Vec<PathBuf> {
    steam_libs().into_iter().map(|l| l.join("steamapps")).filter(|d| d.is_dir()).take(8).collect()
}

fn wait_loop(mut sources: Vec<Source>, stop: Option<HANDLE>, post: Post<()>) {
    while !sources.is_empty() {
        let mut handles: Vec<HANDLE> = sources.iter().map(Source::handle).collect();
        if let Some(s) = stop {
            handles.push(s);
        }
        let r = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
        let i = r.0.wrapping_sub(WAIT_OBJECT_0.0) as usize;
        if i >= sources.len() {
            break;
        }
        if !sources[i].arm() {
            sources.remove(i);
        }
        post(());
    }
}

/// Reports whenever apps are installed or removed; sleeps in between.
pub fn watch(post: Post<()>) {
    crate::util::thread("apps-watch", move || {
        let mut sources = vec![];
        for id in [&FOLDERID_StartMenu, &FOLDERID_CommonStartMenu] {
            if let Some(dir) = known_dir(id) {
                sources.extend(Source::dir(&dir, true));
            }
        }
        for dir in steam_dirs() {
            sources.extend(Source::dir(&dir, false));
        }
        const PACKAGES: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";
        for (root, path) in [(HKEY_CURRENT_USER, PACKAGES)].into_iter().chain(LISTS) {
            sources.extend(Source::reg(root, path));
        }
        wait_loop(sources, None, post);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn web_pins_preserve_the_destination_but_label_only_the_site() {
        let url = web_url(" HTTPS://WWW.Example.com/A%20B?token=Case#Here\r\n").unwrap();
        assert_eq!(url, "https://www.example.com/A%20B?token=Case#Here");
        assert_eq!(website_name(&url), Some("example.com"));
        assert_eq!(web_url("https://example.com"), web_url("https://example.com/"));
        assert_eq!(web_url("http://[::1]:8080?demo").as_deref(), Some("http://[::1]:8080/?demo"));
        assert_eq!(website_name("http://localhost:8123/"), Some("localhost:8123"));
        for bad in [
            r"C:\Demo\App.exe",
            "file:///C:/Demo/App.exe",
            "javascript:alert(1)",
            "shell:AppsFolder",
            "https:///empty",
            "https://a:b@host/",
            "http://a:70000/",
            "https://example.org/\nhttps://other.org/",
            "https://example.org/\" --args",
            "https://example.org/\0",
            r"https://example.org\@other.org",
            "https://../",
        ] {
            assert!(web_url(bad).is_none(), "{bad:?}");
        }
    }
    #[test]
    fn only_read_the_web_address_from_internet_shortcuts() {
        let text = "\u{feff}[Other]\r\nURL=https://wrong.org\r\n[internetshortcut]\r\nIconFile=\\\\host\\share\\icon.ico\r\nUrl = https://Example.org/Path\0";
        let wide: Vec<_> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        for data in [text.as_bytes(), wide.as_slice()] {
            assert_eq!(shortcut_url(data).as_deref(), Some("https://example.org/Path"));
        }
        assert!(shortcut_url(b"[InternetShortcut]\nURL=file:///C:/App.exe").is_none());
        assert!(shortcut_url(b"[Other]\nURL=https://example.org").is_none());
        assert!(shortcut_url(&[0xff, 0xfe, 0]).is_none());
        assert!(shortcut_url(&vec![b'x'; SHORTCUT_LIMIT + 1]).is_none());
    }
    #[test]
    fn dropped_programs_use_their_path_and_profile_shortcuts_keep_their_arguments() {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap() };
        let dir = std::env::temp_dir().join(format!("smooth-pin-{}-{}", std::process::id(), crate::util::now()));
        std::fs::create_dir(&dir).unwrap();
        let exe = std::env::current_exe().unwrap().to_str().unwrap().to_owned();
        assert_eq!(pin_file(&exe).as_deref(), Some(exe.as_str()));
        let link = dir.join("Profile.LNK");
        write_link(&link, &exe, "", "plain").unwrap();
        assert!(pin_file(link.to_str().unwrap()).unwrap().eq_ignore_ascii_case(&exe));
        write_link(&link, &exe, "--profile Example", "profile").unwrap();
        assert_eq!(pin_file(link.to_str().unwrap()).as_deref(), link.to_str());
        let url = dir.join("Site.URL");
        std::fs::write(&url, "[InternetShortcut]\nURL=https://example.com").unwrap();
        assert_eq!(pin_file(url.to_str().unwrap()).as_deref(), Some("https://example.com/"));
        write_link(&link, url.to_str().unwrap(), "", "document").unwrap();
        assert!(pin_file(link.to_str().unwrap()).is_none());
        for bad in [r"\\server\share\App.exe", r"\\?\C:\App.exe", r"C:\path.txt:App.exe", "missing.exe", "document.pdf", "helper.cmd"] {
            assert!(pin_file(bad).is_none(), "{bad:?}");
        }
        std::fs::remove_file(link).unwrap();
        std::fs::remove_file(url).unwrap();
        std::fs::remove_dir(dir).unwrap();
        unsafe { CoUninitialize() };
    }
    #[test]
    fn browser_icons_use_one_explicit_web_origin_only() {
        for args in [
            "https://www.YouTube.com",
            r#""https://www.YouTube.com/watch?v=123#more""#,
            r#"--app="https://www.YouTube.com/watch?v=1""#,
            r#"--profile-directory="Profile 1" --app=https://www.YouTube.com/"#,
        ] {
            assert_eq!(browser_site(r"C:\Apps\Chrome.exe", args).as_deref(), Some("https://www.youtube.com/"));
        }
        assert_eq!(browser_site(r"C:\Apps\firefox.exe", "-new-tab https://example.org:8443/path").as_deref(), Some("https://example.org:8443/"));
        assert_eq!(browser_site("msedge_proxy.exe", "--app=https://Example.org/help").as_deref(), Some("https://example.org/"));
        assert!(browser_site(r"C:\Apps\chat.exe", "https://example.org").is_none());
        for args in
            ["", "--app-id=123", "file:///c:/file.html", "--app=https://name:secret@example.org/", "https://example.org https://example.net", "--unknown https://example.org", "\"https://example.org"]
        {
            assert!(browser_site("msedge.exe", args).is_none(), "{args:?}");
        }
    }
    #[test]
    fn local_shortcut_icons_keep_launch_identity_and_take_precedence_over_the_site() {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap() };
        let dir = std::env::temp_dir().join(format!("smooth-icon-{}-{}", std::process::id(), crate::util::now()));
        std::fs::create_dir(&dir).unwrap();
        let ico = dir.join("Custom icon.ICO");
        std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("../shell/res/smooth.ico"), &ico).unwrap();
        let ico = ico.to_str().unwrap();
        let url = dir.join("Site.url");
        let path = url.to_str().unwrap();
        std::fs::write(path, format!("[InternetShortcut]\nURL=https://Example.org/Path\nIconFile=\"{ico}\"")).unwrap();
        assert_eq!(pin_file_with_icon(path), Some(("https://example.org/Path".into(), Some(ico.into()))));
        for bad in [r"\\server\share\icon.ico", r"\\?\C:\icon.ico", "https://example.org/image.ico", r"%SystemRoot%\system32\shell32.dll"] {
            std::fs::write(path, format!("[InternetShortcut]\nIconFile={bad}\nURL=https://example.org/Path")).unwrap();
            assert_eq!(pin_file_with_icon(path), Some(("https://example.org/Path".into(), None)));
        }
        // An empty file stands in for a browser. No application or URL is opened.
        let browser = dir.join("chrome.exe");
        std::fs::write(&browser, []).unwrap();
        let browser = browser.to_str().unwrap();
        let path = dir.join("Example.lnk");
        let id = path.to_str().unwrap();
        let assign = |resource: &str| unsafe {
            let link = read_shortcut(id).unwrap();
            link.SetIconLocation(&HSTRING::from(resource), 0).unwrap();
            link.cast::<IPersistFile>().unwrap().Save(&HSTRING::from(id), true).unwrap();
        };
        write_link(&path, browser, "", "Browser").unwrap();
        assign(ico);
        let (target, key) = pin_file_with_icon(id).unwrap();
        assert!(target.eq_ignore_ascii_case(browser));
        assert_eq!(key.as_deref(), Some(id));
        assert_eq!(icon(id, 48).unwrap(), assigned_icon(ico, 0, 48).unwrap());
        write_link(&path, browser, "--app=https://www.YouTube.com/watch?v=123", "App").unwrap();
        assert_eq!(pin_file_with_icon(id), Some((id.into(), None)));
        assert_eq!(shortcut_website(id).as_deref(), Some("https://www.youtube.com/"));
        assign(ico);
        assert_eq!(shortcut_website(id), None);
        std::fs::write(ico, b"invalid icon").unwrap();
        assert_eq!(shortcut_website(id).as_deref(), Some("https://www.youtube.com/"));
        assign(r"%SystemRoot%\System32\shell32.dll");
        assert!(icon(id, 32).is_some());
        assert_eq!(shortcut_website(id), None);
        for f in [id, browser, ico, url.to_str().unwrap()] {
            std::fs::remove_file(f).unwrap();
        }
        std::fs::remove_dir(dir).unwrap();
        unsafe { CoUninitialize() };
    }
    #[test]
    fn a_shortcut_with_arguments_does_not_own_the_program() {
        let a = |n: &str, t: &str| App { id: n.into(), name: n.into(), target: t.into(), ..Default::default() };
        let cmd = format!("{}\\system32\\cmd.exe", std::env::var("SystemRoot").unwrap());
        let v = own_targets(vec![(a("Build prompt", &cmd), true), (a("Mail", r"C:\B\brave.exe"), true), (a("Brave", r"C:\B\brave.exe"), false), (a("Discord", r"C:\D\Update.exe"), true)]);
        assert_eq!(v.iter().map(|a| a.target.is_empty()).collect::<Vec<_>>(), [true, true, false, false]);
    }
    #[test]
    fn programs_with_and_without_an_icon() {
        assert!(has_icon(&format!("{}\\explorer.exe", std::env::var("SystemRoot").unwrap())));
        assert!(!has_icon(&std::env::current_exe().unwrap().to_string_lossy()), "tests are built without one");
    }
    #[test]
    fn dir_watcher_hears_added_and_removed_shortcuts() {
        use std::sync::mpsc::channel;
        use std::time::Duration;
        use windows::Win32::System::Threading::SetEvent;
        let dir = std::env::temp_dir().join(format!("smooth-apps-watch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let stop = unsafe { CreateEventW(None, true, false, None) }.unwrap();
        let stop_raw = stop.0 as isize;
        let (tx, rx) = channel();
        let (ready_tx, ready_rx) = channel();
        let watch_dir = dir.clone();
        let handle = std::thread::spawn(move || {
            let src = Source::dir(&watch_dir, true).unwrap();
            let _ = ready_tx.send(());
            wait_loop(
                vec![src],
                Some(HANDLE(stop_raw as _)),
                std::sync::Arc::new(move |()| {
                    let _ = tx.send(());
                }),
            );
        });
        ready_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let file = dir.join("demo.lnk");
        std::fs::write(&file, b"x").unwrap();
        assert!(rx.recv_timeout(Duration::from_secs(2)).is_ok(), "adding a shortcut notifies");
        while rx.try_recv().is_ok() {}
        std::fs::remove_file(&file).unwrap();
        assert!(rx.recv_timeout(Duration::from_secs(2)).is_ok(), "removing a shortcut notifies");
        unsafe {
            let _ = SetEvent(stop);
        }
        handle.join().unwrap();
        unsafe {
            let _ = CloseHandle(stop);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn a_shortcut_keeps_its_arguments() {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let windows = std::env::var("SystemRoot").unwrap();
        let at = std::env::temp_dir().join(format!("smooth-arguments-{}.lnk", std::process::id()));
        write_link(&at, &format!(r"{windows}\System32\cmd.exe"), r#"/k dir "%SystemRoot%\Fonts""#, "").unwrap();
        let (target, args) = behind(&at.to_string_lossy());
        let _ = std::fs::remove_file(&at);
        assert_eq!(target.to_lowercase(), format!(r"{windows}\System32\cmd.exe").to_lowercase());
        assert_eq!(args, format!(r#"/k dir "{windows}\Fonts""#));
    }
}
