//! `update.json`: o que a release publica, assinado com a chave do projeto. Nada dele vale antes da assinatura.
use crate::{FILES, MAX_FILE};
use frog_devland_win::crypto::{self, Digest};
use serde_json::Value;

/// Um arquivo da release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// Nome, sem pasta.
    pub name: String,
    /// Bytes.
    pub size: u64,
    /// SHA-256.
    pub sha256: Digest,
}

/// Uma release conferida.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    /// `X.Y.Z`.
    pub version: String,
    /// O pacote.
    pub zip: Item,
    /// Os exes, na ordem de [`FILES`].
    pub files: Vec<Item>,
}

/// `X.Y.Z` → números. Só esse formato (sem `v`, sem sufixo).
fn parse_version(v: &str) -> Option<[u32; 3]> {
    let mut it = v.split('.');
    let mut n = || {
        let p = it.next()?;
        (!p.is_empty() && p.len() <= 6 && p.bytes().all(|b| b.is_ascii_digit())).then(|| p.parse().ok())?
    };
    let out = [n()?, n()?, n()?];
    it.next().is_none().then_some(out)
}

/// `latest` é maior que `current`? Versão fora do formato nunca é.
pub fn newer(latest: &str, current: &str) -> bool {
    matches!((parse_version(latest), parse_version(current)), (Some(a), Some(b)) if a > b)
}

/// Chave pública embutida (`None` = ainda não gerada).
pub fn public_key() -> Option<[u8; 64]> {
    #[cfg(feature = "test-source")]
    if let Ok(k) = std::env::var("DEVLAND_UPDATE_KEY") {
        return crypto::unhex(k.trim());
    }
    parse_key(include_str!("../update-key.hex"))
}

fn parse_key(text: &str) -> Option<[u8; 64]> {
    text.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#')).and_then(crypto::unhex)
}

fn item(v: &Value) -> Option<Item> {
    let name = v.get("name")?.as_str()?;
    let ok = (1..=80).contains(&name.len()) && !name.starts_with('.') && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'));
    let size = v.get("size")?.as_u64().filter(|s| (1..=MAX_FILE).contains(s))?;
    let sha256 = crypto::unhex(v.get("sha256")?.as_str()?)?;
    ok.then(|| Item { name: name.to_owned(), size, sha256 })
}

impl Release {
    /// Confere a assinatura (`sig` = 128 dígitos hexadecimais de r‖s sobre os bytes de `json`) e só então lê.
    pub fn verified(json: &[u8], sig: &[u8], key: &[u8; 64]) -> Result<Self, String> {
        let sig = std::str::from_utf8(sig).ok().and_then(|s| crypto::unhex::<64>(s.trim())).ok_or("assinatura ilegível")?;
        if !crypto::ecdsa_p256_ok(key, &crypto::sha256(json)?, &sig) {
            return Err("assinatura não confere".into());
        }
        Self::parse(json).ok_or_else(|| "manifesto inválido".into())
    }

    fn parse(json: &[u8]) -> Option<Self> {
        let v: Value = serde_json::from_slice(json).ok()?;
        let field = |k: &str| v.get(k).and_then(Value::as_str);
        // Outro app ou outra arquitetura assinados com a mesma chave não servem aqui.
        if field("app") != Some("frog-devland") || field("arch") != Some("x64") {
            return None;
        }
        let version = field("version").filter(|x| parse_version(x).is_some())?.to_owned();
        let list = v.get("files")?.as_array()?.iter().map(item).collect::<Option<Vec<_>>>()?;
        let files: Vec<Item> = FILES.iter().filter_map(|f| list.iter().find(|i| i.name == *f).cloned()).collect();
        if list.len() != FILES.len() || files.len() != FILES.len() {
            return None;
        }
        Some(Self { version, zip: item(v.get("zip")?).filter(|z| z.name.ends_with(".zip"))?, files })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn json(version: &str, files: &[(&str, u64, String)]) -> String {
        let f: Vec<Value> = files.iter().map(|(n, s, h)| serde_json::json!({ "name": n, "size": s, "sha256": h })).collect();
        serde_json::json!({ "app": "frog-devland", "arch": "x64", "version": version, "zip": { "name": "p.zip", "size": 1, "sha256": "00".repeat(32) }, "files": f }).to_string()
    }

    fn four() -> Vec<(&'static str, u64, String)> {
        FILES.iter().map(|f| (*f, 3, "ab".repeat(32))).collect()
    }

    #[test]
    fn versions() {
        assert!(newer("1.3.1", "1.3.0") && newer("1.10.0", "1.9.9") && newer("2.0.0", "1.99.99"));
        assert!(!newer("1.3.0", "1.3.0") && !newer("1.2.9", "1.3.0"));
        for bad in ["v1.4.0", "1.4", "1.4.0-rc.1", "1.4.0.1", "", "1..0", "+1.4.0", "1.4.99999999"] {
            assert!(!newer(bad, "1.0.0"), "{bad}");
        }
    }

    #[test]
    fn manifest_is_strict() {
        let good = json("1.4.0", &four());
        let r = Release::parse(good.as_bytes()).expect("válido");
        assert_eq!(r.files.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), FILES);
        assert!(Release::parse(json("1.4", &four()).as_bytes()).is_none(), "versão");
        assert!(Release::parse(json("1.4.0", &four()[..3]).as_bytes()).is_none(), "falta um exe");
        let mut extra = four();
        extra.push(("outro.exe", 1, "ab".repeat(32)));
        assert!(Release::parse(json("1.4.0", &extra).as_bytes()).is_none(), "exe a mais");
        for (from, to) in [("x64", "arm64"), ("\"frog-devland\"", "\"outro\""), ("p.zip", "../p.zip"), ("p.zip", "p.exe"), ("\"size\":3", "\"size\":0")] {
            assert!(Release::parse(good.replace(from, to).as_bytes()).is_none(), "{from} → {to}");
        }
    }

    #[test]
    fn nothing_is_read_without_the_signature() {
        let good = json("1.4.0", &four());
        assert!(Release::verified(good.as_bytes(), "00".repeat(64).as_bytes(), &[1; 64]).unwrap_err().contains("não confere"));
        assert!(Release::verified(good.as_bytes(), b"lixo", &[1; 64]).unwrap_err().contains("ilegível"));
    }

    #[test]
    fn key_file() {
        assert_eq!(parse_key("# nada\n\n"), None);
        assert_eq!(parse_key(&format!("# c\n{}\n", "01".repeat(64))), Some([1; 64]));
        let text = include_str!("../update-key.hex");
        let empty = text.lines().all(|l| l.trim().is_empty() || l.starts_with('#'));
        assert!(empty || parse_key(text).is_some(), "update-key.hex: vazio ou 128 dígitos");
    }
}
