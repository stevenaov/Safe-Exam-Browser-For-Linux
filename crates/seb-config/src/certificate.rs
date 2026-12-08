use crate::crypto::{decrypt_rncryptor, encrypt_rncryptor, CryptoError};
use openssl::{
    pkcs12::Pkcs12,
    pkey::{HasPublic, PKey, Private},
    rsa::{Padding, Rsa},
    x509::X509,
};
use sha1::{Digest, Sha1};

const KEY_HASH_LEN: usize = 20;
const SYMMETRIC_KEY_LEN: usize = 32;
const MAX_LEGACY_CIPHERTEXT: usize = 4 * 1024 * 1024;

#[derive(Clone, Copy, Debug)]
pub enum CertificateEncryption {
    Legacy,
    Hybrid,
}

impl CertificateEncryption {
    pub(crate) fn prefix(self) -> &'static [u8; 4] {
        match self {
            Self::Legacy => b"pkhs",
            Self::Hybrid => b"phsk",
        }
    }
}

pub struct CertificateIdentity {
    private: Rsa<Private>,
    fingerprint: [u8; KEY_HASH_LEN],
}

impl CertificateIdentity {
    /// Imports the leaf certificate and its corresponding RSA private key.
    pub fn from_pkcs12(bytes: &[u8], password: &str) -> Result<Self, CryptoError> {
        if password.contains('\0') {
            return Err(CryptoError::InvalidCertificatePassword);
        }
        let identity = Pkcs12::from_der(bytes)?.parse2(password)?;
        let certificate = identity.cert.ok_or(CryptoError::MissingCertificateKey)?;
        let private = identity.pkey.ok_or(CryptoError::MissingCertificateKey)?;
        Self::from_parts(certificate, private)
    }

    fn from_parts(certificate: X509, private: PKey<Private>) -> Result<Self, CryptoError> {
        let public = certificate.public_key()?;
        if !public.public_eq(&private) {
            return Err(CryptoError::CertificateMismatch);
        }
        let private = private.rsa()?;
        let fingerprint = public_key_fingerprint(&private)?;
        Ok(Self {
            private,
            fingerprint,
        })
    }

    pub(crate) fn decrypt(
        &self,
        payload: &[u8],
        mode: CertificateEncryption,
    ) -> Result<Vec<u8>, CryptoError> {
        let (fingerprint, ciphertext) = payload
            .split_at_checked(KEY_HASH_LEN)
            .ok_or(CryptoError::InvalidCertificateEnvelope)?;
        if fingerprint != self.fingerprint {
            return Err(CryptoError::CertificateMismatch);
        }
        let block_len = self.private.size() as usize;
        match mode {
            CertificateEncryption::Legacy => {
                if ciphertext.is_empty()
                    || ciphertext.len() > MAX_LEGACY_CIPHERTEXT
                    || ciphertext.len() % block_len != 0
                {
                    return Err(CryptoError::InvalidCertificateEnvelope);
                }
                let mut plaintext = Vec::with_capacity(ciphertext.len());
                let mut block = vec![0; block_len];
                for encrypted in ciphertext.chunks_exact(block_len) {
                    let len = self
                        .private
                        .private_decrypt(encrypted, &mut block, Padding::PKCS1)
                        .map_err(|_| CryptoError::InvalidCertificateEnvelope)?;
                    plaintext.extend_from_slice(&block[..len]);
                }
                Ok(plaintext)
            }
            CertificateEncryption::Hybrid => {
                let (length, remaining) = ciphertext
                    .split_at_checked(4)
                    .ok_or(CryptoError::InvalidCertificateEnvelope)?;
                let key_len =
                    u32::from_le_bytes(length.try_into().expect("four-byte length")) as usize;
                if key_len != block_len {
                    return Err(CryptoError::InvalidCertificateEnvelope);
                }
                let (encrypted_key, data) = remaining
                    .split_at_checked(key_len)
                    .ok_or(CryptoError::InvalidCertificateEnvelope)?;
                let mut key = vec![0; block_len];
                let len = self
                    .private
                    .private_decrypt(encrypted_key, &mut key, Padding::PKCS1)
                    .map_err(|_| CryptoError::InvalidCertificateEnvelope)?;
                if len != SYMMETRIC_KEY_LEN {
                    return Err(CryptoError::InvalidCertificateEnvelope);
                }
                let password = openssl::base64::encode_block(&key[..len]);
                decrypt_rncryptor(data, &password)
            }
        }
    }
}

pub(crate) fn encrypt(
    inner: &[u8],
    certificate: &[u8],
    mode: CertificateEncryption,
) -> Result<Vec<u8>, CryptoError> {
    let certificate = X509::from_pem(certificate).or_else(|_| X509::from_der(certificate))?;
    let key = certificate.public_key()?.rsa()?;
    let mut payload = Vec::new();
    payload.extend_from_slice(mode.prefix());
    payload.extend_from_slice(&public_key_fingerprint(&key)?);

    let mut rsa_block = vec![0; key.size() as usize];
    match mode {
        CertificateEncryption::Legacy => {
            // The Windows client uses RSA PKCS#1 v1.5 and key-size minus 32 per block.
            let chunk_size = rsa_block
                .len()
                .checked_sub(32)
                .filter(|size| *size > 0)
                .ok_or(CryptoError::InvalidCertificateEnvelope)?;
            if inner.len().div_ceil(chunk_size) > MAX_LEGACY_CIPHERTEXT / rsa_block.len() {
                return Err(CryptoError::InvalidCertificateEnvelope);
            }
            for chunk in inner.chunks(chunk_size) {
                let len = key.public_encrypt(chunk, &mut rsa_block, Padding::PKCS1)?;
                payload.extend_from_slice(&rsa_block[..len]);
            }
        }
        CertificateEncryption::Hybrid => {
            let mut symmetric_key = [0; SYMMETRIC_KEY_LEN];
            openssl::rand::rand_bytes(&mut symmetric_key)?;
            let len = key.public_encrypt(&symmetric_key, &mut rsa_block, Padding::PKCS1)?;
            let encrypted =
                encrypt_rncryptor(inner, &openssl::base64::encode_block(&symmetric_key))?;
            payload.extend_from_slice(&(len as u32).to_le_bytes());
            payload.extend_from_slice(&rsa_block[..len]);
            payload.extend_from_slice(&encrypted);
        }
    }
    Ok(payload)
}

fn public_key_fingerprint<T: HasPublic>(key: &Rsa<T>) -> Result<[u8; KEY_HASH_LEN], CryptoError> {
    // X509Certificate2.PublicKey.EncodedKeyValue for RSA holds the PKCS#1 public key bytes.
    Ok(Sha1::digest(key.public_key_to_der_pkcs1()?).into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use openssl::{asn1::Asn1Time, hash::MessageDigest, x509::X509Name};

    fn identity() -> (Vec<u8>, CertificateIdentity) {
        let key = PKey::from_rsa(Rsa::generate(2048).unwrap()).unwrap();
        let mut name = X509Name::builder().unwrap();
        name.append_entry_by_text("CN", "SEB Test").unwrap();
        let name = name.build();
        let mut cert = X509::builder().unwrap();
        cert.set_subject_name(&name).unwrap();
        cert.set_issuer_name(&name).unwrap();
        cert.set_pubkey(&key).unwrap();
        cert.set_not_before(&Asn1Time::days_from_now(0).unwrap())
            .unwrap();
        cert.set_not_after(&Asn1Time::days_from_now(1).unwrap())
            .unwrap();
        cert.sign(&key, MessageDigest::sha256()).unwrap();
        let cert = cert.build();
        let pkcs12 = Pkcs12::builder()
            .name("SEB test")
            .pkey(&key)
            .cert(&cert)
            .build2("secret")
            .unwrap()
            .to_der()
            .unwrap();
        let identity = CertificateIdentity::from_pkcs12(&pkcs12, "secret").unwrap();
        (cert.to_pem().unwrap(), identity)
    }

    #[test]
    fn certificate_envelopes_keep_the_original_plist_and_inner_password() {
        let (certificate, identity) = identity();
        let xml = br#"<plist version="1.0"><dict><key>startURL</key><string>https://test.invalid/</string></dict></plist>"#;
        for mode in [CertificateEncryption::Legacy, CertificateEncryption::Hybrid] {
            let file =
                crate::encode_seb_for_certificate(xml, &certificate, mode, Some("inner")).unwrap();
            assert!(matches!(
                crate::decode_seb_container(&file, None),
                Err(CryptoError::CertificateRequired)
            ));
            assert!(matches!(
                crate::decode_seb_with_identity(&file, None, Some(&identity)),
                Err(CryptoError::PasswordRequired)
            ));
            assert_eq!(
                crate::decode_seb_with_identity(&file, Some("inner"), Some(&identity)).unwrap(),
                xml
            );
        }
    }

    #[test]
    fn hybrid_envelope_rejects_invalid_lengths_and_a_different_identity() {
        let (certificate, signer) = identity();
        let (_, different) = identity();
        let mut blocks =
            encrypt(b"test payload", &certificate, CertificateEncryption::Hybrid).unwrap();
        assert!(matches!(
            different.decrypt(&blocks[4..], CertificateEncryption::Hybrid),
            Err(CryptoError::CertificateMismatch)
        ));
        blocks[4 + KEY_HASH_LEN..][..4].fill(0xff);
        assert!(matches!(
            signer.decrypt(&blocks[4..], CertificateEncryption::Hybrid),
            Err(CryptoError::InvalidCertificateEnvelope)
        ));
    }
}
