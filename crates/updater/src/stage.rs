//! Consulta, download e preparo: `update\<versão>\{update.json, update.json.sig, bin\*.exe}`. A pasta só ganha o
//! nome final depois de tudo conferido.
use crate::manifest::{Release, newer, public_key};
use crate::{FILES, Item, MAX_FILE};
use frog_devland_win::crypto;
use std::path::{Path, PathBuf};
use std::time::Duration;

const JSON: &str = "update.json";
const SIG: &str = "update.json.sig";
/// Versão que não abriu ou não deu para instalar: não é tentada de novo.
const FAILED: &str = "failed";

/// De onde vem a release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// Releases do repositório (`dono/nome`) no GitHub.
    GitHub(&'static str),
    /// Pasta local (teste de ponta a ponta).
    #[cfg(feature = "test-source")]
    Dir(PathBuf),
}

impl Source {
    fn small(&self, name: &str) -> Result<Vec<u8>, String> {
        match self {
            Self::GitHub(repo) => frog_devland_win::net::https_get("github.com", &format!("/{repo}/releases/latest/download/{name}"), "application/octet-stream", 64 * 1024),
            #[cfg(feature = "test-source")]
            Self::Dir(d) => std::fs::read(d.join(name)).map_err(|e| e.to_string()),
        }
    }

    fn package(&self, r: &Release, to: &Path) -> Result<(), String> {
        let mut f = std::fs::File::create(to).map_err(|e| e.to_string())?;
        match self {
            // A tag da versão, não `latest`: uma release nova no meio do caminho não troca o pacote.
            Self::GitHub(repo) => frog_devland_win::net::https_download("github.com", &format!("/{repo}/releases/download/v{}/{}", r.version, r.zip.name), &mut f, r.zip.size).map(|_| ()),
            #[cfg(feature = "test-source")]
            Self::Dir(d) => std::fs::File::open(d.join(&r.zip.name)).and_then(|mut z| std::io::copy(&mut z, &mut f)).map(|_| ()).map_err(|e| e.to_string()),
        }
    }
}

/// Release publicada, com a assinatura já conferida.
#[derive(Debug, Clone)]
pub struct Found {
    /// O manifesto.
    pub release: Release,
    /// Já não deu certo nesta máquina: não baixar de novo.
    pub failed: bool,
    json: Vec<u8>,
    sig: Vec<u8>,
}

/// Versão pronta para instalar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Staged {
    /// `update\<versão>`.
    pub dir: PathBuf,
    /// O manifesto (assinatura conferida ao ler do disco).
    pub release: Release,
}

impl Staged {
    /// Lê e confere a assinatura de uma pasta preparada (não os exes: [`Staged::verify`]).
    pub fn load(dir: &Path) -> Result<Self, String> {
        let key = public_key().ok_or("sem chave pública")?;
        let read = |n: &str| {
            use std::io::Read;
            let mut v = Vec::new();
            std::fs::File::open(dir.join(n)).and_then(|f| f.take(64 * 1024).read_to_end(&mut v)).map(|_| v).map_err(|e| format!("{n}: {e}"))
        };
        Ok(Self { release: Release::verified(&read(JSON)?, &read(SIG)?, &key)?, dir: dir.to_path_buf() })
    }

    /// Caminho de um exe preparado.
    pub fn bin(&self, name: &str) -> PathBuf {
        self.dir.join("bin").join(name)
    }

    /// Confere tamanho e SHA-256 dos quatro exes.
    pub fn verify(&self) -> Result<(), String> {
        self.release.files.iter().try_for_each(|i| matches(&self.bin(&i.name), i))
    }
}

/// O arquivo é exatamente o `item`?
pub(crate) fn matches(p: &Path, item: &Item) -> Result<(), String> {
    let (sha, len) = crypto::sha256_file(p, MAX_FILE).map_err(|e| format!("{}: {e}", item.name))?;
    if len == item.size && sha == item.sha256 { Ok(()) } else { Err(format!("{}: conteúdo diferente do assinado", item.name)) }
}

/// Consulta a release publicada. `Ok(None)` = nada mais novo que `current`.
pub fn check(src: &Source, root: &Path, current: &str) -> Result<Option<Found>, String> {
    let key = public_key().ok_or("sem chave pública")?;
    let (json, sig) = (src.small(JSON)?, src.small(SIG)?);
    let release = Release::verified(&json, &sig, &key)?;
    let failed = failed(root).as_deref() == Some(release.version.as_str());
    Ok(newer(&release.version, current).then_some(Found { release, failed, json, sig }))
}

/// Baixa, confere e prepara. Já preparada e íntegra = não baixa de novo.
pub fn download(src: &Source, root: &Path, found: &Found) -> Result<Staged, String> {
    let r = &found.release;
    let dir = root.join(&r.version);
    if let Ok(s) = Staged::load(&dir)
        && s.release == *r
        && s.verify().is_ok()
    {
        return Ok(s);
    }
    let io = |e: std::io::Error| e.to_string();
    std::fs::create_dir_all(root).map_err(io)?;
    let tmp = root.join(format!("{}.tmp", r.version));
    for d in [&tmp, &dir] {
        if d.exists() {
            std::fs::remove_dir_all(d).map_err(io)?;
        }
    }
    let result = (|| {
        std::fs::create_dir_all(tmp.join("bin")).map_err(io)?;
        let zip = tmp.join("pkg.zip");
        src.package(r, &zip)?;
        matches(&zip, &r.zip)?;
        unzip(&tmp)?;
        let _ = std::fs::remove_file(&zip);
        std::fs::write(tmp.join(JSON), &found.json).map_err(io)?;
        std::fs::write(tmp.join(SIG), &found.sig).map_err(io)?;
        let s = Staged { dir: tmp.clone(), release: r.clone() };
        s.verify()?;
        std::fs::rename(&tmp, &dir).map_err(io)?;
        Ok(Staged { dir: dir.clone(), ..s })
    })();
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&tmp);
    }
    result
}

/// Extrai só os exes de `dir\pkg.zip` para `dir\bin` com o `tar.exe` do Windows (bsdtar: lê zip; argv, sem shell).
/// Caminhos relativos: ele converte os argumentos para ANSI e não acharia uma pasta de usuário fora dela.
fn unzip(dir: &Path) -> Result<(), String> {
    let tar = frog_devland_win::system::windows_dir().ok_or("pasta do Windows")?.join(r"System32\tar.exe");
    let mut args = vec!["-xf", "pkg.zip", "-C", "bin"];
    args.extend(FILES);
    match frog_devland_win::launch::output_in(&tar, &args, Some(dir), 4096, Some(Duration::from_secs(60))) {
        Ok((true, ..)) => Ok(()),
        Ok((false, _, err)) => Err(format!("tar: {}", String::from_utf8_lossy(&err).lines().next().unwrap_or("falhou").chars().take(160).collect::<String>())),
        Err(e) => Err(format!("tar: {e}")),
    }
}

/// A versão mais nova já preparada, maior que `current` e que ainda não falhou aqui.
pub fn staged(root: &Path, current: &str) -> Option<Staged> {
    let bad = failed(root);
    let mut best: Option<Staged> = None;
    for e in std::fs::read_dir(root).ok()?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !newer(&name, current) || bad.as_deref() == Some(name.as_str()) || best.as_ref().is_some_and(|b| !newer(&name, &b.release.version)) {
            continue;
        }
        if let Ok(s) = Staged::load(&e.path())
            && s.release.version == name
        {
            best = Some(s);
        }
    }
    best
}

/// Versão marcada como "não tentar de novo".
pub fn failed(root: &Path) -> Option<String> {
    std::fs::read_to_string(root.join(FAILED)).ok().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

pub(crate) fn set_failed(root: &Path, version: &str) {
    let _ = std::fs::create_dir_all(root).and_then(|()| std::fs::write(root.join(FAILED), version));
}

/// Apaga o que sobrou: preparos interrompidos, versões que não são mais novas que `current` e a que falhou.
pub fn clean(root: &Path, current: &str) {
    let bad = failed(root);
    for e in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let is_dir = e.file_type().is_ok_and(|t| t.is_dir());
        if is_dir && (!newer(&name, current) || bad.as_deref() == Some(name.as_str())) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
    if bad.is_some_and(|v| !newer(&v, current)) {
        let _ = std::fs::remove_file(root.join(FAILED));
    }
}
