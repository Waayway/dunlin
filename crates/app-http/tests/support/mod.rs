//! A throwaway HTTPS server on localhost, for proving that a client's root store is
//! really what decides whether a handshake completes.
//!
//! Deliberately not `tokio-rustls`: one thread, blocking `rustls::StreamOwned`, and a
//! certificate generated per server so nothing resembling a key is ever written to disk
//! or committed. No network leaves the loopback interface.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

use rustls::pki_types::{CertificateDer, PrivateKeyDer};

/// The body every request gets, so a test can tell "the handshake worked" from "something
/// else answered".
pub const BODY: &str = "ok";

pub struct TlsServer {
    port: u16,
    certificate: CertificateDer<'static>,
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl TlsServer {
    /// Starts a server on an ephemeral loopback port with a fresh self-signed certificate
    /// for `localhost`. No authority anywhere has heard of it, which is the point.
    pub fn start() -> Self {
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
        // The client offers h2 and http/1.1 (that is what `app_http` advertises); this
        // server only speaks the latter, so it says so rather than letting the client
        // negotiate a protocol nothing here implements.
        config.alpn_protocols = vec![b"http/1.1".to_vec()];
        let config = Arc::new(config);

        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("an ephemeral loopback port");
        let port = listener.local_addr().expect("the bound address").port();
        let stop = Arc::new(AtomicBool::new(false));
        let join = std::thread::spawn({
            let stop = Arc::clone(&stop);
            move || {
                for stream in listener.incoming() {
                    if stop.load(Ordering::SeqCst) {
                        return;
                    }
                    if let Ok(stream) = stream {
                        // A rejected handshake is the expected outcome in half these
                        // tests, so a failure here is never fatal to the server.
                        let _ = serve(&config, stream);
                    }
                }
            }
        });

        Self {
            port,
            certificate,
            stop,
            join: Some(join),
        }
    }

    /// `https://localhost:<port>/`. The host name matters: it has to match the
    /// certificate's SAN, or a rejected handshake would prove nothing about roots.
    pub fn url(&self) -> String {
        format!("https://localhost:{}/", self.port)
    }

    /// The server's own certificate, to hand to a client as an extra root.
    pub fn certificate(&self) -> CertificateDer<'static> {
        self.certificate.clone()
    }
}

impl Drop for TlsServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // Wake the blocking `accept` so the thread sees the flag and returns.
        let _ = TcpStream::connect(("127.0.0.1", self.port));
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

fn serve(config: &Arc<rustls::ServerConfig>, stream: TcpStream) -> std::io::Result<()> {
    let connection = rustls::ServerConnection::new(Arc::clone(config))
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    let mut tls = rustls::StreamOwned::new(connection, stream);
    let mut request = [0u8; 1024];
    // One read is enough: a GET with no body arrives in a single segment on loopback, and
    // nothing here cares what it says.
    let _ = tls.read(&mut request)?;
    tls.write_all(
        format!(
            "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{BODY}",
            BODY.len()
        )
        .as_bytes(),
    )?;
    tls.flush()
}
