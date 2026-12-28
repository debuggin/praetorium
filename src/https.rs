//! A new connection reads the two PEM files where they are, including after renewal by rename.
use crate::settings::Settings;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use tokio_rustls::TlsAcceptor;
#[cfg(not(any(windows, target_os = "macos")))]
use tokio_rustls::rustls::crypto::aws_lc_rs as provider;
#[cfg(any(windows, target_os = "macos"))]
use tokio_rustls::rustls::crypto::ring as provider;
use tokio_rustls::rustls::pki_types::{CertificateDer, DnsName, PrivateKeyDer, pem::PemObject};
use tokio_rustls::rustls::{ServerConfig, client::verify_server_name, server::ParsedCertificate};
use x509_parser::prelude::{ASN1Time, parse_x509_certificate};

pub(crate) struct Https {
    pub domain: String,
    pub loopback: bool,
    certificate: PathBuf,
    key: PathBuf,
}

impl Https {
    pub fn configured(settings: &Settings, resolve: impl FnOnce(&str) -> Vec<IpAddr>) -> Option<Self> {
        if settings.domain.is_none() && settings.certificate.is_none() && settings.key.is_none() {
            return None;
        }
        let domain = settings.domain.as_deref().unwrap_or_default().to_ascii_lowercase();
        let addresses = DnsName::try_from(domain.as_str()).map(|_| resolve(&domain)).unwrap_or_default();
        // A failed lookup must not turn off HTTPS on the LAN.
        let loopback = !addresses.is_empty() && addresses.iter().all(IpAddr::is_loopback);
        Some(Self {
            domain,
            loopback,
            certificate: settings.certificate.clone().unwrap_or_default(),
            key: settings.key.clone().unwrap_or_default(),
        })
    }

    pub fn authority(&self, port: u16) -> String {
        if port == 443 { self.domain.clone() } else { format!("{}:{port}", self.domain) }
    }

    pub fn http_host(&self, port: u16, host: &str) -> bool {
        self.domain != "localhost"
            && DnsName::try_from(self.domain.as_str()).is_ok()
            && (host == format!("{}:{port}", self.domain) || port == 80 && host == self.domain)
    }

    pub fn acceptor(&self) -> Result<TlsAcceptor, String> {
        let name = DnsName::try_from(self.domain.as_str()).map_err(|_| "Give a domain name in settings.toml.")?;
        let pem = read(&self.certificate, "certificate")?;
        let chain = CertificateDer::pem_slice_iter(&pem)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| "Cannot read the certificate as PEM.")?;
        let leaf = chain.first().ok_or("No PEM certificate in the certificate file.")?;
        let (_, cert) = parse_x509_certificate(leaf).map_err(|_| "Cannot read the certificate.")?;
        let now = ASN1Time::now();
        if now > cert.validity().not_after {
            return Err("The certificate has expired.".into());
        }
        if now < cert.validity().not_before {
            return Err("The certificate is not valid yet.".into());
        }
        let parsed = ParsedCertificate::try_from(leaf).map_err(|_| "Cannot read the certificate.")?;
        verify_server_name(&parsed, &name.into()).map_err(|_| "The certificate does not cover the configured domain.")?;
        let key = PrivateKeyDer::from_pem_slice(&read(&self.key, "key")?)
            .map_err(|_| "Cannot read the key as an unencrypted PEM key.")?;
        #[allow(deprecated)] // ring has no post-quantum groups, but needs no AWS-LC toolchain on Windows or macOS.
        let config = ServerConfig::builder_with_provider(provider::default_provider().into())
            .with_safe_default_protocol_versions()
            .map_err(|e| e.to_string())?
            .with_no_client_auth()
            .with_single_cert(chain, key)
            .map_err(|_| "The key is invalid or does not match the certificate.")?;
        Ok(TlsAcceptor::from(std::sync::Arc::new(config)))
    }
}

fn read(path: &Path, what: &str) -> Result<Vec<u8>, String> {
    if path.as_os_str().is_empty() {
        return Err(format!("Give the {what} file in settings.toml."));
    }
    // Keep host paths separate from the image's own files.
    let file = if std::env::var_os("OFFICINA_CONTAINER").is_some() {
        Path::new("/run/officina-https").join(path.strip_prefix("/").map_err(|_| "Give an absolute Linux path.")?)
    } else {
        path.to_owned()
    };
    std::fs::read(file).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => format!("The {what} file is missing."),
        _ => format!("Cannot read the {what} file. {e}"),
    })
}
