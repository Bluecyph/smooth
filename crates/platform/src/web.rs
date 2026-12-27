//! Fetching documents, and new versions of the program.
use std::ffi::c_void;
use windows::core::*;
use windows::Win32::Foundation::E_INVALIDARG;
use windows::Win32::Networking::WinHttp::*;

struct Handle(*mut c_void);
impl Handle {
    fn new(p: *mut c_void) -> Result<Handle> {
        if p.is_null() {
            Err(Error::from_thread())
        } else {
            Ok(Handle(p))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

const LIMIT: usize = 8 << 20;

pub fn get(url: &str) -> Result<String> {
    fetch(url, LIMIT, |_| {}).map(|b| String::from_utf8_lossy(&b).into_owned())
}
/// The server has answered that there is no such thing.
pub fn missing(e: &Error) -> bool {
    e.code() == status(404)
}
fn status(code: u32) -> HRESULT {
    HRESULT(0x8019_0000u32 as i32 | code as i32)
}

/// Not more than about `limit` bytes. `so_far` hears how many there are.
pub fn fetch(url: &str, limit: usize, so_far: impl FnMut(usize)) -> Result<Vec<u8>> {
    request(url, limit, so_far, false)
}

/// Only conventional HTTPS icon paths. Keep the original page, query, cookies
/// and authentication out of the request, including when a server redirects.
pub fn site_icon(host: &str, px: u32) -> Option<crate::image::Pixels> {
    use std::net::ToSocketAddrs;
    if !public_name(host) {
        return None;
    }
    let addresses = (host, 443).to_socket_addrs().ok()?;
    let mut found = false;
    for addr in addresses {
        if !public_address(addr.ip()) {
            return None;
        }
        found = true;
    }
    if !found {
        return None;
    }
    for path in ["/favicon.ico", "/apple-touch-icon.png"] {
        match request(&format!("https://{host}{path}"), 512 * 1024, |_| {}, true) {
            Ok(bytes) => {
                if let Some(icon) = crate::image::decode_site_icon(&bytes, px) {
                    return Some(icon);
                }
            }
            Err(e) if missing(&e) || (300..400).any(|c| e.code() == status(c)) => continue,
            Err(_) => break,
        }
    }
    None
}

/// Return only the name that may be contacted, never the path the user pinned.
pub fn icon_host(address: &str) -> Option<String> {
    let normalized = crate::apps::web_url(address)?;
    let (scheme, rest) = normalized.split_once("://")?;
    let authority = rest.split_once('/')?.0;
    let host = authority.strip_suffix(if scheme == "http" { ":80" } else { ":443" }).unwrap_or(authority).trim_end_matches('.');
    // The bare YouTube host redirects to its canonical www name.
    let host = if host == "youtube.com" { "www.youtube.com" } else { host };
    public_name(host).then(|| host.to_owned())
}

fn public_name(host: &str) -> bool {
    let Some((_, last)) = host.rsplit_once('.') else { return false };
    host.len() <= 253
        && host.split('.').all(|s| !s.is_empty() && s.len() <= 63 && !s.starts_with('-') && !s.ends_with('-') && s.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-'))
        && last.bytes().any(|c| c.is_ascii_lowercase())
        && !matches!(last, "local" | "internal" | "localhost" | "localdomain" | "lan" | "home" | "arpa" | "test" | "invalid" | "example" | "onion" | "corp")
}
fn public_address(ip: std::net::IpAddr) -> bool {
    use std::net::IpAddr;
    match ip {
        IpAddr::V4(v) => {
            let [a, b, ..] = v.octets();
            a != 0 && a < 224 && !v.is_private() && !v.is_loopback() && !v.is_link_local() && !v.is_documentation() && !(a == 100 && (64..=127).contains(&b)) && !(a == 198 && (b == 18 || b == 19))
        }
        IpAddr::V6(v) => {
            let [a, b, ..] = v.segments();
            (a & 0xe000) == 0x2000 && (a, b) != (0x2001, 0xdb8) && (a & 0xfff0) != 0x3ff0
        }
    }
}

fn request(url: &str, limit: usize, mut so_far: impl FnMut(usize), icon: bool) -> Result<Vec<u8>> {
    unsafe {
        let wide: Vec<u16> = url.encode_utf16().collect();
        // A length of 0 tells WinHTTP to look for a terminating NUL, which wide does not have.
        if wide.is_empty() {
            return Err(E_INVALIDARG.into());
        }
        let mut u = URL_COMPONENTS { dwStructSize: size_of::<URL_COMPONENTS>() as u32, dwHostNameLength: u32::MAX, dwUrlPathLength: u32::MAX, ..Default::default() };
        WinHttpCrackUrl(&wide, 0, &mut u)?;
        // Nothing the shell fetches has a reason to travel unencrypted.
        if u.nScheme != WINHTTP_INTERNET_SCHEME_HTTPS {
            return Err(E_INVALIDARG.into());
        }
        let host = HSTRING::from_wide(std::slice::from_raw_parts(u.lpszHostName.0, u.dwHostNameLength as usize));
        // SAFETY: the host pointer lies inside wide, which outlives this block.
        let after = u.lpszHostName.0.offset_from(wide.as_ptr()) as usize + u.dwHostNameLength as usize;
        let path = HSTRING::from_wide(&request_path(&wide[after..]));
        let agent = HSTRING::from(concat!("Smooth/", env!("CARGO_PKG_VERSION")));
        let s = Handle::new(WinHttpOpen(&agent, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        if icon {
            WinHttpSetTimeouts(s.0, 2500, 2500, 2500, 3500)?;
        } else {
            WinHttpSetTimeouts(s.0, 5000, 5000, 5000, 10000)?;
        }
        // No compression: with it, reading fails on some machines, and the documents are small.
        let c = Handle::new(WinHttpConnect(s.0, &host, u.nPort, 0))?;
        let r = Handle::new(WinHttpOpenRequest(c.0, w!("GET"), &path, None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        if icon {
            let disabled = WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION;
            WinHttpSetOption(Some(r.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&disabled.to_ne_bytes()))?;
            WinHttpSetOption(Some(r.0), WINHTTP_OPTION_AUTOLOGON_POLICY, Some(&WINHTTP_AUTOLOGON_SECURITY_LEVEL_HIGH.to_ne_bytes()))?;
        }
        WinHttpSendRequest(r.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut())?;
        let (mut code, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut())?;
        if code != 200 {
            return Err(Error::new(status(code), format!("HTTP {code}")));
        }
        let mut out = vec![];
        let mut b = [0u8; 16384];
        loop {
            let mut n = 0;
            WinHttpReadData(r.0, b.as_mut_ptr() as _, b.len() as u32, &mut n)?;
            if n == 0 || out.len() > limit {
                break;
            }
            if icon && out.len() + n as usize > limit {
                return Err(E_INVALIDARG.into());
            }
            out.extend_from_slice(&b[..n as usize]);
            so_far(out.len());
        }
        Ok(out)
    }
}

/// What follows the host in a URL, as the path of a request: `:port` is dropped, a missing path
/// becomes `/` (also before a query), and the `#fragment` is never sent.
fn request_path(rest: &[u16]) -> Vec<u16> {
    let rest = rest.strip_prefix(&[b':' as u16]).map_or(rest, |r| {
        let n = r.iter().take_while(|c| (b'0' as u16..=b'9' as u16).contains(c)).count();
        &r[n..]
    });
    let rest = &rest[..rest.iter().position(|c| *c == b'#' as u16).unwrap_or(rest.len())];
    let mut out = vec![];
    if rest.first() != Some(&(b'/' as u16)) {
        out.push(b'/' as u16);
    }
    out.extend_from_slice(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn path(s: &str) -> String {
        String::from_utf16(&request_path(&s.encode_utf16().collect::<Vec<_>>())).unwrap()
    }
    #[test]
    fn a_missing_path_is_the_root() {
        assert_eq!(path(""), "/");
        assert_eq!(path("?ics=1"), "/?ics=1");
        assert_eq!(path(":8443"), "/");
        assert_eq!(path(":8443?x=1#f"), "/?x=1");
    }
    #[test]
    fn paths_stay_and_fragments_go() {
        assert_eq!(path("/a/b?x=1#frag"), "/a/b?x=1");
        assert_eq!(path(":443/cal.ics#top"), "/cal.ics");
    }
    #[test]
    fn only_https_is_fetched() {
        assert!(fetch("http://example.com/a", 10, |_| {}).is_err());
        assert!(fetch("", 10, |_| {}).is_err());
    }
    #[test]
    fn website_icons_use_only_the_validated_host() {
        assert_eq!(icon_host("https://YouTube.com/watch?v=123#abc").as_deref(), Some("www.youtube.com"));
        assert_eq!(icon_host("https://WWW.Example.COM:443/private?q=secret").as_deref(), Some("www.example.com"));
        assert_eq!(icon_host("http://a.b.example.com:80").as_deref(), Some("a.b.example.com"));
        for url in [
            "file:///C:/example",
            "http://localhost:8080",
            "http://127.0.0.1",
            "http://[::1]/",
            "https://router.lan",
            "https://user@example.com/",
            "https://host.internal/",
            "https://example.com:5555/",
            "https://dev/",
            "https://example.com\\@localhost/",
        ] {
            assert_eq!(icon_host(url), None, "{url}");
        }
        for addr in ["0.0.0.0", "127.0.0.1", "192.168.0.1", "172.18.0.3", "10.0.0.1", "100.64.0.5", "169.254.169.254", "::1", "fd00::2", "fe80::1", "::ffff:127.0.0.1"] {
            assert!(!public_address(addr.parse().unwrap()), "{addr}");
        }
    }
}
