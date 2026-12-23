//! A troca dos exes na própria pasta. Exe em uso pode ser renomeado, mas não sobrescrito: cada atual vira `.old`
//! e o novo entra com o nome dele. O app é o último e entra por cima (rename atômico): em nenhum instante a
//! pasta fica sem `frog-devland.exe`.
use crate::stage::{Staged, matches};
use crate::{FILES, stage};
use std::path::{Path, PathBuf};

/// Troca em andamento (linhas: a versão, a pasta do app e, se é para voltar, `back`). Existe do 1º rename até o
/// app novo dizer que abriu, ou até a volta terminar.
const TRYING: &str = "trying";
const BACK: &str = "back";
/// Falhas seguidas de disco com a mesma versão (`<versão> <n>`).
const TRIES: &str = "tries";
const MAX_TRIES: u32 = 3;

fn with(dir: &Path, name: &str, ext: &str) -> PathBuf {
    dir.join(format!("{name}{ext}"))
}

/// `rename` com insistência curta (até ~3 s): logo depois de um exe fechar, o Windows (ou o antivírus) ainda pode
/// segurar o arquivo por um instante.
fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    const ACCESS_DENIED: i32 = 5;
    const SHARING_VIOLATION: i32 = 32;
    for _ in 0..20 {
        match std::fs::rename(from, to) {
            Err(e) if matches!(e.raw_os_error(), Some(ACCESS_DENIED | SHARING_VIOLATION)) => std::thread::sleep(std::time::Duration::from_millis(150)),
            r => return r,
        }
    }
    std::fs::rename(from, to)
}

/// Dá para criar e apagar um arquivo na pasta do app?
pub fn writable(dir: &Path) -> bool {
    let p = dir.join(format!(".devland-write-{}", std::process::id()));
    let ok = std::fs::write(&p, b"").is_ok();
    let _ = std::fs::remove_file(&p);
    ok
}

/// Tira os `.old*` e `.new` de trocas anteriores. Um `.old` ainda em uso (ponte aberta num agente) vira
/// `.old1`…: o nome `.old` fica livre para a próxima.
pub fn sweep(dir: &Path) {
    for f in FILES {
        let _ = std::fs::remove_file(with(dir, f, ".new"));
        let _ = std::fs::remove_file(with(dir, f, ".old.tmp"));
        for n in 1..=9 {
            let _ = std::fs::remove_file(with(dir, f, &format!(".old{n}")));
        }
        let old = with(dir, f, ".old");
        if old.exists() && std::fs::remove_file(&old).is_err() {
            let _ = (1..=9).map(|n| with(dir, f, &format!(".old{n}"))).find(|p| !p.exists()).map(|p| std::fs::rename(&old, p));
        }
    }
}

/// Instala `s` em `dir` (o app já fechou). Erro = tudo como estava.
pub(crate) fn apply(root: &Path, s: &Staged, dir: &Path) -> Result<(), String> {
    s.verify()?;
    sweep(dir);
    if FILES.iter().any(|f| with(dir, f, ".old").exists()) {
        return Err("sobra de uma troca anterior em uso".into());
    }
    // A parte lenta primeiro, com os atuais intactos. Conferidos já na pasta final.
    for i in &s.release.files {
        let new = with(dir, &i.name, ".new");
        if let Err(e) = std::fs::copy(s.bin(&i.name), &new).map_err(|e| format!("{}: {e}", i.name)).and_then(|_| matches(&new, i)) {
            sweep(dir);
            return Err(e);
        }
    }
    std::fs::write(root.join(TRYING), format!("{}\n{}", s.release.version, dir.display())).map_err(|e| {
        sweep(dir);
        e.to_string()
    })?;
    for f in FILES.iter().rev() {
        if let Err(e) = put(dir, f) {
            let back = restore(dir);
            // Volta incompleta: a marca e os `.old` ficam para a próxima partida terminar.
            if back.is_ok() {
                let _ = std::fs::remove_file(root.join(TRYING));
            }
            return Err(format!("{f}: {e}{}", back.err().map(|b| format!("; ao desfazer: {b}")).unwrap_or_default()));
        }
    }
    Ok(())
}

fn put(dir: &Path, f: &str) -> std::io::Result<()> {
    let (cur, old, new) = (dir.join(f), with(dir, f, ".old"), with(dir, f, ".new"));
    if f == FILES[0] {
        // Cópia primeiro (inteira ou nada), depois o novo por cima.
        let tmp = with(dir, f, ".old.tmp");
        std::fs::copy(&cur, &tmp)?;
        std::fs::rename(&tmp, &old)?;
    } else {
        rename(&cur, &old)?;
    }
    rename(&new, &cur)
}

/// Devolve os `.old` aos nomes de antes. O novo em uso sai do caminho como `.old1`….
pub(crate) fn restore(dir: &Path) -> Result<(), String> {
    let mut err = None;
    for f in FILES {
        let (cur, old) = (dir.join(f), with(dir, f, ".old"));
        if old.exists() && std::fs::rename(&old, &cur).is_err() {
            let aside = (1..=9).map(|n| with(dir, f, &format!(".old{n}"))).find(|p| !p.exists());
            let away = if cur.exists() { aside.ok_or_else(|| std::io::Error::other("sem nome livre")).and_then(|p| rename(&cur, &p)) } else { Ok(()) };
            let r = away.and_then(|()| rename(&old, &cur));
            if let Err(e) = r {
                err = Some(format!("{f}: {e}"));
            }
        }
        let _ = std::fs::remove_file(with(dir, f, ".new"));
    }
    err.map_or(Ok(()), Err)
}

/// Há uma troca pela metade nesta pasta?
pub fn interrupted(root: &Path, dir: &Path) -> bool {
    trying(root, dir).is_some()
}

/// `(versão, é para voltar)` da troca em andamento, se ela é desta pasta (outra cópia do app não mexe nela).
fn trying(root: &Path, dir: &Path) -> Option<(String, bool)> {
    let s = std::fs::read_to_string(root.join(TRYING)).ok()?;
    let mut l = s.lines().map(str::trim);
    let v = l.next()?.to_owned();
    let ours = l.next().is_none_or(|d| Path::new(d) == dir);
    ours.then(|| (v, l.next() == Some(BACK)))
}

/// Na partida do app (com o mutex da instância): fecha uma troca que ficou pela metade; `None` = não havia.
/// Se a volta não der inteira, a marca e os `.old` ficam para a próxima partida. Devolve o que fez, para o log.
pub fn recover(root: &Path, dir: &Path, current: &str) -> Option<String> {
    let (v, back) = trying(root, dir)?;
    // A troca terminou, mas o aplicador não viveu para anotar.
    let done = if v == current && !back {
        format!("troca para a {v} concluída")
    } else {
        // Sem volta pedida, este app ainda é o de antes: o `.old` dele é só a cópia.
        if v != current {
            let _ = std::fs::remove_file(with(dir, FILES[0], ".old"));
        }
        stage::set_failed(root, &v);
        if let Err(e) = restore(dir) {
            return Some(format!("troca para a {v} interrompida: desfeita em parte ({e}); termina na próxima abertura"));
        }
        format!("troca para a {v} interrompida: desfeita")
    };
    let _ = std::fs::remove_file(root.join(TRYING));
    sweep(dir);
    Some(done)
}

/// O app novo abriu.
pub(crate) fn confirm(root: &Path) {
    let _ = std::fs::remove_file(root.join(TRYING));
    let _ = std::fs::remove_file(root.join(TRIES));
}

/// O app novo não abriu: volta e não tenta essa versão de novo.
pub(crate) fn reject(root: &Path, dir: &Path, version: &str) -> Result<(), String> {
    let _ = std::fs::write(root.join(TRYING), format!("{version}\n{}\n{BACK}", dir.display()));
    stage::set_failed(root, version);
    restore(dir)?;
    let _ = std::fs::remove_file(root.join(TRYING));
    Ok(())
}

/// Falha de disco (nada mudou): conta, e desiste da versão na 3ª seguida.
pub(crate) fn count_failure(root: &Path, version: &str) {
    let p = root.join(TRIES);
    let before = std::fs::read_to_string(&p).unwrap_or_default();
    let n = before.trim().strip_prefix(version).and_then(|n| n.trim().parse::<u32>().ok()).unwrap_or(0) + 1;
    if n >= MAX_TRIES {
        stage::set_failed(root, version);
        let _ = std::fs::remove_file(&p);
    } else {
        let _ = std::fs::write(&p, format!("{version} {n}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Item, Release};
    use frog_devland_win::crypto;

    struct Lab {
        base: PathBuf,
        root: PathBuf,
        dir: PathBuf,
        s: Staged,
    }

    impl Drop for Lab {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.base);
        }
    }

    fn lab(name: &str) -> Lab {
        let base = std::env::temp_dir().join(format!("devland-swap-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (root, dir) = (base.join("update"), base.join("app"));
        let st = root.join("1.4.0");
        std::fs::create_dir_all(st.join("bin")).unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        let files = FILES
            .iter()
            .map(|f| {
                let new = format!("novo {f}");
                std::fs::write(st.join("bin").join(f), &new).unwrap();
                std::fs::write(dir.join(f), format!("velho {f}")).unwrap();
                Item { name: (*f).into(), size: new.len() as u64, sha256: crypto::sha256(new.as_bytes()).unwrap() }
            })
            .collect::<Vec<_>>();
        let zip = Item { name: "p.zip".into(), size: 1, sha256: [0; 32] };
        Lab { s: Staged { dir: st, release: Release { version: "1.4.0".into(), zip, files } }, base, root, dir }
    }

    fn all(l: &Lab, prefix: &str) -> bool {
        FILES.iter().all(|f| std::fs::read_to_string(l.dir.join(f)).is_ok_and(|t| t == format!("{prefix} {f}")))
    }

    fn only_the_four(l: &Lab) -> bool {
        std::fs::read_dir(&l.dir).unwrap().count() == FILES.len()
    }

    #[test]
    fn swaps_and_confirms() {
        let l = lab("ok");
        apply(&l.root, &l.s, &l.dir).unwrap();
        assert!(all(&l, "novo") && l.dir.join("frog-devland.exe.old").exists());
        assert!(interrupted(&l.root, &l.dir) && !interrupted(&l.root, &l.base), "outra pasta não mexe na troca");
        confirm(&l.root);
        assert_eq!(recover(&l.root, &l.dir, "1.4.0"), None);
        sweep(&l.dir);
        assert!(all(&l, "novo") && only_the_four(&l));
    }

    #[test]
    fn a_version_that_does_not_open_goes_back() {
        let l = lab("volta");
        apply(&l.root, &l.s, &l.dir).unwrap();
        reject(&l.root, &l.dir, "1.4.0").unwrap();
        assert!(all(&l, "velho") && only_the_four(&l));
        assert_eq!(stage::failed(&l.root).as_deref(), Some("1.4.0"));
        // Não é tentada de novo, e a pasta dela sai na limpeza.
        assert!(stage::staged(&l.root, "1.3.0").is_none());
        stage::clean(&l.root, "1.3.0");
        assert!(!l.root.join("1.4.0").exists() && stage::failed(&l.root).is_some());
        stage::clean(&l.root, "1.4.0");
        assert!(stage::failed(&l.root).is_none(), "marca velha sai depois de passar da versão");
    }

    #[test]
    fn a_changed_file_changes_nothing() {
        let l = lab("mexido");
        std::fs::write(l.s.bin(FILES[2]), "outro conteúdo").unwrap();
        assert!(apply(&l.root, &l.s, &l.dir).unwrap_err().contains(FILES[2]));
        assert!(all(&l, "velho") && only_the_four(&l) && !l.root.join(TRYING).exists());
    }

    /// Queda no meio da troca, em cada ponto: a partida seguinte (ainda a versão antiga) devolve tudo.
    #[test]
    fn a_crash_at_any_point_recovers() {
        for stop in 0..FILES.len() {
            let l = lab(&format!("queda{stop}"));
            for i in &l.s.release.files {
                std::fs::copy(l.s.bin(&i.name), with(&l.dir, &i.name, ".new")).unwrap();
            }
            std::fs::write(l.root.join(TRYING), "1.4.0").unwrap();
            for f in FILES.iter().rev().take(stop) {
                put(&l.dir, f).unwrap();
            }
            // Pior caso do seguinte: já saiu do nome e o novo ainda não entrou.
            let next = FILES[FILES.len() - 1 - stop];
            if next != FILES[0] {
                std::fs::rename(l.dir.join(next), with(&l.dir, next, ".old")).unwrap();
            }
            assert!(l.dir.join(FILES[0]).exists(), "o app nunca some");
            assert!(recover(&l.root, &l.dir, "1.3.0").is_some());
            assert!(all(&l, "velho") && only_the_four(&l), "parou em {stop}");
        }
    }

    /// Um arquivo preso na volta: nada do que falta se perde, e a partida seguinte termina.
    #[test]
    fn a_partial_way_back_is_finished_later() {
        use std::os::windows::fs::OpenOptionsExt;
        let l = lab("parcial");
        apply(&l.root, &l.s, &l.dir).unwrap();
        let old = with(&l.dir, FILES[2], ".old");
        let busy = std::fs::OpenOptions::new().read(true).share_mode(1).open(&old).unwrap();
        assert!(reject(&l.root, &l.dir, "1.4.0").is_err());
        assert!(old.exists() && interrupted(&l.root, &l.dir));
        drop(busy);
        // Mesmo se quem abrir for o app novo.
        assert!(recover(&l.root, &l.dir, "1.4.0").is_some());
        assert!(all(&l, "velho") && only_the_four(&l) && !interrupted(&l.root, &l.dir));
    }

    #[test]
    fn a_running_helper_does_not_block() {
        let l = lab("uso");
        // Um exe de verdade rodando no lugar da ponte.
        let ping = frog_devland_win::system::windows_dir().unwrap().join(r"System32\ping.exe");
        let bridge = l.dir.join(FILES[3]);
        std::fs::copy(&ping, &bridge).unwrap();
        let mut child = std::process::Command::new(&bridge).args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let r = apply(&l.root, &l.s, &l.dir);
        confirm(&l.root);
        sweep(&l.dir);
        // Outra troca com o `.old` da anterior ainda em uso.
        let again = apply(&l.root, &l.s, &l.dir);
        child.kill().unwrap();
        child.wait().unwrap();
        r.unwrap();
        again.unwrap();
        assert!(all(&l, "novo"));
    }

    #[test]
    fn gives_up_after_three_disk_failures() {
        let l = lab("tres");
        count_failure(&l.root, "1.4.0");
        count_failure(&l.root, "1.4.0");
        assert!(stage::failed(&l.root).is_none());
        count_failure(&l.root, "1.4.0");
        assert_eq!(stage::failed(&l.root).as_deref(), Some("1.4.0"));
    }

    #[test]
    fn write_check() {
        let l = lab("escrita");
        assert!(writable(&l.dir) && only_the_four(&l));
        assert!(!writable(&l.dir.join("nao-existe")));
    }
}
