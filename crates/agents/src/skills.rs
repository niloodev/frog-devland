//! Skills que o app instala: a versão do app entra só por cima da versão do app. O hash do que foi gravado fica em
//! `%LOCALAPPDATA%\<app>\skills.json`; editada pela pessoa (ou dela, com o mesmo nome), a nossa vai para `SKILL.md.novo`.
use crate::{Kind, is_link, link_err, mcp_name_ok};
use frog_devland_i18n::{fmt, t};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

/// Uma mexida por vez (troca de idioma, assistente e limpeza podem coincidir, e dividem o `skills.json`).
static LOCK: Mutex<()> = Mutex::new(());

fn lock() -> MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Marcas das skills que o app instala, uma por idioma (a do usuário com o mesmo nome nunca é sobrescrita).
pub const SKILL_MARKS: [&str; 2] = ["Skill do Frog Devland", "Frog Devland skill"];

/// FNV-1a de 64 bits do texto sem o CR (o repo sai com CRLF ou LF). Só para saber se mudou; não é segurança. Puro.
pub fn text_hash(s: &str) -> u64 {
    s.bytes().filter(|b| *b != b'\r').fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// Registro das skills gravadas: caminho → hash.
fn state_path() -> Option<PathBuf> {
    frog_devland_win::app::local_dir().map(|d| d.join("skills.json"))
}

fn load(state: &Path) -> BTreeMap<String, u64> {
    std::fs::read_to_string(state).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn key(file: &Path) -> String {
    file.to_string_lossy().to_lowercase()
}

/// O arquivo é um texto do app: o hash registrado ou uma versão nossa (`known`; o registro pode ter se perdido).
fn untouched(state: &Path, file: &Path, text: &str, known: &[u64]) -> bool {
    let h = text_hash(text);
    known.contains(&h) || load(state).get(&key(file)) == Some(&h)
}

/// Anota o que foi gravado em `file` (temporário + `rename`: uma queda não deixa o registro pela metade).
fn record(state: &Path, file: &Path, body: &str) -> Result<(), String> {
    let mut m = load(state);
    if m.insert(key(file), text_hash(body)) == Some(text_hash(body)) {
        return Ok(());
    }
    let text = serde_json::to_string_pretty(&m).map_err(|e| e.to_string())?;
    let tmp = state.with_extension("json.tmp");
    write_if_changed(&tmp, &text)?;
    std::fs::rename(&tmp, state).map_err(|e| format!("{}: {e}", state.display()))
}

/// `FILE_FLAG_OPEN_REPARSE_POINT`: abre o próprio link (não o alvo).
const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
/// `FILE_ATTRIBUTE_REPARSE_POINT` (junction, symlink).
const REPARSE: u32 = 0x400;

/// Grava `body` em `p` se o conteúdo for outro. Abre sem seguir link e confere pelo handle (sem janela
/// entre checar e gravar).
pub fn write_if_changed(p: &Path, body: &str) -> Result<(), String> {
    use std::io::{Read, Seek, Write};
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    let err = |e: std::io::Error| format!("{}: {e}", p.display());
    let mut f = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).custom_flags(OPEN_REPARSE_POINT).open(p).map_err(err)?;
    let m = f.metadata().map_err(err)?;
    if m.file_attributes() & REPARSE != 0 || !m.is_file() {
        return Err(fmt(t!("{}: não é um arquivo comum", "{}: not a regular file"), &[&p.display()]));
    }
    let mut cur = String::new();
    if f.read_to_string(&mut cur).is_ok() && cur == body {
        return Ok(());
    }
    f.set_len(0).map_err(err)?;
    f.rewind().map_err(err)?;
    f.write_all(body.as_bytes()).map_err(err)
}

/// Grava `body` em `file` (`…\SKILL.md`), ou em `SKILL.md.novo` se a pessoa mexeu no que está lá. `state` = o
/// `skills.json`; `known` = hashes dos textos nossos (publicados e atuais). Devolve onde ficou a nossa. Bloqueia.
pub fn put_skill(state: &Path, file: &Path, body: &str, known: &[u64]) -> Result<PathBuf, String> {
    let _one = lock();
    put_in(state, file, body, known)
}

fn put_in(state: &Path, file: &Path, body: &str, known: &[u64]) -> Result<PathBuf, String> {
    if is_link(file) {
        return Err(link_err(file));
    }
    let same = match std::fs::read_to_string(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Ok(cur) if text_hash(&cur) == text_hash(body) => true,
        Ok(cur) if untouched(state, file, &cur, known) => false,
        // Editada, dela ou ilegível (UTF-16, travada): fica.
        _ => {
            let new = file.with_extension("md.novo");
            if is_link(&new) {
                return Err(link_err(&new));
            }
            // A `.novo` em que a pessoa mexeu (juntando as duas) também fica.
            let edited = std::fs::read_to_string(&new).is_ok_and(|t| !untouched(state, &new, &t, known));
            if !edited {
                write_if_changed(&new, body)?;
                record(state, &new, body)?;
            }
            return Ok(new);
        }
    };
    if !same {
        write_if_changed(file, body)?;
    }
    record(state, file, body)?;
    Ok(file.to_owned())
}

/// Instala (ou atualiza) a skill `name` em `<skills do agente>/<name>/SKILL.md` ([`put_skill`]). Devolve o caminho
/// gravado. Bloqueia.
pub fn install_skill(kind: Kind, home: &Path, name: &str, body: &str, known: &[u64]) -> Result<PathBuf, String> {
    let state = state_path().ok_or(t!("pasta do app indisponível", "app folder unavailable"))?;
    let _one = lock();
    install_in(&state, kind, home, name, body, known)
}

fn install_in(state: &Path, kind: Kind, home: &Path, name: &str, body: &str, known: &[u64]) -> Result<PathBuf, String> {
    if !mcp_name_ok(name) || !has_mark(body) {
        return Err(t!("skill inválida", "invalid skill").into());
    }
    let dir = kind.skills_dir(home).join(name);
    // Sem seguir link: a pasta tem que ser uma pasta de verdade (ou não existir).
    if is_link(&dir) {
        return Err(link_err(&dir));
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    put_in(state, &dir.join("SKILL.md"), body, known)
}

/// App com outra versão ou outro idioma: a skill já instalada e que ninguém editou passa a ser `body`. Nada é criado
/// (nem `.novo`). `Ok(true)` = trocou. Bloqueia.
pub fn refresh_skill(kind: Kind, home: &Path, name: &str, body: &str, known: &[u64]) -> Result<bool, String> {
    let state = state_path().ok_or(t!("pasta do app indisponível", "app folder unavailable"))?;
    let _one = lock();
    refresh_in(&state, kind, home, name, body, known)
}

fn refresh_in(state: &Path, kind: Kind, home: &Path, name: &str, body: &str, known: &[u64]) -> Result<bool, String> {
    let file = kind.skills_dir(home).join(name).join("SKILL.md");
    if !mcp_name_ok(name) || is_link(&kind.skills_dir(home).join(name)) || is_link(&file) {
        return Ok(false);
    }
    let Ok(cur) = std::fs::read_to_string(&file) else { return Ok(false) };
    if !has_mark(&cur) || text_hash(&cur) == text_hash(body) || !untouched(state, &file, &cur, known) {
        return Ok(false);
    }
    install_in(state, kind, home, name, body, known).map(|_| true)
}

fn has_mark(text: &str) -> bool {
    SKILL_MARKS.iter().any(|m| text.contains(m))
}

/// Arquivo existe e tem uma das [`SKILL_MARKS`] (o link conta como não nosso).
fn marked(f: &Path) -> bool {
    !is_link(f) && std::fs::read_to_string(f).is_ok_and(|t| has_mark(&t))
}

/// A skill `name` do agente é a nossa (`SKILL.md` com uma das [`SKILL_MARKS`]). Bloqueia (disco).
pub fn skill_is_ours(kind: Kind, home: &Path, name: &str) -> bool {
    mcp_name_ok(name) && !is_link(&kind.skills_dir(home).join(name)) && marked(&kind.skills_dir(home).join(name).join("SKILL.md"))
}

/// Tira a skill `name`: `SKILL.md` e `SKILL.md.novo` só se tiverem a marca (a do usuário fica) e a pasta, se ficar
/// vazia. A nossa que a pessoa editou vira `SKILL.md.bak` (`known` como em [`put_skill`]). Recusa link.
/// `Ok(Some(true))` = tirou e guardou uma `.bak`; `Ok(None)` = nada lá. Bloqueia.
pub fn remove_skill(kind: Kind, home: &Path, name: &str, known: &[u64]) -> Result<Option<bool>, String> {
    let state = state_path().ok_or(t!("pasta do app indisponível", "app folder unavailable"))?;
    let _one = lock();
    remove_in(&state, kind, home, name, known)
}

/// Primeiro nome livre: `SKILL.md.bak`, `.bak2`… (a cópia de uma remoção anterior não se perde).
fn free_bak(dir: &Path) -> PathBuf {
    let name = |i: u32| dir.join(if i == 1 { "SKILL.md.bak".into() } else { format!("SKILL.md.bak{i}") });
    (1..100).map(name).find(|p| std::fs::symlink_metadata(p).is_err()).unwrap_or_else(|| name(100))
}

fn remove_in(state: &Path, kind: Kind, home: &Path, name: &str, known: &[u64]) -> Result<Option<bool>, String> {
    if !mcp_name_ok(name) {
        return Err(t!("skill inválida", "invalid skill").into());
    }
    let dir = kind.skills_dir(home).join(name);
    if is_link(&dir) {
        return Err(link_err(&dir));
    }
    let mut removed = None;
    for f in [dir.join("SKILL.md"), dir.join("SKILL.md.novo")] {
        if is_link(&f) {
            return Err(link_err(&f));
        }
        if marked(&f) {
            let edited = std::fs::read_to_string(&f).is_ok_and(|t| !untouched(state, &f, &t, known));
            let r = if edited { std::fs::rename(&f, free_bak(&dir)) } else { std::fs::remove_file(&f) };
            r.map_err(|e| format!("{}: {e}", f.display()))?;
            removed = Some(edited || removed == Some(true));
        }
    }
    // Só sai vazia (`remove_dir` não apaga pasta com algo dentro).
    let _ = std::fs::remove_dir(&dir);
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edited_skill_is_never_overwritten() {
        let home = std::env::temp_dir().join(format!("agents-skill-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let state = home.join("skills.json");
        let put = |b: &str, known: &[u64]| install_in(&state, Kind::Codex, &home, "tarefas", b, known).unwrap();
        let (pt, en) = (format!("{}\nregras\n", SKILL_MARKS[0]), format!("{}\nrules\n", SKILL_MARKS[1]));
        let p = put(&pt, &[]);
        assert_eq!(p, home.join(r".agents\skills\tarefas\SKILL.md"));
        let read = |p: &Path| std::fs::read_to_string(p).unwrap();
        // Outro idioma por cima da nossa: troca (e o CRLF de um checkout não conta como edição).
        std::fs::write(&p, pt.replace('\n', "\r\n")).unwrap();
        assert_eq!(refresh_in(&state, Kind::Codex, &home, "tarefas", &en, &[]), Ok(true));
        assert_eq!(read(&p), en);
        // Editada mantendo a marca: fica, e a nossa vai para `.novo`; o refresh nem isso.
        std::fs::write(&p, format!("{en}minha regra\n")).unwrap();
        assert_eq!(refresh_in(&state, Kind::Codex, &home, "tarefas", &pt, &[]), Ok(false));
        assert!(!p.with_extension("md.novo").exists());
        assert_eq!(put(&pt, &[]).file_name().unwrap(), "SKILL.md.novo");
        assert!(read(&p).ends_with("minha regra\n"));
        // A `.novo` em que a pessoa mexeu também fica.
        std::fs::write(p.with_extension("md.novo"), format!("{pt}juntei")).unwrap();
        put(&pt, &[]);
        assert!(read(&p.with_extension("md.novo")).ends_with("juntei"));
        // Sem registro (instalada até a v1.2): só troca se for uma versão publicada.
        std::fs::remove_file(&state).unwrap();
        std::fs::write(&p, &pt).unwrap();
        assert_eq!(put(&en, &[]).file_name().unwrap(), "SKILL.md.novo");
        assert_eq!(put(&en, &[text_hash(&pt)]), p);
        assert_eq!(read(&p), en);
        assert!(install_in(&state, Kind::Claude, &home, "x", "sem marca", &[]).is_err());
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn removing_keeps_the_users() {
        let home = std::env::temp_dir().join(format!("agents-skill-rm-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let state = home.join("skills.json");
        let body = format!("{}\n", SKILL_MARKS[0]);
        let p = install_in(&state, Kind::Codex, &home, "tarefas", &body, &[]).unwrap();
        std::fs::write(&p, "minha skill").unwrap();
        let q = install_in(&state, Kind::Codex, &home, "tarefas", &body, &[]).unwrap();
        assert!(!skill_is_ours(Kind::Claude, &home, "x") && !skill_is_ours(Kind::Codex, &home, "tarefas"), "a do usuário não é nossa");
        let remove = |n: &str| remove_in(&state, Kind::Codex, &home, n, &[]);
        assert_eq!(remove("tarefas"), Ok(Some(false)), "só a nossa `.novo` sai");
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "minha skill");
        assert!(!q.exists() && p.parent().unwrap().is_dir());
        // Só a nossa: apagada e a pasta vazia sai junto.
        std::fs::remove_file(&p).unwrap();
        install_in(&state, Kind::Codex, &home, "tarefas", &body, &[]).unwrap();
        assert!(skill_is_ours(Kind::Codex, &home, "tarefas"));
        assert_eq!(remove("tarefas"), Ok(Some(false)));
        assert!(!p.parent().unwrap().exists());
        assert_eq!(remove("tarefas"), Ok(None), "nada lá");
        // Veio da v1.2 e o registro não existe: publicada não é editada.
        install_in(&state, Kind::Codex, &home, "tarefas", &body, &[]).unwrap();
        std::fs::remove_file(&state).unwrap();
        assert_eq!(remove_in(&state, Kind::Codex, &home, "tarefas", &[text_hash(&body)]), Ok(Some(false)));
        assert!(!p.parent().unwrap().exists());
        assert!(remove("../x").is_err());
        // A nossa, editada: sai da lista do agente, mas o texto dela fica guardado.
        install_in(&state, Kind::Codex, &home, "tarefas", &body, &[]).unwrap();
        std::fs::write(&p, format!("{body}minha regra")).unwrap();
        assert_eq!(remove("tarefas"), Ok(Some(true)));
        assert!(!p.exists() && std::fs::read_to_string(p.with_extension("md.bak")).unwrap().ends_with("minha regra"));
        // De novo: a primeira cópia continua lá.
        install_in(&state, Kind::Codex, &home, "tarefas", &body, &[]).unwrap();
        std::fs::write(&p, format!("{body}outra")).unwrap();
        assert_eq!(remove("tarefas"), Ok(Some(true)));
        assert!(std::fs::read_to_string(p.with_extension("md.bak")).unwrap().ends_with("minha regra") && p.with_extension("md.bak2").exists());
        let _ = std::fs::remove_dir_all(&home);
    }
}
