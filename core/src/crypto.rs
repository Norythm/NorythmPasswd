use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, AesGcm,
};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::Engine as _;
use ed25519_dalek::{Signature, VerifyingKey};
use pbkdf2::pbkdf2_hmac;
use rand::{rngs::OsRng, RngCore};
use sha2::{Digest, Sha256};
use typenum::U16;
use zeroize::{Zeroize, Zeroizing};

type Aes256Gcm16 = AesGcm<aes::Aes256, U16, U16>;

const SECURITY_PEPPER: &str = "MasterVault_Security_Pepper_2026";
pub const VAULT_VERSION_V2: u8 = 0x02;
pub const VAULT_V3_MAGIC: [u8; 4] = *b"NPV3";
pub const VAULT_VERSION_V3: u8 = 0x03;
pub const KDF_ID_ARGON2ID: u8 = 0x01;
pub const V3_HEADER_LEN: usize = 48;
pub const V3_NONCE_LEN: usize = 12;

pub const ARGON2_DEFAULT_M_COST: u32 = 65_536;
pub const ARGON2_DEFAULT_T_COST: u32 = 3;
pub const ARGON2_DEFAULT_P_COST: u32 = 4;
pub const ARGON2_MAX_M_COST: u32 = 1_048_576;
pub const ARGON2_MAX_T_COST: u32 = 20;
pub const ARGON2_MAX_P_COST: u32 = 16;

pub const PUBLIC_KEY_BYTES: [u8; 32] = [
    197, 216, 244, 186, 38, 252, 223, 220,
    78, 217, 96, 45, 212, 89, 179, 99,
    72, 132, 117, 32, 199, 224, 182, 7,
    176, 207, 100, 148, 51, 17, 40, 151,
];

pub const PBKDF2_ITERATIONS: u32 = 100_000;
pub const KEY_LEN: usize = 32;
pub const SALT_LEN: usize = 16;
pub const IV_LEN: usize = 16;
pub const TAG_LEN: usize = 16;

pub type MasterKey = Zeroizing<[u8; KEY_LEN]>;
pub type DecryptResult = Result<(Zeroizing<Vec<u8>>, MasterKey, bool), CryptoError>;
pub type V3EncryptResult = Result<(Vec<u8>, MasterKey, [u8; SALT_LEN]), CryptoError>;
pub type V3DecryptResult =
    Result<(Zeroizing<Vec<u8>>, MasterKey, [u8; SALT_LEN], Argon2Params), CryptoError>;
pub type V3KeyDecryptResult =
    Result<(Zeroizing<Vec<u8>>, [u8; SALT_LEN], Argon2Params), CryptoError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Zeroize)]
pub struct Argon2Params {
    pub m_cost: u32,
    pub t_cost: u32,
    pub p_cost: u32,
}

impl Default for Argon2Params {
    fn default() -> Self {
        Self {
            m_cost: ARGON2_DEFAULT_M_COST,
            t_cost: ARGON2_DEFAULT_T_COST,
            p_cost: ARGON2_DEFAULT_P_COST,
        }
    }
}

impl Argon2Params {
    pub fn validate(&self) -> Result<(), CryptoError> {
        if self.m_cost == 0 || self.m_cost > ARGON2_MAX_M_COST {
            return Err(CryptoError::InvalidHeader(format!(
                "m_cost out of bounds: {}",
                self.m_cost
            )));
        }
        if self.t_cost == 0 || self.t_cost > ARGON2_MAX_T_COST {
            return Err(CryptoError::InvalidHeader(format!(
                "t_cost out of bounds: {}",
                self.t_cost
            )));
        }
        if self.p_cost == 0 || self.p_cost > ARGON2_MAX_P_COST {
            return Err(CryptoError::InvalidHeader(format!(
                "p_cost out of bounds: {}",
                self.p_cost
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CryptoError {
    InvalidKeyLength(usize),
    InvalidDataLength(usize),
    InvalidHeader(String),
    InvalidHex(String),
    EncryptionFailed,
    DecryptionFailed,
    Argon2Error(String),
}

impl std::fmt::Display for CryptoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidKeyLength(n) => write!(f, "invalid key length: {n} (expected {KEY_LEN})"),
            Self::InvalidDataLength(n) => write!(f, "data too short: {n} bytes"),
            Self::InvalidHeader(e) => write!(f, "invalid vault header: {e}"),
            Self::InvalidHex(e) => write!(f, "invalid hex: {e}"),
            Self::EncryptionFailed => write!(f, "encryption failed"),
            Self::DecryptionFailed => write!(f, "decryption failed"),
            Self::Argon2Error(e) => write!(f, "argon2 error: {e}"),
        }
    }
}

impl std::error::Error for CryptoError {}

impl From<argon2::Error> for CryptoError {
    fn from(e: argon2::Error) -> Self {
        CryptoError::Argon2Error(e.to_string())
    }
}

pub fn verify_license_key_with(key: &str, verifying_key: &VerifyingKey) -> Option<String> {
    let (payload_b64, sig_b64) = key.split_once('.')?;
    let payload = base64::engine::general_purpose::STANDARD
        .decode(payload_b64.trim())
        .ok()?;
    let sig_bytes = base64::engine::general_purpose::STANDARD
        .decode(sig_b64.trim())
        .ok()?;
    let sig_array: [u8; 64] = sig_bytes.as_slice().try_into().ok()?;
    let signature = Signature::from_bytes(&sig_array);
    verifying_key.verify_strict(&payload, &signature).ok()?;
    String::from_utf8(payload).ok()
}

pub fn verify_license_key(key: &str) -> Option<String> {
    if PUBLIC_KEY_BYTES == [0u8; 32] {
        return None;
    }
    let verifying_key = VerifyingKey::from_bytes(&PUBLIC_KEY_BYTES).ok()?;
    verify_license_key_with(key, &verifying_key)
}

pub fn sign_license_key_ed25519(
    private_key_hex: &str,
    payload: &str,
) -> Result<String, CryptoError> {
    use ed25519_dalek::{Signer, SigningKey};

    let priv_bytes = Zeroizing::new(
        hex::decode(private_key_hex.trim()).map_err(|e| CryptoError::InvalidHex(e.to_string()))?,
    );
    let key_bytes: Zeroizing<[u8; 32]> = Zeroizing::new(
        priv_bytes
            .as_slice()
            .try_into()
            .map_err(|_| CryptoError::InvalidKeyLength(priv_bytes.len()))?,
    );
    let signing_key = SigningKey::from_bytes(&key_bytes);
    let sig = signing_key.sign(payload.as_bytes());
    let payload_b64 = base64::engine::general_purpose::STANDARD.encode(payload);
    let sig_b64 = base64::engine::general_purpose::STANDARD.encode(sig.to_bytes());
    Ok(format!("{payload_b64}.{sig_b64}"))
}

fn normalize_argon2_salt(salt: &[u8]) -> Vec<u8> {
    if salt.len() >= 8 {
        salt.to_vec()
    } else {
        let mut hasher = Sha256::new();
        hasher.update(b"MasterPasswd_Argon2_Salt_Pad:");
        hasher.update(salt);
        hasher.finalize().to_vec()
    }
}

pub fn derive_key_argon2id_with_params(
    password: &[u8],
    salt: &[u8],
    argon_params: Argon2Params,
) -> Result<MasterKey, CryptoError> {
    argon_params.validate()?;
    let mut key = Zeroizing::new([0u8; KEY_LEN]);
    let norm_salt = normalize_argon2_salt(salt);
    let params = Params::new(
        argon_params.m_cost,
        argon_params.t_cost,
        argon_params.p_cost,
        Some(KEY_LEN),
    )?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    argon
        .hash_password_into(password, &norm_salt, key.as_mut())
        .map_err(|e| CryptoError::Argon2Error(e.to_string()))?;
    Ok(key)
}

pub fn derive_key_argon2id(password: &[u8], salt: &[u8]) -> Result<MasterKey, CryptoError> {
    derive_key_argon2id_with_params(password, salt, Argon2Params::default())
}

pub fn is_v3_vault(data: &[u8]) -> bool {
    data.len() >= VAULT_V3_MAGIC.len() && data[..4] == VAULT_V3_MAGIC
}

fn encode_v3_header(
    params: Argon2Params,
    salt: [u8; SALT_LEN],
    nonce: [u8; V3_NONCE_LEN],
) -> [u8; V3_HEADER_LEN] {
    let mut header = [0u8; V3_HEADER_LEN];
    header[0..4].copy_from_slice(&VAULT_V3_MAGIC);
    header[4] = VAULT_VERSION_V3;
    header[5] = KDF_ID_ARGON2ID;
    header[6..8].copy_from_slice(&0u16.to_le_bytes());
    header[8..12].copy_from_slice(&params.m_cost.to_le_bytes());
    header[12..16].copy_from_slice(&params.t_cost.to_le_bytes());
    header[16..20].copy_from_slice(&params.p_cost.to_le_bytes());
    header[20..36].copy_from_slice(&salt);
    header[36..48].copy_from_slice(&nonce);
    header
}

struct ParsedV3Header<'a> {
    header: &'a [u8],
    params: Argon2Params,
    salt: [u8; SALT_LEN],
    nonce: [u8; V3_NONCE_LEN],
    ct_and_tag: &'a [u8],
}

fn parse_v3_header(data: &[u8]) -> Result<ParsedV3Header<'_>, CryptoError> {
    if data.len() < V3_HEADER_LEN + TAG_LEN {
        return Err(CryptoError::InvalidDataLength(data.len()));
    }
    let header = &data[..V3_HEADER_LEN];
    if header[0..4] != VAULT_V3_MAGIC {
        return Err(CryptoError::InvalidHeader("magic mismatch".to_string()));
    }
    if header[4] != VAULT_VERSION_V3 {
        return Err(CryptoError::InvalidHeader(format!(
            "unsupported version: {}",
            header[4]
        )));
    }
    if header[5] != KDF_ID_ARGON2ID {
        return Err(CryptoError::InvalidHeader(format!(
            "unsupported kdf_id: {}",
            header[5]
        )));
    }
    let flags = u16::from_le_bytes([header[6], header[7]]);
    if flags != 0 {
        return Err(CryptoError::InvalidHeader(format!(
            "unsupported flags: {flags}"
        )));
    }

    let params = Argon2Params {
        m_cost: u32::from_le_bytes([header[8], header[9], header[10], header[11]]),
        t_cost: u32::from_le_bytes([header[12], header[13], header[14], header[15]]),
        p_cost: u32::from_le_bytes([header[16], header[17], header[18], header[19]]),
    };
    params.validate()?;

    let mut salt = [0u8; SALT_LEN];
    salt.copy_from_slice(&header[20..36]);
    let mut nonce = [0u8; V3_NONCE_LEN];
    nonce.copy_from_slice(&header[36..48]);

    Ok(ParsedV3Header {
        header,
        params,
        salt,
        nonce,
        ct_and_tag: &data[V3_HEADER_LEN..],
    })
}

pub fn encrypt_vault_v3_with_key(
    plaintext: &[u8],
    key: &[u8],
    salt: [u8; SALT_LEN],
    params: Argon2Params,
) -> Result<Vec<u8>, CryptoError> {
    if key.len() != KEY_LEN {
        return Err(CryptoError::InvalidKeyLength(key.len()));
    }
    params.validate()?;

    let mut nonce = [0u8; V3_NONCE_LEN];
    OsRng.fill_bytes(&mut nonce);

    let header = encode_v3_header(params, salt, nonce);
    let cipher =
        Aes256Gcm::new_from_slice(key).map_err(|_| CryptoError::InvalidKeyLength(key.len()))?;
    let ct_and_tag = cipher
        .encrypt(
            aes_gcm::Nonce::from_slice(&nonce),
            Payload {
                msg: plaintext,
                aad: &header,
            },
        )
        .map_err(|_| CryptoError::EncryptionFailed)?;

    let mut out = Vec::with_capacity(V3_HEADER_LEN + ct_and_tag.len());
    out.extend_from_slice(&header);
    out.extend_from_slice(&ct_and_tag);
    Ok(out)
}

pub fn encrypt_vault_v3(plaintext: &[u8], password: &[u8]) -> V3EncryptResult {
    let params = Argon2Params::default();
    let salt = generate_salt();
    let key = derive_key_argon2id_with_params(password, &salt, params)?;
    let blob = encrypt_vault_v3_with_key(plaintext, key.as_ref(), salt, params)?;
    Ok((blob, key, salt))
}

pub fn decrypt_vault_v3_with_key(data: &[u8], key: &[u8]) -> V3KeyDecryptResult {
    if key.len() != KEY_LEN {
        return Err(CryptoError::InvalidKeyLength(key.len()));
    }
    if data.len() < V3_HEADER_LEN + TAG_LEN {
        return Err(CryptoError::InvalidDataLength(data.len()));
    }
    let header = &data[..V3_HEADER_LEN];
    let nonce = &header[36..48];
    let ct_and_tag = &data[V3_HEADER_LEN..];

    let cipher =
        Aes256Gcm::new_from_slice(key).map_err(|_| CryptoError::InvalidKeyLength(key.len()))?;
    let plain = Zeroizing::new(
        cipher
            .decrypt(
                aes_gcm::Nonce::from_slice(nonce),
                Payload {
                    msg: ct_and_tag,
                    aad: header,
                },
            )
            .map_err(|_| CryptoError::DecryptionFailed)?,
    );

    let parsed = parse_v3_header(data)?;
    Ok((plain, parsed.salt, parsed.params))
}

pub fn decrypt_vault_v3(data: &[u8], password: &[u8]) -> V3DecryptResult {
    let parsed = parse_v3_header(data)?;
    let key = derive_key_argon2id_with_params(password, &parsed.salt, parsed.params)?;
    let cipher = Aes256Gcm::new_from_slice(key.as_ref())
        .map_err(|_| CryptoError::InvalidKeyLength(KEY_LEN))?;
    let plain = Zeroizing::new(
        cipher
            .decrypt(
                aes_gcm::Nonce::from_slice(&parsed.nonce),
                Payload {
                    msg: parsed.ct_and_tag,
                    aad: parsed.header,
                },
            )
            .map_err(|_| CryptoError::DecryptionFailed)?,
    );
    Ok((plain, key, parsed.salt, parsed.params))
}

pub fn derive_key_pbkdf2(password: &[u8], salt: &[u8]) -> Zeroizing<[u8; 32]> {
    let mut key = Zeroizing::new([0u8; KEY_LEN]);
    pbkdf2_hmac::<Sha256>(password, salt, PBKDF2_ITERATIONS, key.as_mut());
    key
}

pub fn derive_key(password: &[u8], salt: &[u8]) -> Result<Zeroizing<[u8; 32]>, CryptoError> {
    derive_key_argon2id(password, salt)
}

pub fn generate_salt() -> [u8; SALT_LEN] {
    let mut salt = [0u8; SALT_LEN];
    OsRng.fill_bytes(&mut salt);
    salt
}

pub fn encrypt_vault_data(key: &[u8], plaintext: &[u8]) -> Result<Vec<u8>, CryptoError> {
    if key.len() != KEY_LEN {
        return Err(CryptoError::InvalidKeyLength(key.len()));
    }
    let mut iv = [0u8; IV_LEN];
    OsRng.fill_bytes(&mut iv);

    let cipher = Aes256Gcm16::new_from_slice(key).map_err(|_| CryptoError::InvalidKeyLength(key.len()))?;
    let ct_and_tag = cipher
        .encrypt(aes_gcm::Nonce::<U16>::from_slice(&iv), plaintext)
        .map_err(|_| CryptoError::EncryptionFailed)?;
    let (ct, tag) = ct_and_tag.split_at(ct_and_tag.len() - TAG_LEN);

    let mut out = Vec::with_capacity(1 + IV_LEN + TAG_LEN + ct.len());
    out.push(VAULT_VERSION_V2);
    out.extend_from_slice(&iv);
    out.extend_from_slice(tag);
    out.extend_from_slice(ct);
    Ok(out)
}

fn decrypt_vault_raw(key: &[u8], raw: &[u8]) -> Result<Zeroizing<Vec<u8>>, CryptoError> {
    if key.len() != KEY_LEN {
        return Err(CryptoError::InvalidKeyLength(key.len()));
    }
    if raw.len() < IV_LEN + TAG_LEN {
        return Err(CryptoError::InvalidDataLength(raw.len()));
    }
    let iv = &raw[..IV_LEN];
    let tag = &raw[IV_LEN..IV_LEN + TAG_LEN];
    let ct = &raw[IV_LEN + TAG_LEN..];

    let mut payload = Vec::with_capacity(ct.len() + TAG_LEN);
    payload.extend_from_slice(ct);
    payload.extend_from_slice(tag);

    let cipher = Aes256Gcm16::new_from_slice(key).map_err(|_| CryptoError::InvalidKeyLength(key.len()))?;
    cipher
        .decrypt(aes_gcm::Nonce::<U16>::from_slice(iv), payload.as_ref())
        .map(Zeroizing::new)
        .map_err(|_| CryptoError::DecryptionFailed)
}

pub fn decrypt_vault_data(key: &[u8], data: &[u8]) -> Result<Zeroizing<Vec<u8>>, CryptoError> {
    if key.len() != KEY_LEN {
        return Err(CryptoError::InvalidKeyLength(key.len()));
    }
    if data.first() == Some(&VAULT_VERSION_V2) {
        if let Ok(plain) = decrypt_vault_raw(key, &data[1..]) {
            return Ok(plain);
        }
    }
    decrypt_vault_raw(key, data)
}

pub fn decrypt_vault_dual_kdf(
    password: &[u8],
    salt: &[u8],
    data: &[u8],
) -> DecryptResult {
    if data.first() == Some(&VAULT_VERSION_V2) {
        let argon_key = derive_key_argon2id(password, salt)?;
        if let Ok(plain) = decrypt_vault_raw(argon_key.as_ref(), &data[1..]) {
            return Ok((plain, argon_key, false));
        }

        // Fallback: legacy V1 ciphertext whose random 16-byte IV starts with 0x02
        let pbkdf2_key = derive_key_pbkdf2(password, salt);
        if let Ok(plain) = decrypt_vault_raw(pbkdf2_key.as_ref(), data) {
            return Ok((plain, argon_key, true));
        }

        if let Ok(plain) = decrypt_vault_raw(argon_key.as_ref(), data) {
            return Ok((plain, argon_key, true));
        }

        Err(CryptoError::DecryptionFailed)
    } else {
        let pbkdf2_key = derive_key_pbkdf2(password, salt);
        if let Ok(plain) = decrypt_vault_raw(pbkdf2_key.as_ref(), data) {
            let target_argon_key = derive_key_argon2id(password, salt)?;
            return Ok((plain, target_argon_key, true));
        }

        let argon_key = derive_key_argon2id(password, salt)?;
        if let Ok(plain) = decrypt_vault_raw(argon_key.as_ref(), data) {
            return Ok((plain, argon_key, true));
        }

        Err(CryptoError::DecryptionFailed)
    }
}

pub fn decode_sys_config(b64: &str) -> Option<serde_json::Value> {
    let raw = base64::engine::general_purpose::STANDARD
        .decode(b64.trim())
        .ok()?;
    if raw.len() >= 28 {
        let (iv, rest) = raw.split_at(12);
        let (tag, ct) = rest.split_at(16);
        let pepper = Sha256::digest(SECURITY_PEPPER.as_bytes());
        if let Ok(cipher) = Aes256Gcm::new_from_slice(&pepper) {
            let mut payload = Vec::with_capacity(ct.len() + tag.len());
            payload.extend_from_slice(ct);
            payload.extend_from_slice(tag);
            if let Ok(plain) = cipher.decrypt(aes_gcm::Nonce::from_slice(iv), payload.as_ref()) {
                return serde_json::from_slice(&plain).ok();
            }
        }
    }
    serde_json::from_slice(&raw).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_mock_string() {
        let key = derive_key(b"correct horse battery staple", b"some-salt-value").expect("derive");
        let plaintext = b"{\"vault\": {\"example\": \"secret-data-123\"}}";
        let enc = encrypt_vault_data(key.as_ref(), plaintext).expect("encrypt");
        assert_eq!(enc[0], VAULT_VERSION_V2);
        assert_eq!(enc.len(), 1 + IV_LEN + TAG_LEN + plaintext.len());
        let dec = decrypt_vault_data(key.as_ref(), &enc).expect("decrypt");
        assert_eq!(dec.as_slice(), plaintext);
    }

    #[test]
    fn wrong_key_fails() {
        let key = derive_key(b"password-one", b"salt").expect("derive");
        let wrong = derive_key(b"password-two", b"salt").expect("derive");
        let enc = encrypt_vault_data(key.as_ref(), b"mock secret").expect("encrypt");
        assert!(decrypt_vault_data(wrong.as_ref(), &enc).is_err());
    }

    #[test]
    fn bad_key_len_rejected() {
        assert!(encrypt_vault_data(&[0u8; 16], b"x").is_err());
        assert!(decrypt_vault_data(&[0u8; 16], &[0u8; 64]).is_err());
    }

    #[test]
    fn truncated_data_rejected() {
        let key = derive_key(b"pw", b"salt").expect("derive");
        assert!(decrypt_vault_data(key.as_ref(), &[0u8; 10]).is_err());
    }

    #[test]
    fn dual_kdf_v2_header_and_pbkdf2_fallback() {
        let password = b"my-secure-password";
        let salt = b"sixteen_byte_salt_123";
        let secret = b"my-sensitive-credentials";

        let pbkdf2_key = derive_key_pbkdf2(password, salt);
        let iv = [0u8; IV_LEN];
        let cipher = Aes256Gcm16::new_from_slice(pbkdf2_key.as_ref()).unwrap();
        let ct_tag = cipher.encrypt(aes_gcm::Nonce::<U16>::from_slice(&iv), secret.as_ref()).unwrap();
        let (ct, tag) = ct_tag.split_at(ct_tag.len() - TAG_LEN);
        let mut v1_enc = Vec::new();
        v1_enc.extend_from_slice(&iv);
        v1_enc.extend_from_slice(tag);
        v1_enc.extend_from_slice(ct);

        let (dec1, argon_target_key, upgraded) =
            decrypt_vault_dual_kdf(password, salt, &v1_enc).expect("dual kdf pbkdf2");
        assert_eq!(dec1.as_slice(), secret);
        assert!(upgraded);

        let enc_v2 = encrypt_vault_data(argon_target_key.as_ref(), secret).expect("argon enc");
        assert_eq!(enc_v2[0], VAULT_VERSION_V2);

        let (dec2, _, upgraded2) =
            decrypt_vault_dual_kdf(password, salt, &enc_v2).expect("dual kdf argon");
        assert_eq!(dec2.as_slice(), secret);
        assert!(!upgraded2);
    }

    #[test]
    fn v1_ciphertext_with_0x02_iv_prefix_falls_back_to_pbkdf2() {
        let password = b"legacy-v1-password";
        let salt = b"sixteen_byte_salt_v1";
        let secret = b"{\"vault\":{\"Test\":{\"email\":\"a@b.c\",\"password\":\"pw\"}}}";

        let pbkdf2_key = derive_key_pbkdf2(password, salt);
        let mut iv = [0xABu8; IV_LEN];
        iv[0] = VAULT_VERSION_V2;

        let cipher = Aes256Gcm16::new_from_slice(pbkdf2_key.as_ref()).unwrap();
        let ct_tag = cipher
            .encrypt(aes_gcm::Nonce::<U16>::from_slice(&iv), secret.as_ref())
            .unwrap();
        let (ct, tag) = ct_tag.split_at(ct_tag.len() - TAG_LEN);

        let mut v1_enc = Vec::with_capacity(IV_LEN + TAG_LEN + ct.len());
        v1_enc.extend_from_slice(&iv);
        v1_enc.extend_from_slice(tag);
        v1_enc.extend_from_slice(ct);
        assert_eq!(v1_enc[0], VAULT_VERSION_V2);

        let (dec, argon_key, upgraded) =
            decrypt_vault_dual_kdf(password, salt, &v1_enc).expect("v1 0x02 fallback");
        assert_eq!(dec.as_slice(), secret);
        assert!(upgraded);

        let dec_raw = decrypt_vault_data(pbkdf2_key.as_ref(), &v1_enc).expect("direct v1 0x02");
        assert_eq!(dec_raw.as_slice(), secret);

        let enc_v2 = encrypt_vault_data(argon_key.as_ref(), &dec).expect("re-encrypt v2");
        let (dec2, _, upgraded2) =
            decrypt_vault_dual_kdf(password, salt, &enc_v2).expect("v2 decrypt");
        assert_eq!(dec2.as_slice(), secret);
        assert!(!upgraded2);
    }

    #[test]
    fn ed25519_strict_license_verification() {
        use ed25519_dalek::SigningKey;

        let mut secret = Zeroizing::new([0u8; 32]);
        OsRng.fill_bytes(secret.as_mut());
        let signing_key = SigningKey::from_bytes(&secret);
        let verifying_key = signing_key.verifying_key();
        let priv_hex = Zeroizing::new(hex::encode(secret.as_ref()));

        let license =
            sign_license_key_ed25519(&priv_hex, "LIF-user_xyz_123").expect("sign license");

        assert!(license.contains('.'));
        assert_eq!(
            verify_license_key_with(&license, &verifying_key),
            Some("LIF-user_xyz_123".to_string())
        );
        assert_eq!(verify_license_key(&license), None);

        let tampered = format!("tampered.{}", license.split('.').nth(1).unwrap());
        assert_eq!(verify_license_key_with(&tampered, &verifying_key), None);
    }

    #[test]
    fn v3_encrypt_decrypt_roundtrip_password_and_cached_key() {
        let password = b"v3-strong-passphrase";
        let plaintext = b"{\"vault\":{\"GitHub\":{\"email\":\"a@b.c\",\"password\":\"pw\"}}}";

        let (blob, key, salt) = encrypt_vault_v3(plaintext, password).expect("encrypt v3");
        assert!(is_v3_vault(&blob));
        assert_eq!(blob.len(), V3_HEADER_LEN + plaintext.len() + TAG_LEN);

        let (dec_pw, key2, salt2, params) =
            decrypt_vault_v3(&blob, password).expect("decrypt v3 with password");
        assert_eq!(dec_pw.as_slice(), plaintext);
        assert_eq!(key.as_ref(), key2.as_ref());
        assert_eq!(salt, salt2);
        assert_eq!(params, Argon2Params::default());

        let (dec_key, salt3, params3) =
            decrypt_vault_v3_with_key(&blob, key.as_ref()).expect("decrypt v3 with cached key");
        assert_eq!(dec_key.as_slice(), plaintext);
        assert_eq!(salt, salt3);
        assert_eq!(params, params3);

        // Re-encrypt using cached key produces fresh nonce and decrypts cleanly
        let blob2 = encrypt_vault_v3_with_key(b"updated", key.as_ref(), salt, params)
            .expect("re-encrypt with cached key");
        assert_ne!(&blob[36..48], &blob2[36..48]);
        let (dec_updated, _, _, _) =
            decrypt_vault_v3(&blob2, password).expect("decrypt updated v3");
        assert_eq!(dec_updated.as_slice(), b"updated");
    }

    #[test]
    fn v3_aad_tamper_detection_across_header_fields() {
        let password = b"tamper-test-password";
        let plaintext = b"sensitive-vault-json";
        let (blob, key, _) = encrypt_vault_v3(plaintext, password).expect("encrypt v3");

        // Flip 1 bit in magic (0), m_cost (8), t_cost (12), p_cost (16), salt (20), nonce (36)
        for &offset in &[0usize, 8, 12, 16, 20, 36] {
            let mut tampered = blob.clone();
            tampered[offset] ^= 0x01;
            assert_eq!(
                decrypt_vault_v3_with_key(&tampered, key.as_ref()),
                Err(CryptoError::DecryptionFailed),
                "expected DecryptionFailed when flipping bit at header offset {offset}"
            );
        }

        // Password path rejects in-bounds param, salt, and nonce flips with DecryptionFailed
        for &offset in &[8usize, 12, 16, 20, 36] {
            let mut tampered = blob.clone();
            tampered[offset] ^= 0x01;
            assert_eq!(
                decrypt_vault_v3(&tampered, password),
                Err(CryptoError::DecryptionFailed),
                "expected password-path DecryptionFailed at offset {offset}"
            );
        }

        // Crafted DoS Argon2 params rejected before key derivation
        let mut dos_blob = blob.clone();
        dos_blob[8..12].copy_from_slice(&(ARGON2_MAX_M_COST + 1).to_le_bytes());
        assert!(matches!(
            decrypt_vault_v3(&dos_blob, password),
            Err(CryptoError::InvalidHeader(_))
        ));
    }

    #[test]
    fn v3_wrong_password_rejected() {
        let (blob, _, _) = encrypt_vault_v3(b"secret", b"right-password").expect("encrypt v3");
        assert_eq!(
            decrypt_vault_v3(&blob, b"wrong-password"),
            Err(CryptoError::DecryptionFailed)
        );
    }
}
