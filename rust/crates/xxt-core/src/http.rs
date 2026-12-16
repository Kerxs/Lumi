//! HTTP for everything that talks to 超星 and the answer services.
//!
//! [`Session`]: one shared cookie jar and connection pool,
//! browser headers, (connect 10 s, read 20 s) timeouts, and retries with backoff for connection
//! failures and 502/503/504 (GET only for statuses and read failures, like urllib3's Retry).

use once_cell::sync::Lazy;
use parking_lot::RwLock;
use serde_json::Value;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};
use ureq::http;

pub const CHROME_UA: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/118.0.0.0 Safari/537.36";

pub fn browser_headers() -> Vec<(String, String)> {
    vec![
        ("User-Agent".into(), CHROME_UA.into()),
        (
            "sec-ch-ua".into(),
            r#""Chromium";v="118", "Google Chrome";v="118", "Not=A?Brand";v="99""#.into(),
        ),
        ("sec-ch-ua-mobile".into(), "?0".into()),
        ("sec-ch-ua-platform".into(), r#""Windows""#.into()),
    ]
}

#[derive(Debug, thiserror::Error)]
pub enum HttpError {
    /// Connection-level failure (no network, refused, reset, timeout): wait for the network.
    #[error("网络错误: {0}")]
    Network(String),
    #[error("请求错误: {0}")]
    Other(String),
}

impl HttpError {
    pub fn is_network(&self) -> bool {
        matches!(self, HttpError::Network(_))
    }
    /// The encrypted connection failed (proxy, packet capture, antivirus HTTPS scanning, clock).
    pub fn is_tls(&self) -> bool {
        match self {
            HttpError::Other(m) | HttpError::Network(m) => {
                let l = m.to_lowercase();
                l.starts_with("tls:") || l.contains("rustls") || l.contains("certificate") || l.contains("handshake")
            }
        }
    }
    pub fn is_timeout(&self) -> bool {
        matches!(self, HttpError::Network(m) if m.contains("timeout") || m.contains("超时"))
    }
}

fn classify(e: ureq::Error) -> HttpError {
    match e {
        ureq::Error::Timeout(t) => HttpError::Network(format!("timeout ({t})")),
        ureq::Error::HostNotFound => HttpError::Network("host not found".into()),
        ureq::Error::ConnectionFailed => HttpError::Network("connection failed".into()),
        ureq::Error::Io(io) => HttpError::Network(format!("io: {io}")),
        ureq::Error::Protocol(p) => HttpError::Network(format!("protocol: {p}")),
        ureq::Error::Tls(t) => HttpError::Other(format!("tls: {t}")),
        other => HttpError::Other(other.to_string()),
    }
}

#[derive(Debug, Clone)]
pub struct Response {
    pub status: u16,
    pub url: String,
    pub headers: BTreeMap<String, String>,
    pub body: Vec<u8>,
}

impl Response {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
    pub fn json(&self) -> Option<Value> {
        serde_json::from_slice(&self.body).ok()
    }
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(&name.to_lowercase()).map(String::as_str)
    }
    pub fn ok(&self) -> bool {
        self.status == 200
    }
}

/// Called with the bytes read so far while a response body arrives (the hot fix download bar).
#[derive(Clone, Default)]
pub struct Progress(pub Option<std::sync::Arc<dyn Fn(u64) + Send + Sync>>);

impl std::fmt::Debug for Progress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() { "Progress(..)" } else { "Progress(None)" })
    }
}

#[derive(Debug, Clone, Default)]
pub struct Request {
    pub method: String,
    pub url: String,
    pub query: Vec<(String, String)>,
    pub headers: Vec<(String, String)>,
    pub body: Option<(String, Vec<u8>)>,
    pub timeout: Option<(Duration, Duration)>,
    pub no_redirects: bool,
    /// Retry connection failures / 502-504 (true for the 超星 session).
    pub retry: Option<bool>,
    pub progress: Progress,
}

impl Request {
    pub fn get(url: impl Into<String>) -> Self {
        Request {
            method: "GET".into(),
            url: url.into(),
            ..Default::default()
        }
    }
    pub fn post(url: impl Into<String>) -> Self {
        Request {
            method: "POST".into(),
            url: url.into(),
            ..Default::default()
        }
    }
    pub fn query<K: ToString, V: ToString>(mut self, k: K, v: V) -> Self {
        self.query.push((k.to_string(), v.to_string()));
        self
    }
    pub fn queries<K: ToString, V: ToString>(mut self, items: impl IntoIterator<Item = (K, V)>) -> Self {
        for (k, v) in items {
            self.query.push((k.to_string(), v.to_string()));
        }
        self
    }
    pub fn header<K: ToString, V: ToString>(mut self, k: K, v: V) -> Self {
        self.headers.retain(|(n, _)| !n.eq_ignore_ascii_case(&k.to_string()));
        self.headers.push((k.to_string(), v.to_string()));
        self
    }
    pub fn headers(mut self, items: &[(String, String)]) -> Self {
        for (k, v) in items {
            self = self.header(k, v);
        }
        self
    }
    pub fn form<K: AsRef<str>, V: AsRef<str>>(mut self, items: impl IntoIterator<Item = (K, V)>) -> Self {
        let mut ser = url::form_urlencoded::Serializer::new(String::new());
        for (k, v) in items {
            ser.append_pair(k.as_ref(), v.as_ref());
        }
        self.body = Some(("application/x-www-form-urlencoded".into(), ser.finish().into_bytes()));
        self
    }
    pub fn json(mut self, v: &Value) -> Self {
        self.body = Some(("application/json".into(), serde_json::to_vec(v).unwrap_or_default()));
        self
    }
    pub fn timeout(mut self, connect: f64, read: f64) -> Self {
        self.timeout = Some((Duration::from_secs_f64(connect), Duration::from_secs_f64(read)));
        self
    }
    pub fn timeout_all(self, secs: f64) -> Self {
        self.timeout(secs, secs)
    }
    pub fn no_redirects(mut self) -> Self {
        self.no_redirects = true;
        self
    }
    pub fn no_retry(mut self) -> Self {
        self.retry = Some(false);
        self
    }

    /// Report the body's bytes as they arrive.
    pub fn on_progress(mut self, f: impl Fn(u64) + Send + Sync + 'static) -> Self {
        self.progress = Progress(Some(std::sync::Arc::new(f)));
        self
    }

    pub fn full_url(&self) -> String {
        if self.query.is_empty() {
            return self.url.clone();
        }
        let mut ser = url::form_urlencoded::Serializer::new(String::new());
        for (k, v) in &self.query {
            ser.append_pair(k, v);
        }
        let sep = if self.url.contains('?') { '&' } else { '?' };
        format!("{}{}{}", self.url, sep, ser.finish())
    }
}

#[derive(Clone, Default)]
pub struct ClientOptions {
    pub proxy: Option<String>,
    /// PEM certificates to trust instead of the public roots (pinned telemetry server).
    pub pinned_pem: Option<Vec<u8>>,
    pub verify: bool,
    pub default_headers: Vec<(String, String)>,
    pub timeout: Option<(Duration, Duration)>,
    pub retry: bool,
    pub count_stats: bool,
}

pub struct Client {
    agent: RwLock<ureq::Agent>,
    opts: ClientOptions,
}

/// A ureq agent configured like the client (for streaming downloads: update, video preview).
pub fn build_agent(opts: &ClientOptions) -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig};
    let mut tls = TlsConfig::builder().unversioned_rustls_crypto_provider(crypto_provider());
    if let Some(pem) = &opts.pinned_pem {
        let certs: Vec<_> = ureq::tls::parse_pem(pem)
            .filter_map(|p| match p {
                Ok(ureq::tls::PemItem::Certificate(c)) => Some(c),
                _ => None,
            })
            .collect();
        tls = tls.root_certs(RootCerts::new_with_certs(&certs));
    } else {
        tls = tls.root_certs(default_roots());
    }
    if !opts.verify && opts.pinned_pem.is_none() {
        tls = tls.disable_verification(true);
    }
    let proxy = match &opts.proxy {
        Some(p) if !p.is_empty() => ureq::Proxy::new(p).ok(),
        Some(_) => None,
        None => ureq::Proxy::try_from_env(),
    };
    let (connect, read) = opts.timeout.unwrap_or((Duration::from_secs(10), Duration::from_secs(20)));
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .tls_config(tls.build())
        .proxy(proxy)
        .timeout_connect(Some(connect))
        .timeout_recv_response(Some(read))
        .timeout_recv_body(Some(read))
        .max_redirects(10)
        .save_redirect_history(true)
        .user_agent(ureq::config::AutoHeaderValue::None)
        .build()
        .into()
}

/// Roots for ordinary HTTPS: Mozilla's list, and on Windows also the roots the system trusts.
/// Programs that intercept HTTPS on purpose (GitHub accelerators such as Watt Toolkit, antivirus
/// HTTPS scanning, company proxies) add their own root to the Windows store and browsers trust it;
/// with Mozilla's list alone every request through them failed with
/// "invalid peer certificate: UnknownIssuer" (update checks, 超星, AI services). Only adds roots:
/// everything Mozilla's list accepts is still accepted.
fn default_roots() -> ureq::tls::RootCerts {
    #[cfg(windows)]
    {
        static ROOTS: Lazy<ureq::tls::RootCerts> = Lazy::new(|| with_extra_roots(&windows_roots()));
        ROOTS.clone()
    }
    #[cfg(not(windows))]
    ureq::tls::RootCerts::WebPki
}

/// Mozilla's roots plus `extra` (DER certificates; ones rustls cannot parse are skipped).
#[cfg(any(windows, test))]
fn with_extra_roots(extra: &[Vec<u8>]) -> ureq::tls::RootCerts {
    use ureq::tls::Certificate;
    let mut certs: Vec<Certificate<'static>> = webpki_root_certs::TLS_SERVER_ROOT_CERTS
        .iter()
        .map(|c| Certificate::from_der(c.as_ref()).to_owned())
        .collect();
    certs.extend(extra.iter().map(|d| Certificate::from_der(d).to_owned()));
    ureq::tls::RootCerts::new_with_certs(&certs)
}

/// The certificates in the current user's "Trusted Root Certification Authorities" store (which
/// includes the machine's). Empty when the store cannot be opened.
#[cfg(windows)]
fn windows_roots() -> Vec<Vec<u8>> {
    use windows_sys::Win32::Security::Cryptography::{
        CertCloseStore, CertEnumCertificatesInStore, CertOpenSystemStoreW, X509_ASN_ENCODING,
    };
    let name: Vec<u16> = "ROOT\0".encode_utf16().collect();
    let mut out = Vec::new();
    // SAFETY: the store handle is checked and closed; each context is only read before the next
    // CertEnumCertificatesInStore call frees it, and the bytes are copied out.
    unsafe {
        let store = CertOpenSystemStoreW(0, name.as_ptr());
        if store.is_null() {
            return out;
        }
        let mut ctx = CertEnumCertificatesInStore(store, std::ptr::null());
        while !ctx.is_null() {
            let c = &*ctx;
            if c.dwCertEncodingType & X509_ASN_ENCODING != 0 && !c.pbCertEncoded.is_null() && c.cbCertEncoded > 0 {
                out.push(std::slice::from_raw_parts(c.pbCertEncoded, c.cbCertEncoded as usize).to_vec());
            }
            ctx = CertEnumCertificatesInStore(store, ctx);
        }
        CertCloseStore(store, 0);
    }
    out
}

/// ring (not aws-lc-rs): builds for Android without cmake / NASM.
pub fn crypto_provider() -> std::sync::Arc<rustls::crypto::CryptoProvider> {
    static P: Lazy<std::sync::Arc<rustls::crypto::CryptoProvider>> = Lazy::new(|| {
        #[allow(deprecated)]
        let p = rustls::crypto::ring::default_provider();
        std::sync::Arc::new(p)
    });
    P.clone()
}

impl Client {
    pub fn new(opts: ClientOptions) -> Self {
        Client {
            agent: RwLock::new(build_agent(&opts)),
            opts,
        }
    }

    /// Plain client (like a bare `requests.post`): system proxy unless `proxy` says otherwise
    /// (Some("") = direct), no retries.
    pub fn plain(proxy: Option<String>, verify: bool) -> Self {
        Client::new(ClientOptions {
            proxy,
            verify,
            ..Default::default()
        })
    }

    /// Drop the pooled connections (they are dead after a network change); cookies stay.
    pub fn reset_connections(&self) {
        let mut agent = self.agent.write();
        let mut saved = Vec::new();
        let all: Vec<(String, String)> = {
            let jar = agent.cookie_jar_lock();
            let _ = jar.save_json(&mut saved);
            jar.iter().map(|c| (c.name().to_string(), c.value().to_string())).collect()
        };
        let fresh = build_agent(&self.opts);
        {
            let mut jar = fresh.cookie_jar_lock();
            let _ = jar.load_json(std::io::Cursor::new(saved));
            // save_json only keeps cookies with an expiry date; the login's session cookies (and
            // the ones cookies.txt put there) have none and were lost on every network change.
            // Put them back the way cookies.txt stores them: name=value for every chaoxing.com host.
            let have: Vec<String> = jar.iter().map(|c| c.name().to_string()).collect();
            let uri: http::Uri = "https://mooc1.chaoxing.com/".parse().unwrap();
            for (k, v) in all.iter().filter(|(k, _)| !have.contains(k)) {
                if let Ok(c) = ureq::Cookie::parse(format!("{k}={v}; Domain=chaoxing.com; Path=/"), &uri) {
                    let _ = jar.insert(c, &uri);
                }
            }
        }
        *agent = fresh;
    }

    pub fn send(&self, req: Request) -> Result<Response, HttpError> {
        let started = Instant::now();
        let result = self.send_inner(&req);
        if self.opts.count_stats {
            crate::telemetry::count("net.requests");
            crate::telemetry::timing("net.cx", started.elapsed().as_secs_f64());
            if let Err(e) = &result {
                if e.is_timeout() {
                    crate::telemetry::count("net.timeout");
                }
                crate::telemetry::count("net.fail");
            }
        }
        result
    }

    fn send_inner(&self, req: &Request) -> Result<Response, HttpError> {
        let retry = req.retry.unwrap_or(self.opts.retry);
        let idempotent = req.method == "GET" || req.method == "HEAD";
        let (mut connect_left, mut read_left, mut total_left) = (6, 3, 6);
        let mut errors = 0u32;
        loop {
            let result = self.once(req);
            let again = match &result {
                Ok(r) if retry && idempotent && [502, 503, 504].contains(&r.status) && total_left > 0 => true,
                Err(HttpError::Network(m)) if retry && total_left > 0 => {
                    let connect_phase =
                        m.contains("connection failed") || m.contains("host not found") || m.contains("Connect") || m.contains("refused");
                    if connect_phase && connect_left > 0 {
                        connect_left -= 1;
                        true
                    } else if idempotent && read_left > 0 {
                        read_left -= 1;
                        true
                    } else {
                        false
                    }
                }
                _ => false,
            };
            if !again {
                return result;
            }
            total_left -= 1;
            errors += 1;
            if errors > 1 {
                let wait = (2f64.powi(errors as i32 - 1)).min(120.0);
                std::thread::sleep(Duration::from_secs_f64(wait));
            }
        }
    }

    fn once(&self, req: &Request) -> Result<Response, HttpError> {
        if crate::debugtools::offline() {
            return Err(HttpError::Network("connection failed（调试工具：已断网）".into()));
        }
        let agent = self.agent.read().clone();
        let mut builder = http::Request::builder()
            .method(req.method.as_str())
            .uri(test_origin::rewrite(&req.full_url()));
        let mut names: Vec<String> = Vec::new();
        for (k, v) in &req.headers {
            names.push(k.to_lowercase());
            builder = builder.header(k.as_str(), v.as_str());
        }
        for (k, v) in &self.opts.default_headers {
            if !names.contains(&k.to_lowercase()) {
                builder = builder.header(k.as_str(), v.as_str());
            }
        }
        let body = match &req.body {
            Some((ct, data)) => {
                if !names.contains(&"content-type".to_string()) {
                    builder = builder.header("Content-Type", ct.as_str());
                }
                data.clone()
            }
            None => Vec::new(),
        };
        let request = builder.body(body).map_err(|e| HttpError::Other(e.to_string()))?;
        let mut conf = agent.configure_request(request);
        if req.no_redirects {
            conf = conf.max_redirects(0).max_redirects_will_error(false);
        }
        if let Some((c, r)) = req.timeout {
            conf = conf
                .timeout_connect(Some(c))
                .timeout_recv_response(Some(r))
                .timeout_recv_body(Some(r));
        }
        if req.method == "POST" && req.body.is_none() {
            conf = conf.allow_non_standard_methods(false);
        }
        let request = conf.build();
        let mut resp = agent.run(request).map_err(classify)?;
        let status = resp.status().as_u16();
        let url = {
            use ureq::ResponseExt;
            test_origin::restore(&resp.get_uri().to_string())
        };
        let mut headers = BTreeMap::new();
        for (k, v) in resp.headers() {
            let key = k.as_str().to_lowercase();
            let val = v.to_str().unwrap_or("").to_string();
            headers
                .entry(key)
                .and_modify(|e: &mut String| {
                    e.push_str(", ");
                    e.push_str(&val);
                })
                .or_insert(val);
        }
        let body = match &req.progress.0 {
            None => resp
                .body_mut()
                .with_config()
                .limit(64 * 1024 * 1024)
                .read_to_vec()
                .map_err(classify)?,
            Some(report) => {
                use std::io::Read;
                let mut reader = resp.body_mut().with_config().limit(64 * 1024 * 1024).reader();
                let (mut out, mut buf) = (Vec::new(), vec![0u8; 64 * 1024]);
                loop {
                    let n = reader.read(&mut buf).map_err(|e| HttpError::Network(e.to_string()))?;
                    if n == 0 {
                        break;
                    }
                    out.extend_from_slice(&buf[..n]);
                    report(out.len() as u64);
                }
                out
            }
        };
        Ok(Response {
            status,
            url,
            headers,
            body,
        })
    }

    // ------------------------------------------------------------- cookies

    pub fn cookie(&self, name: &str) -> Option<String> {
        let agent = self.agent.read();
        let jar = agent.cookie_jar_lock();
        let v = jar.iter().find(|c| c.name() == name).map(|c| c.value().to_string());
        v
    }

    pub fn cookies(&self) -> Vec<(String, String)> {
        let agent = self.agent.read();
        let jar = agent.cookie_jar_lock();
        let mut out: Vec<(String, String)> = Vec::new();
        for c in jar.iter() {
            if let Some(slot) = out.iter_mut().find(|(n, _)| n == c.name()) {
                slot.1 = c.value().to_string();
            } else {
                out.push((c.name().to_string(), c.value().to_string()));
            }
        }
        out
    }

    /// Add cookies valid for every chaoxing.com host (like requests' domain-less cookies).
    pub fn set_cookies(&self, items: &[(String, String)]) {
        let agent = self.agent.read();
        let mut jar = agent.cookie_jar_lock();
        let uri: http::Uri = "https://mooc1.chaoxing.com/".parse().unwrap();
        for (k, v) in items {
            if k.is_empty() {
                continue;
            }
            let raw = format!("{k}={v}; Domain=chaoxing.com; Path=/");
            if let Ok(c) = ureq::Cookie::parse(raw, &uri) {
                let _ = jar.insert(c, &uri);
            }
        }
    }

    pub fn clear_cookies(&self) {
        let agent = self.agent.read();
        agent.cookie_jar_lock().clear();
    }
}

// --------------------------------------------------------------------- the 超星 session

static SESSION: Lazy<RwLock<std::sync::Arc<Client>>> = Lazy::new(|| RwLock::new(std::sync::Arc::new(new_session())));

fn new_session() -> Client {
    Client::new(ClientOptions {
        proxy: None,
        pinned_pem: None,
        verify: true,
        default_headers: browser_headers(),
        timeout: Some((Duration::from_secs(10), Duration::from_secs(20))),
        retry: true,
        count_stats: true,
    })
}

/// The shared 超星 session (cookies loaded from cookies.txt by `cookies::load_into_session`).
pub fn session() -> std::sync::Arc<Client> {
    SESSION.read().clone()
}

/// A new session for a new run (tests, the phone's second run in the same process).
pub fn reset_session() {
    *SESSION.write() = std::sync::Arc::new(new_session());
}

pub fn reset_connections() {
    session().reset_connections();
}

/// "https://host/path" with query dropped and long numeric / hex segments masked (for logs).
pub fn safe_url(raw: &str) -> String {
    let Ok(u) = url::Url::parse(raw) else {
        return "(地址无法解析)".into();
    };
    let re = regex::Regex::new(r"^(?:\d{5,}|[0-9a-fA-F]{16,})$").unwrap();
    let path: Vec<String> = u
        .path()
        .split('/')
        .map(|s| if re.is_match(s) { "*".to_string() } else { s.to_string() })
        .collect();
    let host = u.host_str().unwrap_or("");
    let port = u.port().map(|p| format!(":{p}")).unwrap_or_default();
    format!("{}://{}{}{}", u.scheme(), host, port, path.join("/"))
}

pub fn timestamp_ms() -> String {
    format!("{}", chrono::Utc::now().timestamp_millis())
}

#[cfg(test)]
mod tests {
    /// An HTTPS-intercepting program (a GitHub accelerator) answers with a certificate from its own
    /// root: refused with Mozilla's roots alone (UnknownIssuer), accepted once that root is added
    /// (on Windows it comes from the system store), and Mozilla's roots are all still there.
    #[test]
    fn extra_roots_trust_an_intercepting_proxy() {
        use std::io::{Read, Write};
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tls");
        let ca = std::fs::read(dir.join("ca.der")).unwrap();
        let leaf = rustls::pki_types::CertificateDer::from(std::fs::read(dir.join("leaf.der")).unwrap());
        let key = rustls::pki_types::PrivateKeyDer::Pkcs8(std::fs::read(dir.join("leaf.key.der")).unwrap().into());
        let config = std::sync::Arc::new(
            rustls::ServerConfig::builder_with_provider(super::crypto_provider())
                .with_safe_default_protocol_versions()
                .unwrap()
                .with_no_client_auth()
                .with_single_cert(vec![leaf], key)
                .unwrap(),
        );
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for tcp in listener.incoming().take(2).flatten() {
                let conn = rustls::ServerConnection::new(config.clone()).unwrap();
                let mut tls = rustls::StreamOwned::new(conn, tcp);
                let mut req = Vec::new();
                let mut buf = [0u8; 1024];
                while !req.windows(4).any(|w| w == b"\r\n\r\n") {
                    match tls.read(&mut buf) {
                        Ok(n) if n > 0 => req.extend_from_slice(&buf[..n]),
                        _ => break, // the refused handshake ends here
                    }
                }
                let _ = tls.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok");
                let _ = tls.flush();
            }
        });
        let get = |roots: ureq::tls::RootCerts| {
            let tls = ureq::tls::TlsConfig::builder()
                .unversioned_rustls_crypto_provider(super::crypto_provider())
                .root_certs(roots)
                .build();
            let agent: ureq::Agent = ureq::Agent::config_builder().tls_config(tls).proxy(None).build().into();
            agent.get(&format!("https://localhost:{port}/")).call().map(|r| r.status().as_u16())
        };
        let refused = get(ureq::tls::RootCerts::WebPki).unwrap_err().to_string();
        assert!(refused.contains("UnknownIssuer"), "{refused}");
        assert_eq!(get(super::with_extra_roots(std::slice::from_ref(&ca))).unwrap(), 200);

        match super::with_extra_roots(&[ca]) {
            ureq::tls::RootCerts::Specific(c) => assert_eq!(c.len(), webpki_root_certs::TLS_SERVER_ROOT_CERTS.len() + 1),
            other => panic!("{other:?}"),
        }
    }

    /// On Windows the system's roots are read (every Windows has some) and used by default.
    #[cfg(windows)]
    #[test]
    fn windows_roots_are_added_by_default() {
        assert!(!super::windows_roots().is_empty());
        match super::default_roots() {
            ureq::tls::RootCerts::Specific(c) => assert!(c.len() > webpki_root_certs::TLS_SERVER_ROOT_CERTS.len()),
            other => panic!("{other:?}"),
        }
    }

    use super::*;

    /// One shared session; cookies survive
    /// `reset_connections` (dropping dead pooled connections after a network change).
    #[test]
    fn one_session_and_cookies_survive_reset() {
        let _g = crate::testsrv::lock();
        reset_session();
        let a = session();
        assert!(std::sync::Arc::ptr_eq(&a, &session()), "the same session every time");
        a.set_cookies(&[("_uid".into(), "42".into()), ("fid".into(), "7".into())]);
        assert_eq!(session().cookie("_uid").as_deref(), Some("42"));
        reset_connections();
        assert_eq!(session().cookie("_uid").as_deref(), Some("42"));
        assert_eq!(session().cookie("fid").as_deref(), Some("7"));
        reset_session();
        assert!(session().cookie("_uid").is_none(), "a new run starts without cookies");
    }

    /// A body cut off mid-way (ChunkedEncodingError in requests) is a network error: the
    /// scheduler waits for the network instead of failing the chapter.
    #[test]
    fn cut_off_body_is_a_network_error() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for mut s in listener.incoming().flatten() {
                let mut buf = [0u8; 2048];
                let _ = s.read(&mut buf);
                let _ = s.write_all(
                    b"HTTP/1.1 200 OK
Content-Length: 1000

only a little",
                );
                // closed here, 987 bytes short
            }
        });
        let c = Client::plain(Some(String::new()), true);
        let e = c.send(Request::get(format!("http://127.0.0.1:{port}/x")).no_retry()).err().unwrap();
        assert!(e.is_network(), "{e:?}");
        let refused = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let e = c
            .send(Request::get(format!("http://127.0.0.1:{refused}/x")).no_retry())
            .err()
            .unwrap();
        assert!(e.is_network() && !e.is_tls(), "{e:?}");
    }

    /// GETs are retried on 502/503/504 (requests' Retry), POSTs are not (they may have happened).
    #[test]
    fn retries_gets_on_gateway_errors_not_posts() {
        use crate::testsrv::{Reply, Server};
        use std::sync::atomic::{AtomicUsize, Ordering};
        let n = std::sync::Arc::new(AtomicUsize::new(0));
        let n2 = n.clone();
        let srv = Server::start(move |_| {
            if n2.fetch_add(1, Ordering::SeqCst) == 0 {
                Reply::new(503, "x")
            } else {
                Reply::ok("fine")
            }
        });
        let c = Client::new(ClientOptions {
            proxy: Some(String::new()),
            verify: true,
            retry: true,
            ..Default::default()
        });
        let r = c.send(Request::get(format!("{}/g", srv.origin))).unwrap();
        assert_eq!((r.status, r.text().as_str()), (200, "fine"));
        assert_eq!(srv.hits_to("/g").len(), 2);
        n.store(0, Ordering::SeqCst);
        let r = c.send(Request::post(format!("{}/p", srv.origin)).form([("a", "1")])).unwrap();
        assert_eq!(r.status, 503);
        assert_eq!(srv.hits_to("/p").len(), 1);
    }

    #[test]
    fn safe_url_masks_ids() {
        assert_eq!(
            safe_url("https://mooc1.chaoxing.com/mooc-ans/multimedia/log/a/123456789/0123456789abcdef0123?enc=x"),
            "https://mooc1.chaoxing.com/mooc-ans/multimedia/log/a/*/*"
        );
    }

    #[test]
    fn query_encoding() {
        let r = Request::get("https://a/b").query("x", "1 2").query("y", "中");
        assert_eq!(r.full_url(), "https://a/b?x=1+2&y=%E4%B8%AD");
    }
}

/// Tests only: send every `https://<host>.chaoxing.com/…` / `cldisk.com` request to a local mock
/// server as `http://127.0.0.1:<port>/<host>/…` (and report the response URL the original way).
#[doc(hidden)]
pub mod test_origin {
    use parking_lot::RwLock;

    static ORIGIN: RwLock<Option<String>> = RwLock::new(None);

    /// `Some("http://127.0.0.1:<port>")` or None. Only loopback addresses are accepted.
    pub fn set(origin: Option<&str>) {
        *ORIGIN.write() = origin
            .filter(|o| o.starts_with("http://127.0.0.1:"))
            .map(|o| o.trim_end_matches('/').to_string());
    }

    fn ours(host: &str) -> bool {
        host == "chaoxing.com" || host.ends_with(".chaoxing.com") || host.ends_with(".cldisk.com")
    }

    pub fn rewrite(url: &str) -> String {
        let Some(origin) = ORIGIN.read().clone() else {
            return url.to_string();
        };
        let Some(rest) = url.strip_prefix("https://") else {
            return url.to_string();
        };
        let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
        if !ours(host) {
            return url.to_string();
        }
        format!("{origin}/{host}{}", if path.is_empty() { "/" } else { path })
    }

    pub fn restore(url: &str) -> String {
        let Some(origin) = ORIGIN.read().clone() else {
            return url.to_string();
        };
        match url.strip_prefix(&format!("{origin}/")) {
            Some(rest) => format!("https://{rest}"),
            None => url.to_string(),
        }
    }
}
