//! Local video proxy for the read-only preview (ui/videoproxy.py). The WebView page cannot send
//! the Referer the 超星 video CDN wants, so the page and the video are served from 127.0.0.1 and
//! the proxy forwards with that Referer, passing Range through so the <video> can stream and seek.
//! Only registered addresses on *.chaoxing.com / *.cldisk.com are served, each under a random
//! token: not an open proxy. Each address is tried with the system proxy, then directly; refused
//! or unreachable → the next address; all failed → `on_problem(url, status, reason)`.

use once_cell::sync::Lazy;
use parking_lot::Mutex;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

pub const REFERER: &str = "https://mooc1.chaoxing.com/ananas/modules/video/index.html?v=2025-0725-1842";
pub const USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/118.0.0.0 Safari/537.36";
const PASS_REQUEST: [&str; 3] = ["range", "if-range", "accept"];
const PASS_RESPONSE: [&str; 6] = [
    "content-type",
    "content-length",
    "content-range",
    "accept-ranges",
    "last-modified",
    "etag",
];
pub const REFUSED: [u16; 4] = [401, 403, 404, 410];
const MAX_ENTRIES: usize = 32;
const HOSTS: [&str; 2] = ["chaoxing.com", "cldisk.com"];

pub fn allowed(url: &str) -> bool {
    let Ok(u) = url::Url::parse(url) else { return false };
    let host = u.host_str().unwrap_or("").to_lowercase();
    (u.scheme() == "http" || u.scheme() == "https") && HOSTS.iter().any(|h| host == *h || host.ends_with(&format!(".{h}")))
}

type Problem = Box<dyn Fn(String, u16, String) + Send + Sync>;

struct State {
    port: u16,
    urls: VecDeque<(String, Vec<String>)>,
    pages: VecDeque<(String, Vec<u8>)>,
    on_problem: Option<std::sync::Arc<Problem>>,
}

static STATE: Lazy<Mutex<State>> = Lazy::new(|| {
    Mutex::new(State {
        port: 0,
        urls: VecDeque::new(),
        pages: VecDeque::new(),
        on_problem: None,
    })
});

fn token() -> String {
    let mut b = [0u8; 12];
    for x in b.iter_mut() {
        *x = rand_byte();
    }
    base64_url(&b)
}

fn rand_byte() -> u8 {
    (xxt_core::util::rand_i64(0, 255)) as u8
}

fn base64_url(b: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for chunk in b.chunks(3) {
        let n = (chunk[0] as u32) << 16 | (*chunk.get(1).unwrap_or(&0) as u32) << 8 | *chunk.get(2).unwrap_or(&0) as u32;
        for i in 0..(chunk.len() + 1) {
            out.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}

pub fn set_on_problem(f: impl Fn(String, u16, String) + Send + Sync + 'static) {
    STATE.lock().on_problem = Some(std::sync::Arc::new(Box::new(f)));
}

fn start() -> u16 {
    let mut st = STATE.lock();
    if st.port != 0 {
        return st.port;
    }
    let Ok(listener) = TcpListener::bind("127.0.0.1:0") else { return 0 };
    st.port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
    std::thread::Builder::new()
        .name("video-proxy".into())
        .spawn(move || {
            for conn in listener.incoming().flatten() {
                std::thread::spawn(move || {
                    let _ = serve(conn);
                });
            }
        })
        .ok();
    st.port
}

/// Local address for one video (its addresses tried in order). None: no allowed address.
pub fn register(sources: &[String]) -> Option<String> {
    let mut usable: Vec<String> = Vec::new();
    for s in sources {
        if !s.is_empty() && allowed(s) && !usable.contains(s) {
            usable.push(s.clone());
        }
    }
    if usable.is_empty() {
        return None;
    }
    let port = start();
    let t = token();
    let mut st = STATE.lock();
    st.urls.push_back((t.clone(), usable));
    while st.urls.len() > MAX_ENTRIES {
        st.urls.pop_front();
    }
    Some(format!("http://127.0.0.1:{port}/v/{t}"))
}

/// Serve a page from the proxy (same 127.0.0.1 origin as the videos).
pub fn register_page(html: &str) -> String {
    let port = start();
    let t = token();
    let mut st = STATE.lock();
    st.pages.push_back((t.clone(), html.as_bytes().to_vec()));
    while st.pages.len() > MAX_ENTRIES {
        st.pages.pop_front();
    }
    format!("http://127.0.0.1:{port}/p/{t}")
}

fn lookup(path: &str) -> Option<Vec<String>> {
    let t = path.get(3..)?.split(['?', '#']).next()?;
    STATE.lock().urls.iter().find(|(k, _)| k == t).map(|(_, v)| v.clone())
}

fn promote(path: &str, working: &str) {
    let Some(t) = path.get(3..).and_then(|p| p.split(['?', '#']).next()) else {
        return;
    };
    let mut st = STATE.lock();
    if let Some((_, urls)) = st.urls.iter_mut().find(|(k, _)| k == t) {
        if urls.first().map(String::as_str) != Some(working) {
            if let Some(i) = urls.iter().position(|u| u == working) {
                let u = urls.remove(i);
                urls.insert(0, u);
            }
        }
    }
}

fn report(url: &str, status: u16, reason: &str) {
    let cb = STATE.lock().on_problem.clone();
    if let Some(cb) = cb {
        cb(url.to_string(), status, reason.to_string());
    }
}

fn simple(conn: &mut TcpStream, status: u16, text: &str, ctype: &str, body: &[u8], head: bool) -> std::io::Result<()> {
    write!(
        conn,
        "HTTP/1.1 {status} {text}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    if !head {
        conn.write_all(body)?;
    }
    conn.flush()
}

static AGENTS: Lazy<[ureq::Agent; 2]> = Lazy::new(|| {
    let make = |proxy: Option<String>| {
        xxt_core::http::build_agent(&xxt_core::http::ClientOptions {
            proxy,
            verify: true,
            timeout: Some((Duration::from_secs(20), Duration::from_secs(20))),
            ..Default::default()
        })
    };
    [make(None), make(Some(String::new()))]
});

fn serve(mut conn: TcpStream) -> std::io::Result<()> {
    conn.set_read_timeout(Some(Duration::from_secs(30)))?;
    let mut reader = BufReader::new(conn.try_clone()?);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("").to_string();
    let mut headers: Vec<(String, String)> = Vec::new();
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h)? == 0 || h.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            headers.push((k.trim().to_lowercase(), v.trim().to_string()));
        }
    }
    let head = method == "HEAD";
    if method != "GET" && !head {
        return simple(&mut conn, 405, "Method Not Allowed", "text/plain", b"", head);
    }
    if let Some(rest) = path.strip_prefix("/p/") {
        let t = rest.split(['?', '#']).next().unwrap_or("").to_string();
        let page = STATE.lock().pages.iter().find(|(k, _)| *k == t).map(|(_, v)| v.clone());
        return match page {
            Some(p) => simple(&mut conn, 200, "OK", "text/html; charset=utf-8", &p, head),
            None => simple(&mut conn, 404, "Not Found", "text/plain", b"", head),
        };
    }
    if path.starts_with("/f/") {
        if let Some(urls) = lookup(&path) {
            report(&urls[0], 0, "页面多次加载失败");
        }
        return simple(&mut conn, 204, "No Content", "text/plain", b"", true);
    }
    if !path.starts_with("/v/") {
        return simple(&mut conn, 404, "Not Found", "text/plain", b"", head);
    }
    let Some(urls) = lookup(&path) else {
        return simple(&mut conn, 404, "Not Found", "text/plain", b"", head);
    };
    let (mut last_status, mut last_reason) = (502u16, String::new());
    let mut opened = None;
    'outer: for url in &urls {
        let mut reasons = Vec::new();
        // tests: the mock 超星 (debug builds only set an origin)
        let target = &xxt_core::http::test_origin::rewrite(url);
        for agent in AGENTS.iter() {
            let mut req = if head { agent.head(target) } else { agent.get(target) }
                .header("Referer", REFERER)
                .header("User-Agent", USER_AGENT);
            for (k, v) in &headers {
                if PASS_REQUEST.contains(&k.as_str()) {
                    req = req.header(k.as_str(), v.as_str());
                }
            }
            match req.call() {
                Err(e) => reasons.push(e.to_string().chars().take(80).collect::<String>()),
                Ok(resp) => {
                    let status = resp.status().as_u16();
                    if REFUSED.contains(&status) || status >= 500 {
                        last_status = status;
                        last_reason = format!("HTTP {status}");
                        continue 'outer;
                    }
                    promote(&path, url);
                    opened = Some(resp);
                    break 'outer;
                }
            }
        }
        last_status = 502;
        last_reason = reasons.join("；");
    }
    let Some(resp) = opened else {
        let code = if REFUSED.contains(&last_status) { last_status } else { 502 };
        report(&urls[0], code, &last_reason);
        return simple(&mut conn, code, "Upstream Error", "text/plain", b"", head);
    };
    let status = resp.status();
    let mut out = format!("HTTP/1.1 {} {}\r\n", status.as_u16(), status.canonical_reason().unwrap_or(""));
    for name in PASS_RESPONSE {
        if let Some(v) = resp.headers().get(name).and_then(|v| v.to_str().ok()) {
            out.push_str(&format!("{name}: {v}\r\n"));
        }
    }
    out.push_str("Connection: close\r\n\r\n");
    conn.write_all(out.as_bytes())?;
    if head {
        return Ok(());
    }
    let mut body = resp.into_body();
    let mut r = body.as_reader();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = match r.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        if conn.write_all(&buf[..n]).is_err() {
            break; // the <video> closed or seeked: normal
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_chaoxing_hosts() {
        assert!(allowed("https://s1.cldisk.com/a.mp4"));
        assert!(allowed("http://mooc1.chaoxing.com/x"));
        assert!(!allowed("https://evilchaoxing.com/x"));
        assert!(!allowed("file:///c:/x"));
        assert!(register(&["https://example.com/a.mp4".into()]).is_none());
    }

    #[test]
    fn pages_and_unknown_tokens() {
        let page = register_page("<p>hi</p>");
        let get = |url: &str| {
            let u = url::Url::parse(url).unwrap();
            let mut s = TcpStream::connect(("127.0.0.1", u.port().unwrap())).unwrap();
            write!(s, "GET {} HTTP/1.1\r\nHost: x\r\n\r\n", u.path()).unwrap();
            let mut t = String::new();
            s.read_to_string(&mut t).unwrap();
            t
        };
        let r = get(&page);
        assert!(r.starts_with("HTTP/1.1 200") && r.ends_with("<p>hi</p>"), "{r}");
        let port = url::Url::parse(&page).unwrap().port().unwrap();
        assert!(get(&format!("http://127.0.0.1:{port}/v/nope")).starts_with("HTTP/1.1 404"));
    }

    /// A fake video CDN on 127.0.0.1 (reached through `test_origin`): refuses without 超星's
    /// Referer, answers ranges with 206, `gone.mp4` is 404. Returns (origin, requests seen).
    fn fake_cdn() -> (String, std::sync::Arc<Mutex<Vec<String>>>) {
        let seen = std::sync::Arc::new(Mutex::new(Vec::new()));
        let s2 = seen.clone();
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
        std::thread::spawn(move || {
            for mut c in l.incoming().flatten() {
                let mut r = BufReader::new(c.try_clone().unwrap());
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                let path = line.split_whitespace().nth(1).unwrap_or("").to_string();
                let (mut referer, mut range) = (String::new(), String::new());
                loop {
                    let mut h = String::new();
                    if r.read_line(&mut h).unwrap_or(0) == 0 || h.trim().is_empty() {
                        break;
                    }
                    let (k, v) = h.split_once(':').unwrap_or(("", ""));
                    match k.trim().to_lowercase().as_str() {
                        "referer" => referer = v.trim().to_string(),
                        "range" => range = v.trim().to_string(),
                        _ => {}
                    }
                }
                s2.lock().push(path.clone());
                let body = b"0123456789";
                let reply = if referer != REFERER {
                    "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string()
                } else if path.ends_with("gone.mp4") {
                    "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string()
                } else if range == "bytes=2-5" {
                    "HTTP/1.1 206 Partial Content\r\nContent-Type: video/mp4\r\nContent-Range: bytes 2-5/10\r\nAccept-Ranges: bytes\r\nContent-Length: 4\r\nConnection: close\r\n\r\n2345".to_string()
                } else {
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: video/mp4\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        std::str::from_utf8(body).unwrap()
                    )
                };
                let _ = c.write_all(reply.as_bytes());
            }
        });
        (origin, seen)
    }

    fn fetch(url: &str, range: Option<&str>) -> String {
        let u = url::Url::parse(url).unwrap();
        let mut s = TcpStream::connect(("127.0.0.1", u.port().unwrap())).unwrap();
        let extra = range.map(|r| format!("Range: {r}\r\n")).unwrap_or_default();
        write!(s, "GET {} HTTP/1.1\r\nHost: x\r\n{extra}\r\n", u.path()).unwrap();
        let mut t = String::new();
        s.read_to_string(&mut t).unwrap();
        t
    }

    /// test_videoproxy.py: forwards with 超星's Referer, passes Range through, moves to the next
    /// address when one is refused and remembers the working one, reports when all fail.
    #[test]
    fn forwards_with_referer_ranges_and_falls_back() {
        let (origin, seen) = fake_cdn();
        xxt_core::http::test_origin::set(Some(&origin));
        let problems = std::sync::Arc::new(Mutex::new(Vec::<(String, u16)>::new()));
        let p2 = problems.clone();
        set_on_problem(move |url, status, _| p2.lock().push((url, status)));

        let local = register(&["https://s1.cldisk.com/gone.mp4".into(), "https://s2.cldisk.com/v.mp4".into()]).unwrap();
        let r = fetch(&local, None);
        assert!(r.starts_with("HTTP/1.1 200") && r.ends_with("0123456789"), "{r}");
        assert!(
            seen.lock().iter().any(|p| p == "/s1.cldisk.com/gone.mp4"),
            "the first address was tried"
        );
        // the working address is now first: the refused one is not asked again
        seen.lock().clear();
        let r = fetch(&local, Some("bytes=2-5"));
        assert!(r.starts_with("HTTP/1.1 206"), "{r}");
        assert!(
            r.to_lowercase().contains("content-range: bytes 2-5/10") && r.ends_with("2345"),
            "{r}"
        );
        assert_eq!(seen.lock().first().map(String::as_str), Some("/s2.cldisk.com/v.mp4"));
        assert!(problems.lock().is_empty(), "one address worked: nothing to report");

        // every address refused: the page gets the status and the window is told once
        let dead = register(&["https://s1.cldisk.com/gone.mp4".into()]).unwrap();
        assert!(fetch(&dead, None).starts_with("HTTP/1.1 404"));
        assert_eq!(problems.lock().as_slice(), &[("https://s1.cldisk.com/gone.mp4".to_string(), 404)]);
        // the page gave up (/f/): reported with status 0, answered 204
        let port = url::Url::parse(&local).unwrap().port().unwrap();
        let token = url::Url::parse(&local).unwrap().path()[3..].to_string();
        assert!(fetch(&format!("http://127.0.0.1:{port}/f/{token}"), None).starts_with("HTTP/1.1 204"));
        assert_eq!(problems.lock().last().unwrap().1, 0);
        // hosts that only look like 超星's are never registered
        assert!(register(&["https://chaoxing.com.evil.io/v.mp4".into(), "https://evilcldisk.com/v.mp4".into()]).is_none());
        xxt_core::http::test_origin::set(None);
    }
}
