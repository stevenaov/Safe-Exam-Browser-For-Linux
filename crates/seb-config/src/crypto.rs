use aes::cipher::{block_padding::Pkcs7, BlockDecryptMut, BlockEncryptMut, KeyIvInit};
use crate::certificate::{self, CertificateEncryption, CertificateIdentity};
use flate2::{read::GzDecoder, write::GzEncoder, Compression};
use hmac::{Hmac, Mac};
use pbkdf2::pbkdf2_hmac;
use rand::RngCore;
use sha2::Sha256;
use std::io::{Read, Write};
use thiserror::Error;

type Aes256CbcDec = cbc::Decryptor<aes::Aes256>;
type Aes256CbcEnc = cbc::Encryptor<aes::Aes256>;
type HmacSha256 = Hmac<Sha256>;

const GZIP_MAGIC: [u8; 2] = [0x1f, 0x8b];
const RNCRYPTOR_PBKDF2_ITERATIONS: u32 = 10_000;
const RNCRYPTOR_HEADER_LEN: usize = 34; // version(1) + options(1) + enc_salt(8) + hmac_salt(8) + iv(16)
const RNCRYPTOR_HMAC_LEN: usize = 32;
const MAX_DECOMPRESSED_SIZE: u64 = 64 * 1024 * 1024;

#[derive(Debug, Error)]
pub enum CryptoError {
    #[error("archivo .seb vacío o corrupto")]
    EmptyInput,
    #[error("error al descomprimir gzip: {0}")]
    GzipError(#[from] std::io::Error),
    #[error("el contenido descomprimido del .seb excede 64 MiB")]
    DecompressedSizeLimit,
    #[error("el archivo .seb está cifrado con contraseña; proporciónala con --password")]
    PasswordRequired,
    #[error("contraseña incorrecta o archivo .seb dañado (HMAC inválido)")]
    InvalidPasswordOrCorrupt,
    #[error("formato RNCryptor no soportado (versión {0})")]
    UnsupportedRncryptorVersion(u8),
    #[error("cifrado por certificado ({0}) aún no soportado en esta versión")]
    UnsupportedCertificateEncryption(String),
    #[error("selecciona el certificado PKCS#12 con la clave privada de este archivo .seb")]
    CertificateRequired,
    #[error("la clave privada no corresponde al certificado de este archivo .seb")]
    CertificateMismatch,
    #[error("la identidad PKCS#12 debe contener un certificado y una clave privada RSA")]
    MissingCertificateKey,
    #[error("contraseña de certificado inválida")]
    InvalidCertificatePassword,
    #[error("contenedor cifrado con certificado inválido o demasiado grande")]
    InvalidCertificateEnvelope,
    #[error("error al procesar el certificado o la clave RSA: {0}")]
    Certificate(#[from] openssl::error::ErrorStack),
    #[error("error al descifrar bloque AES-256-CBC")]
    DecryptFailed,
}

/// Decodifica el contenedor .seb (gzip externo + prefijo `plnd`/`pswd`/`pwcc` + gzip interno)
/// y devuelve los bytes del plist XML/binario listo para parsear.
pub fn decode_seb_container(raw: &[u8], password: Option<&str>) -> Result<Vec<u8>, CryptoError> {
    decode_seb_with_identity(raw, password, None)
}

pub fn decode_seb_with_identity(
    raw: &[u8],
    password: Option<&str>,
    identity: Option<&CertificateIdentity>,
) -> Result<Vec<u8>, CryptoError> {
    if raw.is_empty() {
        return Err(CryptoError::EmptyInput);
    }

    // 1. Si el archivo ya es XML/plist plano sin comprimir, devolverlo directamente.
    if looks_like_plist(raw) {
        return Ok(raw.to_vec());
    }

    // 2. Descomprimir capa gzip externa si corresponde.
    let inner = if is_gzip(raw) {
        gunzip(raw)?
    } else {
        raw.to_vec()
    };

    if looks_like_plist(&inner) {
        return Ok(inner);
    }

    if inner.len() < 4 {
        return Err(CryptoError::EmptyInput);
    }

    let prefix = &inner[..4];
    let payload = &inner[4..];

    match prefix {
        b"plnd" => {
            // Datos sin cifrar (habitualmente comprimidos con gzip).
            if is_gzip(payload) {
                gunzip(payload)
            } else {
                Ok(payload.to_vec())
            }
        }
        b"pswd" => {
            let decrypted = match password {
                Some(pwd) => decrypt_rncryptor(payload, pwd)?,
                None => decrypt_rncryptor(payload, "")
                    .map_err(|_| CryptoError::PasswordRequired)?,
            };
            if is_gzip(&decrypted) {
                gunzip(&decrypted)
            } else {
                Ok(decrypted)
            }
        }
        b"pwcc" => {
            // Según `BinaryParser.cs` y `ConfigurationRepository.cs` del SEB oficial:
            // - Sin contraseña del usuario, SEB prueba primero `""` (IsHash=true) y `SHA256("")`.
            // - Con contraseña del usuario, SEB aplica SHA-256 hex minúsculas antes de PBKDF2.
            let decrypted = match password {
                Some(pwd) => {
                    let hashed = crate::plist_parser::sha256_hex(pwd);
                    decrypt_rncryptor(payload, &hashed)
                        .or_else(|_| decrypt_rncryptor(payload, pwd))?
                }
                None => {
                    let empty_hash = crate::plist_parser::sha256_hex("");
                    decrypt_rncryptor(payload, "")
                        .or_else(|_| decrypt_rncryptor(payload, &empty_hash))
                        .map_err(|_| CryptoError::PasswordRequired)?
                }
            };
            if is_gzip(&decrypted) {
                gunzip(&decrypted)
            } else {
                Ok(decrypted)
            }
        }
        b"pkhs" | b"phsk" => {
            let identity = identity.ok_or(CryptoError::CertificateRequired)?;
            let mode = if prefix == b"pkhs" { CertificateEncryption::Legacy } else { CertificateEncryption::Hybrid };
            let inner = identity.decrypt(payload, mode)?;
            match decode_seb_container(&inner, password) {
                Err(CryptoError::CertificateRequired) => Err(CryptoError::InvalidCertificateEnvelope),
                result => result,
            }
        }
        b"pkph" => Err(CryptoError::UnsupportedCertificateEncryption("pkph".into())),
        _ => {
            // Intento de respaldo: algunos archivos pueden venir doblemente comprimidos.
            if is_gzip(&inner) {
                gunzip(&inner)
            } else {
                Ok(inner)
            }
        }
    }
}

pub fn encode_seb_for_certificate(
    plist_bytes: &[u8],
    certificate: &[u8],
    mode: CertificateEncryption,
    password: Option<&str>,
) -> Result<Vec<u8>, CryptoError> {
    let inner = match password {
        Some(password) => encode_password_block(plist_bytes, password)?,
        None => {
            let mut plain = Vec::with_capacity(4 + plist_bytes.len());
            plain.extend_from_slice(b"plnd");
            plain.extend_from_slice(plist_bytes);
            gzip(&plain)?
        }
    };
    gzip(&certificate::encrypt(&inner, certificate, mode)?)
}

/// Empaqueta bytes XML plist en un archivo `.seb` sin cifrar (`plnd` + gzip).
pub fn encode_plain_seb(plist_bytes: &[u8]) -> Result<Vec<u8>, CryptoError> {
    let compressed_plist = gzip(plist_bytes)?;
    let mut prefixed = Vec::with_capacity(4 + compressed_plist.len());
    prefixed.extend_from_slice(b"plnd");
    prefixed.extend_from_slice(&compressed_plist);
    gzip(&prefixed)
}

/// Empaqueta bytes XML plist en un archivo `.seb` cifrado con contraseña (`pswd` + RNCryptor v2 + gzip).
pub fn encode_password_seb(plist_bytes: &[u8], password: &str) -> Result<Vec<u8>, CryptoError> {
    gzip(&encode_password_block(plist_bytes, password)?)
}

fn encode_password_block(plist_bytes: &[u8], password: &str) -> Result<Vec<u8>, CryptoError> {
    let compressed_plist = gzip(plist_bytes)?;
    let encrypted = encrypt_rncryptor(&compressed_plist, password)?;
    let mut prefixed = Vec::with_capacity(4 + encrypted.len());
    prefixed.extend_from_slice(b"pswd");
    prefixed.extend_from_slice(&encrypted);
    Ok(prefixed)
}

fn is_gzip(data: &[u8]) -> bool {
    data.len() >= 2 && data[0] == GZIP_MAGIC[0] && data[1] == GZIP_MAGIC[1]
}

fn looks_like_plist(data: &[u8]) -> bool {
    let trimmed = data
        .iter()
        .position(|&b| !b.is_ascii_whitespace())
        .map(|idx| &data[idx..])
        .unwrap_or(data);
    trimmed.starts_with(b"<?xml")
        || trimmed.starts_with(b"<plist")
        || trimmed.starts_with(b"bplist00")
}

fn gunzip(data: &[u8]) -> Result<Vec<u8>, CryptoError> {
    let decoder = GzDecoder::new(data);
    let mut out = Vec::new();
    decoder.take(MAX_DECOMPRESSED_SIZE + 1).read_to_end(&mut out)?;
    if out.len() as u64 > MAX_DECOMPRESSED_SIZE {
        return Err(CryptoError::DecompressedSizeLimit);
    }
    Ok(out)
}

fn gzip(data: &[u8]) -> Result<Vec<u8>, CryptoError> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(data)?;
    Ok(encoder.finish()?)
}

pub(crate) fn decrypt_rncryptor(data: &[u8], password: &str) -> Result<Vec<u8>, CryptoError> {
    if data.len() <= RNCRYPTOR_HEADER_LEN + RNCRYPTOR_HMAC_LEN {
        return Err(CryptoError::InvalidPasswordOrCorrupt);
    }

    let version = data[0];
    if version != 2 && version != 3 {
        return Err(CryptoError::UnsupportedRncryptorVersion(version));
    }

    let enc_salt = &data[2..10];
    let hmac_salt = &data[10..18];
    let iv = &data[18..34];
    let ciphertext_end = data.len() - RNCRYPTOR_HMAC_LEN;
    let ciphertext = &data[34..ciphertext_end];
    let expected_hmac = &data[ciphertext_end..];

    let mut enc_key = [0u8; 32];
    let mut hmac_key = [0u8; 32];
    pbkdf2_hmac::<sha1::Sha1>(
        password.as_bytes(),
        enc_salt,
        RNCRYPTOR_PBKDF2_ITERATIONS,
        &mut enc_key,
    );
    pbkdf2_hmac::<sha1::Sha1>(
        password.as_bytes(),
        hmac_salt,
        RNCRYPTOR_PBKDF2_ITERATIONS,
        &mut hmac_key,
    );

    let mut mac =
        HmacSha256::new_from_slice(&hmac_key).map_err(|_| CryptoError::InvalidPasswordOrCorrupt)?;
    mac.update(&data[..ciphertext_end]);
    mac.verify_slice(expected_hmac)
        .map_err(|_| CryptoError::InvalidPasswordOrCorrupt)?;

    let mut buf = ciphertext.to_vec();
    let plaintext = Aes256CbcDec::new(&enc_key.into(), iv.into())
        .decrypt_padded_mut::<Pkcs7>(&mut buf)
        .map_err(|_| CryptoError::DecryptFailed)?;
    Ok(plaintext.to_vec())
}

pub(crate) fn encrypt_rncryptor(plaintext: &[u8], password: &str) -> Result<Vec<u8>, CryptoError> {
    let mut rng = rand::thread_rng();
    let mut enc_salt = [0u8; 8];
    let mut hmac_salt = [0u8; 8];
    let mut iv = [0u8; 16];
    rng.fill_bytes(&mut enc_salt);
    rng.fill_bytes(&mut hmac_salt);
    rng.fill_bytes(&mut iv);

    let mut enc_key = [0u8; 32];
    let mut hmac_key = [0u8; 32];
    pbkdf2_hmac::<sha1::Sha1>(
        password.as_bytes(),
        &enc_salt,
        RNCRYPTOR_PBKDF2_ITERATIONS,
        &mut enc_key,
    );
    pbkdf2_hmac::<sha1::Sha1>(
        password.as_bytes(),
        &hmac_salt,
        RNCRYPTOR_PBKDF2_ITERATIONS,
        &mut hmac_key,
    );

    let ciphertext = Aes256CbcEnc::new(&enc_key.into(), &iv.into())
        .encrypt_padded_vec_mut::<Pkcs7>(plaintext);

    let mut out = Vec::with_capacity(RNCRYPTOR_HEADER_LEN + ciphertext.len() + RNCRYPTOR_HMAC_LEN);
    out.push(0x02); // RNCryptor v2 (usado por SEB)
    out.push(0x01); // Password option
    out.extend_from_slice(&enc_salt);
    out.extend_from_slice(&hmac_salt);
    out.extend_from_slice(&iv);
    out.extend_from_slice(&ciphertext);

    let mut mac =
        HmacSha256::new_from_slice(&hmac_key).map_err(|_| CryptoError::InvalidPasswordOrCorrupt)?;
    mac.update(&out);
    out.extend_from_slice(&mac.finalize().into_bytes());

    Ok(out)
}
