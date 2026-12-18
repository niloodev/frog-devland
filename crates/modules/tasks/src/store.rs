//! Dados da Task Land: quadros → colunas → tarefas (ordem = ordem dos vetores), etiquetas e checklist.
//! Toda mudança passa por [`Op`] (a UI e o MCP usam as mesmas), validada aqui. Puro: sem I/O.
use frog_devland_i18n::{fmt, t};
use serde::{Deserialize, Serialize};

/// Limites (arquivo e MCP não passam disto).
pub mod limits {
    /// Quadros.
    pub const BOARDS: usize = 50;
    /// Colunas por quadro.
    pub const COLUMNS: usize = 50;
    /// Tarefas por quadro.
    pub const TASKS: usize = 2000;
    /// Etiquetas por quadro.
    pub const LABELS: usize = 50;
    /// Itens de checklist por tarefa.
    pub const CHECKS: usize = 200;
    /// Nome de quadro/coluna/etiqueta (caracteres).
    pub const NAME: usize = 100;
    /// Título de tarefa (caracteres).
    pub const TITLE: usize = 200;
    /// Texto de item de checklist (caracteres).
    pub const CHECK: usize = 300;
    /// Descrição (bytes).
    pub const BODY: usize = 64 * 1024;
    /// Tarefas no store inteiro.
    pub const TOTAL_TASKS: usize = 5000;
    /// Soma das descrições no store inteiro (bytes; abaixo do teto de leitura do `tasks.json`).
    pub const TOTAL_BODY: usize = 16 * 1024 * 1024;
    /// Maior id aceito ao ler (arquivo editado à mão).
    pub const MAX_ID: u64 = 1 << 53;
}

/// Tom (cores do Notion): colunas e etiquetas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    /// Cinza (padrão).
    #[default]
    Gray,
    /// Marrom.
    Brown,
    /// Laranja.
    Orange,
    /// Amarelo.
    Yellow,
    /// Verde.
    Green,
    /// Azul.
    Blue,
    /// Roxo.
    Purple,
    /// Rosa.
    Pink,
    /// Vermelho.
    Red,
}

impl Tone {
    /// Todos, na ordem do menu.
    pub const ALL: [Tone; 9] = [Tone::Gray, Tone::Brown, Tone::Orange, Tone::Yellow, Tone::Green, Tone::Blue, Tone::Purple, Tone::Pink, Tone::Red];

    /// Nome no idioma da interface.
    pub fn label(self) -> &'static str {
        match self {
            Tone::Gray => t!("Cinza", "Gray"),
            Tone::Brown => t!("Marrom", "Brown"),
            Tone::Orange => t!("Laranja", "Orange"),
            Tone::Yellow => t!("Amarelo", "Yellow"),
            Tone::Green => t!("Verde", "Green"),
            Tone::Blue => t!("Azul", "Blue"),
            Tone::Purple => t!("Roxo", "Purple"),
            Tone::Pink => t!("Rosa", "Pink"),
            Tone::Red => t!("Vermelho", "Red"),
        }
    }
}

/// Prioridade.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Priority {
    /// Baixa.
    Low,
    /// Média.
    Medium,
    /// Alta.
    High,
    /// Urgente.
    Urgent,
}

impl Priority {
    /// Todas, da menor para a maior.
    pub const ALL: [Priority; 4] = [Priority::Low, Priority::Medium, Priority::High, Priority::Urgent];

    /// Nome no idioma da interface.
    pub fn label(self) -> &'static str {
        match self {
            Priority::Low => t!("Baixa", "Low"),
            Priority::Medium => t!("Média", "Medium"),
            Priority::High => t!("Alta", "High"),
            Priority::Urgent => t!("Urgente", "Urgent"),
        }
    }

    /// Tom do chip.
    pub fn tone(self) -> Tone {
        match self {
            Priority::Low => Tone::Gray,
            Priority::Medium => Tone::Yellow,
            Priority::High => Tone::Orange,
            Priority::Urgent => Tone::Red,
        }
    }
}

/// Data (sem hora), gravada como `"AAAA-MM-DD"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    /// Ano.
    pub y: u16,
    /// Mês 1..=12.
    pub m: u8,
    /// Dia 1..=31.
    pub d: u8,
}

impl Date {
    /// Data válida (calendário gregoriano, anos 1970..=9999).
    pub fn new(y: u16, m: u8, d: u8) -> Option<Self> {
        ((1970..=9999).contains(&y) && (1..=12).contains(&m) && d >= 1 && d <= days_in_month(y, m)).then_some(Self { y, m, d })
    }

    /// `"AAAA-MM-DD"`.
    pub fn parse(s: &str) -> Option<Self> {
        let mut it = s.trim().splitn(3, '-');
        let (y, m, d) = (it.next()?.parse().ok()?, it.next()?.parse().ok()?, it.next()?.parse().ok()?);
        Self::new(y, m, d)
    }

    /// Dias desde 1970-01-01 (para somar dias e comparar).
    pub fn days(self) -> i64 {
        // Algoritmo de Howard Hinnant (days_from_civil).
        let (y, m, d) = (i64::from(self.y) - i64::from(self.m <= 2), i64::from(self.m), i64::from(self.d));
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    /// Data de `days` dias desde 1970-01-01.
    pub fn from_days(days: i64) -> Self {
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u8;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
        let y = (yoe + era * 400 + i64::from(m <= 2)).clamp(1970, 9999) as u16;
        Self { y, m, d }
    }

    /// Mais `n` dias.
    pub fn plus_days(self, n: i64) -> Self {
        Self::from_days(self.days() + n)
    }

    /// Dia da semana, 0 = domingo.
    pub fn weekday(self) -> u8 {
        ((self.days() + 4).rem_euclid(7)) as u8
    }

    /// "12 dez" (no ano corrente) ou "12 dez 2027" ("12 Dec" em inglês).
    pub fn short(self, today: Date) -> String {
        let m = match self.m {
            1 => t!("jan", "Jan"),
            2 => t!("fev", "Feb"),
            3 => t!("mar", "Mar"),
            4 => t!("abr", "Apr"),
            5 => t!("mai", "May"),
            6 => t!("jun", "Jun"),
            7 => t!("jul", "Jul"),
            8 => t!("ago", "Aug"),
            9 => t!("set", "Sep"),
            10 => t!("out", "Oct"),
            11 => t!("nov", "Nov"),
            _ => t!("dez", "Dec"),
        };
        // pt-BR: "15 dez" / "15 dez 2027"; inglês (EUA): "Dec 15" / "Dec 15, 2027".
        let en = frog_devland_i18n::lang() == frog_devland_i18n::Lang::En;
        match (self.y == today.y, en) {
            (true, false) => format!("{} {m}", self.d),
            (false, false) => format!("{} {m} {}", self.d, self.y),
            (true, true) => format!("{m} {}", self.d),
            (false, true) => format!("{m} {}, {}", self.d, self.y),
        }
    }
}

/// Dias no mês.
pub fn days_in_month(y: u16, m: u8) -> u8 {
    match m {
        2 if (y.is_multiple_of(4) && !y.is_multiple_of(100)) || y.is_multiple_of(400) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

impl std::fmt::Display for Date {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.y, self.m, self.d)
    }
}

impl Serialize for Date {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Date {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Date::parse(&s).ok_or_else(|| serde::de::Error::custom("data inválida (AAAA-MM-DD)"))
    }
}

/// Etiqueta de um quadro.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Label {
    /// Id.
    pub id: u64,
    /// Nome.
    pub name: String,
    /// Cor.
    #[serde(default)]
    pub tone: Tone,
}

/// Item de checklist.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Check {
    /// Id.
    pub id: u64,
    /// Texto.
    pub text: String,
    /// Feito.
    #[serde(default)]
    pub done: bool,
}

/// Tarefa.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Task {
    /// Id.
    pub id: u64,
    /// Título.
    pub title: String,
    /// Descrição em Markdown (imagens: `![](img/<nome>.png)`).
    #[serde(default)]
    pub body: String,
    /// Etiquetas (ids do quadro).
    #[serde(default)]
    pub labels: Vec<u64>,
    /// Prioridade.
    #[serde(default)]
    pub priority: Option<Priority>,
    /// Entrega.
    #[serde(default)]
    pub due: Option<Date>,
    /// Checklist.
    #[serde(default)]
    pub checklist: Vec<Check>,
    /// Criada (segundos Unix).
    #[serde(default)]
    pub created: u64,
    /// Alterada (segundos Unix).
    #[serde(default)]
    pub updated: u64,
}

impl Task {
    /// Itens feitos / total.
    pub fn progress(&self) -> (usize, usize) {
        (self.checklist.iter().filter(|c| c.done).count(), self.checklist.len())
    }

    /// Atrasada em relação a `today` (entrega antes de hoje).
    pub fn late(&self, today: Date) -> bool {
        self.due.is_some_and(|d| d < today)
    }
}

/// Coluna.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Column {
    /// Id.
    pub id: u64,
    /// Nome.
    pub name: String,
    /// Cor.
    #[serde(default)]
    pub tone: Tone,
    /// Coluna de concluídas (`None` = pelo nome, ver [`Column::is_done`]).
    #[serde(default)]
    pub done: Option<bool>,
    /// Tarefas, em ordem.
    #[serde(default)]
    pub tasks: Vec<Task>,
}

impl Column {
    /// Guarda tarefas concluídas (nunca atrasadas): escolha do usuário ou, sem ela, o nome "Feito".
    pub fn is_done(&self) -> bool {
        self.done.unwrap_or_else(|| self.name.eq_ignore_ascii_case("feito") || self.name.eq_ignore_ascii_case("done"))
    }
}

/// Quadro.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Board {
    /// Id.
    pub id: u64,
    /// Nome.
    pub name: String,
    /// Emoji do título (vazio = ícone padrão).
    #[serde(default)]
    pub emoji: String,
    /// Colunas, em ordem.
    #[serde(default)]
    pub columns: Vec<Column>,
    /// Etiquetas disponíveis.
    #[serde(default)]
    pub labels: Vec<Label>,
}

impl Board {
    /// Total de tarefas.
    pub fn task_count(&self) -> usize {
        self.columns.iter().map(|c| c.tasks.len()).sum()
    }

    /// Etiqueta por id.
    pub fn label(&self, id: u64) -> Option<&Label> {
        self.labels.iter().find(|l| l.id == id)
    }
}

/// Tudo (o arquivo `tasks.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Store {
    /// Versão do formato.
    #[serde(default = "one")]
    pub version: u32,
    /// Próximo id livre.
    #[serde(default)]
    pub next_id: u64,
    /// Quadro aberto.
    #[serde(default)]
    pub active: u64,
    /// Quadros.
    #[serde(default)]
    pub boards: Vec<Board>,
}

fn one() -> u32 {
    1
}

/// Uma mudança. Campos `Option` em `Update*` = não mexer.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Op {
    /// Novo quadro (com as colunas A fazer / Fazendo / Feito).
    CreateBoard { name: String, #[serde(default)] emoji: Option<String> },
    /// Renomear/trocar emoji.
    UpdateBoard { board: u64, #[serde(default)] name: Option<String>, #[serde(default)] emoji: Option<String> },
    /// Excluir quadro (e tudo dentro).
    DeleteBoard { board: u64 },
    /// Abrir quadro.
    SetActive { board: u64 },
    /// Nova coluna (`index` = posição; fim por padrão).
    CreateColumn { board: u64, name: String, #[serde(default)] tone: Option<Tone>, #[serde(default)] index: Option<usize> },
    /// Renomear/cor/coluna de concluídas.
    UpdateColumn { column: u64, #[serde(default)] name: Option<String>, #[serde(default)] tone: Option<Tone>, #[serde(default)] done: Option<bool> },
    /// Mover coluna para `index` (no mesmo quadro).
    MoveColumn { column: u64, index: usize },
    /// Excluir coluna e suas tarefas.
    DeleteColumn { column: u64 },
    /// Nova tarefa (`index` = posição na coluna; fim por padrão).
    CreateTask {
        column: u64,
        title: String,
        #[serde(default)]
        body: Option<String>,
        #[serde(default)]
        index: Option<usize>,
        #[serde(default)]
        labels: Option<Vec<u64>>,
        #[serde(default)]
        priority: Option<Priority>,
        #[serde(default)]
        due: Option<Date>,
    },
    /// Editar tarefa. `priority`/`due`: `Some(None)` limpa (no JSON, `null` explícito).
    UpdateTask {
        task: u64,
        #[serde(default)]
        title: Option<String>,
        #[serde(default)]
        body: Option<String>,
        #[serde(default)]
        labels: Option<Vec<u64>>,
        #[serde(default, deserialize_with = "some")]
        priority: Option<Option<Priority>>,
        #[serde(default, deserialize_with = "some")]
        due: Option<Option<Date>>,
    },
    /// Mover tarefa para `column` (pode ser outra) na posição `index`.
    MoveTask { task: u64, column: u64, index: usize },
    /// Excluir tarefa.
    DeleteTask { task: u64 },
    /// Nova etiqueta.
    CreateLabel { board: u64, name: String, #[serde(default)] tone: Option<Tone> },
    /// Renomear/cor.
    UpdateLabel { label: u64, #[serde(default)] name: Option<String>, #[serde(default)] tone: Option<Tone> },
    /// Excluir etiqueta (sai das tarefas).
    DeleteLabel { label: u64 },
    /// Liga/desliga uma etiqueta numa tarefa.
    ToggleLabel { task: u64, label: u64 },
    /// Novo item de checklist.
    AddCheck { task: u64, text: String },
    /// Editar item.
    UpdateCheck { task: u64, check: u64, #[serde(default)] text: Option<String>, #[serde(default)] done: Option<bool> },
    /// Excluir item.
    DeleteCheck { task: u64, check: u64 },
}

/// `null` explícito vira `Some(None)` (limpar), ausente vira `None` (não mexer).
fn some<'de, T: Deserialize<'de>, D: serde::Deserializer<'de>>(d: D) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

fn name(s: &str, max: usize, what: &str) -> Result<String, String> {
    let t: String = s.trim().chars().filter(|c| !c.is_control()).collect();
    if t.is_empty() {
        return Err(fmt(t!("{} vazio", "{} is empty"), &[&what]));
    }
    if t.chars().count() > max {
        return Err(fmt(t!("{} com mais de {} caracteres", "{} is longer than {} characters"), &[&what, &max]));
    }
    Ok(t)
}

fn body(s: &str) -> Result<String, String> {
    if s.len() > limits::BODY {
        return Err(fmt(t!("descrição maior que {} KiB", "description larger than {} KiB"), &[&(limits::BODY / 1024)]));
    }
    Ok(s.chars().filter(|c| !c.is_control() || *c == '\n' || *c == '\t').collect())
}

fn emoji(s: &str) -> String {
    s.trim().chars().filter(|c| !c.is_control()).take(4).collect()
}

/// Onde está uma tarefa: (quadro, coluna, posição).
pub type TaskPos = (usize, usize, usize);

impl Default for Store {
    fn default() -> Self {
        Self::new()
    }
}

impl Store {
    /// Store novo com "Meu quadro" (A fazer / Fazendo / Feito), no idioma de agora.
    pub fn new() -> Self {
        let mut s = Self { version: 1, next_id: 1, active: 0, boards: Vec::new() };
        let _ = s.apply(Op::CreateBoard { name: t!("Meu quadro", "My board").into(), emoji: Some("📋".into()) }, 0);
        s
    }

    fn id(&mut self) -> u64 {
        self.next_id = self.next_id.max(1);
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// Índice do quadro.
    pub fn board_index(&self, id: u64) -> Option<usize> {
        self.boards.iter().position(|b| b.id == id)
    }

    /// Quadro aberto (o 1º se o ativo sumiu).
    pub fn active_board(&self) -> Option<&Board> {
        self.boards.iter().find(|b| b.id == self.active).or(self.boards.first())
    }

    /// (quadro, coluna) da coluna.
    pub fn column_pos(&self, id: u64) -> Option<(usize, usize)> {
        self.boards.iter().enumerate().find_map(|(b, x)| x.columns.iter().position(|c| c.id == id).map(|c| (b, c)))
    }

    /// Posição da tarefa.
    pub fn task_pos(&self, id: u64) -> Option<TaskPos> {
        for (b, x) in self.boards.iter().enumerate() {
            for (c, col) in x.columns.iter().enumerate() {
                if let Some(t) = col.tasks.iter().position(|t| t.id == id) {
                    return Some((b, c, t));
                }
            }
        }
        None
    }

    /// Tarefa por id.
    pub fn task(&self, id: u64) -> Option<&Task> {
        self.task_pos(id).map(|(b, c, t)| &self.boards[b].columns[c].tasks[t])
    }

    fn task_mut(&mut self, id: u64) -> Result<&mut Task, String> {
        let (b, c, t) = self.task_pos(id).ok_or(t!("tarefa não encontrada", "task not found"))?;
        Ok(&mut self.boards[b].columns[c].tasks[t])
    }

    fn label_pos(&self, id: u64) -> Option<(usize, usize)> {
        self.boards.iter().enumerate().find_map(|(b, x)| x.labels.iter().position(|l| l.id == id).map(|i| (b, i)))
    }

    /// Ids maiores que `next_id` (arquivo editado à mão) não podem repetir: acerta `next_id`. Ids acima de
    /// `limits::MAX_ID` = arquivo recusado.
    pub fn fix_ids(&mut self) -> Result<(), String> {
        let mut max = 0;
        for b in &self.boards {
            max = max.max(b.id);
            max = b.labels.iter().map(|l| l.id).fold(max, u64::max);
            for c in &b.columns {
                max = max.max(c.id);
                for t in &c.tasks {
                    max = max.max(t.id);
                    max = t.checklist.iter().map(|x| x.id).fold(max, u64::max);
                }
            }
        }
        if max >= limits::MAX_ID || self.next_id >= limits::MAX_ID {
            return Err(t!("ids grandes demais", "ids too large").into());
        }
        self.next_id = self.next_id.max(max + 1);
        if self.boards.is_empty() {
            *self = Self::new();
        } else if self.board_index(self.active).is_none() {
            self.active = self.boards[0].id;
        }
        Ok(())
    }

    fn totals(&self) -> (usize, usize) {
        self.boards.iter().flat_map(|b| b.columns.iter()).flat_map(|c| c.tasks.iter()).fold((0, 0), |(n, s), t| (n + 1, s + t.body.len()))
    }

    /// Aplica `op` (`now` = segundos Unix). Devolve o id criado/afetado.
    pub fn apply(&mut self, op: Op, now: u64) -> Result<u64, String> {
        match op {
            Op::CreateBoard { name: n, emoji: e } => {
                if self.boards.len() >= limits::BOARDS {
                    return Err(fmt(t!("no máximo {} quadros", "at most {} boards"), &[&limits::BOARDS]));
                }
                let n = name(&n, limits::NAME, t!("nome", "name"))?;
                let id = self.id();
                let mut b = Board { id, name: n, emoji: e.as_deref().map(emoji).unwrap_or_default(), columns: Vec::new(), labels: Vec::new() };
                // Nomes no idioma de agora; a de concluídas já nasce marcada (em inglês o nome não é "Feito").
                for (n, tone, done) in [(t!("A fazer", "To do"), Tone::Gray, None), (t!("Fazendo", "Doing"), Tone::Blue, None), (t!("Feito", "Done"), Tone::Green, Some(true))] {
                    let cid = self.id();
                    b.columns.push(Column { id: cid, name: n.into(), tone, done, tasks: Vec::new() });
                }
                self.boards.push(b);
                self.active = id;
                Ok(id)
            }
            Op::UpdateBoard { board, name: n, emoji: e } => {
                let i = self.board_index(board).ok_or(t!("quadro não encontrado", "board not found"))?;
                if let Some(n) = n {
                    self.boards[i].name = name(&n, limits::NAME, t!("nome", "name"))?;
                }
                if let Some(e) = e {
                    self.boards[i].emoji = emoji(&e);
                }
                Ok(board)
            }
            Op::DeleteBoard { board } => {
                let i = self.board_index(board).ok_or(t!("quadro não encontrado", "board not found"))?;
                if self.boards.len() == 1 {
                    return Err(t!("o último quadro não pode ser excluído", "the last board can't be deleted").into());
                }
                self.boards.remove(i);
                if self.active == board {
                    self.active = self.boards[i.min(self.boards.len() - 1)].id;
                }
                Ok(board)
            }
            Op::SetActive { board } => {
                self.board_index(board).ok_or(t!("quadro não encontrado", "board not found"))?;
                self.active = board;
                Ok(board)
            }
            Op::CreateColumn { board, name: n, tone, index } => {
                let i = self.board_index(board).ok_or(t!("quadro não encontrado", "board not found"))?;
                if self.boards[i].columns.len() >= limits::COLUMNS {
                    return Err(fmt(t!("no máximo {} colunas", "at most {} columns"), &[&limits::COLUMNS]));
                }
                let n = name(&n, limits::NAME, t!("nome", "name"))?;
                let id = self.id();
                let cols = &mut self.boards[i].columns;
                let at = index.unwrap_or(cols.len()).min(cols.len());
                cols.insert(at, Column { id, name: n, tone: tone.unwrap_or_default(), done: None, tasks: Vec::new() });
                Ok(id)
            }
            Op::UpdateColumn { column, name: n, tone, done } => {
                let (b, c) = self.column_pos(column).ok_or(t!("coluna não encontrada", "column not found"))?;
                let col = &mut self.boards[b].columns[c];
                if let Some(n) = n {
                    let n = name(&n, limits::NAME, t!("nome", "name"))?;
                    // "Feito" renomeada continua sendo a de concluídas.
                    if col.is_done() {
                        col.done = Some(true);
                    }
                    col.name = n;
                }
                if let Some(t) = tone {
                    col.tone = t;
                }
                if done.is_some() {
                    col.done = done;
                }
                Ok(column)
            }
            Op::MoveColumn { column, index } => {
                let (b, c) = self.column_pos(column).ok_or(t!("coluna não encontrada", "column not found"))?;
                let cols = &mut self.boards[b].columns;
                let col = cols.remove(c);
                let at = index.min(cols.len());
                cols.insert(at, col);
                Ok(column)
            }
            Op::DeleteColumn { column } => {
                let (b, c) = self.column_pos(column).ok_or(t!("coluna não encontrada", "column not found"))?;
                self.boards[b].columns.remove(c);
                Ok(column)
            }
            Op::CreateTask { column, title, body: bd, index, labels, priority, due } => {
                let (b, c) = self.column_pos(column).ok_or(t!("coluna não encontrada", "column not found"))?;
                if self.boards[b].task_count() >= limits::TASKS {
                    return Err(fmt(t!("no máximo {} tarefas por quadro", "at most {} tasks per board"), &[&limits::TASKS]));
                }
                let title = name(&title, limits::TITLE, t!("título", "title"))?;
                let bd = bd.as_deref().map(body).transpose()?.unwrap_or_default();
                let (n, sum) = self.totals();
                if n >= limits::TOTAL_TASKS || sum + bd.len() > limits::TOTAL_BODY {
                    return Err(t!("limite total de tarefas/descrições atingido", "total task/description limit reached").into());
                }
                let labels: Vec<u64> = labels.unwrap_or_default().into_iter().filter(|l| self.boards[b].label(*l).is_some()).collect();
                let id = self.id();
                let tasks = &mut self.boards[b].columns[c].tasks;
                let at = index.unwrap_or(tasks.len()).min(tasks.len());
                tasks.insert(at, Task { id, title, body: bd, labels, priority, due, checklist: Vec::new(), created: now, updated: now });
                Ok(id)
            }
            Op::UpdateTask { task, title, body: bd, labels, priority, due } => {
                let (b, _, _) = self.task_pos(task).ok_or(t!("tarefa não encontrada", "task not found"))?;
                let labels = labels.map(|v| v.into_iter().filter(|l| self.boards[b].label(*l).is_some()).collect::<Vec<_>>());
                let title = title.map(|t| name(&t, limits::TITLE, t!("título", "title"))).transpose()?;
                let bd = bd.as_deref().map(body).transpose()?;
                if let Some(b) = &bd {
                    let old = self.task(task).map_or(0, |t| t.body.len());
                    if self.totals().1 - old + b.len() > limits::TOTAL_BODY {
                        return Err(t!("limite total de descrições atingido", "total description limit reached").into());
                    }
                }
                let t = self.task_mut(task)?;
                if let Some(x) = title {
                    t.title = x;
                }
                if let Some(x) = bd {
                    t.body = x;
                }
                if let Some(x) = labels {
                    t.labels = x;
                }
                if let Some(x) = priority {
                    t.priority = x;
                }
                if let Some(x) = due {
                    t.due = x;
                }
                t.updated = now;
                Ok(task)
            }
            Op::MoveTask { task, column, index } => {
                let (b, c, i) = self.task_pos(task).ok_or(t!("tarefa não encontrada", "task not found"))?;
                let (b2, c2) = self.column_pos(column).ok_or(t!("coluna não encontrada", "column not found"))?;
                if b != b2 {
                    return Err(t!("a coluna é de outro quadro", "the column belongs to another board").into());
                }
                let mut t = self.boards[b].columns[c].tasks.remove(i);
                t.updated = now;
                let tasks = &mut self.boards[b].columns[c2].tasks;
                let at = index.min(tasks.len());
                tasks.insert(at, t);
                Ok(task)
            }
            Op::DeleteTask { task } => {
                let (b, c, i) = self.task_pos(task).ok_or(t!("tarefa não encontrada", "task not found"))?;
                self.boards[b].columns[c].tasks.remove(i);
                Ok(task)
            }
            Op::CreateLabel { board, name: n, tone } => {
                let i = self.board_index(board).ok_or(t!("quadro não encontrado", "board not found"))?;
                if self.boards[i].labels.len() >= limits::LABELS {
                    return Err(fmt(t!("no máximo {} etiquetas", "at most {} labels"), &[&limits::LABELS]));
                }
                let n = name(&n, limits::NAME, t!("nome", "name"))?;
                if let Some(l) = self.boards[i].labels.iter().find(|l| l.name.eq_ignore_ascii_case(&n)) {
                    return Ok(l.id);
                }
                let id = self.id();
                self.boards[i].labels.push(Label { id, name: n, tone: tone.unwrap_or_default() });
                Ok(id)
            }
            Op::UpdateLabel { label, name: n, tone } => {
                let (b, i) = self.label_pos(label).ok_or(t!("etiqueta não encontrada", "label not found"))?;
                if let Some(n) = n {
                    self.boards[b].labels[i].name = name(&n, limits::NAME, t!("nome", "name"))?;
                }
                if let Some(t) = tone {
                    self.boards[b].labels[i].tone = t;
                }
                Ok(label)
            }
            Op::DeleteLabel { label } => {
                let (b, i) = self.label_pos(label).ok_or(t!("etiqueta não encontrada", "label not found"))?;
                self.boards[b].labels.remove(i);
                for c in &mut self.boards[b].columns {
                    for t in &mut c.tasks {
                        t.labels.retain(|l| *l != label);
                    }
                }
                Ok(label)
            }
            Op::ToggleLabel { task, label } => {
                let (b, _, _) = self.task_pos(task).ok_or(t!("tarefa não encontrada", "task not found"))?;
                if self.boards[b].label(label).is_none() {
                    return Err(t!("etiqueta não encontrada neste quadro", "label not found on this board").into());
                }
                let t = self.task_mut(task)?;
                match t.labels.iter().position(|l| *l == label) {
                    Some(i) => {
                        t.labels.remove(i);
                    }
                    None => t.labels.push(label),
                }
                t.updated = now;
                Ok(task)
            }
            Op::AddCheck { task, text } => {
                let text = name(&text, limits::CHECK, "item")?;
                let id = self.id();
                let t = self.task_mut(task)?;
                if t.checklist.len() >= limits::CHECKS {
                    return Err(fmt(t!("no máximo {} itens", "at most {} items"), &[&limits::CHECKS]));
                }
                t.checklist.push(Check { id, text, done: false });
                t.updated = now;
                Ok(id)
            }
            Op::UpdateCheck { task, check, text, done } => {
                let text = text.map(|x| name(&x, limits::CHECK, "item")).transpose()?;
                let t = self.task_mut(task)?;
                let c = t.checklist.iter_mut().find(|c| c.id == check).ok_or(t!("item não encontrado", "item not found"))?;
                if let Some(x) = text {
                    c.text = x;
                }
                if let Some(d) = done {
                    c.done = d;
                }
                t.updated = now;
                Ok(check)
            }
            Op::DeleteCheck { task, check } => {
                let t = self.task_mut(task)?;
                let i = t.checklist.iter().position(|c| c.id == check).ok_or(t!("item não encontrado", "item not found"))?;
                t.checklist.remove(i);
                t.updated = now;
                Ok(check)
            }
        }
    }
}

/// Nomes de imagens (`img/<nome>.png`) citadas num Markdown, só os válidos (`[0-9a-f]{1,32}.png`).
pub fn image_refs(md: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = md;
    while let Some(i) = rest.find("](img/") {
        rest = &rest[i + 6..];
        let end = rest.find(')').unwrap_or(rest.len());
        let name = &rest[..end];
        if valid_image_name(name) && !out.iter().any(|x: &String| x == name) {
            out.push(name.to_owned());
        }
        rest = &rest[end..];
    }
    out
}

/// Maior prefixo aceito como cliente/projeto em [`split_title`] (caracteres).
const CLIENT_MAX: usize = 24;

/// "Cliente - Tarefa" → (`Some("Cliente")`, "Tarefa"): corta no 1º " - " se há texto dos dois lados e o
/// prefixo é curto; senão o título inteiro. Só exibição (o título salvo não muda). Puro.
pub fn split_title(t: &str) -> (Option<&str>, &str) {
    match t.split_once(" - ").map(|(a, b)| (a.trim(), b.trim())) {
        Some((a, b)) if !a.is_empty() && !b.is_empty() && a.chars().count() <= CLIENT_MAX => (Some(a), b),
        _ => (None, t),
    }
}

/// Nome de arquivo de imagem aceito (`[0-9a-f]{1,32}.png`): sem barras nem `..`.
pub fn valid_image_name(n: &str) -> bool {
    n.strip_suffix(".png").is_some_and(|h| (1..=32).contains(&h.len()) && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_store_has_default_board() {
        let s = Store::new();
        let b = s.active_board().unwrap();
        assert_eq!(b.columns.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["A fazer", "Fazendo", "Feito"]);
    }

    #[test]
    fn task_lifecycle() {
        let mut s = Store::new();
        let b = s.active;
        let cols: Vec<u64> = s.active_board().unwrap().columns.iter().map(|c| c.id).collect();
        let t1 = s.apply(Op::CreateTask { column: cols[0], title: " Escrever ".into(), body: None, index: None, labels: None, priority: Some(Priority::High), due: None }, 10).unwrap();
        let t2 = s.apply(Op::CreateTask { column: cols[0], title: "Revisar".into(), body: None, index: Some(0), labels: None, priority: None, due: None }, 10).unwrap();
        assert_eq!(s.task_pos(t2), Some((0, 0, 0)), "index 0 vai para o topo");
        assert_eq!(s.task(t1).unwrap().title, "Escrever");
        s.apply(Op::MoveTask { task: t1, column: cols[2], index: 0 }, 11).unwrap();
        assert_eq!(s.task_pos(t1), Some((0, 2, 0)));
        let l = s.apply(Op::CreateLabel { board: b, name: "Bug".into(), tone: Some(Tone::Red) }, 0).unwrap();
        s.apply(Op::ToggleLabel { task: t1, label: l }, 12).unwrap();
        assert_eq!(s.task(t1).unwrap().labels, vec![l]);
        s.apply(Op::DeleteLabel { label: l }, 0).unwrap();
        assert!(s.task(t1).unwrap().labels.is_empty());
        let c = s.apply(Op::AddCheck { task: t1, text: "a".into() }, 0).unwrap();
        s.apply(Op::UpdateCheck { task: t1, check: c, text: None, done: Some(true) }, 0).unwrap();
        assert_eq!(s.task(t1).unwrap().progress(), (1, 1));
        assert!(s.apply(Op::CreateTask { column: cols[0], title: "   ".into(), body: None, index: None, labels: None, priority: None, due: None }, 0).is_err());
        s.apply(Op::DeleteTask { task: t2 }, 0).unwrap();
        assert!(s.task(t2).is_none());
    }

    #[test]
    fn columns_move_and_boards_delete() {
        let mut s = Store::new();
        let cols: Vec<u64> = s.active_board().unwrap().columns.iter().map(|c| c.id).collect();
        s.apply(Op::MoveColumn { column: cols[2], index: 0 }, 0).unwrap();
        assert_eq!(s.active_board().unwrap().columns[0].id, cols[2]);
        let first = s.active;
        assert!(s.apply(Op::DeleteBoard { board: first }, 0).is_err(), "último quadro fica");
        let b2 = s.apply(Op::CreateBoard { name: "Outro".into(), emoji: None }, 0).unwrap();
        assert_eq!(s.active, b2);
        s.apply(Op::DeleteBoard { board: b2 }, 0).unwrap();
        assert_eq!(s.active, first);
    }

    #[test]
    fn json_ops_and_dates() {
        let op: Op = serde_json::from_str(r#"{"op":"update_task","task":3,"due":null,"priority":"urgent"}"#).unwrap();
        assert_eq!(op, Op::UpdateTask { task: 3, title: None, body: None, labels: None, priority: Some(Some(Priority::Urgent)), due: Some(None) });
        let d = Date::parse("2026-12-10").unwrap();
        assert_eq!(Date::from_days(d.days()), d);
        assert_eq!(d.plus_days(22), Date::new(2027, 1, 1).unwrap());
        assert_eq!(d.weekday(), 4, "quinta-feira");
        assert!(Date::parse("2026-02-30").is_none());
        let s = Store::new();
        let back: Store = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
    }

    #[test]
    fn done_column() {
        let mut s = Store::new();
        let cols: Vec<u64> = s.active_board().unwrap().columns.iter().map(|c| c.id).collect();
        let done = |s: &Store| s.active_board().unwrap().columns.iter().map(Column::is_done).collect::<Vec<_>>();
        assert_eq!(done(&s), [false, false, true], "\"Feito\" já vem marcada");
        let up = |column, name: Option<&str>, done| Op::UpdateColumn { column, name: name.map(Into::into), tone: None, done };
        s.apply(up(cols[2], Some("Entregue"), None), 0).unwrap();
        s.apply(up(cols[0], None, Some(true)), 0).unwrap();
        assert_eq!(done(&s), [true, false, true], "renomear não desmarca");
        s.apply(up(cols[2], None, Some(false)), 0).unwrap();
        assert_eq!(done(&s), [true, false, false]);
        // Arquivo de antes do campo.
        let c: Column = serde_json::from_str(r#"{"id":1,"name":"FEITO","tone":"green","tasks":[]}"#).unwrap();
        assert!(c.done.is_none() && c.is_done());
    }

    #[test]
    fn client_prefix() {
        assert_eq!(split_title("Acme - Melhoria de Layout"), (Some("Acme"), "Melhoria de Layout"));
        assert_eq!(split_title("Acme - App - iOS"), (Some("Acme"), "App - iOS"), "só o 1º traço");
        for t in ["Sem cliente", " - só depois", "só antes - ", "pós-venda", "Um prefixo comprido demais para ser cliente - x"] {
            assert_eq!(split_title(t), (None, t));
        }
    }

    #[test]
    fn image_names() {
        assert_eq!(image_refs("a ![](img/ab12.png) b ![x](img/../x.png) ![](img/ab12.png)"), vec!["ab12.png".to_owned()]);
        assert!(!valid_image_name("../a.png") && !valid_image_name("AB.png"));
    }
}
