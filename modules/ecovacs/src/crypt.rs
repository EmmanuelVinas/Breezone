//! The account's e-mail, encrypted for Ecovacs when it asks to confirm a new device: with the
//! public key it gives (`common/getConfig`), RSA (PKCS#1 v1.5) or P-256 (ECIES: an ephemeral
//! key, HKDF-SHA256 of the shared secret with the ephemeral key as info, AES-256-GCM; the
//! ephemeral key, the nonce and the cipher with its tag follow each other).

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use p256::pkcs8::DecodePublicKey;
use rand_core::{CryptoRng, RngCore};

/// The randomness of the host.
pub struct Rng;

impl RngCore for Rng {
    fn next_u32(&mut self) -> u32 {
        let mut b = [0u8; 4];
        self.fill_bytes(&mut b);
        u32::from_le_bytes(b)
    }

    fn next_u64(&mut self) -> u64 {
        let mut b = [0u8; 8];
        self.fill_bytes(&mut b);
        u64::from_le_bytes(b)
    }

    fn fill_bytes(&mut self, dest: &mut [u8]) {
        let _ = self.try_fill_bytes(dest);
    }

    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), rand_core::Error> {
        getrandom::fill(dest).map_err(|_| rand_core::Error::from(core::num::NonZeroU32::new(rand_core::Error::CUSTOM_START).expect("non-zero")))
    }
}

impl CryptoRng for Rng {}

/// `data` encrypted with the public key (DER, SubjectPublicKeyInfo).
pub fn encrypt(der: &[u8], data: &[u8]) -> Result<Vec<u8>, String> {
    if let Ok(key) = rsa::RsaPublicKey::from_public_key_der(der) {
        return key.encrypt(&mut Rng, rsa::Pkcs1v15Encrypt, data).map_err(|e| e.to_string());
    }
    let key = p256::PublicKey::from_public_key_der(der).map_err(|_| "clé publique d'Ecovacs inconnue".to_string())?;
    ecies(&key, data, &mut Rng)
}

pub fn ecies(key: &p256::PublicKey, data: &[u8], rng: &mut (impl RngCore + CryptoRng)) -> Result<Vec<u8>, String> {
    let ephemeral = p256::ecdh::EphemeralSecret::random(rng);
    let public = p256::EncodedPoint::from(ephemeral.public_key());
    let mut k = [0u8; 32];
    ephemeral.diffie_hellman(key).extract::<sha2::Sha256>(None).expand(public.as_bytes(), &mut k).map_err(|e| e.to_string())?;
    let cipher = Aes256Gcm::new_from_slice(&k).map_err(|e| e.to_string())?;
    let mut nonce = [0u8; 12];
    rng.fill_bytes(&mut nonce);
    let sealed = cipher.encrypt(Nonce::from_slice(&nonce), data).map_err(|_| "chiffrement impossible".to_string())?;
    let mut out = public.as_bytes().to_vec();
    out.extend_from_slice(&nonce);
    out.extend(sealed);
    Ok(out)
}
