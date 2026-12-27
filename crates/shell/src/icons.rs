//! Where pictures come from. A key is an app id, a path, or one of these prefixes.
use smooth_platform::image::Pixels;
use smooth_platform::{apps, image, web, wins};
use std::path::Path;
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

/// Pixels of an app icon; depends on how fine the screens are.
pub static SIZE: AtomicI32 = AtomicI32::new(64);

/// Pictures that came with notifications.
pub const FACE: &str = "face:";

/// Pictures to look at closely: only a few of them are kept.
pub const BIG: &str = "big:";

pub fn site_candidate(key: &str) -> bool {
    key.starts_with("https://") || key.starts_with("http://") || (key.get(1..3) == Some(":\\") && Path::new(key).extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")))
}

/// Only an explicit pin can cause a site request. Search results, previews,
/// notification senders and files in the clipboard all use the local loader.
pub fn pinned_site(cfg: &smooth_core::config::Config, key: &str) -> bool {
    let bar = &cfg.bar;
    cfg.feeds.site_icons
        && site_candidate(key)
        && !bar.icons.contains_key(key)
        && (bar.pins.as_ref().is_some_and(|pins| pins.iter().any(|id| id == key)) || bar.start_pins.as_ref().is_some_and(|pins| pins.iter().any(|id| id == key)))
}

/// Called by the dedicated site worker. Use a site's name alone as the cache
/// identity and store just the decoded, scaled picture as a local PNG.
pub fn pinned_icon(key: &str, folder: &Path) -> Option<Pixels> {
    let address = if key.get(1..3) == Some(":\\") { apps::shortcut_website(key)? } else { key.to_owned() };
    let host = web::icon_host(&address)?;
    cached_icon(folder, &host, |host| web::site_icon(host, 96))
}

fn cached_icon(folder: &Path, host: &str, fetch: impl FnOnce(&str) -> Option<Pixels>) -> Option<Pixels> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    use std::io::Read;
    let mut hash = DefaultHasher::new();
    host.hash(&mut hash);
    let path = folder.join(format!("{:016x}.png", hash.finish()));
    if let Ok(f) = std::fs::File::open(&path) {
        let mut bytes = Vec::new();
        if f.take(512 * 1024 + 1).read_to_end(&mut bytes).is_ok() {
            if let Some(icon) = image::decode_site_icon(&bytes, 96) {
                return Some(icon);
            }
        }
    }
    let icon = fetch(host)?;
    let tmp = path.with_extension("tmp");
    if std::fs::create_dir_all(folder).is_ok() && image::save_png(&tmp, &icon).is_ok() {
        let _ = std::fs::rename(tmp, path);
    }
    Some(icon)
}

/// Slow; runs on a worker thread. `window` is one of the app's, if it has any.
pub fn load(key: &str, window: Option<isize>) -> Option<Pixels> {
    if let Some(p) = key.strip_prefix("preview:") {
        return apps::preview(p, 256);
    }
    if let Some(p) = key.strip_prefix(BIG) {
        return image::load(p, crate::jobs::BIG).ok().or_else(|| apps::preview(p, 256));
    }
    if let Some(p) = key.strip_prefix("wall:") {
        return image::load(p, 280).ok();
    }
    if let Some(p) = key.strip_prefix(FACE) {
        return image::load(p, 128).ok();
    }
    if key.starts_with("tray:") || key.is_empty() || apps::website_name(key).is_some() {
        return None;
    }
    let ext = std::path::Path::new(key).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    // An icon chosen by the user.
    if key.contains(":\\") && ["png", "jpg", "jpeg", "ico", "webp", "bmp"].contains(&ext.as_str()) {
        return image::load(key, 96).ok();
    }
    // Without an icon in the program Windows would only give a blank one.
    let own = window.filter(|_| ext == "exe" && !apps::has_icon(key)).and_then(wins::icon);
    own.or_else(|| apps::icon(key, SIZE.load(Relaxed))).or_else(|| apps::sender_icon(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_require_explicit_pins_and_respect_overrides_and_opt_out() {
        let mut cfg = smooth_core::config::Config::default();
        let site = "https://www.youtube.com/watch?v=private";
        let shortcut = r"C:\apps\Youtube.LNK";
        assert!(!pinned_site(&cfg, site));
        assert!(load(site, None).is_none());
        cfg.bar.pins = Some(vec![site.into(), "paint".into()]);
        assert!(pinned_site(&cfg, site));
        assert!(!pinned_site(&cfg, "paint"));
        assert!(!pinned_site(&cfg, shortcut));
        cfg.bar.start_pins = Some(vec![shortcut.into()]);
        assert!(pinned_site(&cfg, shortcut));
        cfg.bar.icons.insert(site.into(), "user.ico".into());
        assert!(!pinned_site(&cfg, site));
        cfg.feeds.site_icons = false;
        assert!(!pinned_site(&cfg, shortcut));
    }

    #[test]
    fn cached_icons_do_not_need_the_network() {
        use windows::Win32::System::Com::*;
        let _guard = crate::GRAPHICS_TEST.lock().unwrap();
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap() };
        let folder = std::env::temp_dir().join(format!("smooth-icon-cache-{}", std::process::id()));
        std::fs::create_dir(&folder).unwrap();
        let icon = Pixels { w: 4, h: 4, bgra: [20, 100, 220, 255].repeat(16) };
        let host = "site.example.com";
        assert!(cached_icon(&folder, host, |_| Some(icon.clone())).is_some());
        let cached = cached_icon(&folder, host, |_| panic!("cache should satisfy second lookup")).unwrap();
        assert_eq!(cached.bgra, icon.bgra);
        let entry = std::fs::read_dir(&folder).unwrap().next().unwrap().unwrap().path();
        assert_eq!(entry.extension().unwrap(), "png");
        std::fs::remove_file(entry).unwrap();
        std::fs::remove_dir(folder).unwrap();
        unsafe { CoUninitialize() };
    }
}
