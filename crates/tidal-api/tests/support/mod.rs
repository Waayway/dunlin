//! A local server that plays TIDAL's OAuth host, over TLS or in the clear, plus the fake
//! secret store a finished login is written to.
//!
//! The certificate is generated per server with `rcgen` — the pattern `app-http`'s
//! `tests/support` already uses, so nothing resembling a private key is ever written to
//! disk, and the throwaway root is the only thing that makes the handshake succeed. The
//! server itself is more than `app-http`'s: it reads a whole HTTP/1.1 request (headers and
//! form body), routes on the path, and answers the device-authorization and token
//! endpoints in the shapes RFC 8628 and `tidlers` expect.
//!
//! Loopback only, no account, no sound card, no display. Every token and user name below
//! is invented for this test.
#![allow(dead_code)] // Each test binary that includes this module uses a part of it.

pub mod paging_server;

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use app_core::{SecretError, SecretStore};
use rustls::pki_types::{CertificateDer, PrivateKeyDer};

/// The device code the server hands out first: its token endpoint says
/// `authorization_pending` once and then succeeds.
pub const PENDING_THEN_OK: &str = "device-code-pending-then-ok";
/// The device code the server hands out second: its token endpoint says `expired_token`.
pub const EXPIRED: &str = "device-code-expired";
/// The user name a successful login reports, so `LoginState::LoggedIn` can be checked for
/// something other than emptiness.
pub const USERNAME: &str = "dunlin-test-user";
/// A header the injected client sets and `tidlers` does not, so a request arriving with it
/// can only have been sent by the injected client.
pub const MARKER_HEADER: &str = "x-dunlin-injected-client";

/// What the server has been asked, and how often.
#[derive(Default)]
struct Served {
    /// The raw text of every request, in order.
    requests: Vec<String>,
    /// How many device-authorization requests have been answered, which is what decides
    /// whether the next device code is [`PENDING_THEN_OK`] or [`EXPIRED`].
    device_authorizations: usize,
    /// How many token polls [`PENDING_THEN_OK`] has had; the first one is pending.
    ok_polls: usize,
}

/// A loopback HTTP server in TIDAL's place.
pub struct AuthServer {
    port: u16,
    scheme: &'static str,
    host: &'static str,
    certificate: Option<CertificateDer<'static>>,
    served: Arc<Mutex<Served>>,
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl AuthServer {
    /// Over TLS, with a fresh self-signed certificate for `localhost` that no authority
    /// has heard of. [`AuthServer::certificate`] is the only way to make a handshake with
    /// it succeed.
    pub fn start_tls() -> Self {
        let generated = rcgen::generate_simple_self_signed(vec!["localhost".to_string()])
            .expect("a self-signed certificate for localhost");
        let certificate = generated.cert.der().clone();
        let key = PrivateKeyDer::try_from(generated.signing_key.serialize_der())
            .expect("the generated key is PKCS#8");

        let mut config = rustls::ServerConfig::builder_with_provider(Arc::new(
            rustls::crypto::aws_lc_rs::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .expect("the default protocol versions")
        .with_no_client_auth()
        .with_single_cert(vec![certificate.clone()], key)
        .expect("the certificate matches the key");
        // The client offers h2 and http/1.1; this server speaks only the latter and says
        // so rather than letting the client pick a protocol nothing here implements.
        config.alpn_protocols = vec![b"http/1.1".to_vec()];
        let config = Arc::new(config);

        Self::spawn("https", "localhost", Some(certificate), move |stream| {
            let connection = rustls::ServerConnection::new(Arc::clone(&config))
                .map_err(|error| std::io::Error::other(error.to_string()))?;
            Ok(Box::new(rustls::StreamOwned::new(connection, stream)))
        })
    }

    /// In the clear. For the test that only has to see which client sent the request, and
    /// where TLS would prove nothing it does not already prove elsewhere.
    pub fn start_plain() -> Self {
        Self::spawn("http", "127.0.0.1", None, |stream| Ok(Box::new(stream)))
    }

    fn spawn(
        scheme: &'static str,
        host: &'static str,
        certificate: Option<CertificateDer<'static>>,
        wrap: impl Fn(TcpStream) -> std::io::Result<Box<dyn ReadWrite>> + Send + 'static,
    ) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("an ephemeral loopback port");
        let port = listener.local_addr().expect("the bound address").port();
        let served: Arc<Mutex<Served>> = Arc::new(Mutex::new(Served::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let join = std::thread::spawn({
            let served = Arc::clone(&served);
            let stop = Arc::clone(&stop);
            move || {
                for stream in listener.incoming() {
                    if stop.load(Ordering::SeqCst) {
                        return;
                    }
                    if let Ok(stream) = stream {
                        // A refused handshake is the expected outcome of one of these
                        // tests, so a failure here is never fatal to the server.
                        let _ = wrap(stream).and_then(|mut io| serve(&mut *io, &served));
                    }
                }
            }
        });
        Self {
            port,
            scheme,
            host,
            certificate,
            served,
            stop,
            join: Some(join),
        }
    }

    /// The origin to install with `tidlers::set_test_base_url`. The host name matters for
    /// the TLS server: it has to match the certificate's SAN, or a refused handshake would
    /// prove nothing about roots.
    pub fn base_url(&self) -> String {
        format!("{}://{}:{}", self.scheme, self.host, self.port)
    }

    /// The server's own certificate, to hand to a client as an extra root.
    pub fn certificate(&self) -> CertificateDer<'static> {
        self.certificate
            .clone()
            .expect("a plain server has no certificate")
    }

    /// The raw text of every request served so far, in order.
    pub fn requests(&self) -> Vec<String> {
        self.lock().requests.clone()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Served> {
        match self.served.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

impl Drop for AuthServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // Wake the blocking `accept` so the thread sees the flag and returns.
        let _ = TcpStream::connect(("127.0.0.1", self.port));
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

/// A loopback server with one job: answer every request as a successful refresh-token
/// grant, counting how many it was asked — what F-15's single-flight test needs. Plain
/// (no TLS, no routing): the whole point is that nothing but a refresh should ever
/// reach it, so counting every request it serves *is* counting refreshes.
pub struct RefreshServer {
    port: u16,
    hits: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl RefreshServer {
    pub fn start() -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("an ephemeral loopback port");
        let port = listener.local_addr().expect("the bound address").port();
        let hits = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let join = std::thread::spawn({
            let hits = Arc::clone(&hits);
            let stop = Arc::clone(&stop);
            move || {
                for stream in listener.incoming() {
                    if stop.load(Ordering::SeqCst) {
                        return;
                    }
                    let Ok(mut stream) = stream else { continue };
                    if read_request(&mut stream).is_err() {
                        continue;
                    }
                    hits.fetch_add(1, Ordering::SeqCst);
                    let body = token_json();
                    let _ = stream.write_all(
                        format!(
                            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                            body.len(),
                            body
                        )
                        .as_bytes(),
                    );
                }
            }
        });
        Self {
            port,
            hits,
            stop,
            join: Some(join),
        }
    }

    pub fn base_url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    pub fn refresh_calls(&self) -> usize {
        self.hits.load(Ordering::SeqCst)
    }
}

impl Drop for RefreshServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(("127.0.0.1", self.port));
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

pub trait ReadWrite: Read + Write {}
impl<T: Read + Write> ReadWrite for T {}

/// One request, one response, then the connection closes. `Connection: close` keeps this
/// honest: reqwest opens a fresh connection per request instead of pipelining into a
/// server that only ever answers once.
fn serve(io: &mut dyn ReadWrite, served: &Arc<Mutex<Served>>) -> std::io::Result<()> {
    let request = read_request(io)?;
    let body = {
        let mut served = match served.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        served.requests.push(request.clone());
        respond(&request, &mut served)
    };
    io.write_all(
        format!(
            "HTTP/1.1 {}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
            body.status,
            body.json.len(),
            body.json
        )
        .as_bytes(),
    )?;
    io.flush()
}

/// Headers up to the blank line, then exactly `content-length` bytes of body. Reading once
/// would usually be enough on loopback, but "usually" is how a test starts failing one run
/// in fifty.
fn read_request(io: &mut dyn ReadWrite) -> std::io::Result<String> {
    let mut raw: Vec<u8> = Vec::new();
    let mut byte = [0u8; 1];
    let headers_end = loop {
        if io.read(&mut byte)? == 0 {
            return Ok(String::from_utf8_lossy(&raw).to_string());
        }
        raw.push(byte[0]);
        if raw.ends_with(b"\r\n\r\n") {
            break raw.len();
        }
    };
    let headers = String::from_utf8_lossy(&raw).to_lowercase();
    let length: usize = headers
        .lines()
        .find_map(|line| line.strip_prefix("content-length:"))
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(0);
    raw.resize(headers_end + length, 0);
    io.read_exact(&mut raw[headers_end..])?;
    Ok(String::from_utf8_lossy(&raw).to_string())
}

struct Reply {
    status: &'static str,
    json: String,
}

/// TIDAL's OAuth endpoints, as much of them as the device-code flow touches.
///
/// Both failure answers use HTTP 400 with an error body, which is what RFC 8628 §3.5 says
/// and what TIDAL really does: `authorization_pending` is the *normal* "keep polling"
/// signal, not a fault.
fn respond(request: &str, served: &mut Served) -> Reply {
    let path = request.lines().next().unwrap_or_default().to_string();
    if path.contains("/v1/oauth2/device_authorization") {
        served.device_authorizations += 1;
        let device_code = if served.device_authorizations == 1 {
            PENDING_THEN_OK
        } else {
            EXPIRED
        };
        return Reply {
            status: "200 OK",
            json: format!(
                r#"{{"deviceCode":"{device_code}","userCode":"ABCDE",
                    "verificationUri":"link.tidal.test",
                    "verificationUriComplete":"link.tidal.test/ABCDE",
                    "expiresIn":10,"interval":1}}"#
            ),
        };
    }
    if path.contains("/v1/oauth2/token") {
        if request.contains(EXPIRED) {
            return Reply {
                status: "400 Bad Request",
                json: error_json("expired_token", "the device code has expired"),
            };
        }
        served.ok_polls += 1;
        if served.ok_polls == 1 {
            return Reply {
                status: "400 Bad Request",
                json: error_json("authorization_pending", "the user has not finished yet"),
            };
        }
        return Reply {
            status: "200 OK",
            json: token_json(),
        };
    }
    Reply {
        status: "404 Not Found",
        json: r#"{"error":"not_found"}"#.to_string(),
    }
}

fn error_json(error: &str, description: &str) -> String {
    format!(
        r#"{{"status":400,"error":"{error}","sub_status":1002,"error_description":"{description}"}}"#
    )
}

/// A successful token response. Every value is invented; `tidlers` only requires that it
/// deserializes into its `OAuthTokenResponse`, user record and all.
fn token_json() -> String {
    format!(
        r#"{{"scope":"r_usr w_usr w_sub","clientName":"Dunlin test",
            "token_type":"Bearer","access_token":"not-a-real-access-token",
            "refresh_token":"not-a-real-refresh-token","expires_in":86400,"user_id":1,
            "user":{{"userId":1,"email":"nobody@example.invalid","countryCode":"NL",
                     "username":"{USERNAME}","birthday":0,"channelId":0,"parentId":0,
                     "acceptedEULA":true,"created":0,"updated":0,
                     "accountLinkCreated":false,"emailVerified":true,"newUser":false}}}}"#
    )
}

/// An `app_core::SecretStore` in memory, standing in for the platform's own. On Android
/// this is the Keystore reached through `dunlin_ffi::SecretStoreCallback`, which is a
/// `SecretStore` by the time `tidal-api` sees it (`dunlin_ffi::ForeignSecretStore::wrap`);
/// `uniffi` adds nothing this test could exercise.
#[derive(Default)]
pub struct FakeSecrets {
    entries: Mutex<std::collections::HashMap<String, String>>,
}

impl FakeSecrets {
    /// Whether anything is stored under `key`. Deliberately not a getter: a session blob
    /// is not something a test should print.
    pub fn holds(&self, key: &str) -> bool {
        self.lock().contains_key(key)
    }

    /// How long the stored value is, as the one thing worth asserting about it.
    pub fn len_of(&self, key: &str) -> usize {
        self.lock().get(key).map(String::len).unwrap_or(0)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, std::collections::HashMap<String, String>> {
        match self.entries.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

impl SecretStore for FakeSecrets {
    fn get(&self, key: &str) -> Result<Option<String>, SecretError> {
        Ok(self.lock().get(key).cloned())
    }

    fn set(&self, key: &str, value: &str) -> Result<(), SecretError> {
        self.lock().insert(key.to_string(), value.to_string());
        Ok(())
    }

    fn delete(&self, key: &str) -> Result<(), SecretError> {
        self.lock().remove(key);
        Ok(())
    }
}
