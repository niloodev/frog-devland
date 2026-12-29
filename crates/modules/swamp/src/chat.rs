//! O modelo da conversa (contrato visual: `docs/DESIGN.md`, seção Swamp Land). Redutor puro: eventos da
//! sessão entram, itens da ilha e a atividade do Wooglet saem.

use crate::mascot::{Activity, Mood, Tool};
use crate::proto::{Ask, Event, MoodTag, ToolUse};
use frog_devland_i18n::{fmt, m, t};
use serde_json::Value;

/// Estado de uma linha de ferramenta.
#[derive(Debug, Clone, PartialEq)]
pub enum Run {
    /// Rodando agora (barra indeterminada).
    Running,
    /// Parada esperando a aprovação do usuário (sem barra).
    Waiting,
    /// Terminou bem.
    Done,
    /// Saiu com erro (primeira linha da saída).
    Failed(String),
    /// Esperava você e foi cancelada: não chegou a rodar (o rótulo já diz o motivo).
    NotRun,
}

/// Uma ação do Wooglet, já no idioma da interface ("Buscou…", "Editou… +12 −3").
#[derive(Debug, Clone, PartialEq)]
pub struct ToolRow {
    pub id: String,
    pub tool: Tool,
    pub label: String,
    /// Linhas adicionadas e removidas (edições).
    pub diff: Option<(usize, usize)>,
    pub run: Run,
    /// Ação de um subagente.
    pub sub: bool,
}

/// O que espera o usuário.
#[derive(Debug, Clone, PartialEq)]
pub enum Card {
    /// Rodar/editar/usar: título-pergunta, o alvo, o que vai ser feito (resumo do input, com invisíveis
    /// escapados), se é perigoso (pede segurar) e as regras que o "Sempre permitir" gravaria (já filtradas).
    Tool { ask: Ask, title: String, target: String, detail: String, danger: bool, rules: Vec<Value> },
    /// `AskUserQuestion`: as perguntas estão em `ask.input["questions"]`.
    Question { ask: Ask },
    /// `ExitPlanMode`: o plano em Markdown.
    Plan { ask: Ask, plan: String },
}

/// Tom de um aviso.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// Informação (destaque).
    Info,
    /// Algo que já passou, só para constar (sem destaque).
    Past,
    /// Atenção (API cheia).
    Caution,
    /// Erro.
    Critical,
}

/// Um item do chat. (O cartão é maior que os outros, mas há no máximo uns 150 itens na tela: caixa não
/// compensa o custo nos `match`.)
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::large_enum_variant)]
pub enum Item {
    /// Fala do usuário (`queued` = na fila da ilha, ainda não enviada).
    User { text: String, queued: bool },
    /// Fala do Wooglet; `id` estável (o Markdown da ilha é guardado por ele).
    Woo { id: u64, text: String },
    /// Linhas de ferramenta seguidas.
    Tools(Vec<ToolRow>),
    /// O que espera o usuário.
    Card(Card),
    /// Aviso (API cheia, memória guardada, interrompido).
    Notice { tone: Tone, title: String, text: String, undo: Vec<String> },
}

/// Uma tarefa da lista (TodoWrite).
#[derive(Debug, Clone, PartialEq)]
pub struct Todo {
    pub text: String,
    /// `pending`, `in_progress` ou `completed`.
    pub status: String,
}

/// O que mudou para quem desenha o sapo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Beat {
    Activity(Activity),
    /// Fim do turno (com o humor da resposta).
    Finished(Mood),
    /// Atividade e uma reação na hora (etiqueta no meio da resposta, teste que passou, erro…).
    Emote(Activity, Mood),
}

/// A conversa.
#[derive(Debug, Default)]
pub struct Chat {
    /// O que a ilha mostra, em ordem.
    pub items: Vec<Item>,
    /// A lista de tarefas mais recente (`TodoWrite`).
    pub todos: Vec<Todo>,
    /// Turno em andamento.
    pub busy: bool,
    /// Modo de permissão atual (`default`, `acceptEdits`, `plan`, `auto`).
    pub mode: String,
    /// Modelo atual (id do Claude Code).
    pub model: String,
    pub session_id: String,
    /// Custo estimado da sessão (do `result`).
    pub cost_usd: f64,
    /// Quantas vezes o histórico foi podado (a ilha poda o Markdown junto).
    pub pruned: u64,
    /// Fala do Wooglet sendo escrita agora (índice em `items`).
    writing: Option<usize>,
    next_woo: u64,
    /// Já houve fala ou ferramenta neste turno (a etiqueta do começo de um trecho novo anima na hora).
    spoke: bool,
    tag: MoodTag,
    mood: Option<Mood>,
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn file_name(p: &str) -> String {
    p.rsplit(['\\', '/']).next().unwrap_or(p).to_string()
}

/// O que vai ao modelo quando a pessoa nega uma ferramenta (volta como erro dela; a tela fala com a pessoa).
pub(crate) fn denied() -> &'static str {
    m!("A pessoa não permitiu.", "The person didn't allow it.")
}

fn short(t: &str, max: usize) -> String {
    let one = t.lines().next().unwrap_or_default();
    if one.chars().count() > max { format!("{}…", one.chars().take(max).collect::<String>()) } else { one.to_string() }
}

/// Comandos de checagem: passar deixa o Wooglet orgulhoso.
const CHECKS: [&str; 6] = ["test", "clippy", "check", "lint", "build", "tsc"];

/// Teto do histórico em memória; ao passar, ficam os `KEEP_ITEMS` mais novos (a tela mostra os últimos `SHOWN`).
const MAX_ITEMS: usize = 400;
const KEEP_ITEMS: usize = 300;

/// Título do aviso de API cheia (trocado no lugar a cada tentativa), em pt-BR e inglês.
const RETRY: (&str, &str) = ("A API está cheia", "The API is busy");

/// Programas que apagam ou reescrevem algo sem volta (sempre perigosos).
const DESTROY: [&str; 21] = [
    "rmdir", "del", "erase", "rd", "remove-item", "ri", "clear-content", "clear-disk", "format", "format-volume", "diskpart", "mkfs", "shred", "dd", "shutdown", "stop-computer", "restart-computer", "vssadmin", "cipher", "takeown", "icacls",
];
/// Subcomandos do git que podem destruir trabalho (o resto dos argumentos decide).
const GIT_SUBS: [&str; 8] = ["push", "reset", "clean", "checkout", "restore", "branch", "stash", "filter-branch"];

/// Comandos que destroem algo sem volta: pedem segurar 0,9 s. Lista negra **normalizada**: separa em
/// comandos (`; & | ( ) { }`, quebra de linha, `$(`, crase), tira aspas, caminho e `.exe`, olha as flags em
/// qualquer ordem e trata como perigoso o que esconde o comando (`bash -c`, `powershell -c/-e…`, `eval`).
pub fn dangerous(cmd: &str) -> bool {
    let c = cmd.to_lowercase().replace(['"', '\''], " ").replace("$(", " ; ").replace('`', " ; ");
    c.split([';', '&', '|', '(', ')', '\n', '{', '}']).any(|part| {
        let words: Vec<&str> = part
            .split_whitespace()
            .map(|w| {
                let w = w.rsplit(['\\', '/']).next().unwrap_or(w);
                w.strip_suffix(".exe").unwrap_or(w)
            })
            .collect();
        let Some((&prog, args)) = words.split_first() else { return false };
        let has = |w: &str| args.contains(&w);
        // Flag curta em qualquer combinação (`-rf`, `-fr`, `-r -f`) ou longa.
        let short_flag = |ch: char| args.iter().any(|a| a.starts_with('-') && !a.starts_with("--") && a.contains(ch));
        let runs_destroyer = || args.iter().any(|a| *a == "rm" || DESTROY.contains(a));
        match prog {
            // Esconde o comando de verdade: não dá para julgar.
            "bash" | "sh" | "zsh" => short_flag('c'),
            "cmd" => has("/c") || has("/k"),
            "powershell" | "pwsh" => args.iter().any(|a| a.starts_with("-c") || a.starts_with("-e") || a.starts_with("/c") || a.starts_with("/e")),
            "iex" | "invoke-expression" | "eval" => true,
            "xargs" | "sudo" | "doas" | "nohup" | "time" | "env" => runs_destroyer() || dangerous(&args.join(" ")),
            "rm" => short_flag('r') || short_flag('f') || has("--recursive") || has("--force"),
            p if DESTROY.contains(&p) => true,
            "find" => has("-delete") || (has("-exec") && runs_destroyer()),
            "git" => {
                let Some(i) = args.iter().position(|a| GIT_SUBS.contains(a)) else { return false };
                let rest = &args[i + 1..];
                let any = |f: &dyn Fn(&str) -> bool| rest.iter().any(|a| f(a));
                match args[i] {
                    "push" => any(&|a| a.starts_with("--force") || a == "-f" || a.starts_with('+') || a.contains(":+") || matches!(a, "--mirror" | "--delete" | "-d" | "--prune")),
                    "reset" => any(&|a| matches!(a, "--hard" | "--keep" | "--merge")),
                    "clean" => any(&|a| a.starts_with('-') && !a.starts_with("--") && a.contains('f')) || any(&|a| a == "--force"),
                    "checkout" | "restore" => any(&|a| matches!(a, "--" | "." | "--staged" | "--worktree" | "-f" | "--force")),
                    "branch" => any(&|a| matches!(a, "-d" | "--delete")),
                    "stash" => any(&|a| matches!(a, "drop" | "clear")),
                    _ => true, // filter-branch
                }
            }
            "wsl" => args.iter().any(|a| matches!(*a, "--shutdown" | "--unregister" | "--terminate" | "-t")),
            "docker" => (has("system") || has("volume") || has("image") || has("container") || has("network")) && (has("prune") || has("rm")),
            _ => part.contains("drop table") || part.contains("drop database") || part.contains("truncate table"),
        }
    })
}

/// O que um comando perigoso destrói, em uma frase (a legenda do cartão).
pub fn danger_reason(cmd: &str) -> &'static str {
    let c = cmd.to_lowercase();
    if c.contains("\\u{") {
        t!("Tem caracteres invisíveis: o que aparece pode não ser o que roda.", "Has invisible characters: what you see may not be what runs.")
    } else if c.contains("git") && c.contains("push") {
        t!("Reescreve o histórico no remoto: os commits de lá que você não tem somem.", "Rewrites the remote history: commits there that you don't have are lost.")
    } else if c.contains("git") {
        t!("Descarta mudanças locais que ainda não foram guardadas num commit.", "Discards local changes that aren't in a commit yet.")
    } else if c.contains("wsl") {
        t!("Desliga o WSL: tudo o que roda nele para.", "Shuts down WSL: everything running in it stops.")
    } else if ["bash", "sh -c", "cmd", "powershell", "pwsh", "iex", "invoke-expression", "eval"].iter().any(|w| c.contains(w)) {
        t!("Roda um comando escondido que não dá para conferir antes.", "Runs a hidden command that can't be checked first.")
    } else if c.contains("docker") {
        t!("Apaga imagens, volumes ou containers do Docker.", "Deletes Docker images, volumes or containers.")
    } else if ["rm", "del", "erase", "rd", "remove-item", "rmdir", "find"].iter().any(|w| c.split_whitespace().any(|x| x.trim_start_matches(['(', '/']).ends_with(w))) {
        t!("Apaga arquivos sem passar pela lixeira.", "Deletes files without using the Recycle Bin.")
    } else {
        t!("Pode apagar ou reescrever algo sem volta. Confira antes.", "May delete or overwrite something for good. Check first.")
    }
}

/// Escapa invisíveis e controle de direção (bidi) na exibição: o que aparece tem que ser o que roda.
/// Devolve o texto e se havia algo escondido (aí o cartão vira perigoso).
pub fn visible(s: &str) -> (String, bool) {
    let mut hidden = false;
    let out = s
        .chars()
        .map(|c| {
            let sneaky = matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}' | '\u{061C}') || (c.is_control() && c != '\n' && c != '\t');
            if sneaky {
                hidden = true;
                format!("\\u{{{:04X}}}", c as u32)
            } else {
                c.to_string()
            }
        })
        .collect();
    (out, hidden)
}

/// Programas cujo perigo depende do resto do comando (intérpretes, wrappers): sozinhos num prefixo, liberariam
/// tudo (`Bash(wsl:*)` deixaria passar `wsl --shutdown`).
const OPEN_ENDED: [&str; 22] = [
    "bash", "sh", "zsh", "cmd", "powershell", "pwsh", "wsl", "git", "docker", "find", "xargs", "sudo", "env", "python", "python3", "node", "npx", "deno", "perl", "ruby", "eval", "iex",
];

/// Um prefixo de "Sempre permitir" que deixaria passar comando perigoso: vazio, de um programa aberto
/// (`OPEN_ENDED`), ou que fica perigoso com qualquer um dos finais de teste.
fn risky_prefix(prefix: &str) -> bool {
    const PROBES: [&str; 10] = ["-rf --force", "--shutdown", "push --force", "reset --hard", "clean -fdx", "system prune", "-c x", "/c x", "-delete", "-exec rm {} +"];
    let lower = prefix.to_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();
    let prog = words.first().map(|w| w.rsplit(['\\', '/']).next().unwrap_or(w).trim_end_matches(".exe")).unwrap_or_default();
    prefix.is_empty() || (words.len() == 1 && OPEN_ENDED.contains(&prog)) || dangerous(prefix) || PROBES.iter().any(|p| dangerous(&format!("{prefix} {p}")))
}

/// Regras do "Sempre permitir" que a ilha aceita gravar: só `addRules` no projeto (`localSettings`) ou na
/// sessão, sem `setMode`/`addDirectories`/`userSettings`, e nunca uma regra que cubra comando perigoso
/// (`Bash(git push:*)` liberaria o `--force` depois, sem segurar).
pub fn safe_rules(suggestions: &[Value]) -> Vec<Value> {
    suggestions
        .iter()
        .filter(|s| s["type"] == "addRules" && matches!(s["destination"].as_str(), Some("localSettings" | "session")))
        .filter(|s| {
            s["rules"].as_array().is_some_and(|rules| {
                !rules.is_empty()
                    && rules.iter().all(|r| {
                        let tool = r["toolName"].as_str().unwrap_or_default();
                        let content = r["ruleContent"].as_str().unwrap_or_default();
                        let shell = matches!(tool, "Bash" | "PowerShell");
                        let prefix = content.trim_end_matches(":*").trim_end_matches('*').trim();
                        !(shell && risky_prefix(prefix))
                    })
            })
        })
        .cloned()
        .collect()
}

/// Cada regra como o Claude Code grava em `permissions.allow` ("Bash(cargo build:*)", "Read").
pub fn rule_strings(rules: &[Value]) -> Vec<String> {
    rules
        .iter()
        .flat_map(|s| s["rules"].as_array().cloned().unwrap_or_default())
        .map(|r| match r["ruleContent"].as_str() {
            Some(c) if !c.is_empty() => format!("{}({c})", r["toolName"].as_str().unwrap_or_default()),
            _ => r["toolName"].as_str().unwrap_or_default().to_string(),
        })
        .collect()
}

/// As regras em texto ("Bash(cargo build:*)"), para o rótulo do botão.
pub fn rules_text(rules: &[Value]) -> String {
    rule_strings(rules).join(", ")
}


/// Como a mensagem do usuário mexe com o Wooglet: carinho e agradecimento = apaixonado, risada = rindo,
/// grosseria = indignado. Palavras inteiras, sem diferenciar maiúsculas.
pub fn user_mood(text: &str) -> Option<Mood> {
    let t = text.to_lowercase();
    let words: Vec<&str> = t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let starts = |list: &[&str]| words.iter().any(|w| list.iter().any(|l| w.starts_with(l)));
    let word = |list: &[&str]| words.iter().any(|w| list.contains(w));
    if t.contains('❤') || t.contains("<3") || starts(&["obrigad", "valeu", "brigad", "maravilh", "fofinh"]) || word(&["amo", "fofo", "lindo", "perfeito", "amei"]) {
        Some(Mood::Apaixonado)
    } else if starts(&["kkk", "haha", "rsrs", "kakak", "hehe"]) || word(&["rs"]) {
        Some(Mood::Rindo)
    // Palavrão solto costuma ser comemoração ("porra, passou tudo!"): só insulto deixa ele indignado.
    } else if word(&["burro", "idiota", "inútil", "inutil", "lixo", "imprestável", "imprestavel"]) {
        Some(Mood::Indignado)
    } else {
        None
    }
}

/// Os verbos das linhas de ferramenta, nos dois idiomas: passado, gerúndio e negado.
const VERBS: [(&str, &str, &str); 16] = [
    ("Leu", "Lendo", "Não leu"),
    ("Buscou", "Buscando", "Não buscou"),
    ("Procurou", "Procurando", "Não procurou"),
    ("Editou", "Editando", "Não editou"),
    ("Escreveu", "Escrevendo", "Não escreveu"),
    ("Rodou", "Rodando", "Não rodou"),
    ("Abriu", "Abrindo", "Não abriu"),
    ("Pesquisou", "Pesquisando", "Não pesquisou"),
    ("Read", "Reading", "Didn't read"),
    ("Searched", "Searching", "Didn't search"),
    ("Looked for", "Looking for", "Didn't look for"),
    ("Edited", "Editing", "Didn't edit"),
    ("Wrote", "Writing", "Didn't write"),
    ("Ran", "Running", "Didn't run"),
    ("Opened", "Opening", "Didn't open"),
    ("Looked up", "Looking up", "Didn't look up"),
];

/// Troca o verbo do rótulo. Só o verbo inteiro (um nome de ferramenta como "ReadX" não vira "ReadingX").
fn with_verb(label: &str, form: fn(&(&'static str, &'static str, &'static str)) -> &'static str) -> Option<String> {
    VERBS.iter().find_map(|v| label.strip_prefix(v.0).filter(|rest| rest.starts_with(' ')).map(|rest| format!("{}{rest}", form(v))))
}

/// A ação em andamento no gerúndio ("Rodou cargo test" → "Rodando cargo test"): o passado mentiria
/// sobre o estado enquanto ela roda. Vale nos dois idiomas (a linha nasce no idioma do momento).
pub fn doing(label: &str) -> String {
    with_verb(label, |v| v.1).unwrap_or_else(|| label.to_string())
}

/// A ação que não chegou a rodar, com o motivo ("Não rodou cargo test: ficou sem resposta").
fn not_done(label: &str, why: &str) -> String {
    match with_verb(label, |v| v.2) {
        Some(l) => format!("{l}: {why}"),
        None => fmt(t!("{} (cancelado: {})", "{} (canceled: {})"), &[&label, &why]),
    }
}

/// Linha e alvo de uma ferramenta.
fn describe(t: &ToolUse) -> (Tool, String, Option<(usize, usize)>) {
    let i = &t.input;
    let tool = Tool::of(&t.name);
    let lines = |k: &str| s(i, k).lines().count();
    let (label, diff) = match t.name.as_str() {
        "Read" => (fmt(t!("Leu {}", "Read {}"), &[&file_name(&s(i, "file_path"))]), None),
        "Grep" => (fmt(t!("Buscou “{}”", "Searched “{}”"), &[&short(&s(i, "pattern"), 40)]), None),
        "Glob" => (fmt(t!("Procurou {}", "Looked for {}"), &[&short(&s(i, "pattern"), 40)]), None),
        "Edit" | "MultiEdit" => (fmt(t!("Editou {}", "Edited {}"), &[&file_name(&s(i, "file_path"))]), Some((lines("new_string"), lines("old_string")))),
        "Write" => (fmt(t!("Escreveu {}", "Wrote {}"), &[&file_name(&s(i, "file_path"))]), Some((lines("content"), 0))),
        "Bash" | "PowerShell" => (fmt(t!("Rodou {}", "Ran {}"), &[&short(&s(i, "command"), 60)]), None),
        "WebFetch" => (fmt(t!("Abriu {}", "Opened {}"), &[&short(&s(i, "url"), 60)]), None),
        "WebSearch" => (fmt(t!("Pesquisou “{}”", "Looked up “{}”"), &[&short(&s(i, "query"), 40)]), None),
        "Task" | "Agent" => (fmt(t!("Subagente: {}", "Subagent: {}"), &[&short(&s(i, "description"), 50)]), None),
        n if n.starts_with("mcp__frog-devland") => (format!("Devland: {}", n.splitn(3, "__").nth(2).unwrap_or(n)), None),
        n => (n.to_string(), None),
    };
    (tool, label, diff)
}

/// Primeiras linhas de um texto, com "…" se passar (o cartão mostra o que vai ser feito, sem rolar).
fn preview(t: &str, max_lines: usize, max_chars: usize) -> String {
    let mut out: String = t.lines().take(max_lines).collect::<Vec<_>>().join("\n");
    if out.chars().count() > max_chars {
        out = out.chars().take(max_chars).collect();
    }
    if out.len() < t.trim_end().len() {
        out.push('…');
    }
    out
}

/// Título, alvo e detalhe de um cartão de aprovação. Ferramenta genérica ou MCP mostra o input (resumido):
/// aprovar às cegas um `send_email` não pode acontecer.
fn card_text(name: &str, i: &Value) -> (&'static str, String, String) {
    match name {
        "Bash" | "PowerShell" => (t!("Rodar este comando?", "Run this command?"), s(i, "command"), s(i, "description")),
        "Edit" | "MultiEdit" => (t!("Editar este arquivo?", "Edit this file?"), s(i, "file_path"), preview(&s(i, "new_string"), 6, 400)),
        "Write" => (t!("Criar ou trocar este arquivo?", "Create or replace this file?"), s(i, "file_path"), preview(&s(i, "content"), 6, 400)),
        "NotebookEdit" => (t!("Editar este notebook?", "Edit this notebook?"), s(i, "notebook_path"), preview(&s(i, "new_source"), 6, 400)),
        "WebFetch" => (t!("Abrir este endereço?", "Open this address?"), s(i, "url"), preview(&s(i, "prompt"), 2, 200)),
        n => {
            let shown = n.strip_prefix("mcp__").map(|r| r.replacen("__", " › ", 1)).unwrap_or_else(|| n.to_string());
            let json = serde_json::to_string_pretty(i).unwrap_or_default();
            (t!("Usar esta ferramenta?", "Use this tool?"), shown, if json == "{}" { String::new() } else { preview(&json, 10, 600) })
        }
    }
}

impl Chat {
    /// Mensagem do usuário. Com turno em andamento vai para a fila da ilha (sai junta no fim, `take_queued`).
    pub fn user(&mut self, text: &str) {
        self.items.push(Item::User { text: text.to_string(), queued: self.busy });
        if !self.busy {
            self.start_turn();
        }
    }

    /// Há mensagem esperando na fila?
    pub fn has_queued(&self) -> bool {
        self.items.iter().any(|i| matches!(i, Item::User { queued: true, .. }))
    }

    /// Fala do usuário que espera a vez (`take_queued`).
    pub fn enqueue(&mut self, text: &str) {
        self.items.push(Item::User { text: text.to_string(), queued: true });
    }

    /// Fala do usuário que já saiu por outro caminho (o motivo de recusar um cartão): aparece, sem ir para a fila.
    pub fn user_sent(&mut self, text: &str) {
        self.items.push(Item::User { text: text.to_string(), queued: false });
    }

    /// Turno sem fala visível (o `/diario`: antes de dormir ou por ⋯ › Guardar).
    pub fn hidden_turn(&mut self) {
        self.start_turn();
    }

    /// As mensagens que esperavam saem agora, juntas (no fim do turno ou com a próxima fala, se a sessão
    /// fechou), e abrem o turno seguinte. A fila fica na ilha, não no stdin do Claude, para o "Tirar" funcionar.
    /// Um comando (`/compact`) só vale sozinho: vai num turno dele, e o resto da fila espera o próximo.
    pub fn take_queued(&mut self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for i in &mut self.items {
            if let Item::User { text, queued, .. } = i
                && *queued
            {
                if out.first().is_some_and(|first| first.starts_with('/') || text.starts_with('/')) {
                    break;
                }
                *queued = false;
                out.push(text.clone());
            }
        }
        if !out.is_empty() {
            self.start_turn();
        }
        out
    }

    /// Estas falas ficaram sem resposta nenhuma (a sessão fechou antes): voltam para a fila.
    pub fn requeue(&mut self, texts: &[String]) {
        for t in texts.iter().rev() {
            if let Some(Item::User { queued, .. }) = self.items.iter_mut().rev().find(|i| matches!(i, Item::User { queued: false, text } if text == t)) {
                *queued = true;
            }
        }
    }

    /// Tira da fila a mensagem `index`, se ainda não saiu e ainda é aquela (`text`) (botão "Tirar").
    pub fn unqueue(&mut self, index: usize, text: &str) -> Option<String> {
        match self.items.get(index) {
            Some(Item::User { queued: true, text: t }) if t == text => match self.items.remove(index) {
                Item::User { text, .. } => Some(text),
                _ => None,
            },
            _ => None,
        }
    }

    fn start_turn(&mut self) {
        // Histórico em memória com teto (o diário guarda o dia): corta no começo de um turno, quando nenhum
        // índice (fala sendo escrita, fila) está em uso.
        if self.items.len() > MAX_ITEMS {
            let cut = self.items.len() - KEEP_ITEMS;
            self.items.drain(..cut);
            self.pruned += 1;
        }
        self.spoke = false;
        self.busy = true;
        self.writing = None;
        self.tag = MoodTag::default();
        self.mood = None;
    }

    /// Cartão pendente (aprovação, pergunta ou plano).
    pub fn pending(&self) -> Option<&Card> {
        self.items.iter().rev().find_map(|i| match i {
            Item::Card(c) => Some(c),
            _ => None,
        })
    }

    /// O usuário respondeu o cartão: sai da conversa (a linha da ferramenta volta a rodar).
    pub fn resolve(&mut self, request_id: &str) {
        let id = self.items.iter().find_map(|i| match i {
            Item::Card(Card::Tool { ask, .. }) if ask.request_id == request_id => ask.tool_use_id.clone(),
            _ => None,
        });
        if let Some(id) = id {
            self.set_run(&id, Run::Running);
        }
        self.items.retain(|i| !matches!(i, Item::Card(Card::Tool { ask, .. } | Card::Question { ask } | Card::Plan { ask, .. }) if ask.request_id == request_id));
    }

    fn woo(&mut self, text: String) {
        self.next_woo += 1;
        self.items.push(Item::Woo { id: self.next_woo, text });
    }

    /// A sessão acabou (caiu ou a ilha encerrou): libera o turno, tira os cartões e o que rodava falhou.
    pub fn abort_running(&mut self) {
        self.busy = false;
        self.writing = None;
        self.set_runs(|r| *r == Run::Running, Run::Failed(t!("A sessão fechou no meio.", "The session closed midway.").into()));
        self.cancel_cards(t!("a sessão fechou", "the session closed"));
    }

    /// O cartão esperou demais: sai, e a conversa conta o que ficou sem resposta.
    pub fn expire_cards(&mut self) {
        self.cancel_cards(t!("ficou sem resposta", "you didn't answer"));
    }

    /// Tira os cartões sem perder o que eles pediam: a linha da ferramenta diz que não rodou; a pergunta e o
    /// plano, que não têm linha, viram um aviso no lugar.
    fn cancel_cards(&mut self, why: &str) {
        for item in &mut self.items {
            let (title, text) = match item {
                Item::Tools(rows) => {
                    for r in rows.iter_mut().filter(|r| r.run == Run::Waiting) {
                        (r.run, r.label, r.diff) = (Run::NotRun, not_done(&r.label, why), None);
                    }
                    continue;
                }
                Item::Card(Card::Question { ask }) => {
                    let asked: Vec<&str> = ask.input["questions"].as_array().into_iter().flatten().filter_map(|q| q["question"].as_str()).collect();
                    (t!("Pergunta sem resposta", "Unanswered question"), short(&asked.join(" "), 200))
                }
                Item::Card(Card::Plan { plan, .. }) => {
                    let head = plan.lines().map(|l| l.trim_start_matches('#').trim()).find(|l| !l.is_empty()).unwrap_or_default();
                    (t!("Plano sem resposta", "Unanswered plan"), short(head, 200))
                }
                _ => continue,
            };
            *item = Item::Notice { tone: Tone::Past, title: title.into(), text, undo: Vec::new() };
        }
        self.items.retain(|i| !matches!(i, Item::Card(_)));
    }

    fn set_runs(&mut self, from: impl Fn(&Run) -> bool, to: Run) {
        for item in &mut self.items {
            if let Item::Tools(rows) = item {
                for r in rows.iter_mut().filter(|r| from(&r.run)) {
                    r.run = to.clone();
                }
            }
        }
    }

    fn row(&self, id: &str) -> Option<&ToolRow> {
        self.items.iter().rev().find_map(|i| match i {
            Item::Tools(rows) => rows.iter().find(|r| r.id == id),
            _ => None,
        })
    }

    fn set_run(&mut self, id: &str, run: Run) {
        for item in self.items.iter_mut().rev() {
            if let Item::Tools(rows) = item
                && let Some(r) = rows.iter_mut().find(|r| r.id == id)
            {
                r.run = run;
                return;
            }
        }
    }

    /// Linha de ferramenta rodando agora (a barra anima só por ela).
    pub fn running(&self) -> bool {
        self.items.iter().rev().take(8).any(|i| matches!(i, Item::Tools(r) if r.iter().any(|r| r.run == Run::Running)))
    }

    /// A API está cheia e o CLI está tentando de novo (o aviso é o último item).
    pub fn retrying(&self) -> bool {
        matches!(self.items.last(), Some(Item::Notice { title, .. }) if title == RETRY.0 || title == RETRY.1)
    }

    /// O aviso de "tentando de novo" sai quando a resposta volta (e é trocado no lugar a cada tentativa).
    fn drop_retry(&mut self) {
        if self.retrying() {
            self.items.pop();
        }
    }

    /// "Sempre permitir" gravado: o aviso diz a regra e oferece Desfazer.
    pub fn allowed(&mut self, rules: Vec<String>) {
        let text = fmt(t!("Liberado sem perguntar: {}.", "Allowed without asking: {}."), &[&rules.join(", ")]);
        self.items.push(Item::Notice { tone: Tone::Info, title: t!("Sempre permitir", "Always allow").into(), text, undo: rules });
    }

    /// As regras que o Desfazer do aviso `index` vai tirar (vazio = não é um aviso com Desfazer).
    pub fn undo_rules(&self, index: usize) -> Vec<String> {
        match self.items.get(index) {
            Some(Item::Notice { undo, .. }) => undo.clone(),
            _ => Vec::new(),
        }
    }

    /// O Desfazer gravou: o aviso dessas regras vira confirmação, sem botão. `later` = turno em andamento (vale no
    /// fim dele). Achado pelas regras, não pela posição: o histórico pode ter sido podado enquanto gravava.
    pub fn undone(&mut self, rules: &[String], later: bool) {
        let found = self.items.iter_mut().rev().find(|i| matches!(i, Item::Notice { undo, .. } if !undo.is_empty() && undo == rules));
        if let Some(Item::Notice { title, text, undo, .. }) = found {
            *title = t!("Desfeito", "Undone").into();
            *text = if later {
                t!("A regra saiu das permissões do lar; vale quando esta resposta terminar (a sessão recarrega).", "The rule left the home folder's permissions; it applies when this reply ends (the session reloads).").into()
            } else {
                t!("A regra saiu das permissões do lar e a sessão recarregou: vou perguntar de novo.", "The rule left the home folder's permissions and the session reloaded: I'll ask again.").into()
            };
            undo.clear();
        }
    }

    /// O Desfazer não conseguiu gravar: a regra continua valendo, e o aviso diz isso.
    pub fn undo_failed(&mut self, why: &str) {
        self.notice(Tone::Critical, t!("Não deu para desfazer", "Couldn't undo"), &fmt(t!("{}. A regra continua liberada: tire à mão em ⋯ › Abrir as permissões.", "{}. The rule is still allowed: remove it by hand in ⋯ › Open permissions."), &[&why]));
    }

    /// O id da fala mais antiga entre os últimos `shown` itens (o Markdown das anteriores pode sair).
    pub fn first_woo_shown(&self, shown: usize) -> Option<u64> {
        self.items.iter().skip(self.items.len().saturating_sub(shown)).find_map(|i| match i {
            Item::Woo { id, .. } => Some(*id),
            _ => None,
        })
    }

    /// O id da fala que ainda está sendo escrita.
    pub fn writing_id(&self) -> Option<u64> {
        match self.items.get(self.writing?) {
            Some(Item::Woo { id, .. }) => Some(*id),
            _ => None,
        }
    }

    /// Aviso de informação da ilha (resposta de um comando nativo, como o `/status`).
    pub fn info(&mut self, title: &str, text: &str) {
        self.notice(Tone::Info, title, text);
    }

    fn notice(&mut self, tone: Tone, title: &str, text: &str) {
        self.items.push(Item::Notice { tone, title: title.into(), text: text.into(), undo: Vec::new() });
    }

    fn tool_group(&mut self) -> &mut Vec<ToolRow> {
        if !matches!(self.items.last(), Some(Item::Tools(_))) {
            self.items.push(Item::Tools(Vec::new()));
        }
        match self.items.last_mut() {
            Some(Item::Tools(v)) => v,
            _ => unreachable!("acabou de entrar"),
        }
    }

    /// Aplica um evento. Devolve o que o sapo precisa saber.
    pub fn apply(&mut self, e: &Event) -> Option<Beat> {
        match e {
            Event::Init { session_id, model, permission_mode, .. } => {
                self.session_id = session_id.clone();
                self.model = model.clone();
                if let Some(m) = permission_mode {
                    self.mode = m.clone();
                }
                None
            }
            Event::Mode(m) => {
                self.mode = m.clone();
                None
            }
            Event::Thinking => Some(Beat::Activity(Activity::Thinking)),
            Event::TextDelta { text, parent: None } => {
                self.drop_retry();
                let shown = self.tag.push(text);
                // Vale o humor da última fala do turno (a resposta final, depois das ferramentas). Num trecho
                // depois de ferramenta ou fala, a etiqueta do começo também anima na hora.
                let mut live = None;
                if let Some(m) = self.tag.mood.take() {
                    let mood = Mood::parse(&m).unwrap_or(Mood::Neutro);
                    self.mood = Some(mood);
                    if self.spoke && mood != Mood::Neutro {
                        live = Some(mood);
                    }
                }
                if !shown.trim().is_empty() {
                    self.spoke = true;
                }
                if !shown.is_empty() {
                    match self.writing.and_then(|i| self.items.get_mut(i)) {
                        Some(Item::Woo { text, .. }) => text.push_str(&shown),
                        _ => {
                            self.woo(shown);
                            self.writing = Some(self.items.len() - 1);
                        }
                    }
                }
                // Etiqueta no meio da fala: a reação aparece na hora (a última, se vieram várias).
                match self.tag.take_inline().iter().rev().find_map(|t| Mood::parse(t)).or(live) {
                    Some(m) => Some(Beat::Emote(Activity::Talking, m)),
                    None => Some(Beat::Activity(Activity::Talking)),
                }
            }
            Event::TextDelta { .. } => None,
            Event::Assistant { tools, parent, .. } => {
                self.drop_retry();
                let rest = self.tag.flush();
                if !rest.is_empty() {
                    self.woo(rest);
                }
                // Mensagem completa: a próxima fala pode trazer a sua etiqueta.
                self.tag = MoodTag::default();
                self.writing = None;
                let mut last = None;
                for t in tools {
                    if t.name == "TodoWrite" {
                        self.todos = t.input.get("todos").and_then(Value::as_array).map(|a| a.iter().map(|x| Todo { text: s(x, "content"), status: s(x, "status") }).collect()).unwrap_or_default();
                        continue;
                    }
                    if matches!(t.name.as_str(), "AskUserQuestion" | "ExitPlanMode") {
                        continue; // viram cartão pelo pedido de aprovação
                    }
                    let (tool, label, diff) = describe(t);
                    let sub = parent.is_some();
                    self.tool_group().push(ToolRow { id: t.id.clone(), tool, label, diff, run: Run::Running, sub });
                    self.spoke = true;
                    last = Some(tool);
                }
                last.map(|t| Beat::Activity(Activity::Tool(t)))
            }
            Event::ToolResult { tool_use_id, is_error, summary } => {
                let checked = self.row(tool_use_id).is_some_and(|r| r.tool == Tool::Command && CHECKS.iter().any(|w| r.label.contains(w)));
                self.set_run(tool_use_id, if *is_error { Run::Failed(if summary.contains(denied()) { t!("Você não permitiu", "You didn't allow it").into() } else { short(summary, 80) }) } else { Run::Done });
                // Reações: falhou = preocupado; teste ou checagem que passou = orgulhoso.
                Some(match (*is_error, checked) {
                    (true, _) => Beat::Emote(Activity::Thinking, Mood::Preocupado),
                    (false, true) => Beat::Emote(Activity::Thinking, Mood::Orgulhoso),
                    _ => Beat::Activity(Activity::Thinking),
                })
            }
            Event::Ask(ask) => {
                let card = match ask.tool.as_str() {
                    "AskUserQuestion" => Card::Question { ask: ask.clone() },
                    "ExitPlanMode" => Card::Plan { ask: ask.clone(), plan: s(&ask.input, "plan") },
                    name => {
                        let (title, target, detail) = card_text(name, &ask.input);
                        let (target, hidden_t) = visible(&target);
                        let (detail, hidden_d) = visible(&detail);
                        let danger = hidden_t || hidden_d || (matches!(name, "Bash" | "PowerShell") && dangerous(&s(&ask.input, "command")));
                        // Perigoso nunca ganha "Sempre permitir".
                        let rules = if danger { Vec::new() } else { safe_rules(&ask.suggestions) };
                        Card::Tool { ask: ask.clone(), title: title.into(), target, detail, danger, rules }
                    }
                };
                if let Some(id) = &ask.tool_use_id {
                    self.set_run(id, Run::Waiting);
                }
                let worried = matches!(card, Card::Tool { danger: true, .. });
                self.items.push(Item::Card(card));
                Some(if worried { Beat::Emote(Activity::Approval, Mood::Preocupado) } else { Beat::Activity(Activity::Approval) })
            }
            Event::Retry { attempt, delay_ms, .. } => {
                self.drop_retry();
                let text = fmt(t!("Tentando de novo em {} s ({}ª tentativa). Nada se perde: o pedido continua de onde parou.", "Trying again in {} s (attempt {}). Nothing is lost: the request picks up where it left off."), &[&delay_ms.div_ceil(1000), attempt]);
                self.notice(Tone::Caution, t!(RETRY.0, RETRY.1), &text);
                Some(Beat::Emote(Activity::Thinking, Mood::Bravinho))
            }
            Event::Compacted { before, after } => {
                let text = fmt(t!("Resumi a conversa ({} mil → {} mil tokens). O que importa continua comigo.", "Summarized the conversation ({}k → {}k tokens). What matters is still with me."), &[&(before / 1000), &(after / 1000)]);
                self.notice(Tone::Info, t!("Guardei a memória", "Saved my memory"), &text);
                None
            }
            Event::Denied { .. } => None,
            Event::Result { ok, interrupted, session_id, cost_usd, .. } => {
                self.drop_retry();
                let rest = self.tag.flush();
                if !rest.is_empty() {
                    self.woo(rest);
                }
                self.busy = false;
                self.writing = None;
                if !session_id.is_empty() {
                    self.session_id = session_id.clone();
                }
                self.cost_usd = *cost_usd;
                self.set_runs(|r| matches!(r, Run::Running | Run::Waiting), Run::Done);
                if *interrupted {
                    self.notice(Tone::Info, t!("Parei", "Stopped"), t!("Interrompido. É só falar o que fazer agora.", "Interrupted. Just say what to do now."));
                    return Some(Beat::Emote(Activity::Idle, Mood::Surpreso));
                }
                if !ok {
                    return Some(Beat::Activity(Activity::Error));
                }
                Some(Beat::Finished(self.mood.take().unwrap_or(Mood::Neutro)))
            }
            Event::Reply { .. } | Event::RateLimit { .. } | Event::LostConversation | Event::Other(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proto::parse;

    fn feed(chat: &mut Chat, file: &str) -> Vec<Beat> {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(file);
        std::fs::read_to_string(p).unwrap().lines().filter_map(|l| chat.apply(&parse(l))).collect()
    }

    #[test]
    fn conversa_fala_e_termina() {
        let mut c = Chat::default();
        c.user("oi");
        let beats = feed(&mut c, "conversa.jsonl");
        assert!(beats.contains(&Beat::Activity(Activity::Talking)));
        assert!(matches!(beats.last(), Some(Beat::Finished(_))));
        assert!(!c.busy);
        assert!(c.items.iter().any(|i| matches!(i, Item::Woo { text, .. } if !text.is_empty())));
    }

    #[test]
    fn pergunta_e_plano_viram_cartoes() {
        let mut c = Chat::default();
        c.user("cor");
        feed(&mut c, "pergunta-plano.jsonl");
        assert!(c.items.iter().any(|i| matches!(i, Item::Card(Card::Question { .. }))));
        assert!(c.items.iter().any(|i| matches!(i, Item::Card(Card::Plan { plan, .. }) if plan.contains("cor.txt"))));
        assert!(c.items.iter().any(|i| matches!(i, Item::Card(Card::Tool { title, .. }) if title.ends_with("este arquivo?"))));
    }

    #[test]
    fn humor_da_etiqueta_e_fila() {
        let mut c = Chat::default();
        c.user("roda");
        c.apply(&Event::TextDelta { text: "[[indig".into(), parent: None });
        c.apply(&Event::TextDelta { text: "nado]]3 falharam".into(), parent: None });
        c.user("e o changelog");
        assert!(matches!(c.items.last(), Some(Item::User { queued: true, .. })));
        let b = c.apply(&Event::Result { ok: true, interrupted: false, session_id: "s".into(), cost_usd: 0.1, text: String::new() });
        assert_eq!(b, Some(Beat::Finished(Mood::Indignado)));
        assert_eq!(c.take_queued(), vec!["e o changelog".to_string()], "a fila sai no fim do turno");
        assert!(c.busy && c.take_queued().is_empty());
        assert!(matches!(&c.items[1], Item::Woo { text, .. } if text == "3 falharam"));
        let b = c.apply(&Event::Result { ok: true, interrupted: false, session_id: "s".into(), cost_usd: 0.2, text: String::new() });
        assert_eq!(b, Some(Beat::Finished(Mood::Neutro)));
    }

    #[test]
    fn etiqueta_depois_de_ferramenta() {
        let mut c = Chat::default();
        c.user("passou?");
        c.apply(&Event::Assistant { text: String::new(), tools: vec![], parent: None });
        c.apply(&Event::TextDelta { text: "[[cunt]]Passou TUDO".into(), parent: None });
        assert!(matches!(c.items.last(), Some(Item::Woo { text, .. }) if text == "Passou TUDO"));
        let b = c.apply(&Event::Result { ok: true, interrupted: false, session_id: String::new(), cost_usd: 0.0, text: String::new() });
        assert_eq!(b, Some(Beat::Finished(Mood::Cunt)));
    }

    #[test]
    fn reacoes_no_meio() {
        assert_eq!(user_mood("valeu, Wooglet!"), Some(Mood::Apaixonado));
        assert_eq!(user_mood("KKKKK que isso"), Some(Mood::Rindo));
        assert_eq!(user_mood("manda a amostra"), None);
        assert_eq!(user_mood("porra, passou tudo!"), None, "palavrão solto é comemoração");
        assert_eq!(user_mood("você é burro"), Some(Mood::Indignado));
        let mut c = Chat::default();
        c.user("roda os testes");
        assert_eq!(c.apply(&Event::TextDelta { text: "[[neutro]]Rodei e ".into(), parent: None }), Some(Beat::Activity(Activity::Talking)));
        assert_eq!(c.apply(&Event::TextDelta { text: "[[surpreso]] passou!".into(), parent: None }), Some(Beat::Emote(Activity::Talking, Mood::Surpreso)));
        let t = crate::proto::ToolUse { id: "t1".into(), name: "Bash".into(), input: serde_json::json!({"command": "cargo test"}), parent: None };
        c.apply(&Event::Assistant { text: String::new(), tools: vec![t], parent: None });
        let b = c.apply(&Event::ToolResult { tool_use_id: "t1".into(), is_error: false, summary: "ok".into() });
        assert_eq!(b, Some(Beat::Emote(Activity::Thinking, Mood::Orgulhoso)));
    }

    #[test]
    fn etiqueta_depois_de_ferramenta_anima_na_hora() {
        let mut c = Chat::default();
        c.user("arruma");
        c.apply(&Event::TextDelta { text: "[[neutro]]Vou olhar.".into(), parent: None });
        c.apply(&Event::Assistant { text: String::new(), tools: vec![], parent: None });
        assert_eq!(c.apply(&Event::TextDelta { text: "[[surpreso]]Já estava certo!".into(), parent: None }), Some(Beat::Emote(Activity::Talking, Mood::Surpreso)));
        assert_eq!(c.apply(&Event::TextDelta { text: " [[Feliz demais]] ok".into(), parent: None }), Some(Beat::Emote(Activity::Talking, Mood::Feliz)));
        assert!(matches!(c.items.last(), Some(Item::Woo { text, .. }) if !text.contains("[[")));
    }

    #[test]
    fn historico_tem_teto() {
        let mut c = Chat::default();
        for n in 0..(MAX_ITEMS + 10) {
            c.user(&n.to_string());
            c.apply(&Event::Result { ok: true, interrupted: false, session_id: String::new(), cost_usd: 0.0, text: String::new() });
        }
        c.user("mais um");
        assert!(c.items.len() <= MAX_ITEMS, "{}", c.items.len());
        assert!(matches!(c.items.last(), Some(Item::User { text, .. }) if text == "mais um"), "o mais novo fica");
    }

    #[test]
    fn tirar_da_fila_confere_o_texto() {
        let mut c = Chat::default();
        c.user("primeira");
        c.user("na fila");
        let i = c.items.len() - 1;
        assert_eq!(c.unqueue(i, "outra coisa"), None, "a posição mudou: não tira a mensagem errada");
        assert!(matches!(c.items.last(), Some(Item::User { queued: true, .. })));
        assert_eq!(c.unqueue(i, "na fila").as_deref(), Some("na fila"));
        assert_eq!(c.unqueue(0, "primeira"), None, "a que já saiu não volta");
    }

    #[test]
    fn cartao_cancelado_deixa_o_que_pedia() {
        let ask = |tool: &str, input: serde_json::Value| {
            crate::proto::parse(&serde_json::json!({"type": "control_request", "request_id": tool, "request": {"subtype": "can_use_tool", "tool_name": tool, "tool_use_id": "t1", "input": input, "permission_suggestions": []}}).to_string())
        };
        let mut c = Chat::default();
        c.user("compila");
        c.apply(&crate::proto::parse(&serde_json::json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": "cargo build"}}]}}).to_string()));
        c.apply(&ask("Bash", serde_json::json!({"command": "cargo build"})));
        c.apply(&ask("AskUserQuestion", serde_json::json!({"questions": [{"question": "Qual cor?"}]})));
        c.apply(&ask("ExitPlanMode", serde_json::json!({"plan": "\n# Criar cor.txt\n\n1. Criar"})));
        c.expire_cards();
        assert!(c.pending().is_none());
        assert!(matches!(&c.items[1], Item::Tools(r) if r[0].run == Run::NotRun && r[0].label == "Não rodou cargo build: ficou sem resposta"));
        let notices: Vec<(&str, &str)> = c.items.iter().filter_map(|i| if let Item::Notice { title, text, .. } = i { Some((title.as_str(), text.as_str())) } else { None }).collect();
        assert_eq!(notices, [("Pergunta sem resposta", "Qual cor?"), ("Plano sem resposta", "Criar cor.txt")]);
        // A sessão fecha depois: o motivo continua o verdadeiro.
        c.abort_running();
        assert!(matches!(&c.items[1], Item::Tools(r) if r[0].label.ends_with("ficou sem resposta")));
    }

    #[test]
    fn gerundio() {
        assert_eq!(doing("Rodou cargo test"), "Rodando cargo test");
        assert_eq!(not_done("Rodou cargo test", "ficou sem resposta"), "Não rodou cargo test: ficou sem resposta");
        assert_eq!(not_done("Looked for *.rs", "no answer"), "Didn't look for *.rs: no answer");
        assert_eq!(not_done("Devland: get_wsl", "ficou sem resposta"), "Devland: get_wsl (cancelado: ficou sem resposta)");
        assert_eq!(doing("Subagente: x"), "Subagente: x");
        assert_eq!(doing("Ran cargo test"), "Running cargo test");
        assert_eq!(doing("Looked for *.rs"), "Looking for *.rs");
        assert_eq!(doing("ReadMcpResource"), "ReadMcpResource", "só o verbo inteiro");
    }

    #[test]
    fn perigoso() {
        for c in [
            "git push --force origin main",
            "git push origin main --force",
            "git push origin +main",
            "git -C repo push -f",
            "git clean -xdf",
            "git checkout -- .",
            "rm -rf build",
            "rm --recursive --force x",
            "rm\t-rf x",
            "/bin/rm -rf x",
            "(rm -rf x)",
            "echo ok && rm -fr x",
            "bash -c \"ls\"",
            "powershell -EncodedCommand AAAA",
            "Remove-Item -Recurse x",
            "del a.txt",
            "wsl.exe --shutdown",
            "wsl -t Ubuntu",
            "find . -delete",
            "find . -name x -exec rm {} +",
            "format c:",
            "Clear-Disk 1",
            "vssadmin delete shadows /all",
            "git reset --hard HEAD~1",
            "echo $(rm -rf x)",
            "sudo rm -rf /",
            "iex (irm x)",
        ] {
            assert!(dangerous(c), "{c}");
        }
        for c in ["cargo build --release", "git push", "git push origin main", "ls -la", "git status", "npm run format", "rm a.txt", "git checkout main", "find . -name x", "docker ps"] {
            assert!(!dangerous(c), "{c}");
        }
    }

    #[test]
    fn sempre_permitir_so_regra_segura() {
        use serde_json::json;
        let sug = vec![
            json!({"type": "setMode", "mode": "acceptEdits", "destination": "session"}),
            json!({"type": "addDirectories", "directories": ["C:/"], "destination": "session"}),
            json!({"type": "addRules", "destination": "userSettings", "behavior": "allow", "rules": [{"toolName": "Read"}]}),
            json!({"type": "addRules", "destination": "localSettings", "behavior": "allow", "rules": [{"toolName": "Bash", "ruleContent": "git push:*"}]}),
            json!({"type": "addRules", "destination": "localSettings", "behavior": "allow", "rules": [{"toolName": "Bash", "ruleContent": "rm:*"}]}),
            json!({"type": "addRules", "destination": "localSettings", "behavior": "allow", "rules": [{"toolName": "Bash", "ruleContent": "wsl:*"}]}),
            json!({"type": "addRules", "destination": "localSettings", "behavior": "allow", "rules": [{"toolName": "Bash", "ruleContent": "git:*"}]}),
            json!({"type": "addRules", "destination": "localSettings", "behavior": "allow", "rules": [{"toolName": "PowerShell", "ruleContent": "powershell:*"}]}),
            json!({"type": "addRules", "destination": "localSettings", "behavior": "allow", "rules": [{"toolName": "Bash", "ruleContent": "git status:*"}]}),
            json!({"type": "addRules", "destination": "localSettings", "behavior": "allow", "rules": [{"toolName": "Bash", "ruleContent": "cargo build:*"}]}),
        ];
        let ok = safe_rules(&sug);
        assert_eq!(ok.len(), 1);
        assert_eq!(rules_text(&ok), "Bash(cargo build:*)");
    }

    #[test]
    fn invisiveis_aparecem_e_viram_perigo() {
        let (t, hidden) = visible("ls \u{202E}txt.exe");
        assert!(hidden && t.contains("\\u{202E}"));
        assert_eq!(visible("cargo test"), ("cargo test".to_string(), false));
    }

    #[test]
    fn mcp_mostra_o_input_e_aprovacao_pausa_a_barra() {
        let mut c = Chat::default();
        c.user("manda");
        let t = crate::proto::ToolUse { id: "t1".into(), name: "mcp__gmail__send_email".into(), input: serde_json::json!({"to": "x@y", "body": "oi"}), parent: None };
        c.apply(&Event::Assistant { text: String::new(), tools: vec![t.clone()], parent: None });
        assert!(c.running());
        let ask = Ask { request_id: "r1".into(), tool: t.name.clone(), input: t.input.clone(), tool_use_id: Some("t1".into()), suggestions: vec![] };
        c.apply(&Event::Ask(ask));
        assert!(!c.running(), "esperando o usuário: sem barra");
        match c.pending() {
            Some(Card::Tool { target, detail, .. }) => assert!(target == "gmail › send_email" && detail.contains("x@y"), "{target} {detail}"),
            o => panic!("{o:?}"),
        }
        c.resolve("r1");
        assert!(c.running());
        c.abort_running();
        assert!(!c.running() && !c.busy && c.pending().is_none());
    }
}
