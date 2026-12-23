// A static-file responder for the edge HTTPS benchmark, built on Pingora.
//
// Pingora is a proxy framework: the intended shape of an application is a
// ProxyHttp implementation that picks an upstream peer. This responder answers
// from memory instead, which Pingora supports directly: request_filter writes
// the whole response and returns true, so the proxy never selects a peer.
//
// The document set is loaded once at startup and shared through an Arc, so the
// request path allocates only the header block it hands to the session.
//
// Usage: edge-pingora <port> <www-dir> <cert.pem> <key.pem>
//
// TLS: Pingora's OpenSSL backend (the `openssl` feature), which is what the
// crate documents as the backend you get without choosing one. TLS 1.3 only,
// TLS_AES_128_GCM_SHA256, X25519.

use async_trait::async_trait;
use bytes::Bytes;
use pingora::http::{ResponseHeader, StatusCode};
use pingora::listeners::tls::TlsSettings;
use pingora::prelude::*;
use pingora::protocols::tls::ALPN;
use pingora::server::configuration::ServerConf;
use pingora::tls::ssl::{SslOptions, SslSessionCacheMode, SslVersion};
use std::collections::HashMap;
use std::ops::DerefMut;
use std::time::UNIX_EPOCH;

/// One document, plus the metadata every server in the benchmark reports.
struct Document {
    body: Bytes,
    content_type: &'static str,
    etag: String,
    last_modified: String,
}

/// The whole document root, keyed by request path.
struct DocumentSet {
    documents: HashMap<&'static str, Document>,
}

impl DocumentSet {
    fn load(root: &str) -> Self {
        let specs: [(&'static str, &'static str); 3] = [
            ("/api.json", "application/json"),
            ("/index.html", "text/html"),
            ("/app.js", "application/javascript"),
        ];

        let mut documents = HashMap::with_capacity(specs.len());
        for (path, content_type) in specs {
            let file_path = format!("{root}{path}");
            let body = std::fs::read(&file_path)
                .unwrap_or_else(|e| panic!("reading {file_path}: {e}"));
            let meta = std::fs::metadata(&file_path)
                .unwrap_or_else(|e| panic!("stat {file_path}: {e}"));

            let modified = meta
                .modified()
                .unwrap_or_else(|e| panic!("mtime of {file_path}: {e}"));
            let modified_secs = modified
                .duration_since(UNIX_EPOCH)
                .expect("mtime before the epoch")
                .as_secs();

            // Byte-identical to what nginx and H2O emit for the same file: hex
            // mtime, a dash, hex length, quoted. Matching them means the
            // benchmark compares the same header bytes, not just the same names.
            let etag = format!("\"{:x}-{:x}\"", modified_secs, body.len());

            documents.insert(
                path,
                Document {
                    body: Bytes::from(body),
                    content_type,
                    etag,
                    last_modified: http_date(modified_secs),
                },
            );
        }

        DocumentSet { documents }
    }
}

/// Format a Unix timestamp as an RFC 7231 IMF-fixdate, the format all three
/// reference servers use for Last-Modified and Date.
fn http_date(unix_secs: u64) -> String {
    const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];

    let days = unix_secs / 86_400;
    let secs_of_day = unix_secs % 86_400;
    let hour = secs_of_day / 3_600;
    let minute = (secs_of_day % 3_600) / 60;
    let second = secs_of_day % 60;

    // 1970-01-01 was a Thursday; civil_from_days is the usual Howard Hinnant
    // days-to-civil conversion.
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    if month <= 2 {
        year += 1;
    }

    let weekday = DAYS[(days % 7) as usize];
    format!(
        "{weekday}, {day:02} {} {year} {hour:02}:{minute:02}:{second:02} GMT",
        MONTHS[(month - 1) as usize]
    )
}

/// A ProxyHttp implementation that never proxies: it answers from memory.
struct StaticFiles {
    documents: DocumentSet,
}

#[async_trait]
impl ProxyHttp for StaticFiles {
    type CTX = ();

    fn new_ctx(&self) {}

    async fn upstream_peer(
        &self,
        _session: &mut Session,
        _ctx: &mut Self::CTX,
    ) -> Result<Box<HttpPeer>> {
        // Unreachable: request_filter answers every request. Returning an error
        // rather than a bogus peer keeps the intent honest if that changes.
        Error::e_explain(InternalError, "static responder has no upstream")
    }

    async fn request_filter(&self, session: &mut Session, _ctx: &mut Self::CTX) -> Result<bool> {
        let path = match session.req_header().uri.path() {
            "/" => "/index.html",
            other => other,
        };

        let Some(document) = self.documents.documents.get(path) else {
            let mut response = ResponseHeader::build(StatusCode::NOT_FOUND, Some(6))?;
            response.insert_header("Content-Length", "0")?;
            session.write_response_header(Box::new(response), true).await?;
            return Ok(true);
        };

        let mut response = ResponseHeader::build(StatusCode::OK, Some(6))?;
        response.insert_header("Server", "edge-pingora")?;
        response.insert_header("Content-Type", document.content_type)?;
        response.insert_header("Content-Length", document.body.len().to_string())?;
        response.insert_header("ETag", document.etag.as_str())?;
        response.insert_header("Last-Modified", document.last_modified.as_str())?;
        // Date is filled in by the session itself, from its cached clock.

        session
            .write_response_header(Box::new(response), false)
            .await?;
        session
            .write_response_body(Some(document.body.clone()), true)
            .await?;

        Ok(true)
    }
}

fn main() {
    env_logger::init();

    let args: Vec<String> = std::env::args().collect();
    if args.len() == 2 && (args[1] == "--version" || args[1] == "-V") {
        println!("edge-pingora 0.1.0 (pingora 0.9.1)");
        // pingora-openssl re-exports the openssl crate's ssl module but not its
        // version helper, so ask the linked library directly.
        println!("tls: {}", openssl::version::version());
        return;
    }
    if args.len() != 5 {
        eprintln!("usage: {} <port> <www-dir> <cert.pem> <key.pem>", args[0]);
        std::process::exit(2);
    }
    let port: u16 = args[1].parse().expect("port must be a number");
    let www = args[2].trim_end_matches('/').to_string();
    let cert_path = args[3].clone();
    let key_path = args[4].clone();

    let documents = DocumentSet::load(&www);
    eprintln!("workers: {}", std::env::var("EDGE_WORKERS").unwrap_or_else(|_| "4".into()));
    let no_resumption = std::env::var("EDGE_NO_RESUMPTION")
        .map(|value| value == "1")
        .unwrap_or(false);
    for (path, document) in &documents.documents {
        eprintln!(
            "loaded {path}: {} bytes, {}",
            document.body.len(),
            document.etag
        );
    }

    let mut conf = ServerConf::default();
    // The worker count comes from the runner so the layout can change without a
    // rebuild. Each service runtime gets this many threads.
    conf.threads = std::env::var("EDGE_WORKERS")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(4);
    // Keep the pid and upgrade socket inside the run directory instead of the
    // /tmp defaults, so parallel benchmark servers cannot collide.
    let run_dir = std::env::var("EDGE_RUN_DIR").unwrap_or_else(|_| "/tmp".to_string());
    conf.pid_file = format!("{run_dir}/pingora.pid");
    conf.upgrade_sock = format!("{run_dir}/pingora-upgrade.sock");
    conf.grace_period_seconds = Some(1);

    let mut server = Server::new_with_opt_and_conf(None, conf);
    server.bootstrap();

    let mut tls_settings =
        TlsSettings::intermediate(&cert_path, &key_path).expect("loading the certificate");
    // intermediate_v5 already allows 1.2; pin the version and the suite so all
    // three servers negotiate identically.
    tls_settings
        .deref_mut()
        .set_min_proto_version(Some(SslVersion::TLS1_3))
        .expect("setting the minimum TLS version");
    tls_settings
        .deref_mut()
        .set_max_proto_version(Some(SslVersion::TLS1_3))
        .expect("setting the maximum TLS version");
    tls_settings
        .deref_mut()
        .set_ciphersuites("TLS_AES_128_GCM_SHA256")
        .expect("setting the TLS 1.3 ciphersuite");
    tls_settings
        .deref_mut()
        .set_groups_list("X25519")
        .expect("setting the key exchange group");
    // HTTP/1.1 only: no ALPN protocol is advertised, so a client that offers
    // h2 and http/1.1 falls back to http/1.1.
    tls_settings.set_alpn(ALPN::H1);

    // Session resumption is switchable so one binary serves both handshake
    // scenarios. EDGE_NO_RESUMPTION=1 turns off both mechanisms OpenSSL offers
    // on a server: TLS 1.3 tickets (SSL_OP_NO_TICKET) and the session cache
    // (SSL_SESS_CACHE_OFF). A client then gets a full handshake every time.
    // Without the variable the acceptor keeps OpenSSL's defaults, which is what
    // the resume-1k scenario measures.
    if no_resumption {
        tls_settings.deref_mut().set_options(SslOptions::NO_TICKET);
        tls_settings
            .deref_mut()
            .set_session_cache_mode(SslSessionCacheMode::OFF);
        // Belt and braces: a server that issues no ticket has nothing to resume
        // from, and a zero ticket count states that outright.
        tls_settings
            .deref_mut()
            .set_num_tickets(0)
            .expect("setting the TLS 1.3 ticket count");
        eprintln!("session resumption: disabled (no tickets, session cache off)");
    } else {
        eprintln!("session resumption: enabled (server defaults)");
    }

    let mut service =
        http_proxy_service(&server.configuration, StaticFiles { documents });
    service.add_tls_with_settings(&format!("0.0.0.0:{port}"), None, tls_settings);

    server.add_service(service);
    server.run_forever();
}
