//! The two ciphers of Gree's protocol: AES-128 in ECB with PKCS#7 padding (first firmwares), and
//! AES-128-GCM with a fixed nonce and associated data (firmwares from 2022 on). Both on top of the
//! `aes` block cipher the other modules already use.

use aes::cipher::{BlockCipherDecrypt, BlockCipherEncrypt, KeyInit};
use aes::Aes128;

/// The key every device takes for the binding, by cipher.
pub const GENERIC_V1: &[u8; 16] = b"a3K8Bx%2r8Y7#xDh";
pub const GENERIC_V2: &[u8; 16] = b"{yxAHAY_Lm6pbC/<";
const NONCE: [u8; 12] = [0x54, 0x40, 0x78, 0x44, 0x49, 0x67, 0x5a, 0x51, 0x6c, 0x5e, 0x63, 0x13];
const AAD: &[u8] = b"qualcomm-test";

fn cipher(key: &[u8]) -> Option<Aes128> {
    let key: [u8; 16] = key.try_into().ok()?;
    Some(Aes128::new(&key.into()))
}

fn encrypt_block(c: &Aes128, block: [u8; 16]) -> [u8; 16] {
    let mut b = block.into();
    c.encrypt_block(&mut b);
    b.into()
}

pub fn ecb_encrypt(key: &[u8], plain: &[u8]) -> Option<Vec<u8>> {
    let c = cipher(key)?;
    let pad = 16 - plain.len() % 16;
    let mut data = plain.to_vec();
    data.extend(std::iter::repeat_n(pad as u8, pad));
    Some(data.chunks(16).flat_map(|ch| encrypt_block(&c, ch.try_into().unwrap_or([0; 16]))).collect())
}

/// The plain text, its padding removed (some firmwares pad with anything: cut after the JSON).
pub fn ecb_decrypt(key: &[u8], data: &[u8]) -> Option<Vec<u8>> {
    if data.is_empty() || !data.len().is_multiple_of(16) {
        return None;
    }
    let c = cipher(key)?;
    let mut out = Vec::with_capacity(data.len());
    for ch in data.chunks(16) {
        let mut b: [u8; 16] = ch.try_into().ok()?;
        let mut block = b.into();
        c.decrypt_block(&mut block);
        b = block.into();
        out.extend(b);
    }
    let end = out.iter().rposition(|b| *b == b'}')? + 1;
    out.truncate(end);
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

/// The counter blocks from `J0 + 1` on, applied to `data`.
fn ctr(c: &Aes128, j0: u128, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    for (i, ch) in data.chunks(16).enumerate() {
        let counter = (j0 & !0xFFFF_FFFF) | ((j0 as u32).wrapping_add(i as u32 + 1) as u128);
        let ks = encrypt_block(c, counter.to_be_bytes());
        out.extend(ch.iter().zip(ks).map(|(a, b)| a ^ b));
    }
    out
}

fn gcm_parts(key: &[u8], nonce: &[u8; 12]) -> Option<(Aes128, u128, u128)> {
    let c = cipher(key)?;
    let h = u128::from_be_bytes(encrypt_block(&c, [0; 16]));
    let mut j0 = [0u8; 16];
    j0[..12].copy_from_slice(nonce);
    j0[15] = 1;
    Some((c, h, u128::from_be_bytes(j0)))
}

pub fn gcm_encrypt_with(key: &[u8], nonce: &[u8; 12], aad: &[u8], plain: &[u8]) -> Option<(Vec<u8>, [u8; 16])> {
    let (c, h, j0) = gcm_parts(key, nonce)?;
    let data = ctr(&c, j0, plain);
    let tag = ghash(h, aad, &data) ^ u128::from_be_bytes(encrypt_block(&c, j0.to_be_bytes()));
    Some((data, tag.to_be_bytes()))
}

pub fn gcm_decrypt_with(key: &[u8], nonce: &[u8; 12], aad: &[u8], data: &[u8], tag: &[u8]) -> Option<Vec<u8>> {
    let (c, h, j0) = gcm_parts(key, nonce)?;
    let expected = (ghash(h, aad, data) ^ u128::from_be_bytes(encrypt_block(&c, j0.to_be_bytes()))).to_be_bytes();
    // Compared in full, whatever differs first.
    if tag.len() != 16 || expected.iter().zip(tag).fold(0u8, |acc, (a, b)| acc | (a ^ b)) != 0 {
        return None;
    }
    Some(ctr(&c, j0, data))
}

pub fn gcm_encrypt(key: &[u8], plain: &[u8]) -> Option<(Vec<u8>, [u8; 16])> {
    gcm_encrypt_with(key, &NONCE, AAD, plain)
}

pub fn gcm_decrypt(key: &[u8], data: &[u8], tag: &[u8]) -> Option<Vec<u8>> {
    let mut plain = gcm_decrypt_with(key, &NONCE, AAD, data, tag)?;
    let end = plain.iter().rposition(|b| *b == b'}')? + 1;
    plain.truncate(end);
    Some(plain)
}
