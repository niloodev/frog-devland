//! Leituras fora da UI: status da status line, plano da conta, sessões vivas, resumo de uso e avisos.
use crate::index::{self, Index, Session};
use claude_status::{Status, Window};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Caminhos (pastas pela API, nunca por variável de ambiente).
pub mod paths {
    use std::path::PathBuf;

    /// `~/.claude`.
    pub fn claude_home() -> Option<PathBuf> {
        frog_devland_win::system::user_profile().map(|p| p.join(".claude"))
    }

    /// `%APPDATA%\frog-devland\claude`: o `status.json` (da status line) e o que a ilha guarda.
    pub fn data() -> Option<PathBuf> {
        frog_devland_win::system::roaming_app_data().map(|d| d.join(r"frog-devland\claude"))
    }

    /// `%LOCALAPPDATA%\frog-devland\claude-land\index.json` (cache: dá para apagar).
    pub fn index() -> Option<PathBuf> {
        local().map(|d| d.join("index.json"))
    }

    /// `%LOCALAPPDATA%\frog-devland\claude-land`: índice, backups do `settings.json` e a status line
    /// anterior. Local: não sincroniza com o perfil móvel (o `settings.json` pode ter chaves em `env`); fora
    /// do `claude`, que é a pasta de trabalho do Claude Code da aba Limpeza.
    pub fn local() -> Option<PathBuf> {
        frog_devland_win::system::local_app_data().map(|d| d.join(r"frog-devland\claude-land"))
    }
}

/// Claude Code do WSL: só com a distro rodando. A distro é consultada (`wsl --list --running`, que não liga
/// nada) logo antes de cada acesso, sem cache: com ela parada, nada toca o `\\wsl.localhost` (religaria).
pub mod wsl {
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;

    /// Nome de distro aceito (vira caminho UNC e argumento).
    pub fn distro_ok(d: &str) -> bool {
        !d.is_empty() && d.len() <= 64 && !d.starts_with(['-', '.']) && d.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    }

    /// Rodando com certeza (sem resposta do `wsl` = parada).
    fn running(distro: &str) -> bool {
        distro_ok(distro) && nilo::distro_running_checked(distro) == Some(true)
    }

    /// `~/.claude` do usuário padrão da distro, pelo `\\wsl.localhost`. `None` com a distro parada ou sem
    /// Claude Code lá. O `$HOME` fica em cache por distro (não muda); o "rodando" nunca. Bloqueia: fora da UI.
    pub fn home(distro: &str) -> Option<PathBuf> {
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
        let p = PathBuf::from(format!(r"\\wsl.localhost\{distro}{}", h.replace('/', "\\"))).join(".claude");
        p.is_dir().then_some(p)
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

    /// `C:\x\y.exe` → `/mnt/c/x/y.exe` (montagem padrão do WSL). `None` fora de uma unidade local.
    pub fn mnt_path(p: &Path) -> Option<String> {
        let s = p.to_string_lossy();
        let b = s.as_bytes();
        (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')).then(|| format!("/mnt/{}{}", (b[0] as char).to_ascii_lowercase(), s[2..].replace('\\', "/")))
    }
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

/// Um dia do gráfico.
#[derive(Debug, Clone, PartialEq)]
pub struct DayBar {
    pub tokens: u64,
    /// Dica: "seg 15/12 · 1,2 mi tokens".
    pub tip: String,
    /// Rótulo curto ("15/12").
    pub short: String,
}

/// Linha de sessão pronta para a tela.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionRow {
    pub id: String,
    pub title: String,
    pub project: String,
    pub cwd: PathBuf,
    pub model: String,
    pub last: i64,
    /// Última resposta, pronta ("hoje 14:02").
    pub when: String,
    /// Do Claude Code do WSL.
    pub wsl: bool,
    /// `Some(busy)` = aberta agora.
    pub live: Option<bool>,
    /// Fixada pelo usuário (seção "Fixadas").
    pub pinned: bool,
}

impl SessionRow {
    /// Título da sessão, ou o projeto quando o Claude Code não gerou um.
    pub fn label(&self) -> String {
        if self.title.is_empty() { self.project.clone() } else { self.title.clone() }
    }
}

/// O que a aba Uso e a aba Sessões mostram.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Usage {
    /// Últimos 14 dias (o último é hoje).
    pub days: Vec<DayBar>,
    pub today: u64,
    /// Total dos 7 dias.
    pub week: u64,
    /// Projetos dos 7 dias, maior primeiro (até 6).
    pub projects: Vec<(String, u64)>,
    /// Abertas primeiro, depois as mais recentes (até 12).
    pub sessions: Vec<SessionRow>,
}

/// Dias do gráfico.
pub const CHART_DAYS: i64 = 14;
const WEEKDAYS: [&str; 7] = ["qui", "sex", "sáb", "dom", "seg", "ter", "qua"]; // 1970-01-01 foi quinta

/// 1234 → "1,2 mil"; 3_400_000 → "3,4 mi"; 980 → "980".
pub fn tokens(n: u64) -> String {
    let f = |v: f64, unit: &str| {
        let s = if v < 10.0 { format!("{v:.1}") } else { format!("{v:.0}") };
        format!("{} {unit}", s.replace('.', ","))
    };
    match n {
        0..1_000 => n.to_string(),
        1_000..1_000_000 => f(n as f64 / 1e3, "mil"),
        1_000_000..1_000_000_000 => f(n as f64 / 1e6, "mi"),
        _ => f(n as f64 / 1e9, "bi"),
    }
}

/// Monta o resumo a partir do índice. `today` = dias desde 1970 (local).
pub fn summarize(i: &Index, today: i64, live: &[Live], now: i64, pins: &[String]) -> Usage {
    let total = |d: &str| i.days.get(d).map_or(0, |p| p.values().sum::<u64>());
    let days: Vec<DayBar> = (0..CHART_DAYS)
        .map(|k| {
            let d = today - (CHART_DAYS - 1 - k);
            let (_, m, dd) = index::civil_from_days(d);
            let t = total(&index::day_string(d));
            let wd = WEEKDAYS[d.rem_euclid(7) as usize];
            let when = if d == today { "hoje".to_owned() } else { format!("{wd} {dd:02}/{m:02}") };
            DayBar { tokens: t, tip: format!("{when} · {} tokens", tokens(t)), short: format!("{dd:02}/{m:02}") }
        })
        .collect();
    let mut projects: std::collections::BTreeMap<&str, u64> = Default::default();
    for d in (today - 6)..=today {
        if let Some(p) = i.days.get(&index::day_string(d)) {
            for (name, n) in p {
                *projects.entry(name.as_str()).or_insert(0) += n;
            }
        }
    }
    let mut projects: Vec<(String, u64)> = projects.into_iter().filter(|(_, n)| *n > 0).map(|(k, v)| (if k.is_empty() { "(sem pasta)".to_owned() } else { k.to_owned() }, v)).collect();
    projects.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let week = projects.iter().map(|(_, n)| n).sum();
    projects.truncate(6);
    // Fixadas (todas, mais recentes primeiro) e depois as recentes: abertas primeiro, até 12.
    let ok = |s: &&Session| s.last > 0 && !s.cwd.is_empty();
    let mut pinned: Vec<&Session> = i.sessions.values().filter(ok).filter(|s| pins.contains(&s.id)).collect();
    pinned.sort_by_key(|s| std::cmp::Reverse(s.last));
    let mut recent: Vec<&Session> = i.sessions.values().filter(ok).filter(|s| !pins.contains(&s.id)).collect();
    recent.sort_by_key(|s| (live.iter().all(|l| l.id != s.id), std::cmp::Reverse(s.last)));
    let sessions = pinned
        .into_iter()
        .chain(recent.into_iter().take(12))
        .map(|s| SessionRow {
            pinned: pins.contains(&s.id),
            id: s.id.clone(),
            title: s.title.clone(),
            project: index::project_of(&s.cwd),
            cwd: PathBuf::from(&s.cwd),
            model: s.model.clone(),
            last: s.last,
            when: when(s.last, now),
            wsl: s.wsl,
            live: live.iter().find(|l| l.id == s.id).map(|l| l.busy),
        })
        .collect();
    Usage { today: days.last().map_or(0, |d| d.tokens), days, week, projects, sessions }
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
    pub fn label(self) -> &'static str {
        match self {
            Kind::Session => "sessão",
            Kind::Week => "semana",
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

/// Texto do toast de uma faixa.
pub fn alert_text(k: Kind, band: u8, w: Window, when: &str) -> (String, String) {
    let what = match k {
        Kind::Session => "Sessão do Claude",
        Kind::Week => "Limite semanal do Claude",
    };
    let tail = if band >= 2 { "quase no fim" } else { "chegando perto" };
    (format!("{what}: {:.0}%", w.pct), format!("{} ({tail}). Renova {when}.", what_short(k)))
}

fn what_short(k: Kind) -> &'static str {
    match k {
        Kind::Session => "Uso da sessão de 5 h",
        Kind::Week => "Uso da semana",
    }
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

/// `pins.json`: ids das sessões fixadas (só hex e `-`, até [`MAX_PINS`]).
pub fn read_pins(data: &Path) -> Vec<String> {
    let v: Vec<String> = read_small(&data.join("pins.json")).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    v.into_iter().filter(|id| nilo::session_id_ok(id)).take(MAX_PINS).collect()
}

/// Grava `pins.json` (tmp + rename). Falha volta como erro para a ilha avisar.
pub fn write_pins(data: &Path, pins: &[String]) -> Result<(), String> {
    std::fs::create_dir_all(data).map_err(|e| e.to_string())?;
    let tmp = data.join("pins.json.tmp");
    std::fs::write(&tmp, serde_json::to_vec(pins).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, data.join("pins.json")).map_err(|e| e.to_string())
}

/// Grava `alerts.json` (falha é ignorada: no pior caso o aviso se repete depois de reiniciar).
pub fn write_alerts(data: &Path, a: &Alerts) {
    if std::fs::create_dir_all(data).is_ok()
        && let Ok(j) = serde_json::to_vec(a)
    {
        let _ = std::fs::write(data.join("alerts.json"), j);
    }
}

/// Hora local de um instante: "15:30" se hoje, "amanhã 09:00", ou "qui 09:00".
pub fn when(ts: i64, now: i64) -> String {
    let (Some(t), Some(n)) = (frog_devland_win::system::local_time(ts), frog_devland_win::system::local_time(now)) else { return String::new() };
    let day = |y: u16, m: u8, d: u8| index::days_from_civil(y as i64, m as i64, d as i64);
    let (dt, dn) = (day(t.year, t.month, t.day), day(n.year, n.month, n.day));
    let hm = format!("{:02}:{:02}", t.hour, t.minute);
    match dt - dn {
        0 => hm,
        1 => format!("amanhã {hm}"),
        -1 => format!("ontem {hm}"),
        2..=6 => format!("{} {hm}", WEEKDAYS[dt.rem_euclid(7) as usize]),
        _ => format!("{:02}/{:02} {hm}", t.day, t.month),
    }
}

/// Dias desde 1970 de hoje (local).
pub fn today_days() -> i64 {
    let (y, m, d) = frog_devland_win::system::today();
    index::days_from_civil(y as i64, m as i64, d as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::path::Path;

    #[test]
    fn wsl_paths() {
        assert_eq!(wsl::mnt_path(Path::new(r"C:\Users\eu\frog-statusline.exe")).as_deref(), Some("/mnt/c/Users/eu/frog-statusline.exe"));
        assert!(wsl::mnt_path(Path::new(r"\\srv\x.exe")).is_none());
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
    fn token_text() {
        assert_eq!(tokens(980), "980");
        assert_eq!(tokens(1_234), "1,2 mil");
        assert_eq!(tokens(345_000), "345 mil");
        assert_eq!(tokens(3_400_000), "3,4 mi");
        assert_eq!(tokens(12_000_000_000), "12 bi");
    }

    #[test]
    fn summary() {
        let mut i = Index::default();
        let today = index::days_from_civil(2026, 12, 17);
        let mut p = BTreeMap::new();
        p.insert("frog".to_owned(), 100);
        p.insert("site".to_owned(), 300);
        i.days.insert("2026-12-17".into(), p.clone());
        i.days.insert("2026-12-01".into(), p); // fora dos 7 dias
        i.sessions.insert("a".into(), Session { id: "a".into(), cwd: r"C:\p\frog".into(), last: 10, ..Session::default() });
        i.sessions.insert("b".into(), Session { id: "b".into(), cwd: r"C:\p\site".into(), last: 20, ..Session::default() });
        let u = summarize(&i, today, &[Live { id: "a".into(), busy: true }], 0, &["b".to_owned()]);
        assert_eq!(u.days.len(), CHART_DAYS as usize);
        assert_eq!((u.today, u.week), (400, 400));
        assert_eq!(u.days[13].tip, "hoje · 400 tokens");
        assert_eq!(u.days[0].short, "04/12");
        assert_eq!(u.projects, vec![("site".to_owned(), 300), ("frog".to_owned(), 100)]);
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
