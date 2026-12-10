//! The ciphers of Tuya's local protocol: AES-128 in ECB with PKCS#7 padding (3.3 and 3.4), and
//! AES-128-GCM (3.5), on top of the `aes` block cipher the other modules already use; HMAC-SHA256
//! and CRC-32 for the frames.

use aes::cipher::{BlockCipherDecrypt, BlockCipherEncrypt, KeyInit};
use aes::Aes128;
use hmac::{Hmac, Mac};
use sha2::Sha256;

fn cipher(key: &[u8; 16]) -> Aes128 {
    Aes128::new(&(*key).into())
}

pub fn encrypt_block(key: &[u8; 16], block: [u8; 16]) -> [u8; 16] {
    block_with(&cipher(key), block)
}

fn block_with(c: &Aes128, block: [u8; 16]) -> [u8; 16] {
    let mut b = block.into();
    c.encrypt_block(&mut b);
    b.into()
}

pub fn ecb_encrypt(key: &[u8; 16], plain: &[u8]) -> Vec<u8> {
    let c = cipher(key);
    let pad = 16 - plain.len() % 16;
    let mut data = plain.to_vec();
    data.extend(std::iter::repeat_n(pad as u8, pad));
    data.chunks(16).flat_map(|ch| block_with(&c, ch.try_into().unwrap_or([0; 16]))).collect()
}

/// The plain text, its PKCS#7 padding removed; `None` when the key is not the device's (the
/// padding then makes no sense).
pub fn ecb_decrypt(key: &[u8; 16], data: &[u8]) -> Option<Vec<u8>> {
    if data.is_empty() || !data.len().is_multiple_of(16) {
        return None;
    }
    let c = cipher(key);
    let mut out = Vec::with_capacity(data.len());
    for ch in data.chunks(16) {
        let b: [u8; 16] = ch.try_into().ok()?;
        let mut block = b.into();
        c.decrypt_block(&mut block);
        out.extend(<[u8; 16]>::from(block));
    }
    let pad = *out.last()? as usize;
    if !(1..=16).contains(&pad) || out[out.len() - pad..].iter().any(|b| *b as usize != pad) {
        return None;
    }
    out.truncate(out.len() - pad);
    Some(out)
}

/// Multiplication in GF(2^128), as GCM defines it.
fn gmul(x: u128, y: u128) -> u128 {
    const R: u128 = 0xE1 << 120;
    let (mut z, mut v) = (0u128, y);
    for i in 0..128 {
        if (x >> (127 - i)) & 1 == 1 {
            z ^= v;
        }
        v = if v & 1 == 1 { (v >> 1) ^ R } else { v >> 1 };
    }
    z
}

fn ghash(h: u128, aad: &[u8], data: &[u8]) -> u128 {
    let mut y = 0u128;
    for part in [aad, data] {
        for ch in part.chunks(16) {
            let mut b = [0u8; 16];
            b[..ch.len()].copy_from_slice(ch);
            y = gmul(y ^ u128::from_be_bytes(b), h);
        }
    }
    let lengths = (((aad.len() as u128) * 8) << 64) | ((data.len() as u128) * 8);
    gmul(y ^ lengths, h)
}

fn ctr(c: &Aes128, j0: u128, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    for (i, ch) in data.chunks(16).enumerate() {
        let counter = (j0 & !0xFFFF_FFFF) | ((j0 as u32).wrapping_add(i as u32 + 1) as u128);
        let ks = block_with(c, counter.to_be_bytes());
        out.extend(ch.iter().zip(ks).map(|(a, b)| a ^ b));
    }
    out
}

fn gcm_parts(key: &[u8; 16], nonce: &[u8; 12]) -> (Aes128, u128, u128) {
    let c = cipher(key);
    let h = u128::from_be_bytes(block_with(&c, [0; 16]));
    let mut j0 = [0u8; 16];
    j0[..12].copy_from_slice(nonce);
    j0[15] = 1;
    (c, h, u128::from_be_bytes(j0))
}

pub fn gcm_encrypt(key: &[u8; 16], nonce: &[u8; 12], aad: &[u8], plain: &[u8]) -> (Vec<u8>, [u8; 16]) {
    let (c, h, j0) = gcm_parts(key, nonce);
    let data = ctr(&c, j0, plain);
    let tag = ghash(h, aad, &data) ^ u128::from_be_bytes(block_with(&c, j0.to_be_bytes()));
    (data, tag.to_be_bytes())
}

pub fn gcm_decrypt(key: &[u8; 16], nonce: &[u8; 12], aad: &[u8], data: &[u8], tag: &[u8]) -> Option<Vec<u8>> {
    let (c, h, j0) = gcm_parts(key, nonce);
    let expected = (ghash(h, aad, data) ^ u128::from_be_bytes(block_with(&c, j0.to_be_bytes()))).to_be_bytes();
    if tag.len() != 16 || expected.iter().zip(tag).fold(0u8, |acc, (a, b)| acc | (a ^ b)) != 0 {
        return None;
    }
    Some(ctr(&c, j0, data))
}

pub fn hmac(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut mac = <Hmac<Sha256> as hmac::KeyInit>::new_from_slice(key).expect("any key");
    mac.update(data);
    mac.finalize().into_bytes().into()
}

pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for b in data {
        crc ^= u32::from(*b);
        for _ in 0..8 {
            crc = if crc & 1 == 1 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}
