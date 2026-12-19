//! Tarefas arquivadas: cada uma vira um `.md` em `<tasks>\arquivadas\` (gravado por `io::write_archive`) e sai
//! do quadro por `Op::ArchiveTask`. Aqui só o texto e o nome do arquivo. Puro: sem I/O.
use crate::store::{Date, Store};
use frog_devland_i18n::t;

/// Subpasta das arquivadas dentro da pasta da Task Land.
pub const DIR: &str = "arquivadas";
/// Maior nome de arquivo, em unidades UTF-16 (as do Windows), sem o `.md`: com a pasta do perfil, fica longe dos
/// 260 do `MAX_PATH` que o Explorer e o Bloco de Notas ainda respeitam.
const NAME_MAX: usize = 64;

/// Uma tarefa pronta para ir ao disco.
#[derive(Debug, Clone, PartialEq)]
pub struct Archived {
    /// Id da tarefa no store.
    pub id: u64,
    /// Chave (`F-12`).
    pub key: String,
    /// Nome do arquivo (`F-12 Título.md`), já seguro para o Windows.
    pub file: String,
    /// O Markdown.
    pub text: String,
}

/// O arquivo da tarefa `id` arquivada em `today` (`day` dá o dia de um instante Unix: local na ilha). Erro se
/// não existe ou não está numa coluna de concluídas.
pub fn render(s: &Store, id: u64, today: Date, day: fn(u64) -> Date) -> Result<Archived, String> {
    let (b, c, i) = s.task_pos(id).ok_or(t!("tarefa não encontrada", "task not found"))?;
    let (board, col) = (&s.boards[b], &s.boards[b].columns[c]);
    if !col.is_done() {
        return Err(t!("só tarefas concluídas podem ser arquivadas", "only done tasks can be archived").into());
    }
    let x = &col.tasks[i];
    let key = x.key();
    let mut md = format!("# {key} · {}\n\n", x.title);
    md += &format!("- {}: {} › {}\n", t!("Quadro", "Board"), board.name, col.name);
    let labels: Vec<&str> = x.labels.iter().filter_map(|l| board.label(*l)).map(|l| l.name.as_str()).collect();
    if !labels.is_empty() {
        md += &format!("- {}: {}\n", t!("Etiquetas", "Labels"), labels.join(", "));
    }
    if let Some(p) = x.priority {
        md += &format!("- {}: {}\n", t!("Prioridade", "Priority"), p.label());
    }
    if let Some(d) = x.due {
        md += &format!("- {}: {d}\n", t!("Entrega", "Due"));
    }
    if x.created > 0 {
        md += &format!("- {}: {}\n", t!("Criada", "Created"), day(x.created));
    }
    md += &format!("- {}: {today}\n", t!("Arquivada", "Archived"));
    if !x.checklist.is_empty() {
        md += &format!("\n## {}\n\n", t!("Checklist", "Checklist"));
        for c in &x.checklist {
            md += &format!("- [{}] {}\n", if c.done { "x" } else { " " }, c.text);
        }
    }
    if !x.body.trim().is_empty() {
        // As imagens continuam em `<tasks>\img`: daqui, um nível acima.
        md += &format!("\n## {}\n\n{}\n", t!("Descrição", "Description"), x.body.trim_end().replace("](img/", "](../img/"));
    }
    Ok(Archived { id, file: file_name(&key, &x.title), key, text: md })
}

/// Caractere invisível de formatação (direção do texto, largura zero, hífen suave): no nome, disfarçaria o que o
/// Explorer mostra.
fn invisible(c: char) -> bool {
    matches!(c, '\u{AD}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}')
}

/// Não pode terminar o nome: o corte partiria um emoji ou uma letra acentuada no meio (junção, seletor de
/// variação, acento combinante, tom de pele).
fn joins_previous(c: char) -> bool {
    matches!(c, '\u{200D}' | '\u{FE00}'..='\u{FE0F}' | '\u{0300}'..='\u{036F}' | '\u{1F3FB}'..='\u{1F3FF}')
}

/// `"F-12 Título.md"` sem os caracteres que o Windows recusa nem os invisíveis, espaços juntados e no máximo
/// `NAME_MAX` unidades UTF-16, sem partir um caractere composto.
pub fn file_name(key: &str, title: &str) -> String {
    let clean: String = title.chars().filter(|c| !invisible(*c)).map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { ' ' } else { c }).collect();
    let words: Vec<&str> = clean.split_whitespace().collect();
    let full = format!("{key} {}", words.join(" "));
    let mut name = String::new();
    let mut units = 0;
    for c in full.chars() {
        units += c.len_utf16();
        if units > NAME_MAX {
            // Cortou: tira o pedaço do caractere composto que ficou sem o resto.
            while name.chars().last().is_some_and(joins_previous) {
                name.pop();
            }
            break;
        }
        name.push(c);
    }
    // O Windows corta ponto e espaço do fim do nome.
    format!("{}.md", name.trim_end_matches(['.', ' ']))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Op, Priority};

    #[test]
    fn nome_seguro() {
        assert_eq!(file_name("F-3", "Corrigir  a/b: \"x\"?"), "F-3 Corrigir a b x.md");
        assert_eq!(file_name("F-3", "Fim com ponto..."), "F-3 Fim com ponto.md");
        assert_eq!(file_name("F-3", &"a".repeat(200)).chars().count(), NAME_MAX + 3);
        assert_eq!(file_name("F-3", "a\u{202E}gpj.exe"), "F-3 agpj.exe.md", "sem invisíveis que invertem o nome");
        // Emoji fora do BMP conta 2 unidades; o corte não deixa a junção (ZWJ) pendurada no fim.
        let n = file_name("F-3", &format!("{}\u{1F468}\u{200D}\u{1F469}", "a".repeat(NAME_MAX - 7)));
        assert!(n.encode_utf16().count() <= NAME_MAX + 3 && !n.contains('\u{200D}'), "{n:?}");
    }

    fn utc(secs: u64) -> Date {
        Date::from_days((secs / 86_400) as i64)
    }

    #[test]
    fn markdown_da_arquivada() {
        let mut s = Store::new();
        let cols: Vec<u64> = s.active_board().unwrap().columns.iter().map(|c| c.id).collect();
        let body = "Veja ![](img/ab12.png)".to_owned();
        let id = s.apply(Op::CreateTask { column: cols[0], title: "Login".into(), body: Some(body), index: None, labels: None, priority: Some(Priority::High), due: None }, 86_400 * 3).unwrap();
        s.apply(Op::AddCheck { task: id, text: "testes".into() }, 0).unwrap();
        let today = Date::new(2026, 12, 18).unwrap();
        assert!(render(&s, id, today, utc).is_err(), "fora de concluídas não arquiva");
        s.apply(Op::MoveTask { task: id, column: cols[2], index: 0 }, 0).unwrap();
        let a = render(&s, id, today, utc).unwrap();
        assert_eq!((a.key.as_str(), a.file.as_str()), ("F-1", "F-1 Login.md"));
        for part in ["# F-1 · Login", "- Quadro: Meu quadro › Feito", "- Prioridade: Alta", "- Criada: 1970-01-04", "- Arquivada: 2026-12-18", "- [ ] testes", "![](../img/ab12.png)"] {
            assert!(a.text.contains(part), "falta {part:?} em:\n{}", a.text);
        }
    }
}
