//! Views das abas Desenvolvimento (sub-abas WSL | Windows) e Opções, no padrão de painéis.
use crate::dev::{self, Shortcut, Sub, Tool};
use crate::general::action;
use crate::options::{self, Folder};
use crate::{Msg, Nilo, SHINE, SPIN, frac, gib};
use frog_devland_config::edit::Change;
use frog_devland_i18n::{fmt, t};
use frog_devland_ui::icons;
use frog_devland_ui::{self as ui, Look, kit};
use iced::widget::text::Wrapping;
use iced::widget::{Row, Space, container, toggler};
use iced::{Alignment, Element, Length};

/// Coluna do nome nas linhas de variável.
const NAME_W: f32 = 128.0;
/// Coluna do nome nas grades (ferramentas, informações do WSL) e na linha do disco.
const TOOL_NAME_W: f32 = 88.0;
/// Recuo das linhas de opção: o rótulo começa no x do título do cartão, como nas outras abas.
const OPTION_INDENT: iced::Padding = iced::Padding { left: ui::LIST_LEAD + ui::PAD, ..iced::Padding::ZERO };
/// Largura das listas de escolha nas Opções.
const SELECT_W: f32 = 148.0;
/// Coluna do valor "usado / total" nas barras do WSL.
const USAGE_W: f32 = 108.0;
/// Largura da janela (DIP) a partir da qual as grades têm 2 colunas.
const GRID_2_COLS: f32 = 560.0;
/// Botão de registrar um agente: cabe "Registrar de novo" com o ícone, numa linha.
const REGISTER_W: f32 = 168.0;
/// Largura da janela (DIP) a partir da qual o resultado do registro cabe por extenso ao lado do botão.
pub(crate) const REGISTER_NOTE_MIN: f32 = 480.0;

/// Quantos caracteres de legenda cabem ao lado do botão de registrar numa ilha de largura `w`. Puro.
fn register_note_chars(w: f32) -> usize {
    /// Trilho, margens, nome do agente, bolinha e respiros.
    const TAKEN: f32 = 226.0;
    const CHAR_W: f32 = 6.5;
    if w <= 0.0 { 40 } else { ((w - TAKEN - REGISTER_W) / CHAR_W).max(8.0) as usize }
}

/// 1ª linha de `s` em até `max` caracteres, com "…" se algo ficou de fora. Puro.
fn cut(s: &str, max: usize) -> String {
    let line = s.lines().next().unwrap_or_default();
    if line.len() == s.len() && s.chars().count() <= max {
        return s.to_owned();
    }
    let head: String = line.chars().take(max.saturating_sub(1)).collect();
    format!("{}…", head.trim_end())
}

fn one_line<'a>(t: iced::widget::Text<'a>) -> Element<'a, Msg> {
    container(t.wrapping(Wrapping::None)).width(Length::Fill).clip(true).into()
}

/// Linha "nome — valor" (variável, disco), 28, com ação opcional à direita.
fn kv<'a>(l: &Look, name: &'a str, name_w: f32, value: Element<'a, Msg>, trailing: Option<Element<'a, Msg>>) -> Element<'a, Msg> {
    let mut r = Row::new()
        .push(Space::new().width(ui::LIST_LEAD))
        .push(container(ui::body(l, name).color(l.text_secondary()).wrapping(Wrapping::None)).width(name_w).clip(true))
        .push(value)
        .spacing(ui::PAD)
        .align_y(Alignment::Center);
    if let Some(t) = trailing {
        r = r.push(t);
    }
    kit::line(r, ui::METRIC_H)
}

/// Linha "nome usado / total ▬▬" (memória e disco do WSL).
pub(crate) fn usage_row<'a>(l: &Look, name: &'a str, used: u64, total: u64, color: iced::Color) -> Element<'a, Msg> {
    let value = Row::new()
        // Largura fixa: as barras de memória e disco começam no mesmo x.
        .push(ui::body(l, format!("{} / {}", crate::gib_n(used), gib(total))).wrapping(Wrapping::None).width(USAGE_W))
        .push(container(ui::meter(l, frac(used, total), color)).width(Length::Fill).center_y(ui::METRIC_H))
        .spacing(ui::PAD)
        .align_y(Alignment::Center);
    kv(l, name, TOOL_NAME_W, value.into(), None)
}

/// Ferramentas encontradas em grade de 2 colunas (nome + versão), linhas de 28.
fn tool_grid<'a>(l: &Look, tools: &'a [Tool], cols: usize) -> Vec<Element<'a, Msg>> {
    let found: Vec<(&str, &str)> = tools.iter().filter_map(|t| Some((t.name, t.version.as_deref()?))).collect();
    if found.is_empty() {
        return vec![kit::line(Row::new().push(Space::new().width(ui::LIST_LEAD)).push(ui::caption(l, t!("Nenhuma encontrada", "None found"))).spacing(ui::PAD), ui::METRIC_H)];
    }
    pair_grid(l, found, cols)
}

/// Pares "nome valor" em grade de `cols` (1 ou 2) colunas, linhas de 28 (valor vazio = "instalado").
fn pair_grid<'a>(l: &Look, pairs: Vec<(&'a str, &'a str)>, cols: usize) -> Vec<Element<'a, Msg>> {
    let cell = |&(name, value): &(&'a str, &'a str)| -> Element<'a, Msg> {
        let v: Element<'a, Msg> = if value.is_empty() { one_line(ui::body(l, t!("instalado", "installed")).color(l.text_secondary())) } else { one_line(ui::body(l, value)) };
        Row::new().push(container(ui::body(l, name).color(l.text_secondary()).wrapping(Wrapping::None)).width(TOOL_NAME_W).clip(true)).push(v).spacing(ui::PAD).align_y(Alignment::Center).width(Length::Fill).into()
    };
    pairs
        .chunks(cols.clamp(1, 2))
        .map(|pair| {
            // 16 entre as colunas (versão longa não encosta no nome da 2ª).
            let mut r = Row::new().push(Space::new().width(ui::LIST_LEAD - ui::SPACE_XS)).spacing(ui::PAD + ui::SPACE_XS).align_y(Alignment::Center);
            r = r.push(cell(&pair[0]));
            r = r.push(pair.get(1).map_or_else(|| Space::new().width(Length::Fill).into(), cell));
            kit::line(r, ui::METRIC_H)
        })
        .collect()
}

/// Linha de opção com o controle ocupando o resto (caminho de pasta).
fn option_row_fill<'a>(l: &Look, label: &'a str, control: Element<'a, Msg>) -> Element<'a, Msg> {
    let r = Row::new().push(ui::body(l, label).wrapping(Wrapping::None)).push(container(control).width(Length::Fill)).spacing(ui::PAD).align_y(Alignment::Center);
    kit::line(container(r).padding(OPTION_INDENT), ui::ROW_H_1 + ui::SPACE_XS)
}

/// Linha de opção (32): rótulo à esquerda, controle à direita.
pub(crate) fn option_row<'a>(l: &Look, label: &'a str, control: Element<'a, Msg>) -> Element<'a, Msg> {
    // Rótulo numa linha só (sem quebrar) e o controle encostado à direita: cabe na largura mínima.
    let r = Row::new().push(ui::body(l, label).wrapping(Wrapping::None)).push(Space::new().width(Length::Fill)).push(control).spacing(ui::GAP).align_y(Alignment::Center);
    kit::line(container(r).padding(OPTION_INDENT), ui::ROW_H_1 + ui::SPACE_XS)
}

fn copy_button<'a>(l: &Look, copied: bool, var: usize, part: Option<usize>) -> Element<'a, Msg> {
    let (i, tip) = if copied { (icons::CHECK, t!("Copiado", "Copied")) } else { (icons::COPY, t!("Copiar", "Copy")) };
    kit::tip(l, kit::icon_button(l, i, if copied { l.accent } else { l.text_secondary() }, Some(Msg::Dev(dev::Msg::Copy(var, part)))), tip)
}

fn refresh_dev<'a>(l: &Look) -> Element<'a, Msg> {
    kit::tip(l, kit::icon_button(l, icons::REFRESH, l.text_secondary(), Some(Msg::Dev(dev::Msg::Refresh))), t!("Atualizar", "Refresh"))
}

impl Nilo {
    /// Colunas das grades: 1 em janela estreita (valores não cortam), 2 a partir de [`GRID_2_COLS`].
    fn grid_cols(&self) -> usize {
        if self.width > 0.0 && self.width < GRID_2_COLS { 1 } else { 2 }
    }

    /// Painéis da aba Desenvolvimento: seletor WSL | Windows e os cartões da sub-aba (sem WSL, só os do
    /// Windows, sem seletor).
    pub(crate) fn dev_view(&self, l: &Look) -> Vec<Element<'_, Msg>> {
        if !self.eff.wsl {
            return self.dev_windows(l);
        }
        let sel = usize::from(self.dev.sub == Sub::Windows);
        let switch = kit::selector_bar(l, &["WSL", "Windows"], sel, |i| Msg::Dev(dev::Msg::Sub(if i == 0 { Sub::Wsl } else { Sub::Windows })));
        // Encostado à borda dos cartões e centrado na altura do 1º cabeçalho (bate com o 1º ícone do trilho).
        let mut out = vec![switch];
        out.extend(match self.dev.sub {
            Sub::Wsl => self.dev_wsl(l),
            Sub::Windows => self.dev_windows(l),
        });
        out
    }

    /// WSL: distro (estado, memória × limite, versões), disco (arquivo × em uso, compactar), ferramentas.
    fn dev_wsl(&self, l: &Look) -> Vec<Element<'_, Msg>> {
        let w = self.wsl_state();
        let d = &self.dev;
        // Distro: a linha de informações (limite de memória, WSL, kernel, rede) entra no painel WSL.
        // Em grade de 2 colunas (como as ferramentas): ocupa a largura toda em janela larga.
        let i = &d.info;
        // Posições fixas (Rede|WSL, Kernel|Limite), "—" no que faltar; nada se não leu nenhuma. O limite sai
        // daqui quando já aparece na barra de memória.
        let none = i.memory.is_none() && i.networking.is_none() && i.version.is_none() && i.kernel.is_none();
        let extra = if none {
            Vec::new()
        } else {
            let mut pairs = vec![
                (t!("Rede", "Network"), i.networking.as_deref().unwrap_or("—")),
                ("WSL", i.version.as_deref().unwrap_or("—")),
                ("Kernel", i.kernel.as_deref().map_or("—", |k| k.split('-').next().unwrap_or(k))),
            ];
            if !(w.running && w.mem.is_some() && self.wsl_limit().is_some()) {
                pairs.push((t!("Limite", "Limit"), i.memory.as_deref().unwrap_or("—")));
            }
            pair_grid(l, pairs, self.grid_cols())
        };
        let distro = self.wsl_panel(l, w, extra);
        // Disco: arquivo no Windows × espaço usado dentro da distro (`df`).
        let mut disk_rows: Vec<Element<'_, Msg>> = Vec::new();
        match &d.disk {
            None => disk_rows.push(kit::notice(l, icons::INFO, t!("Disco não encontrado", "Disk not found"), ui::caption(l, t!("A distro não tem ext4.vhdx registrado.", "The distro has no registered ext4.vhdx.")).into(), None)),
            Some(disk) => {
                // Uma barra só: usado dentro da distro sobre o ocupado no Windows (como a Memória na Geral).
                // Sem o `df` (WSL desligado) mostra só o ocupado no Windows. Coluna do nome igual à da grade.
                disk_rows.push(match d.used {
                    Some(u) => kit::tip(l, usage_row(l, t!("Em uso", "In use"), u, disk.alloc, l.accent), t!("Usado na distro / ocupado no Windows", "Used in the distro / taken on Windows")),
                    None if self.wsl_ready() => kv(l, t!("Em uso", "In use"), TOOL_NAME_W, kit::skeleton(l, self.phase(SHINE), Length::Fill, 8.0), None),
                    None => kv(l, t!("No Windows", "On Windows"), TOOL_NAME_W, one_line(ui::body(l, gib(disk.alloc))), None),
                });
                // Compactar: esparso (sparseVhd) libera com fstrim e o WSL ligado; senão diskpart
                // com o WSL parado.
                let can = d.can_compact(self.wsl_gate());
                let tip = match (disk.sparse, w.running) {
                    (true, true) => t!("Liberar o espaço livre da distro (fstrim)", "Release the distro's free space (fstrim)"),
                    (true, false) => t!("Ligue o WSL para liberar o espaço (disco esparso)", "Turn on WSL to release the space (sparse disk)"),
                    (false, true) => t!("Desligue o WSL para compactar", "Turn off WSL to compact"),
                    (false, false) => t!("Compactar o disco (pede permissão de administrador)", "Compact the disk (asks for administrator permission)"),
                };
                // Só o erro ganha texto; o resultado aparece na própria barra. Botão na largura toda (como os da distro).
                if let (None, Some(e)) = (&d.compacting, &d.compact_error) {
                    // Alinhado ao rótulo "Em uso" do `kv`.
                    let r = Row::new().push(Space::new().width(ui::LIST_LEAD)).push(one_line(ui::caption(l, e.as_str()).color(l.critical()))).spacing(ui::PAD);
                    disk_rows.push(kit::line(r, ui::METRIC_H));
                }
                let row: Element<'_, Msg> = if d.compacting.is_some() {
                    let t = if disk.sparse { t!("Liberando o espaço livre…", "Releasing free space…") } else { t!("Compactando… confirme no aviso", "Compacting… confirm the prompt") };
                    kit::busy(l, t, self.phase(SPIN))
                } else {
                    kit::tip(l, action(l, icons::DISK, t!("Compactar", "Compact"), can.then_some(Msg::Dev(dev::Msg::Compact)), false).width(Length::Fill), tip)
                };
                disk_rows.push(kit::line(row, ui::CONTROL_H + ui::GAP));
            }
        }
        let meta = d.disk.as_ref().filter(|k| k.sparse).map(|_| kit::meta(l, t!("esparso", "sparse")));
        let disk = kit::panel(l, kit::header(l, icons::DISK, t!("Disco", "Disk"), meta, None), disk_rows);
        // Ferramentas da distro.
        let tools: Vec<Element<'_, Msg>> = if !self.wsl_ready() {
            // Sem segundo "Ligar": o botão já está no cartão da distro.
            vec![kit::notice(l, icons::POWER, t!("WSL desligado", "WSL is off"), ui::caption(l, t!("Ligue o WSL para ver as versões.", "Turn on WSL to see the versions.")).into(), None)]
        } else {
            match &d.wsl_tools {
                None => kit::skeleton_rows(l, self.phase(SHINE), 2, ui::METRIC_H),
                Some(t) => tool_grid(l, t, self.grid_cols()),
            }
        };
        let refresh = self.wsl_ready().then(|| refresh_dev(l));
        let tools = kit::panel_ext(l, kit::header(l, icons::WRENCH, t!("Ferramentas", "Tools"), None, refresh), tools, self.stretch);
        vec![distro, disk, tools]
    }

    /// Windows: atalhos (shells detectados, Terminal, editor), Android, ferramentas e variáveis.
    fn dev_windows(&self, l: &Look) -> Vec<Element<'_, Msg>> {
        let d = &self.dev;
        let dm = Msg::Dev;
        // Numa linha só em janela larga; na estreita, 2 por linha (os rótulos não estouram).
        let per_row = if self.grid_cols() == 1 { 2 } else { self.eff.shortcuts.len().max(1) };
        let mut rows: Vec<Element<'_, Msg>> = self.launch_note(l).into_iter().collect();
        for chunk in self.eff.shortcuts.chunks(per_row) {
            let mut terms = Row::new().spacing(ui::GAP).align_y(Alignment::Center);
            for s in chunk {
                let icon = if matches!(s, Shortcut::Editor(_)) { icons::CODE } else { icons::TERMINAL };
                terms = terms.push(action(l, icon, s.label(), Some(Msg::Shortcut(*s)), false).width(Length::Fill));
            }
            // Linha incompleta: a vaga fica vazia (os botões mantêm a largura das outras linhas).
            for _ in chunk.len()..per_row {
                terms = terms.push(Space::new().width(Length::Fill));
            }
            rows.push(kit::line(terms, ui::CONTROL_H + ui::GAP));
        }
        let shortcuts = kit::panel(l, kit::header(l, icons::APPS, t!("Atalhos", "Shortcuts"), None, None), rows);
        let [studio, emulators] = self.android_panels(l);
        let tools: Vec<Element<'_, Msg>> = match &d.win_tools {
            None => kit::skeleton_rows(l, self.phase(SHINE), 2, ui::METRIC_H),
            Some(t) => tool_grid(l, t, self.grid_cols()),
        };
        let tools = kit::panel(l, kit::header(l, icons::WRENCH, t!("Ferramentas", "Tools"), None, Some(refresh_dev(l))), tools);
        let mut vars: Vec<Element<'_, Msg>> = Vec::new();
        match &d.env {
            None => vars.extend(kit::skeleton_rows(l, self.phase(SHINE), 2, ui::METRIC_H)),
            Some(env) => {
                let copied = |v: &str| d.copied.as_ref().is_some_and(|(c, t)| c == v && t.elapsed() < dev::COPIED_FOR);
                for (vi, (k, v)) in env.iter().enumerate() {
                    if k.eq_ignore_ascii_case("PATH") {
                        let n = v.split(';').filter(|p| !p.is_empty()).count();
                        let toggle = kit::tip(
                            l,
                            kit::icon_button(l, if d.path_open { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT }, l.text_secondary(), Some(dm(dev::Msg::TogglePath))),
                            t!("Mostrar entradas", "Show entries"),
                        );
                        vars.push(kv(l, "PATH", NAME_W, one_line(ui::caption(l, fmt(t!("{} entradas", "{} entries"), &[&n]))), Some(Row::new().push(toggle).push(copy_button(l, copied(v), vi, None)).into())));
                        if d.path_open {
                            for (pi, p) in v.split(';').filter(|p| !p.is_empty()).take(64).enumerate() {
                                vars.push(kv(l, "", NAME_W, one_line(ui::caption(l, p)), Some(Row::new().push(Space::new().width(kit::ICON_BUTTON)).push(copy_button(l, copied(p), vi, Some(pi))).into())));
                            }
                        }
                    } else {
                        // Copiar sempre na última coluna (o PATH tem também o expandir antes).
                        vars.push(kv(l, k.as_str(), NAME_W, one_line(ui::caption(l, v.as_str())), Some(Row::new().push(Space::new().width(kit::ICON_BUTTON)).push(copy_button(l, copied(v), vi, None)).into())));
                    }
                }
            }
        }
        let vars = kit::panel_ext(l, kit::header(l, icons::LIST, t!("Variáveis", "Variables"), None, None), vars, self.stretch);
        // Quem não usa Android não vê os cartões dele (nem aviso de "não encontrado").
        if self.no_android() { vec![shortcuts, tools, vars] } else { vec![shortcuts, studio, emulators, tools, vars] }
    }

    /// Linha de um agente no painel Agentes: "Registrar" o MCP (com o resultado ao lado). Claude Code sempre
    /// (com o aviso se faltar); Codex só se encontrado.
    fn agent_row(&self, l: &Look, kind: agents::Kind, port: u16) -> Option<Element<'_, Msg>> {
        let o = &self.options;
        let exe = match kind {
            agents::Kind::Claude => o.claude.as_ref(),
            agents::Kind::Codex => o.codex.as_ref(),
        };
        let control: Element<'_, Msg> = match (exe, o.registering) {
            (None, _) if kind == agents::Kind::Codex => return None,
            (None, _) if o.loading => one_line(ui::caption(l, t!("Procurando o claude.exe…", "Looking for claude.exe…")).color(l.text_secondary())),
            (None, _) => one_line(ui::caption(l, t!("claude.exe não encontrado", "claude.exe not found")).color(l.text_secondary())),
            (Some(exe), busy) => {
                // Um registro por vez (os dois CLIs mexem em arquivos do usuário).
                let press = busy.is_none().then(|| Msg::Options(options::Msg::RegisterMcp(kind, exe.clone(), port)));
                let done = matches!(o.registered[options::kind_index(kind)], Some(Ok(())));
                let label = if busy == Some(kind) {
                    t!("Registrando…", "Registering…")
                } else if done {
                    t!("Registrar de novo", "Register again")
                } else {
                    t!("Registrar", "Register")
                };
                // Neutro (não é a ação principal da tela); largura fixa em todos os rótulos (o botão não muda de tamanho).
                let b = action(l, icons::ADD, label, press, false).width(REGISTER_W);
                // Ilha estreita: só o ícone do resultado, com o texto na dica (o botão nunca aperta).
                let narrow = self.width > 0.0 && self.width < REGISTER_NOTE_MIN;
                let icon = |i, c| container(icons::icon(i, ui::ICON, c)).center_x(kit::ICON_BUTTON).center_y(ui::CONTROL_H);
                let note: Option<Element<'_, Msg>> = match &o.registered[options::kind_index(kind)] {
                    Some(Ok(())) if narrow => Some(kit::tip(l, icon(icons::CHECK, l.accent), t!("Registrado", "Registered"))),
                    Some(Ok(())) => Some(kit::status(l, l.accent, t!("Registrado", "Registered"))),
                    Some(Err(e)) if narrow => Some(kit::tip(l, icon(icons::WARNING, l.critical()), e.as_str())),
                    // Cortado na linha; o texto inteiro na dica.
                    Some(Err(e)) => Some(kit::tip(l, kit::status(l, l.critical(), cut(e, register_note_chars(self.width))), e.as_str())),
                    None => None,
                };
                // O resultado fica com o que sobra; botão com largura própria.
                let note = container(note.unwrap_or_else(|| Space::new().into())).align_right(Length::Fill).clip(true);
                return Some(option_row_fill(l, kind.name(), Row::new().push(note).push(b).spacing(ui::GAP).align_y(Alignment::Center).into()));
            }
        };
        Some(option_row(l, kind.name(), control))
    }

    /// Painéis da aba Opções.
    pub(crate) fn options_view(&self, l: &Look) -> Vec<Element<'_, Msg>> {
        let o = &self.options;
        let om = Msg::Options;
        let set = move |c: Change| om(options::Msg::Set(c));
        let mut panels = Vec::new();
        // Geral.
        let status = match (&o.error, o.saving) {
            (Some(e), _) => Some(kit::status(l, l.critical(), e.chars().take(60).collect::<String>())),
            (None, true) => Some(kit::status(l, l.caution(), t!("Salvando…", "Saving…"))),
            _ => None,
        };
        let mut geral = vec![option_row(
            l,
            t!("Iniciar com o Windows", "Start with Windows"),
            match o.autostart {
                Some(on) => toggler(on).on_toggle(move |v| om(options::Msg::Autostart(v))).size(20).into(),
                None => ui::caption(l, "…").into(),
            },
        )];
        geral.push(option_row(l, t!("Notificações", "Notifications"), toggler(self.cfg.notify).on_toggle(move |v| set(Change::NiloBool("notify", v))).size(20).into()));
        if let Some((id, monitor)) = &o.ctx.island {
            let mons = [(t!("Principal", "Primary"), "primary"), (t!("Secundário", "Secondary"), "secondary"), (t!("Todos", "All"), "all")];
            let sel = mons.iter().position(|(_, v)| v == monitor).unwrap_or(0);
            let id2 = id.clone();
            geral.push(option_row(l, t!("Monitor desta ilha", "This island's display"), kit::segmented(l, &mons.map(|m| m.0), sel, move |i| set(Change::IslandMonitor(id2.clone(), mons[i].1)))));
        }
        geral.extend(self.update_rows(l));
        // O assistente (WSL, Docker, terminal, agentes) é do app: só a mensagem sai daqui.
        geral.push(option_row(l, t!("Configuração", "Setup"), action(l, icons::SETTINGS, t!("Revisar", "Review"), Some(Msg::OpenSetup), false).width(kit::BUTTON_WIDE_W).into()));
        panels.push(kit::panel(l, kit::header(l, icons::WRENCH, t!("Geral", "General"), status, None), geral));
        // Layout: só os gestos e atalhos (o mapa daqui saiu: pesava a aba).
        let hint = |what: &'static str, how: &'static str| option_row(l, what, ui::caption(l, how).into());
        let hints = vec![
            hint(t!("Redimensionar", "Resize"), t!("Arraste a borda da ilha", "Drag the island's edge")),
            hint(t!("Mover as ilhas", "Move the islands"), "Win+Shift+G"),
            hint(t!("Trazer para a frente", "Bring to front"), "Win+Shift+D"),
        ];
        panels.push(kit::panel(l, kit::header(l, icons::GRID, "Layout", None, None), hints));
        // Agentes: servidor MCP local e o registro em cada agente detectado (Claude Code, Codex).
        let on = o.ctx.mcp.is_some();
        let meta = match &o.ctx.mcp {
            Some(Ok(_)) => Some(kit::status(l, l.accent, t!("Ouvindo", "Listening"))),
            Some(Err(e)) => Some(kit::tip(l, kit::status(l, l.critical(), e.chars().take(40).collect::<String>()), e.as_str())),
            None => Some(kit::status(l, l.text_tertiary(), t!("Desligado", "Off"))),
        };
        let mut agents_rows = vec![option_row(l, t!("Servidor MCP", "MCP server"), toggler(on).on_toggle(move |v| set(Change::McpEnabled(v))).size(20).into())];
        if let Some(Ok(port)) = &o.ctx.mcp {
            let port = *port;
            let url = Row::new()
                .push(one_line(ui::caption(l, options::mcp_url(port))))
                .push(kit::tip(l, kit::icon_button(l, icons::COPY, l.text_secondary(), Some(om(options::Msg::CopyMcp(port)))), t!("Copiar URL", "Copy URL")))
                .spacing(ui::GAP)
                .align_y(Alignment::Center);
            agents_rows.push(option_row_fill(l, t!("Endereço", "Address"), url.into()));
            for kind in agents::Kind::ALL {
                if let Some(row) = self.agent_row(l, kind, port) {
                    agents_rows.push(row);
                }
            }
        }
        panels.push(kit::panel(l, kit::header(l, icons::ROBOT, t!("Agentes", "Agents"), meta, None), agents_rows));
        // WSL e terminais: só o que existe aqui (perfis = do Windows Terminal; distro = com WSL).
        let pick = |opts: Vec<String>, cur: &str, key: &'static str| -> Element<'_, Msg> {
            let selected = opts.iter().find(|p| p.as_str() == cur).cloned();
            kit::select(l, opts, selected, SELECT_W, move |v| set(Change::NiloText(key, v)))
        };
        let wt = matches!(self.eff.terminal, frog_devland_env::Terminal::Wt(_));
        let mut term = Vec::new();
        if self.eff.wsl {
            term.push(option_row(l, t!("Distro do WSL", "WSL distro"), pick(o.distros.clone(), &self.cfg.distro, "distro")));
        }
        if self.eff.wsl && wt {
            term.push(option_row(l, t!("Terminal do WSL", "WSL terminal"), pick(o.profiles.clone(), &self.cfg.terminal_profile, "terminal_profile")));
        }
        if wt {
            let none = t!("(nenhum)", "(none)");
            let mut msys = vec![none.to_owned()];
            msys.extend(o.profiles.iter().cloned());
            let msys_cur = if self.cfg.msys_profile.is_empty() { none } else { self.cfg.msys_profile.as_str() };
            let selected = msys.iter().find(|p| p.as_str() == msys_cur).cloned();
            let msys_pick = kit::select(l, msys, selected, SELECT_W, move |v| set(Change::NiloText("msys_profile", if v == none { String::new() } else { v })));
            term.push(option_row(l, t!("Terminal do MSYS", "MSYS terminal"), msys_pick));
        }
        if !term.is_empty() {
            let title = if self.eff.wsl { t!("WSL e terminais", "WSL and terminals") } else { t!("Terminais", "Terminals") };
            panels.push(kit::panel(l, kit::header(l, icons::TERMINAL, title, None, None), term));
        }
        // Pastas (como estão no arquivo).
        let folder = |path: String, f: Folder, enabled: bool| -> Element<'_, Msg> {
            let txt = if path.is_empty() { t!("não definida", "not set").to_owned() } else { path };
            Row::new()
                .push(one_line(ui::caption(l, txt)))
                .push(kit::tip(l, kit::icon_button(l, icons::FOLDER_OPEN, l.text_secondary(), enabled.then_some(om(options::Msg::Pick(f)))), t!("Escolher pasta", "Choose folder")))
                .spacing(ui::GAP)
                .align_y(Alignment::Center)
                .into()
        };
        let mut pastas = vec![option_row_fill(l, t!("Projetos (Windows)", "Projects (Windows)"), folder(self.raw.projects.clone(), Folder::Windows, true))];
        if self.eff.wsl {
            pastas.push(option_row_fill(l, t!("Projetos (WSL)", "Projects (WSL)"), folder(self.raw.projects_wsl.clone(), Folder::Wsl, self.wsl_ready())));
        }
        // Editor: só com mais de um na máquina.
        if self.eff.editors.len() > 1 {
            let cur = self.eff.editor.as_ref().map(|e| e.kind.name().to_owned());
            let names: Vec<String> = self.eff.editors.iter().map(|e| e.kind.name().to_owned()).collect();
            let kinds: Vec<_> = self.eff.editors.iter().map(|e| e.kind).collect();
            let set_editor = move |v: String| set(Change::NiloText("editor", kinds.iter().find(|k| k.name() == v).map_or("auto", |k| k.key()).into()));
            pastas.push(option_row(l, t!("Abrir projetos com", "Open projects with"), kit::select(l, names, cur, SELECT_W, set_editor)));
        }
        panels.push(kit::panel(l, kit::header(l, icons::FOLDER, t!("Pastas", "Folders"), None, None), pastas));
        // Aparência.
        let modes = [(t!("Sistema", "System"), "system"), (t!("Escuro", "Dark"), "dark"), (t!("Claro", "Light"), "light")];
        let mats = [(t!("Sistema", "System"), "system"), ("Mica", "mica"), (t!("Acrílico", "Acrylic"), "acrylic"), (t!("Sólido", "Solid"), "none")];
        let msel = modes.iter().position(|(_, v)| *v == o.ctx.mode).unwrap_or(0);
        let bsel = mats.iter().position(|(_, v)| *v == o.ctx.backdrop).unwrap_or(0);
        let rends = [("CPU", "cpu"), ("GPU", "gpu")];
        let rsel = rends.iter().position(|(_, v)| *v == o.ctx.renderer).unwrap_or(0);
        let mut aparencia = vec![
            option_row(l, t!("Tema", "Theme"), kit::segmented(l, &modes.map(|m| m.0), msel, move |i| set(Change::Theme("mode", modes[i].1)))),
            option_row(
                l,
                t!("Renderizador", "Renderer"),
                kit::tip(l, kit::segmented(l, &rends.map(|r| r.0), rsel, move |i| set(Change::Theme("renderer", rends[i].1))), t!("CPU: ~25 MB, janela sólida. GPU: Mica/Acrylic, ~180 MB.", "CPU: ~25 MB, solid window. GPU: Mica/Acrylic, ~180 MB.")),
            ),
        ];
        // Mica/Acrylic só existem na GPU (a janela da CPU não tem alpha).
        if !ui::cpu_renderer() {
            aparencia.push(option_row(l, "Material", kit::segmented(l, &mats.map(|m| m.0), bsel, move |i| set(Change::Theme("backdrop", mats[i].1)))));
        }
        // O renderizador só troca ao reiniciar: avisa enquanto a config e a execução divergem.
        let pending = (o.ctx.renderer == "cpu") != ui::cpu_renderer();
        let meta = pending.then(|| kit::status(l, l.caution(), t!("Reinicie para aplicar", "Restart to apply")));
        let open = kit::tip(l, kit::icon_button(l, icons::DOC, l.text_secondary(), Some(om(options::Msg::OpenConfig))), t!("Abrir config.toml", "Open config.toml"));
        panels.push(kit::panel_ext(l, kit::header(l, icons::PALETTE, t!("Aparência", "Appearance"), meta, Some(open)), aparencia, self.stretch));
        panels
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn register_error_says_it_was_cut() {
        assert_eq!(cut("curto", 10), "curto");
        assert_eq!(cut("sem permissão de escrita", 14), "sem permissão…");
        assert_eq!(cut("linha 1\nlinha 2", 40), "linha 1…", "o resto fica na dica");
        assert!(register_note_chars(480.0) >= 8 && register_note_chars(480.0) < register_note_chars(900.0));
        assert_eq!(register_note_chars(0.0), 40, "largura ainda desconhecida");
    }
}
