//! HTTPS for everything on the LAN. Without a supplied certificate the server keeps one
//! ECDSA key in the data folder and issues itself a fresh certificate for its current
//! addresses at every start. The key, and so the pin clients check, never changes.
use base64::Engine;
use rcgen::{CertificateParams, DnType, KeyPair, SanType};
use sha2::{Digest, Sha256};
use std::path::Path;

pub struct Tls {
    pub cert_pem: Vec<u8>,
    pub key_pem: Vec<u8>,
    /// base64(SHA-256(SubjectPublicKeyInfo)): what Chromium's
    /// `--ignore-certificate-errors-spki-list` and the Android shell pin. None for a supplied cert.
    pub pin: Option<String>,
}

pub fn load(cert: Option<&Path>, key: Option<&Path>, data_dir: &Path) -> anyhow::Result<Tls> {
    if let (Some(c), Some(k)) = (cert, key) {
        return Ok(Tls { cert_pem: std::fs::read(c)?, key_pem: std::fs::read(k)?, pin: None });
    }
    let key_path = data_dir.join("tls-key.pem");
    let key = match std::fs::read_to_string(&key_path) {
        Ok(pem) => KeyPair::from_pem(&pem)?,
        // Only a missing key is replaced; any other error must not silently change the pin.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let k = KeyPair::generate()?;
            write_private(&key_path, k.serialize_pem().as_bytes())?;
            k
        }
        Err(e) => return Err(e.into()),
    };

    let host = crate::discovery::hostname();
    let mut params = CertificateParams::new(vec!["localhost".into(), host.clone(), format!("{host}.local")])?;
    params.distinguished_name.push(DnType::CommonName, format!("Roomcrow {host}"));
    params.subject_alt_names.push(SanType::IpAddress([127, 0, 0, 1].into()));
    for ip in if_addrs::get_if_addrs()?.into_iter().filter(|i| !i.is_loopback()).map(|i| i.ip()) {
        params.subject_alt_names.push(SanType::IpAddress(ip));
    }
    // Apple platforms reject leaf certificates valid for more than 825 days, even self-signed ones.
    // The certificate is reissued at every start and the key (and so the pin) stays.
    // shortcut: a server running 800 days without a restart serves an expired cert; add a timed reissue if that happens.
    let now = time::OffsetDateTime::now_utc();
    params.not_before = now - time::Duration::days(1);
    params.not_after = now + time::Duration::days(800);
    let cert = params.self_signed(&key)?;

    Ok(Tls {
        cert_pem: cert.pem().into_bytes(),
        key_pem: key.serialize_pem().into_bytes(),
        pin: Some(spki_pin(&key.public_key_der())),
    })
}

pub fn spki_pin(spki_der: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(Sha256::digest(spki_der))
}

/// Owner-only on Unix. On Windows the installer restricts the data folder's ACL instead.
pub fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    // Replace, never follow: create_new refuses a planted symlink.
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path)?;
        f.write_all(bytes)
    }
    #[cfg(not(unix))]
    std::fs::write(path, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_is_reused_so_the_pin_is_stable() {
        let dir = std::env::temp_dir().join(format!("rd-tls-{}", crate::db::random_token()));
        std::fs::create_dir_all(&dir).unwrap();
        let a = load(None, None, &dir).unwrap();
        let b = load(None, None, &dir).unwrap();
        assert_eq!(a.pin, b.pin);
        assert_eq!(a.pin.as_ref().unwrap().len(), 44);
        assert!(String::from_utf8(a.cert_pem).unwrap().starts_with("-----BEGIN CERTIFICATE-----"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
