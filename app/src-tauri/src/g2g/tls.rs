//! TLS 1.3 with raw public keys (RFC 7250), both sides, from the rustls that the app already carries for its web requests.
//! Why raw keys and not a certificate made by hand: a pinned certificate is only a wrapping around the key, and we would have to write that wrapping (and read
//! a stranger's) ourselves. With raw keys there is no name, no date and no certificate to read: the other side shows 44 bytes, 12 fixed ones and its key,
//! and rustls checks its signature over this very handshake. Nothing of the encryption is ours.
//! Closed on purpose: TLS 1.2, resuming an old session (a removed device would get in without showing its key), early data, the server name.
use super::keys::Identity;
use super::Why;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::client::{AlwaysResolvesClientRawPublicKeys, Resumption};
use rustls::crypto::{verify_tls13_signature_with_raw_key, CryptoProvider, WebPkiSupportedAlgorithms};
use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer, ServerName, SubjectPublicKeyInfoDer, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::server::{AlwaysResolvesServerRawPublicKeys, NoServerSessionStorage};
use rustls::sign::CertifiedKey;
use rustls::{CertificateError, ClientConfig, ClientConnection, Connection, DigitallySignedStruct, DistinguishedName, Error, ServerConfig, ServerConnection, SignatureScheme};
use std::net::SocketAddr;
use std::sync::Arc;

/// An Ed25519 public key on the wire (RFC 8410): these 12 bytes and the 32 of the key.
const SPKI: [u8; 12] = [0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00];
const EXPORT: &[u8] = b"EXPORTER-GRAVITAS-G2G-1";

pub fn key_of(spki: &[u8]) -> Option<[u8; 32]> {
    spki.strip_prefix(&SPKI)?.try_into().ok()
}

pub fn provider() -> CryptoProvider {
    let mut p = rustls::crypto::ring::default_provider();
    p.cipher_suites.retain(|s| s.tls13().is_some());
    p.kx_groups = vec![rustls::crypto::ring::kx_group::X25519];
    p
}

/// Who may come in.
#[derive(Clone, Copy, Debug)]
pub enum Allow {
    /// the paired device only
    Only([u8; 32]),
    /// anybody with a key: only while the player has the pairing window open, and then only as far as the six digits
    Anybody,
}

#[derive(Debug)]
struct Gate {
    allow: Allow,
    me: [u8; 32],
    algs: WebPkiSupportedAlgorithms,
}

impl Gate {
    fn check(&self, shown: &CertificateDer<'_>, more: &[CertificateDer<'_>]) -> Result<(), Error> {
        let no = || Error::InvalidCertificate(CertificateError::ApplicationVerificationFailure);
        if !more.is_empty() { return Err(no()); }
        let k = key_of(shown).ok_or_else(no)?;
        // (our own key coming back is a mirror, not a device)
        if k == self.me { return Err(no()); }
        match self.allow {
            Allow::Only(p) if p != k => Err(no()),
            _ => Ok(()),
        }
    }
    fn signed(&self, msg: &[u8], shown: &CertificateDer<'_>, dss: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        verify_tls13_signature_with_raw_key(msg, &SubjectPublicKeyInfoDer::from(shown.as_ref()), dss, &self.algs)
    }
}

const ONLY_13: Error = Error::PeerIncompatible(rustls::PeerIncompatible::Tls12NotOffered);

impl ServerCertVerifier for Gate {
    fn verify_server_cert(&self, ee: &CertificateDer<'_>, more: &[CertificateDer<'_>], _: &ServerName<'_>, _: &[u8], _: UnixTime) -> Result<ServerCertVerified, Error> {
        self.check(ee, more).map(|_| ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(&self, _: &[u8], _: &CertificateDer<'_>, _: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> { Err(ONLY_13) }
    fn verify_tls13_signature(&self, msg: &[u8], c: &CertificateDer<'_>, dss: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> { self.signed(msg, c, dss) }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> { vec![SignatureScheme::ED25519] }
    fn requires_raw_public_keys(&self) -> bool { true }
}

impl ClientCertVerifier for Gate {
    fn root_hint_subjects(&self) -> &[DistinguishedName] { &[] }
    fn client_auth_mandatory(&self) -> bool { true }
    fn verify_client_cert(&self, ee: &CertificateDer<'_>, more: &[CertificateDer<'_>], _: UnixTime) -> Result<ClientCertVerified, Error> {
        self.check(ee, more).map(|_| ClientCertVerified::assertion())
    }
    fn verify_tls12_signature(&self, _: &[u8], _: &CertificateDer<'_>, _: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> { Err(ONLY_13) }
    fn verify_tls13_signature(&self, msg: &[u8], c: &CertificateDer<'_>, dss: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> { self.signed(msg, c, dss) }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> { vec![SignatureScheme::ED25519] }
    fn requires_raw_public_keys(&self) -> bool { true }
}

/// Everything one side needs to open connections. Made once, used for each.
#[derive(Clone)]
pub struct Tls {
    pub me: [u8; 32],
    server: Arc<ServerConfig>,
    client: Arc<ClientConfig>,
}

impl Tls {
    pub fn new(me: &Identity, allow: Allow) -> Result<Tls, Why> { Tls::make(me, allow, None) }
    fn make(me: &Identity, allow: Allow, gate_me: Option<[u8; 32]>) -> Result<Tls, Why> {
        let p = Arc::new(provider());
        let secret = PrivatePkcs8KeyDer::from(me.pkcs8());
        let sign = rustls::crypto::ring::sign::any_eddsa_type(&secret).map_err(|_| Why::Keys)?;
        let shown = sign.public_key().ok_or(Why::Keys)?.into_owned();
        let my = key_of(&shown).ok_or(Why::Keys)?;
        let ck = Arc::new(CertifiedKey::new(vec![CertificateDer::from(shown.to_vec())], sign));
        let gate = Arc::new(Gate { allow, me: gate_me.unwrap_or(my), algs: p.signature_verification_algorithms });
        let v13 = &[&rustls::version::TLS13];
        let mut server = ServerConfig::builder_with_provider(p.clone()).with_protocol_versions(v13).map_err(|_| Why::Broken)?
            .with_client_cert_verifier(gate.clone())
            .with_cert_resolver(Arc::new(AlwaysResolvesServerRawPublicKeys::new(ck.clone())));
        server.session_storage = Arc::new(NoServerSessionStorage {});
        server.send_tls13_tickets = 0;
        server.max_early_data_size = 0;
        let mut client = ClientConfig::builder_with_provider(p).with_protocol_versions(v13).map_err(|_| Why::Broken)?
            .dangerous()
            .with_custom_certificate_verifier(gate)
            .with_client_cert_resolver(Arc::new(AlwaysResolvesClientRawPublicKeys::new(ck)));
        client.resumption = Resumption::disabled();
        client.enable_early_data = false;
        client.enable_sni = false;
        Ok(Tls { me: my, server: Arc::new(server), client: Arc::new(client) })
    }

    /// Only for a test: a gate that does not know its own key.
    #[cfg(test)]
    pub(super) fn with_name(me: &Identity, allow: Allow, name: [u8; 32]) -> Result<Tls, Why> { Tls::make(me, allow, Some(name)) }

    pub fn answer(&self) -> Result<Connection, Why> {
        ServerConnection::new(self.server.clone()).map(Connection::from).map_err(|_| Why::Broken)
    }
    pub fn call(&self, to: &SocketAddr) -> Result<Connection, Why> {
        ClientConnection::new(self.client.clone(), ServerName::IpAddress(to.ip().into())).map(Connection::from).map_err(|_| Why::Broken)
    }
}

/// The other side's key, as the gate above saw it (only after the handshake is done).
pub fn peer_key(c: &Connection) -> Option<[u8; 32]> {
    if c.is_handshaking() { return None; }
    match c.peer_certificates()? { [one] => key_of(one), _ => None }
}

/// 32 bytes that only the two ends of THIS connection share. Somebody in between has two connections, so two different values.
pub fn channel(c: &Connection) -> Result<[u8; 32], Why> {
    c.export_keying_material([0u8; 32], EXPORT, None).map_err(|_| Why::Broken)
}

/// What a TLS error means for the player.
pub fn why(e: &Error) -> Why {
    match e {
        Error::InvalidCertificate(_) => Why::WrongKey,
        Error::AlertReceived(_) => Why::Closed,
        _ => Why::Junk,
    }
}
