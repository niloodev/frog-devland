//! SHA-256 e assinatura ECDSA P-256 pelo CNG do Windows (sem crate de criptografia): confere a atualização
//! baixada (ADR 0008). Bloqueia (disco): fora da UI.
use std::io::Read;
use std::path::Path;
use windows::Win32::Security::Cryptography::{
    BCRYPT_ECCPUBLIC_BLOB, BCRYPT_ECDSA_P256_ALG_HANDLE, BCRYPT_ECDSA_PUBLIC_P256_MAGIC, BCRYPT_FLAGS, BCRYPT_HASH_HANDLE, BCRYPT_KEY_HANDLE, BCRYPT_SHA256_ALG_HANDLE, BCryptCreateHash,
    BCryptDestroyHash, BCryptDestroyKey, BCryptFinishHash, BCryptHashData, BCryptImportKeyPair, BCryptVerifySignature,
};

/// Resumo SHA-256.
pub type Digest = [u8; 32];

/// SHA-256 em andamento.
pub struct Sha256(BCRYPT_HASH_HANDLE);

impl Drop for Sha256 {
    fn drop(&mut self) {
        // SAFETY: handle criado em `new` e destruído uma vez só.
        let _ = unsafe { BCryptDestroyHash(self.0) };
    }
}

impl Sha256 {
    /// Começa um resumo.
    pub fn new() -> Result<Self, String> {
        let mut h = BCRYPT_HASH_HANDLE::default();
        // SAFETY: pseudo-handle do SHA-256 (Windows 10+); `h` é local; o CNG aloca o próprio objeto.
        unsafe { BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut h, None, None, 0) }.ok().map_err(|e| e.message())?;
        Ok(Self(h))
    }

    /// Acrescenta bytes.
    pub fn update(&mut self, data: &[u8]) -> Result<(), String> {
        // SAFETY: handle vivo; `data` válido durante a chamada.
        unsafe { BCryptHashData(self.0, data, 0) }.ok().map_err(|e| e.message())
    }

    /// Fecha e devolve o resumo.
    pub fn finish(self) -> Result<Digest, String> {
        let mut out = [0u8; 32];
        // SAFETY: handle vivo; `out` tem os 32 bytes do SHA-256.
        unsafe { BCryptFinishHash(self.0, &mut out, 0) }.ok().map_err(|e| e.message())?;
        Ok(out)
    }
}

/// SHA-256 de `data`.
pub fn sha256(data: &[u8]) -> Result<Digest, String> {
    let mut h = Sha256::new()?;
    h.update(data)?;
    h.finish()
}

/// SHA-256 e tamanho de um arquivo; mais de `max` bytes = erro.
pub fn sha256_file(p: &Path, max: u64) -> Result<(Digest, u64), String> {
    let mut f = std::fs::File::open(p).map_err(|e| e.to_string())?;
    let mut h = Sha256::new()?;
    let mut buf = vec![0u8; 64 * 1024];
    let mut len = 0u64;
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            return Ok((h.finish()?, len));
        }
        len += n as u64;
        if len > max {
            return Err("arquivo grande demais".into());
        }
        h.update(&buf[..n])?;
    }
}

/// `sig` (r‖s, 64 bytes) é a assinatura ECDSA P-256 de `digest` pela chave pública `key` (X‖Y, 64 bytes)?
/// Qualquer falha = `false`.
pub fn ecdsa_p256_ok(key: &[u8; 64], digest: &Digest, sig: &[u8; 64]) -> bool {
    let mut blob = Vec::with_capacity(72);
    blob.extend_from_slice(&BCRYPT_ECDSA_PUBLIC_P256_MAGIC.to_le_bytes());
    blob.extend_from_slice(&32u32.to_le_bytes());
    blob.extend_from_slice(key);
    let mut k = BCRYPT_KEY_HANDLE::default();
    // SAFETY: `blob` é um BCRYPT_ECCPUBLIC_BLOB completo (cabeçalho de 8 bytes + X + Y); a chave importada é
    // destruída logo abaixo, e os slices vivem durante as chamadas.
    unsafe {
        if BCryptImportKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, None, BCRYPT_ECCPUBLIC_BLOB, &mut k, &blob, 0).is_err() {
            return false;
        }
        let ok = BCryptVerifySignature(k, None, digest, sig, BCRYPT_FLAGS(0)).is_ok();
        let _ = BCryptDestroyKey(k);
        ok
    }
}

/// Bytes em hexadecimal minúsculo.
pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// `N` bytes de um hexadecimal com exatamente `2N` dígitos.
pub fn unhex<const N: usize>(s: &str) -> Option<[u8; N]> {
    if s.len() != 2 * N || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0u8; N];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_vectors() {
        assert_eq!(hex(&sha256(b"abc").unwrap()), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(hex(&sha256(b"").unwrap()), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    }

    /// RFC 6979, A.2.5: P-256 + SHA-256, mensagem "sample".
    #[test]
    fn ecdsa_vector() {
        let key = unhex::<64>("60fed4ba255a9d31c961eb74c6356d68c049b8923b61fa6ce669622e60f29fb67903fe1008b8bc99a41ae9e95628bc64f2f1b20c2d7e9f5177a3c294d4462299").unwrap();
        let sig = unhex::<64>("efd48b2aacb6a8fd1140dd9cd45e81d69d2c877b56aaf991c34d0ea84eaf3716f7cb1c942d657c41d436c7a1b6e29f65f3e900dbb9aff4064dc4ab2f843acda8").unwrap();
        assert!(ecdsa_p256_ok(&key, &sha256(b"sample").unwrap(), &sig));
        assert!(!ecdsa_p256_ok(&key, &sha256(b"Sample").unwrap(), &sig), "outra mensagem");
        let mut bad = sig;
        bad[63] ^= 1;
        assert!(!ecdsa_p256_ok(&key, &sha256(b"sample").unwrap(), &bad), "assinatura mexida");
        assert!(!ecdsa_p256_ok(&[0; 64], &sha256(b"sample").unwrap(), &sig), "chave que não é um ponto da curva");
        assert!(!ecdsa_p256_ok(&key, &sha256(b"sample").unwrap(), &[0; 64]), "assinatura zerada");
    }

    #[test]
    fn hex_round_trip() {
        assert_eq!(unhex::<2>("0aFf"), Some([0x0a, 0xff]));
        assert!(unhex::<2>("0a").is_none() && unhex::<1>("zz").is_none() && unhex::<1>("+1").is_none());
    }
}
