//! Todo sprite de `sprites/` e das rodadas em `art/` lê sem erro e só usa glifos que a Cascadia Mono tem.

use std::path::Path;

fn all(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            all(&p, out);
        } else if p.extension().is_some_and(|x| x == "txt") {
            out.push(p);
        }
    }
}

#[test]
fn sprites_validos_e_na_cascadia() {
    let mut files = Vec::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for d in ["sprites", "art"] {
        if root.join(d).is_dir() {
            all(&root.join(d), &mut files);
        }
    }
    assert!(!files.is_empty());
    // Sem a fonte (CI sem Windows) confere só o formato.
    let font = std::fs::read(r"C:\Windows\Fonts\CascadiaMono.ttf").ok();
    let face = font.as_deref().map(|f| ttf_parser::Face::parse(f, 0).unwrap());
    for f in files {
        let s = swamp::sprite::parse(&std::fs::read_to_string(&f).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        let Some(face) = &face else { continue };
        for a in &s.anims {
            for fr in &a.frames {
                for (c, _) in fr.rows.iter().flatten() {
                    assert!(*c == ' ' || face.glyph_index(*c).is_some(), "{}: {c:?} não existe na Cascadia Mono", f.display());
                }
            }
        }
    }
}
