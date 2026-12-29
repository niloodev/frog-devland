//! Leituras fora da UI: status da status line, plano da conta, sessões vivas, resumo de uso e avisos.
use crate::index::{self, Index, Session};
use claude_status::{Status, Window};
use frog_devland_i18n::{fmt, t};
use frog_devland_win::system::LocalTime;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Caminhos (pastas pela API, nunca por variável de ambiente).
pub mod paths {
    use std::path::PathBuf;

    /// `~/.claude`.
    pub fn claude_home() -> Option<PathBuf> {
        frog_devland_win::system::user_profile().map(|p| p.join(".claude"))
    }

    /// `%APPDATA%\<app>\claude`: o `status.json` (da status line) e o que a ilha guarda.
    pub fn data() -> Option<PathBuf> {
        frog_devland_win::app::roaming_dir().map(|d| d.join("claude"))
    }

    /// `%LOCALAPPDATA%\<app>\claude-land\index.json` (cache: dá para apagar).
    pub fn index() -> Option<PathBuf> {
        local().map(|d| d.join("index.json"))
    }

    /// `%LOCALAPPDATA%\<app>\claude-land`: índice, backups do `settings.json` e a status line
    /// anterior. Local: não sincroniza com o perfil móvel (o `settings.json` pode ter chaves em `env`); fora
    /// do `claude`, que é a pasta de trabalho do Claude Code da aba Limpeza.
    pub fn local() -> Option<PathBuf> {
        frog_devland_win::app::local_dir().map(|d| d.join("claude-land"))
    }
}

/// Claude Code do WSL: só com a distro rodando. A distro é consultada (`wsl --list --running`, que não liga
/// nada) logo antes de cada acesso, sem cache: com ela parada, nada toca o `\\wsl.localhost` (religaria).
pub mod wsl {
    use std::path::PathBuf;
    use std::sync::Mutex;

    /// Nome de distro aceito (vira caminho UNC e argumento).
    pub fn distro_ok(d: &str) -> bool {
        !d.is_empty() && d.len() <= 64 && !d.starts_with(['-', '.']) && d.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    }

    /// Rodando com certeza (sem resposta do `wsl` = parada).
    fn running(distro: &str) -> bool {
        distro_ok(distro) && nilo::distro_running_checked(distro) == Some(true)
    }

    /// `~` do usuário padrão da distro, pelo `\\wsl.localhost`. `None` com a distro parada.
    /// O `$HOME` fica em cache por distro (não muda); o "rodando" nunca. Bloqueia: fora da UI.
    pub fn user_home(distro: &str) -> Option<PathBuf> {
        static HOMES: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
        if !running(distro) {
            return None;
        }
        let cached = HOMES.lock().unwrap_or_else(std::sync::PoisonError::into_inner).iter().find(|(d, _)| d == distro).map(|(_, h)| h.clone());
        let h = match cached {
            Some(h) => h,
            None => {
                let h = nilo::wsl_home(distro)?;
                HOMES.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push((distro.to_owned(), h.clone()));
                h
            }
        };
        Some(PathBuf::from(format!(r"\\wsl.localhost\{distro}{}", h.replace('/', "\\"))))
    }

    /// `~/.claude` da distro ([`user_home`]); `None` também sem Claude Code lá.
    pub fn home(distro: &str) -> Option<PathBuf> {
        user_home(distro).map(|h| h.join(".claude")).filter(|p| p.is_dir())
    }

    /// Transcript do WSL (caminho Linux vindo da status line) pelo `\\wsl.localhost`. Só um `.jsonl` dentro
    /// de `/.claude/projects/`, sem `..`, e só com a distro rodando. Bloqueia: fora da UI.
    pub fn unc(distro: &str, linux: &str) -> Option<PathBuf> {
        let ok = linux.starts_with('/')
            && linux.len() <= 512
            && linux.contains("/.claude/projects/")
            && linux.ends_with(".jsonl")
            && !linux.split('/').any(|p| p == "..")
            && !linux.chars().any(|c| c.is_control() || c == '\\' || c == ':');
        (ok && running(distro)).then(|| PathBuf::from(format!(r"\\wsl.localhost\{distro}{}", linux.replace('/', "\\"))))
    }

    pub use frog_devland_win::launch::mnt_path;
}

/// Segundos Unix agora.
pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// `status.json` gravado pela status line (`None` = ainda não há).
pub fn read_status(data: &Path) -> Option<Status> {
    let p = data.join(claude_status::FILE);
    let ok = std::fs::metadata(&p).is_ok_and(|m| m.len() <= claude_status::MAX_BYTES as u64);
    ok.then(|| std::fs::read_to_string(&p).ok()).flatten().and_then(|j| claude_status::parse(&j))
}

#[derive(Deserialize)]
struct Cred {
    #[serde(rename = "claudeAiOauth")]
    oauth: Option<CredOauth>,
}

/// Só estes dois campos são lidos: o resto (tokens) é pulado pelo parser sem ser guardado.
#[derive(Deserialize)]
struct CredOauth {
    #[serde(rename = "subscriptionType")]
    subscription: Option<String>,
    #[serde(rename = "rateLimitTier")]
    tier: Option<String>,
}

/// `max` + `default_claude_max_5x` → `Max 5x`; `pro` → `Pro`.
pub fn plan_label(subscription: &str, tier: &str) -> String {
    let cap = |s: &str| s.chars().take(1).flat_map(char::to_uppercase).chain(s.chars().skip(1)).collect::<String>();
    let mult = tier.rsplit('_').next().filter(|m| m.len() <= 4 && m.ends_with('x') && m[..m.len() - 1].bytes().all(|b| b.is_ascii_digit()) && m.len() > 1);
    let base = cap(subscription.trim());
    let label = match mult {
        Some(m) if !base.is_empty() => format!("{base} {m}"),
        _ => base,
    };
    label.chars().filter(|c| c.is_alphanumeric() || *c == ' ').take(24).collect()
}

/// Plano da conta (`~/.claude/.credentials.json`; só o tipo de assinatura e o tier).
pub fn read_plan() -> Option<String> {
    let p = paths::claude_home()?.join(".credentials.json");
    if std::fs::metadata(&p).ok()?.len() > 64 * 1024 {
        return None;
    }
    let c: Cred = serde_json::from_slice(&std::fs::read(&p).ok()?).ok()?;
    let o = c.oauth?;
    let l = plan_label(o.subscription.as_deref().unwrap_or_default(), o.tier.as_deref().unwrap_or_default());
    (!l.is_empty()).then_some(l)
}

/// Sessão aberta agora (`~/.claude/sessions/<pid>.json`).
#[derive(Debug, Clone, PartialEq)]
pub struct Live {
    pub id: String,
    /// `busy` = trabalhando.
    pub busy: bool,
}

#[derive(Deserialize)]
struct LiveFile {
    pid: u32,
    #[serde(rename = "sessionId", default)]
    session_id: String,
    #[serde(default)]
    status: String,
}

/// Sessões abertas: arquivos `<pid>.json` cujo processo ainda é um `claude*.exe` (o arquivo de uma sessão
/// que caiu fica para trás). Os `.key` da pasta não são lidos.
pub fn read_live() -> Vec<Live> {
    let Some(dir) = paths::claude_home().map(|h| h.join("sessions")) else { return Vec::new() };
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        let name_ok = p.extension().is_some_and(|x| x == "json") && p.file_stem().is_some_and(|s| s.to_string_lossy().bytes().all(|b| b.is_ascii_digit()));
        if !name_ok || !e.file_type().is_ok_and(|t| t.is_file()) || e.metadata().map_or(true, |m| m.len() > 64 * 1024) {
            continue;
        }
        let Some(f) = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice::<LiveFile>(&b).ok()) else { continue };
        let alive = frog_devland_win::procs::exe_of(f.pid).and_then(|x| x.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase())).is_some_and(|n| n.starts_with("claude"));
        if alive && !f.session_id.is_empty() {
            out.push(Live { id: f.session_id, busy: f.status == "busy" });
        }
    }
    out
}

/// Linha de sessão pronta para a tela.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionRow {
    pub id: String,
    /// O que a tela mostra (ver [`title_of`]).
    pub title: String,
    /// Título gerado pelo agente: o que volta ao apagar o nome.
    pub original: String,
    /// Nome guardado no Claude Code (`custom-title`).
    pub custom: String,
    pub project: String,
    pub cwd: PathBuf,
    pub model: String,
    pub last: i64,
    /// Última resposta (o texto sai no idioma da tela: [`When::text`]).
    pub when: Option<When>,
    /// Do Claude Code do WSL.
    pub wsl: bool,
    /// `Some(busy)` = aberta agora.
    pub live: Option<bool>,
    /// Fixada pelo usuário (seção "Fixadas").
    pub pinned: bool,
    /// De qual agente.
    pub kind: agents::Kind,
}

impl SessionRow {
    /// Nome dado na ilha que o Claude Code ainda não conhece (vai no "Retomar").
    pub fn new_name(&self) -> Option<&str> {
        (self.kind == agents::Kind::Claude && !self.title.is_empty() && self.title != self.custom && self.title != self.original).then_some(self.title.as_str())
    }

    /// Título da sessão, ou o projeto quando o Claude Code não gerou um.
    pub fn label(&self) -> String {
        if self.title.is_empty() { self.project.clone() } else { self.title.clone() }
    }
}

/// As sessões que o cartão Sessões mostra.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Usage {
    /// Abertas primeiro, depois as mais recentes (até 12).
    pub sessions: Vec<SessionRow>,
    /// Limites do Codex (do rollout mais novo), se houver.
    pub codex: Option<crate::codex::Limits>,
}

/// Dia da semana abreviado (`i` = dias desde 1970-01-01 mod 7; aquele dia foi quinta).
fn weekday(i: u8) -> &'static str {
    match i {
        0 => t!("qui", "Thu"),
        1 => t!("sex", "Fri"),
        2 => t!("sáb", "Sat"),
        3 => t!("dom", "Sun"),
        4 => t!("seg", "Mon"),
        5 => t!("ter", "Tue"),
        _ => t!("qua", "Wed"),
    }
}

/// Data curta: `13/03` em pt-BR, `Mar 13` em inglês (a ordem muda, não só as palavras).
fn short_date(day: u8, month: u8) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    match frog_devland_i18n::lang() {
        frog_devland_i18n::Lang::En => format!("{} {day}", MONTHS[usize::from(month.clamp(1, 12)) - 1]),
        _ => format!("{day:02}/{month:02}"),
    }
}

/// Dia de um instante em relação a hoje.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Day {
    Today,
    Tomorrow,
    Yesterday,
    /// De 2 a 6 dias adiante (índice de [`weekday`]).
    Weekday(u8),
    /// Mais longe: dia e mês.
    Date(u8, u8),
}

/// Um instante pronto para a tela (hora local); o texto sai no idioma atual só na hora de mostrar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct When {
    pub day: Day,
    pub hour: u8,
    pub minute: u8,
}

impl When {
    fn hm(self) -> String {
        format!("{:02}:{:02}", self.hour, self.minute)
    }

    /// "15:30", "amanhã 09:00", "ontem 14:30", "sex 09:00", "13/03 09:00".
    pub fn text(self) -> String {
        let hm = self.hm();
        match self.day {
            Day::Today => hm,
            Day::Tomorrow => fmt(t!("amanhã {}", "tomorrow {}"), &[&hm]),
            Day::Yesterday => fmt(t!("ontem {}", "yesterday {}"), &[&hm]),
            Day::Weekday(i) => format!("{} {hm}", weekday(i)),
            Day::Date(d, m) => format!("{} {hm}", short_date(d, m)),
        }
    }

    /// Com "às": "às 15:30", "amanhã às 09:00", "sex às 09:00" ("at 15:30", "tomorrow at 09:00").
    pub fn at(self) -> String {
        let hm = self.hm();
        match self.day {
            Day::Today => fmt(t!("às {}", "at {}"), &[&hm]),
            Day::Tomorrow => fmt(t!("amanhã às {}", "tomorrow at {}"), &[&hm]),
            Day::Yesterday => fmt(t!("ontem às {}", "yesterday at {}"), &[&hm]),
            Day::Weekday(i) => fmt(t!("{} às {}", "{} at {}"), &[&weekday(i), &hm]),
            Day::Date(d, m) => fmt(t!("{} às {}", "{} at {}"), &[&short_date(d, m), &hm]),
        }
    }

    /// Frase do toast: "Renova 15:30." / "Resets at 15:30.".
    fn renews(self) -> String {
        let hm = self.hm();
        match self.day {
            Day::Today => fmt(t!("Renova {}.", "Resets at {}."), &[&hm]),
            Day::Tomorrow => fmt(t!("Renova amanhã {}.", "Resets tomorrow at {}."), &[&hm]),
            Day::Yesterday => fmt(t!("Renova ontem {}.", "Resets yesterday at {}."), &[&hm]),
            Day::Weekday(i) => fmt(t!("Renova {} {}.", "Resets {} at {}."), &[&weekday(i), &hm]),
            Day::Date(d, m) => fmt(t!("Renova {} {}.", "Resets {} at {}."), &[&short_date(d, m), &hm]),
        }
    }
}

impl std::fmt::Display for When {
    /// O mesmo que [`When::text`], escrito direto no destino (sem `String` intermediária: a lista de sessões
    /// é refeita a cada redesenho).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        let en = frog_devland_i18n::lang() == frog_devland_i18n::Lang::En;
        match self.day {
            Day::Today => Ok(()),
            Day::Tomorrow => write!(f, "{} ", t!("amanhã", "tomorrow")),
            Day::Yesterday => write!(f, "{} ", t!("ontem", "yesterday")),
            Day::Weekday(i) => write!(f, "{} ", weekday(i)),
            Day::Date(d, m) if en => write!(f, "{} {d} ", MONTHS[usize::from(m.clamp(1, 12)) - 1]),
            Day::Date(d, m) => write!(f, "{d:02}/{m:02} "),
        }?;
        write!(f, "{:02}:{:02}", self.hour, self.minute)
    }
}

/// Pasta no formato de comparação (sem barra no fim, `\`, minúsculas): `C:/Users/x/swamp/` = `c:\users\x\swamp`.
pub fn norm_cwd(p: &str) -> String {
    p.trim_end_matches(['\\', '/']).replace('/', "\\").to_lowercase()
}

/// Monta as sessões a partir do índice, sem as das pastas em `hide` (já passadas por [`norm_cwd`]).
pub fn summarize(i: &Index, others: &[&Session], live: &[Live], now: i64, pins: &[String], names: &[Named], hide: &[String]) -> Usage {
    // As dos outros agentes (`others`) entram como sessões comuns; o `kind` escolhe o "Retomar".
    // Fixadas (todas, mais recentes primeiro) e depois as recentes: abertas primeiro, até 12.
    let ok = |s: &&Session| s.last > 0 && !s.cwd.is_empty() && !hide.contains(&norm_cwd(&s.cwd));
    let mut pinned: Vec<&Session> = i.sessions.values().chain(others.iter().copied()).filter(ok).filter(|s| pins.contains(&s.id)).collect();
    pinned.sort_by_key(|s| std::cmp::Reverse(s.last));
    let mut recent: Vec<&Session> = i.sessions.values().chain(others.iter().copied()).filter(ok).filter(|s| !pins.contains(&s.id)).collect();
    recent.sort_by_key(|s| (live.iter().all(|l| l.id != s.id), std::cmp::Reverse(s.last)));
    let sessions = pinned
        .into_iter()
        .chain(recent.into_iter().take(12))
        .map(|s| SessionRow {
            pinned: pins.contains(&s.id),
            id: s.id.clone(),
            title: title_of(names, &s.id, &s.title, &s.custom).to_owned(),
            original: s.title.clone(),
            custom: s.custom.clone(),
            project: index::project_of(&s.cwd),
            cwd: PathBuf::from(&s.cwd),
            model: s.model.clone(),
            last: s.last,
            when: moment(s.last, now),
            wsl: s.wsl,
            live: live.iter().find(|l| l.id == s.id).map(|l| l.busy),
            kind: s.kind,
        })
        .collect();
    Usage { sessions, codex: None }
}

/// Faixa avisada por janela de limite (persistida: reiniciar não repete o toast).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Warned {
    pub resets_at: i64,
    pub band: u8,
}

/// Avisos das duas janelas (sessão, semana).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Alerts {
    pub five_hour: Warned,
    pub seven_day: Warned,
}

/// Qual janela.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Session,
    Week,
}

impl Kind {
    /// Nome da janela no texto dos avisos ("sessão", "semana").
    pub fn label(self) -> &'static str {
        match self {
            Kind::Session => t!("sessão", "session"),
            Kind::Week => t!("semana", "week"),
        }
    }
}

impl Alerts {
    fn slot(&mut self, k: Kind) -> &mut Warned {
        match k {
            Kind::Session => &mut self.five_hour,
            Kind::Week => &mut self.seven_day,
        }
    }

    /// Janela nova (`w`): devolve a faixa que pede toast (subiu de faixa nesta janela).
    pub fn crossed(&mut self, k: Kind, w: Window) -> Option<u8> {
        let s = self.slot(k);
        if s.resets_at != w.resets_at {
            *s = Warned { resets_at: w.resets_at, band: 0 };
        }
        let b = claude_status::band(w.pct);
        (b > s.band).then(|| {
            s.band = b;
            b
        })
    }

    /// A janela que renovava em `at` passou: `true` se ela tinha chegado a avisar (merece "renovou").
    pub fn renewed(&mut self, k: Kind, at: i64) -> bool {
        let s = self.slot(k);
        let warned = s.resets_at == at && s.band > 0;
        if s.resets_at == at {
            s.band = 0;
        }
        warned
    }
}

/// Texto do toast de uma faixa (`when` = o reset; frases inteiras por idioma).
pub fn alert_text(k: Kind, band: u8, w: Window, when: Option<When>) -> (String, String) {
    let what = match k {
        Kind::Session => t!("Sessão do Claude", "Claude session"),
        Kind::Week => t!("Limite semanal do Claude", "Claude weekly limit"),
    };
    let usage = match (k, band >= 2) {
        (Kind::Session, true) => t!("Uso da sessão de 5 h (quase no fim).", "5-hour session usage (almost used up)."),
        (Kind::Session, false) => t!("Uso da sessão de 5 h (chegando perto).", "5-hour session usage (getting close)."),
        (Kind::Week, true) => t!("Uso da semana (quase no fim).", "Weekly usage (almost used up)."),
        (Kind::Week, false) => t!("Uso da semana (chegando perto).", "Weekly usage (getting close)."),
    };
    let body = match when {
        Some(w) => format!("{usage} {}", w.renews()),
        None => usage.to_owned(),
    };
    (format!("{what}: {:.0}%", w.pct), body)
}

/// `alerts.json`.
pub fn read_alerts(data: &Path) -> Alerts {
    read_small(&data.join("alerts.json")).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Lê um arquivo pequeno nosso (≤ 64 KiB; maior ou ausente = `None`).
pub fn read_small(p: &Path) -> Option<Vec<u8>> {
    std::fs::metadata(p).ok().filter(|m| m.len() <= 64 * 1024)?;
    std::fs::read(p).ok()
}

/// Máximo de sessões fixadas.
pub const MAX_PINS: usize = 24;

/// `pins.json`: ids das sessões fixadas (de qualquer agente, até [`MAX_PINS`]).
pub fn read_pins(data: &Path) -> Vec<String> {
    let v: Vec<String> = read_small(&data.join("pins.json")).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    v.into_iter().filter(|id| agents::session_id_any(id)).take(MAX_PINS).collect()
}

/// Grava `pins.json` (tmp + rename). Falha volta como erro para a ilha avisar.
pub fn write_pins(data: &Path, pins: &[String]) -> Result<(), String> {
    write_json(data, "pins.json", &pins)
}

/// Grava `v` em `file` (tmp + rename).
fn write_json(data: &Path, file: &str, v: &impl Serialize) -> Result<(), String> {
    std::fs::create_dir_all(data).map_err(|e| e.to_string())?;
    let tmp = data.join(format!("{file}.tmp"));
    std::fs::write(&tmp, serde_json::to_vec(v).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, data.join(file)).map_err(|e| e.to_string())
}

/// Máximo de nomes guardados.
pub const MAX_NAMES: usize = 200;
/// Máximo de caracteres num nome.
pub const MAX_NAME: usize = 80;

/// Nome dado na ilha a uma sessão (`names.json`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Named {
    /// Id da sessão (de qualquer agente).
    pub id: String,
    /// Vazio = o título original, no lugar do nome de lá.
    pub name: String,
    /// O nome que a sessão tinha no Claude Code nessa hora: se mudar depois, vale o de lá (`/rename`).
    #[serde(default)]
    pub over: String,
}

/// Título de uma sessão: o nome mais recente, da ilha ou do Claude Code (`custom`), senão o gerado (`auto`). Puro.
pub fn title_of<'a>(names: &'a [Named], id: &str, auto: &'a str, custom: &'a str) -> &'a str {
    match names.iter().find(|n| n.id == id).filter(|n| n.over == custom || n.name == custom) {
        Some(n) if n.name.is_empty() => auto,
        Some(n) => &n.name,
        None if custom.is_empty() => auto,
        None => custom,
    }
}

/// Texto do campo enquanto se digita: uma linha, até [`MAX_NAME`], com `;` e aspas duplas (o Windows Terminal
/// recusa) já trocadas, para a pessoa ver o que será guardado. Puro.
pub fn typed_name(t: &str) -> String {
    let swap = |c| match c {
        ';' => ',',
        '"' => '\'',
        c => c,
    };
    t.chars().filter(|c| !c.is_control()).map(swap).take(MAX_NAME).collect()
}

/// Nome pronto para guardar e para virar argumento: [`typed_name`] sem `-` no início (viraria opção), sem `\\` no
/// fim (escaparia a aspa) e sem o `%` que abre uma `%VARIÁVEL%` (o Windows Terminal trocaria pelo valor). Puro.
pub fn clean_name(t: &str) -> String {
    let t = typed_name(t);
    let mut out = String::with_capacity(t.len());
    let mut it = t.chars().peekable();
    while let Some(c) = it.next() {
        // "50% feito" e "100%" ficam: nenhuma variável começa por espaço ou pontuação.
        if c != '%' || it.peek().is_none_or(|n| n.is_whitespace() || ",.:!?)".contains(*n)) {
            out.push(c);
        }
    }
    out.trim_start_matches(|c: char| c == '-' || c.is_whitespace()).trim_end_matches(|c: char| c == '\\' || c.is_whitespace()).to_owned()
}

/// Guarda o nome (`name` já limpo) da sessão. Passou do teto: sai o mais antigo das não fixadas. Puro.
pub fn set_name(names: &mut Vec<Named>, id: &str, name: &str, custom: &str, pins: &[String]) {
    names.retain(|n| n.id != id);
    // Sem nome nem o que esconder: nada a guardar.
    if name.is_empty() && custom.is_empty() {
        return;
    }
    names.push(Named { id: id.to_owned(), name: name.to_owned(), over: custom.to_owned() });
    while names.len() > MAX_NAMES {
        let i = names.iter().position(|n| !pins.contains(&n.id)).unwrap_or(0);
        names.remove(i);
    }
}

/// `names.json`: nomes dados na ilha (de qualquer agente, até [`MAX_NAMES`]).
pub fn read_names(data: &Path) -> Vec<Named> {
    let p = data.join("names.json");
    let small = std::fs::metadata(&p).is_ok_and(|m| m.len() <= 512 * 1024);
    let v: Vec<Named> = small.then(|| std::fs::read(&p).ok()).flatten().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    v.into_iter().filter(|n| agents::session_id_any(&n.id)).map(|n| Named { name: clean_name(&n.name), ..n }).take(MAX_NAMES).collect()
}

/// Grava `names.json`. Falha volta como erro para a ilha avisar.
pub fn write_names(data: &Path, names: &[Named]) -> Result<(), String> {
    write_json(data, "names.json", &names)
}

/// Grava `alerts.json` (falha é ignorada: no pior caso o aviso se repete depois de reiniciar).
pub fn write_alerts(data: &Path, a: &Alerts) {
    if std::fs::create_dir_all(data).is_ok()
        && let Ok(j) = serde_json::to_vec(a)
    {
        let _ = std::fs::write(data.join("alerts.json"), j);
    }
}

/// Hora local de um instante em relação a agora (`None` = relógio indisponível).
pub fn moment(ts: i64, now: i64) -> Option<When> {
    moment_in(ts, now, frog_devland_win::system::local_time)
}

/// [`moment`] com o relógio de parede dado (`local_time`, ou [`utc_time`] nos dados fixos).
pub fn moment_in(ts: i64, now: i64, clock: fn(i64) -> Option<LocalTime>) -> Option<When> {
    let (t, n) = (clock(ts)?, clock(now)?);
    let day = |y: u16, m: u8, d: u8| index::days_from_civil(y as i64, m as i64, d as i64);
    let (dt, dn) = (day(t.year, t.month, t.day), day(n.year, n.month, n.day));
    let day = match dt - dn {
        0 => Day::Today,
        1 => Day::Tomorrow,
        -1 => Day::Yesterday,
        2..=6 => Day::Weekday(dt.rem_euclid(7) as u8),
        _ => Day::Date(t.day, t.month),
    };
    Some(When { day, hour: t.hour, minute: t.minute })
}

/// Hora UTC de um instante (dados fixos: o mesmo texto em qualquer fuso). `None` fora de 1970..=9999.
#[cfg(any(test, feature = "fixture"))]
pub fn utc_time(secs: i64) -> Option<LocalTime> {
    // Inverso do `index::days_from_civil` (Howard Hinnant).
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = u16::try_from(yoe + era * 400 + i64::from(m <= 2)).ok().filter(|y| (1970..=9999).contains(y))?;
    Some(LocalTime { year, month: m as u8, day: (doy - (153 * mp + 2) / 5 + 1) as u8, hour: (rem / 3600) as u8, minute: (rem % 3600 / 60) as u8 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nome_mais_recente_ganha() {
        let mut n = Vec::new();
        assert_eq!(title_of(&n, "a", "auto", ""), "auto");
        assert_eq!(title_of(&n, "a", "auto", "do terminal"), "do terminal");
        set_name(&mut n, "a", "da ilha", "", &[]);
        assert_eq!(title_of(&n, "a", "auto", ""), "da ilha");
        assert_eq!(title_of(&n, "a", "auto", "da ilha"), "da ilha", "retomada: o Claude Code já sabe o nome");
        assert_eq!(title_of(&n, "a", "auto", "outro"), "outro", "um /rename depois vale mais");
        assert_eq!(title_of(&n, "b", "auto", ""), "auto");
        // Apagar o nome: volta o título original, mesmo com um nome no Claude Code.
        set_name(&mut n, "a", "", "outro", &[]);
        assert_eq!(title_of(&n, "a", "auto", "outro"), "auto");
        set_name(&mut n, "a", "", "", &[]);
        assert!(n.is_empty(), "nada a guardar");
    }

    #[test]
    fn nome_limpo_e_teto_dos_nomes() {
        assert_eq!(clean_name("  --Pix; \"v2\"\n "), "Pix, 'v2'");
        assert_eq!(clean_name(&"ç".repeat(200)).chars().count(), MAX_NAME);
        assert_eq!(clean_name(" - "), "");
        // O Windows Terminal trocaria `%VAR%` pelo valor e leria `\\"` como aspa.
        assert_eq!(clean_name("%ProgramFiles% de 50% para 100%"), "ProgramFiles% de 50% para 100%");
        assert_eq!(clean_name("a %A%B% c"), "a AB% c");
        assert_eq!(clean_name("loja nova \\\\ "), "loja nova");
        let mut n = Vec::new();
        for i in 0..MAX_NAMES + 1 {
            set_name(&mut n, &format!("s{i}"), "x", "", &["s0".to_owned()]);
        }
        assert!(n.len() == MAX_NAMES && n[0].id == "s0" && n[1].id == "s2", "a fixada fica, sai a solta mais antiga");
    }

    #[test]
    fn so_o_nome_novo_vai_ao_retomar() {
        let row = |title: &str, custom: &str, kind| SessionRow { id: "a".into(), title: title.into(), original: "auto".into(), custom: custom.into(), project: String::new(), cwd: PathBuf::new(), model: String::new(), last: 0, when: None, wsl: false, live: None, pinned: false, kind };
        assert_eq!(row("da ilha", "", agents::Kind::Claude).new_name(), Some("da ilha"));
        assert_eq!(row("da ilha", "da ilha", agents::Kind::Claude).new_name(), None);
        assert_eq!(row("auto", "x", agents::Kind::Claude).new_name(), None);
        assert_eq!(row("da ilha", "", agents::Kind::Codex).new_name(), None);
    }

    #[test]
    fn utc_clock() {
        let t = index::parse_ts("2026-03-10T14:30:00Z").expect("data válida");
        assert_eq!(utc_time(t), Some(LocalTime { year: 2026, month: 3, day: 10, hour: 14, minute: 30 }));
        assert_eq!(utc_time(index::parse_ts("2024-02-29T23:59:00Z").expect("bissexto")).map(|t| (t.month, t.day, t.minute)), Some((2, 29, 59)));
        let text = |ts| moment_in(ts, t, utc_time).map(When::text).unwrap_or_default();
        assert_eq!(text(t + 2 * 3600 + 1800), "17:00");
        assert_eq!(text(t - 86_400), "ontem 14:30");
        assert_eq!(text(t + 3 * 86_400), "sex 14:30", "2026-03-13 é sexta");
        assert_eq!(text(t + 20 * 86_400), "30/03 14:30");
    }

    #[test]
    fn at_reads_naturally() {
        let w = |day| When { day, hour: 9, minute: 5 };
        assert_eq!(w(Day::Today).at(), "às 09:05");
        assert_eq!(w(Day::Tomorrow).at(), "amanhã às 09:05");
        assert_eq!(w(Day::Weekday(1)).at(), "sex às 09:05");
        assert_eq!(w(Day::Date(3, 12)).at(), "03/12 às 09:05");
        assert_eq!(w(Day::Tomorrow).renews(), "Renova amanhã 09:05.", "toast igual ao de antes");
    }

    #[test]
    fn wsl_paths() {
        assert!(wsl::distro_ok("Ubuntu-24.04"));
        // Caminhos estranhos são recusados antes de consultar a distro (a distro "x-nao-existe" não roda).
        for bad in ["/home/eu/.claude/projects/../../etc/x.jsonl", "/etc/passwd", "relativo/.claude/projects/a.jsonl", "/home/eu/.claude/projects/a.txt"] {
            assert!(wsl::unc("x-nao-existe", bad).is_none(), "{bad}");
        }
        assert!(!wsl::distro_ok(r"..\x") && !wsl::distro_ok("-d") && !wsl::distro_ok(""));
    }

    #[test]
    fn plans() {
        assert_eq!(plan_label("max", "default_claude_max_5x"), "Max 5x");
        assert_eq!(plan_label("max", "default_claude_max_20x"), "Max 20x");
        assert_eq!(plan_label("pro", "default_claude_ai"), "Pro");
        assert_eq!(plan_label("", "x"), "");
    }

    #[test]
    fn summary() {
        let mut i = Index::default();
        i.sessions.insert("a".into(), Session { id: "a".into(), cwd: r"C:\p\frog".into(), last: 10, ..Session::default() });
        i.sessions.insert("b".into(), Session { id: "b".into(), cwd: r"C:\p\site".into(), last: 20, ..Session::default() });
        let u = summarize(&i, &[], &[Live { id: "a".into(), busy: true }], 0, &["b".to_owned()], &[], &[]);
        let sem_site = summarize(&i, &[], &[], 0, &[], &[], &[norm_cwd("C:/P/Site/")]);
        assert!(sem_site.sessions.iter().all(|s| s.id != "b"), "pasta escondida (o lar do Wooglet) não entra");
        assert_eq!((u.sessions[0].id.as_str(), u.sessions[0].pinned), ("b", true), "fixada primeiro");
        assert_eq!(u.sessions[0].project, "site");
        assert_eq!((u.sessions[1].id.as_str(), u.sessions[1].live), ("a", Some(true)), "depois as recentes, aberta primeiro");
    }

    #[test]
    fn alerts_once_per_band_and_window() {
        let mut a = Alerts::default();
        let w = |pct: f32, at: i64| Window { pct, resets_at: at };
        assert_eq!(a.crossed(Kind::Session, w(50.0, 100)), None);
        assert_eq!(a.crossed(Kind::Session, w(81.0, 100)), Some(1));
        assert_eq!(a.crossed(Kind::Session, w(85.0, 100)), None, "mesma faixa");
        assert_eq!(a.crossed(Kind::Session, w(96.0, 100)), Some(2));
        assert!(a.renewed(Kind::Session, 100));
        assert!(!a.renewed(Kind::Session, 100), "uma vez");
        assert_eq!(a.crossed(Kind::Session, w(82.0, 200)), Some(1), "janela nova avisa de novo");
        assert!(!a.renewed(Kind::Week, 100));
    }
}
