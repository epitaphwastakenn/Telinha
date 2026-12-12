use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// The agent every call to the API goes through. ureq's free functions (`ureq::get`…)
/// build a new agent per request, and with it an empty connection pool, so each call
/// paid a fresh TCP + TLS handshake. An agent shares its pool between clones; a few
/// idle connections per host cover the avatar/chat loaders that run side by side.
pub(crate) fn agent() -> ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT
        .get_or_init(|| crate::net::builder().max_idle_connections_per_host(4).build())
        .clone()
}

/// TLS settings for the live sockets, built once: tungstenite's own `connect` re-reads
/// and parses the whole system root store for every socket. Kept only on success, so a
/// failed read is retried by the next connection like before.
pub(crate) fn tls_config() -> std::io::Result<Arc<rustls::ClientConfig>> {
    static CONFIG: Mutex<Option<Arc<rustls::ClientConfig>>> = Mutex::new(None);
    // Held while loading, so sockets that start together wait for one load.
    let mut slot = CONFIG.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(config) = &*slot {
        return Ok(config.clone());
    }
    #[cfg(windows)]
    let roots = {
        let certs = rustls_native_certs::load_native_certs().certs;
        if certs.is_empty() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "no native root CA certificates found",
            ));
        }
        let mut roots = rustls::RootCertStore::empty();
        roots.add_parsable_certificates(certs);
        roots
    };
    // Android has no root store a native library can read: the roots come with the app.
    #[cfg(not(windows))]
    let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let config = Arc::new(
        rustls::ClientConfig::builder().with_root_certificates(roots).with_no_client_auth(),
    );
    *slot = Some(config.clone());
    Ok(config)
}
