//! Ferramentas MCP da Task Land: esquemas e execução (na thread de UI, dona do store). Cada escrita vira
//! a mesma [`Op`] da interface. Imagens: o app lê/grava o PNG fora da UI ([`image_name`], [`crate::store_png`]).
use crate::store::{Op, Store, Task as Item, image_refs};
use crate::{Msg, Tasks};
use frog_devland_i18n::{fmt, m};
use iced::Task;
use serde_json::{Value, json};

fn obj(props: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": props, "required": required, "additionalProperties": false })
}

const TONES: [&str; 9] = ["gray", "brown", "orange", "yellow", "green", "blue", "purple", "pink", "red"];
const PRIOS: [&str; 4] = ["low", "medium", "high", "urgent"];

/// Esquemas (`tools/list`).
pub fn tools() -> Vec<Value> {
    let id = |d: &str| json!({ "type": "integer", "description": d });
    // Tarefa: o id numérico ou a chave que o usuário vê (`F-12`).
    let task = || json!({ "type": ["integer", "string"], "description": m!("id da tarefa ou a chave (ex.: \"F-12\")", "task id or key (e.g. \"F-12\")") });
    let s = |d: &str| json!({ "type": "string", "description": d });
    let tone = json!({ "type": "string", "enum": TONES });
    let prio = json!({ "type": ["string", "null"], "enum": [PRIOS[0], PRIOS[1], PRIOS[2], PRIOS[3], null], "description": m!("null limpa", "null clears it") });
    let due = json!({ "type": ["string", "null"], "description": m!("AAAA-MM-DD; null limpa", "YYYY-MM-DD; null clears it") });
    let labels = json!({ "type": "array", "items": { "type": "integer" }, "description": m!("ids das etiquetas do quadro", "ids of labels of the board") });
    let t = |name: &str, desc: &str, schema: Value| json!({ "name": name, "description": desc, "inputSchema": schema });
    vec![
        t("tasks_list_boards", m!("Lista os quadros da Task Land (id, nome, emoji, colunas com contagem, etiquetas), qual está aberto e `archive_dir`: a pasta das tarefas arquivadas (um .md por tarefa, `F-12 Título.md`; leia com as suas ferramentas de arquivo; dentro do WSL, `archive_dir_wsl`).", "Lists the Task Land boards (id, name, emoji, columns with counts, labels), which one is open and `archive_dir`: the folder of archived tasks (one .md per task, `F-12 Title.md`; read it with your file tools; inside WSL, `archive_dir_wsl`)."), obj(json!({}), &[])),
        t("tasks_get_board", m!("Quadro completo: colunas em ordem com as tarefas (resumo: id, chave F-n, título, etiquetas, prioridade, entrega, progresso do checklist). Sem `board`, o aberto.", "Full board: columns in order with their tasks (summary: id, F-n key, title, labels, priority, due date, checklist progress). Without `board`, the open one."), obj(json!({ "board": id(m!("id do quadro", "board id")) }), &[])),
        t(
            "tasks_list_tasks",
            m!("Procura tarefas (todas os quadros por padrão). Filtros combinam (E).", "Searches tasks (all boards by default). Filters combine (AND)."),
            obj(json!({ "board": id(m!("só neste quadro", "only in this board")), "column": id(m!("só nesta coluna", "only in this column")), "label": id(m!("com esta etiqueta", "with this label")), "priority": { "type": "string", "enum": PRIOS }, "text": s(m!("no título ou descrição; uma chave (F-12) acha a tarefa", "in the title or description; a key (F-12) finds the task")), "late": { "type": "boolean", "description": m!("só atrasadas", "only late ones") } }), &[]),
        ),
        t("tasks_get_task", m!("Tarefa completa: descrição em Markdown, checklist, etiquetas, coluna e quadro. Imagens aparecem como ![](img/<nome>.png) (use tasks_get_task_image).", "Full task: Markdown description, checklist, labels, column and board. Images show up as ![](img/<name>.png) (use tasks_get_task_image)."), obj(json!({ "task": task() }), &["task"])),
        t("tasks_get_task_image", m!("Imagem (PNG) citada na descrição da tarefa, pela ordem em que aparece (0 = primeira).", "Image (PNG) referenced in the task description, by order of appearance (0 = first)."), obj(json!({ "task": task(), "index": id(m!("0 = primeira", "0 = first")) }), &["task"])),
        t("tasks_add_task_image", m!("Anexa uma imagem PNG (base64) ao fim da descrição da tarefa.", "Appends a PNG image (base64) to the end of the task description."), obj(json!({ "task": task(), "png_base64": s(m!("PNG em base64 (até ~24 MB)", "PNG as base64 (up to ~24 MB)")) }), &["task", "png_base64"])),
        t("tasks_create_board", m!("Cria um quadro (3 colunas padrão com nomes no idioma da interface: A fazer / Fazendo / Feito ou To do / Doing / Done; a de concluídas vem com done: true) e o abre.", "Creates a board (3 default columns named in the interface language: A fazer / Fazendo / Feito or To do / Doing / Done; the one for finished tasks has done: true) and opens it."), obj(json!({ "name": s(m!("nome", "name")), "emoji": s(m!("emoji do título", "title emoji")) }), &["name"])),
        t("tasks_update_board", m!("Renomeia o quadro ou troca o emoji.", "Renames the board or changes its emoji."), obj(json!({ "board": id("id"), "name": s(m!("nome", "name")), "emoji": s("emoji") }), &["board"])),
        t("tasks_delete_board", m!("Exclui o quadro e todas as tarefas dele (o último quadro não pode).", "Deletes the board and all its tasks (the last board can't be deleted)."), obj(json!({ "board": id("id") }), &["board"])),
        t("tasks_open_board", m!("Abre o quadro na ilha.", "Opens the board in the island."), obj(json!({ "board": id("id") }), &["board"])),
        t("tasks_create_column", m!("Cria uma coluna (fim por padrão).", "Creates a column (at the end by default)."), obj(json!({ "board": id(m!("id do quadro", "board id")), "name": s(m!("nome", "name")), "tone": tone, "index": id(m!("posição (0 = primeira)", "position (0 = first)")) }), &["board", "name"])),
        t("tasks_update_column", m!("Renomeia/muda a cor da coluna ou marca como a de concluídas.", "Renames/recolors the column or marks it as the one for finished tasks."), obj(json!({ "column": id("id"), "name": s(m!("nome", "name")), "tone": tone, "done": { "type": "boolean", "description": m!("tarefas daqui estão concluídas (nunca atrasadas)", "tasks here are finished (never late)") } }), &["column"])),
        t("tasks_move_column", m!("Move a coluna para a posição `index` no quadro.", "Moves the column to position `index` in the board."), obj(json!({ "column": id("id"), "index": id(m!("posição final (0 = primeira)", "final position (0 = first)")) }), &["column", "index"])),
        t("tasks_delete_column", m!("Exclui a coluna e as tarefas dela.", "Deletes the column and its tasks."), obj(json!({ "column": id("id") }), &["column"])),
        t(
            "tasks_create_task",
            m!("Cria uma tarefa numa coluna (fim por padrão). `body` em Markdown.", "Creates a task in a column (at the end by default). `body` is Markdown."),
            obj(json!({ "column": id(m!("id da coluna", "column id")), "title": s(m!("título", "title")), "body": s(m!("descrição em Markdown", "Markdown description")), "index": id(m!("posição (0 = topo)", "position (0 = top)")), "labels": labels, "priority": { "type": "string", "enum": PRIOS }, "due": s(m!("AAAA-MM-DD", "YYYY-MM-DD")) }), &["column", "title"]),
        ),
        t(
            "tasks_update_task",
            m!("Edita uma tarefa. Campos ausentes ficam como estão; `priority`/`due` com null limpam. `body` substitui a descrição inteira.", "Edits a task. Missing fields stay as they are; `priority`/`due` with null are cleared. `body` replaces the whole description."),
            obj(json!({ "task": task(), "title": s(m!("título", "title")), "body": s("Markdown"), "labels": labels, "priority": prio, "due": due }), &["task"]),
        ),
        t("tasks_move_task", m!("Move a tarefa para `column` (do mesmo quadro) na posição `index` (posição final; 0 = topo).", "Moves the task to `column` (same board) at position `index` (final position; 0 = top)."), obj(json!({ "task": task(), "column": id(m!("coluna de destino", "target column")), "index": id(m!("posição final", "final position")) }), &["task", "column", "index"])),
        t("tasks_delete_task", m!("Exclui a tarefa (e as imagens só dela).", "Deletes the task (and the images only it uses)."), obj(json!({ "task": task() }), &["task"])),
        t(
            "tasks_archive_task",
            m!("Arquiva uma tarefa concluída (só da coluna com done: true): grava `F-12 Título.md` na pasta `archive_dir` (de tasks_list_boards) e tira a tarefa do quadro. Só quando o usuário pedir.", "Archives a finished task (only from the column with done: true): saves `F-12 Title.md` in the `archive_dir` folder (from tasks_list_boards) and takes the task off the board. Only when the user asks."),
            obj(json!({ "task": task() }), &["task"]),
        ),
        t("tasks_create_label", m!("Cria uma etiqueta no quadro (se já existe com o mesmo nome, devolve a existente).", "Creates a label in the board (if one with the same name exists, returns it)."), obj(json!({ "board": id(m!("id do quadro", "board id")), "name": s(m!("nome", "name")), "tone": tone }), &["board", "name"])),
        t("tasks_update_label", m!("Renomeia/muda a cor de uma etiqueta.", "Renames/recolors a label."), obj(json!({ "label": id("id"), "name": s(m!("nome", "name")), "tone": tone }), &["label"])),
        t("tasks_delete_label", m!("Exclui a etiqueta (sai das tarefas).", "Deletes the label (it leaves the tasks)."), obj(json!({ "label": id("id") }), &["label"])),
        t("tasks_add_checklist_item", m!("Adiciona um item ao checklist da tarefa.", "Adds an item to the task checklist."), obj(json!({ "task": task(), "text": s(m!("texto", "text")) }), &["task", "text"])),
        t("tasks_update_checklist_item", m!("Marca/desmarca ou renomeia um item do checklist.", "Checks/unchecks or renames a checklist item."), obj(json!({ "task": task(), "check": id(m!("id do item", "item id")), "text": s(m!("texto", "text")), "done": { "type": "boolean" } }), &["task", "check"])),
        t("tasks_delete_checklist_item", m!("Remove um item do checklist.", "Removes a checklist item."), obj(json!({ "task": task(), "check": id(m!("id do item", "item id")) }), &["task", "check"])),
    ]
}

/// Ferramentas de escrita → nome da `Op`.
fn op_name(tool: &str) -> Option<&'static str> {
    Some(match tool {
        "tasks_create_board" => "create_board",
        "tasks_update_board" => "update_board",
        "tasks_delete_board" => "delete_board",
        "tasks_open_board" => "set_active",
        "tasks_create_column" => "create_column",
        "tasks_update_column" => "update_column",
        "tasks_move_column" => "move_column",
        "tasks_delete_column" => "delete_column",
        "tasks_create_task" => "create_task",
        "tasks_update_task" => "update_task",
        "tasks_move_task" => "move_task",
        "tasks_delete_task" => "delete_task",
        "tasks_create_label" => "create_label",
        "tasks_update_label" => "update_label",
        "tasks_delete_label" => "delete_label",
        "tasks_add_checklist_item" => "add_check",
        "tasks_update_checklist_item" => "update_check",
        "tasks_delete_checklist_item" => "delete_check",
        _ => return None,
    })
}

/// É uma ferramenta da Task Land.
pub fn owns(tool: &str) -> bool {
    tool.starts_with("tasks_")
}

/// `done_col`: a tarefa está numa coluna de concluídas (nunca atrasada).
fn summary(t: &Item, today: crate::store::Date, done_col: bool) -> Value {
    let (done, total) = t.progress();
    json!({ "id": t.id, "key": t.key(), "title": t.title, "labels": t.labels, "priority": t.priority, "due": t.due, "late": !done_col && t.late(today), "checklist": format!("{done}/{total}"), "has_description": !t.body.trim().is_empty() })
}

fn board_json(s: &Store, i: usize, today: crate::store::Date) -> Value {
    let b = &s.boards[i];
    json!({
        "id": b.id, "name": b.name, "emoji": b.emoji, "active": s.active_board().map(|x| x.id) == Some(b.id),
        "labels": b.labels,
        "columns": b.columns.iter().map(|c| json!({ "id": c.id, "name": c.name, "tone": c.tone, "done": c.is_done(), "tasks": c.tasks.iter().map(|t| summary(t, today, c.is_done())).collect::<Vec<_>>() })).collect::<Vec<_>>(),
    })
}

fn arg_u64(a: &Value, k: &str) -> Option<u64> {
    a.get(k).and_then(Value::as_u64)
}

/// `task` como chave (`"F-12"`) ou id em texto (`"12"`) vira o id numérico; número fica como está (sem cópia).
fn resolve_task<'a>(s: &Store, args: &'a Value) -> Result<std::borrow::Cow<'a, Value>, String> {
    let Some(k) = args.get("task").and_then(Value::as_str) else { return Ok(std::borrow::Cow::Borrowed(args)) };
    let id = match k.trim().parse::<u64>() {
        Ok(id) => id,
        Err(_) => s.task_by_key(k).ok_or_else(|| fmt(m!("tarefa {} não encontrada (use o id numérico ou a chave F-n)", "task {} not found (use the numeric id or the F-n key)"), &[&k]))?,
    };
    let mut a = args.clone();
    a["task"] = json!(id);
    Ok(std::borrow::Cow::Owned(a))
}

/// Executa uma ferramenta de JSON (não as de imagem). Escritas devolvem o id afetado e agendam a gravação.
pub fn call(t: &mut Tasks, tool: &str, args: &Value) -> (Result<Value, String>, Task<Msg>) {
    let today = t.today();
    let archive = if tool == "tasks_list_boards" { t.data_dir().map(crate::io::archive_dir) } else { None };
    let Some(s) = t.store.as_ref() else { return (Err(m!("Task Land ainda carregando; tente de novo", "Task Land is still loading; try again").into()), Task::none()) };
    let args = match resolve_task(s, args) {
        Ok(a) => a,
        Err(e) => return (Err(e), Task::none()),
    };
    let args = args.as_ref();
    let read = match tool {
        "tasks_list_boards" => Some(Ok(json!({
            // Agentes no WSL (ponte `frog-mcp-bridge`) leem a pasta pelo `/mnt/<unidade>/…`.
            "archive_dir": archive.as_deref().map(|d| d.to_string_lossy()),
            "archive_dir_wsl": archive.as_deref().and_then(frog_devland_win::launch::mnt_path),
            "active": s.active_board().map(|b| b.id),
            "boards": s.boards.iter().map(|b| json!({ "id": b.id, "name": b.name, "emoji": b.emoji, "tasks": b.task_count(), "columns": b.columns.iter().map(|c| json!({ "id": c.id, "name": c.name, "tone": c.tone, "done": c.is_done(), "count": c.tasks.len() })).collect::<Vec<_>>(), "labels": b.labels })).collect::<Vec<_>>(),
        }))),
        "tasks_get_board" => Some(match arg_u64(args, "board").map_or_else(|| s.active_board().and_then(|b| s.board_index(b.id)), |b| s.board_index(b)) {
            Some(i) => Ok(board_json(s, i, today)),
            None => Err(m!("quadro não encontrado", "board not found").into()),
        }),
        "tasks_list_tasks" => {
            let text = args.get("text").and_then(Value::as_str).map(|s| s.trim().to_lowercase());
            let prio = args.get("priority").and_then(|p| serde_json::from_value::<crate::store::Priority>(p.clone()).ok());
            let late = args.get("late").and_then(Value::as_bool).unwrap_or(false);
            let mut out = Vec::new();
            for b in s.boards.iter().filter(|b| arg_u64(args, "board").is_none_or(|x| x == b.id)) {
                for c in b.columns.iter().filter(|c| arg_u64(args, "column").is_none_or(|x| x == c.id)) {
                    for x in &c.tasks {
                        let ok = arg_u64(args, "label").is_none_or(|l| x.labels.contains(&l))
                            && prio.is_none_or(|p| x.priority == Some(p))
                            && (!late || (!c.is_done() && x.late(today)))
                            && text.as_ref().is_none_or(|q| x.key_is(q) || crate::board::contains_ci(&x.title, q) || crate::board::contains_ci(&x.body, q));
                        if ok {
                            let mut v = summary(x, today, c.is_done());
                            v["board"] = json!(b.id);
                            v["column"] = json!({ "id": c.id, "name": c.name });
                            out.push(v);
                        }
                    }
                }
            }
            Some(Ok(json!({ "count": out.len(), "tasks": out.into_iter().take(500).collect::<Vec<_>>() })))
        }
        "tasks_get_task" => Some(match arg_u64(args, "task").and_then(|id| s.task_pos(id)) {
            Some((b, c, i)) => {
                let x = &s.boards[b].columns[c].tasks[i];
                let mut v = serde_json::to_value(x).unwrap_or(Value::Null);
                v["key"] = json!(x.key());
                v["board"] = json!({ "id": s.boards[b].id, "name": s.boards[b].name });
                v["column"] = json!({ "id": s.boards[b].columns[c].id, "name": s.boards[b].columns[c].name });
                v["label_names"] = json!(x.labels.iter().filter_map(|l| s.boards[b].label(*l)).map(|l| &l.name).collect::<Vec<_>>());
                v["images"] = json!(image_refs(&x.body));
                Ok(v)
            }
            None => Err(m!("tarefa não encontrada", "task not found").into()),
        }),
        _ => None,
    };
    if let Some(r) = read {
        return (r, Task::none());
    }
    let Some(name) = op_name(tool) else { return (Err(fmt(m!("ferramenta desconhecida: {}", "unknown tool: {}"), &[&tool])), Task::none()) };
    let mut a = args.as_object().cloned().unwrap_or_default();
    a.insert("op".into(), json!(name));
    let op: Op = match serde_json::from_value(Value::Object(a)) {
        Ok(op) => op,
        Err(e) => return (Err(fmt(m!("argumentos inválidos: {}", "invalid arguments: {}"), &[&e])), Task::none()),
    };
    let (r, task) = t.apply(op);
    // Tarefa criada ou mexida: a chave junto (é como o usuário vai chamá-la).
    let key = |id: u64| t.store.as_ref().and_then(|s| s.task(id)).map(Item::key);
    (r.map(|id| json!({ "ok": true, "id": id, "key": key(id) })), task)
}

/// O que a UI entrega à thread do MCP para gravar uma arquivada (vai e volta por JSON no canal MCP↔UI).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ArchiveJob {
    /// Pasta da Task Land (a das arquivadas fica dentro: [`crate::archive_dir`]).
    pub dir: std::path::PathBuf,
    /// O `.md` da tarefa.
    pub archived: crate::archive::Archived,
}

/// `tasks_archive_task`, 1º passo (UI): a pasta da Task Land e o `.md` da tarefa (`task` = id ou chave), que a
/// thread do MCP grava com [`crate::write_archive`] antes de [`archive_apply`].
pub fn archive_render(t: &Tasks, args: &Value) -> Result<ArchiveJob, String> {
    let s = t.store.as_ref().ok_or(m!("Task Land ainda carregando; tente de novo", "Task Land is still loading; try again"))?;
    // Só leitura (ou capturas): o `.md` seria gravado e a tarefa voltaria ao reabrir.
    if !t.writable || t.fixed {
        return Err(m!("Task Land em modo só leitura: nada foi arquivado", "Task Land is read-only: nothing was archived").into());
    }
    let dir = t.data_dir().ok_or(m!("Task Land sem pasta", "Task Land has no folder"))?.to_path_buf();
    let id = arg_u64(resolve_task(s, args)?.as_ref(), "task").ok_or(m!("falta `task`", "missing `task`"))?;
    if t.archiving.contains(&id) {
        return Err(m!("a tarefa já está sendo arquivada pela ilha", "the island is already archiving this task").into());
    }
    Ok(ArchiveJob { dir, archived: crate::archive::render(s, id, t.today(), crate::local_date)? })
}

/// `tasks_archive_task`, último passo (UI): o `.md` já está no disco; a tarefa sai do quadro.
pub fn archive_apply(t: &mut Tasks, id: u64) -> (Result<u64, String>, Task<Msg>) {
    t.apply_external(Op::ArchiveTask { task: id })
}

/// Nome do PNG `index` citado na tarefa (para o app ler fora da UI).
pub fn image_name(t: &Tasks, task: u64, index: usize) -> Result<String, String> {
    let x = t.store.as_ref().and_then(|s| s.task(task)).ok_or(m!("tarefa não encontrada", "task not found"))?;
    image_refs(&x.body).into_iter().nth(index).ok_or_else(|| m!("a tarefa não tem imagem nesse índice", "the task has no image at that index").into())
}

/// Acrescenta `![](img/<nome>)` à descrição (depois de o app gravar o PNG).
pub fn append_image(t: &mut Tasks, task: u64, name: &str) -> (Result<Value, String>, Task<Msg>) {
    let Some(body) = t.store.as_ref().and_then(|s| s.task(task)).map(|x| x.body.clone()) else { return (Err(m!("tarefa não encontrada", "task not found").into()), Task::none()) };
    let sep = if body.is_empty() || body.ends_with('\n') { "" } else { "\n" };
    let (r, task_) = t.apply(Op::UpdateTask { task, title: None, body: Some(format!("{body}{sep}\n![](img/{name})\n")), labels: None, priority: None, due: None });
    (r.map(|_| json!({ "ok": true, "image": name })), task_)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chave_nas_ferramentas() {
        let s = Store::new();
        let cols: Vec<u64> = s.active_board().unwrap().columns.iter().map(|c| c.id).collect();
        let mut t = Tasks { store: Some(s), dir: Some(std::path::PathBuf::from(r"C:\dados\tasks")), writable: true, ..Tasks::default() };
        let created = call(&mut t, "tasks_create_task", &json!({ "column": cols[0], "title": "Login" })).0.unwrap();
        assert_eq!(created["key"], "F-1", "criar devolve a chave");
        let got = call(&mut t, "tasks_get_task", &json!({ "task": "f-1" })).0.unwrap();
        assert_eq!((got["key"].as_str(), got["title"].as_str()), (Some("F-1"), Some("Login")));
        call(&mut t, "tasks_move_task", &json!({ "task": "F-1", "column": cols[2], "index": 0 })).0.unwrap();
        assert_eq!(t.store.as_ref().unwrap().task_pos(created["id"].as_u64().unwrap()).map(|p| p.1), Some(2), "escrita aceita a chave");
        assert!(call(&mut t, "tasks_get_task", &json!({ "task": "F-9" })).0.is_err());
        let found = call(&mut t, "tasks_list_tasks", &json!({ "text": "F-1" })).0.unwrap();
        assert_eq!(found["count"], 1, "a pesquisa acha pela chave");
        let boards = call(&mut t, "tasks_list_boards", &json!({})).0.unwrap();
        assert_eq!(boards["archive_dir"], r"C:\dados\tasks\arquivadas");
        assert_eq!(boards["archive_dir_wsl"], "/mnt/c/dados/tasks/arquivadas");
        let id = created["id"].as_u64().unwrap();
        assert_eq!(call(&mut t, "tasks_get_task", &json!({ "task": id.to_string() })).0.unwrap()["key"], "F-1", "id em texto também vale");
        assert!(call(&mut t, "tasks_archive_task", &json!({ "task": "F-1" })).0.is_err(), "arquivar só pelo fluxo que grava o arquivo");
        let job = archive_render(&t, &json!({ "task": "F-1" })).unwrap();
        assert_eq!((job.dir.as_path(), job.archived.file.as_str()), (std::path::Path::new(r"C:\dados\tasks"), "F-1 Login.md"));
        // O trabalho atravessa o canal MCP↔UI como JSON: volta igual.
        let back: ArchiveJob = serde_json::from_value(serde_json::to_value(&job).unwrap()).unwrap();
        assert_eq!(back, job);
    }
}
