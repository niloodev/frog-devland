//! View da aba Limpeza: Disco C:, Caches, Caches de pacotes, Docker, Emuladores e Claude Code, no padrão de painéis.
use crate::cleanup::{self, GROUPS, Job, PACKS};
use crate::general::action;
use crate::hold::{self, Target};
use crate::{Msg, Nilo, SHINE, SPIN, frac, gib};
use frog_devland_i18n::{fmt, t};
use frog_devland_ui::{self as ui, Look, icons, kit};
use iced::widget::text::Wrapping;
use iced::widget::{Row, Space, container};
use iced::{Alignment, Element, Length};

/// Coluna dos valores (GB), alinhada à direita em todos os painéis.
const VALUE_W: f32 = ui::METRIC_VALUE_W;

fn one_line<'a>(t: iced::widget::Text<'a>) -> Element<'a, Msg> {
    container(t.wrapping(Wrapping::None)).width(Length::Fill).clip(true).into()
}

/// Linha "rótulo … valor" (28): rótulo secundário, valor na coluna da direita e a coluna de ação
/// (vazia sem ação): os valores ficam alinhados entre os painéis.
fn size_row<'a>(l: &Look, label: &'a str, value: Element<'a, Msg>, trailing: Option<Element<'a, Msg>>) -> Element<'a, Msg> {
    let r = Row::new()
        .push(Space::new().width(ui::LIST_LEAD))
        .push(one_line(ui::body(l, label).color(l.text_secondary())))
        .push(container(value).width(VALUE_W).align_right(VALUE_W))
        .push(trailing.unwrap_or_else(|| Space::new().width(kit::ICON_BUTTON).into()))
        .spacing(ui::PAD)
        .align_y(Alignment::Center);
    kit::line(r, ui::METRIC_H)
}

fn value<'a>(l: &Look, s: String) -> Element<'a, Msg> {
    ui::body(l, s).wrapping(Wrapping::None).into()
}

/// Legenda alinhada ao texto das linhas.
fn note(t: iced::widget::Text<'_>) -> Element<'_, Msg> {
    kit::line(Row::new().push(Space::new().width(ui::LIST_LEAD)).push(one_line(t)).spacing(ui::PAD), ui::METRIC_H)
}

fn refresh<'a>(l: &Look) -> Element<'a, Msg> {
    kit::tip(l, kit::icon_button(l, icons::REFRESH, l.text_secondary(), Some(Msg::Cleanup(cleanup::Msg::Refresh))), t!("Atualizar", "Refresh"))
}

impl Nilo {
    pub(crate) fn cleanup_view(&self, l: &Look) -> Vec<Element<'_, Msg>> {
        let c = &self.cleanup;
        let job = c.job.as_ref();
        let hold_btn = |t: Target, label: &'static str, tip: &'static str| -> Element<'_, Msg> {
            let p = hold::progress(self.hold.as_ref(), &t);
            kit::line(kit::tip(l, hold::wide(l, icons::DELETE, label, p, Msg::HoldStart(t), Msg::HoldEnd), tip), ui::CONTROL_H + ui::GAP)
        };
        let busy_line = |label: &'static str| kit::line(kit::busy(l, label, self.phase(SPIN)), ui::CONTROL_H + ui::GAP);
        let retry = || Some(action(l, icons::REFRESH, t!("Tentar de novo", "Try again"), Some(Msg::Cleanup(cleanup::Msg::Refresh)), false).width(kit::BUTTON_WIDE_W).into());

        // Disco C:: livre × total (cor pelo nível, como a Memória) e o último ganho.
        let mut disk: Vec<Element<'_, Msg>> = Vec::new();
        match c.space {
            Some((free, total)) => {
                let f = frac(total.saturating_sub(free), total);
                let r = Row::new()
                    .push(Space::new().width(ui::LIST_LEAD))
                    .push(ui::body(l, fmt(t!("{} livres de {}", "{} free of {}"), &[&gib(free), &gib(total)])).wrapping(Wrapping::None))
                    .push(container(ui::meter(l, f, l.level(f))).width(Length::Fill).center_y(ui::METRIC_H))
                    .spacing(ui::PAD)
                    .align_y(Alignment::Center);
                disk.push(kit::line(r, ui::METRIC_H));
            }
            None => disk.extend(kit::skeleton_rows(l, self.phase(SHINE), 1, ui::METRIC_H)),
        }
        if let Some(t) = &c.last_text {
            disk.push(note(ui::caption(l, t.as_str())));
        }
        if let Some(e) = c.error.as_ref().filter(|_| !c.pack_error) {
            disk.push(note(ui::caption(l, e.as_str()).color(l.critical())));
        }
        let disk = kit::panel(l, kit::header(l, icons::DISK, c.disk_title(), None, Some(refresh(l))), disk);

        // Caches: o que dá para apagar por grupo e "segure para limpar".
        let mut caches: Vec<Element<'_, Msg>> = Vec::new();
        let meta = c.caches.as_ref().map(|v| kit::meta(l, gib(v.iter().sum())));
        match &c.caches {
            None => caches.extend(kit::skeleton_rows(l, self.phase(SHINE), GROUPS.len(), ui::METRIC_H)),
            Some(v) => caches.extend(GROUPS.iter().zip(v).map(|(g, b)| size_row(l, g.name(), value(l, gib(*b)), None))),
        }
        caches.push(if job == Some(&Job::Caches) {
            busy_line(t!("Limpando os caches…", "Clearing the caches…"))
        } else {
            hold_btn(
                Target::Caches,
                t!("Segure para limpar os caches", "Hold to clear the caches"),
                t!("Apaga o conteúdo dessas pastas (Temp: só o que tem mais de 1 dia; o que estiver em uso fica)", "Deletes what's in these folders (Temp: only items older than 1 day; anything in use stays)"),
            )
        });
        let caches = kit::panel(l, kit::header(l, icons::FOLDER, "Caches", meta, None), caches);

        // Caches de pacotes: só os que existem aqui; cada um com o próprio segurar.
        let packs = c.packs.as_ref().filter(|v| !v.is_empty()).map(|list| {
            let mut rows: Vec<Element<'_, Msg>> = list
                .iter()
                .map(|&(i, size)| {
                    let name = PACKS[i].name;
                    let (v, act): (Element<'_, Msg>, Element<'_, Msg>) = if job == Some(&Job::Pack(i)) {
                        (kit::busy(l, t!("Apagando…", "Deleting…"), self.phase(SPIN)), Space::new().width(kit::ICON_BUTTON).into())
                    } else if let (Some(b), Some(_)) = (size, job) {
                        let off = kit::icon_button(l, icons::DELETE, l.text_secondary(), None);
                        (value(l, gib(b)), kit::tip(l, off, t!("Espere a limpeza atual terminar", "Wait for the current cleanup to finish")))
                    } else if let Some(0) = size {
                        (value(l, gib(0)), Space::new().width(kit::ICON_BUTTON).into())
                    } else if let Some(b) = size {
                        let t = Target::Pack(i);
                        let p = hold::progress(self.hold.as_ref(), &t);
                        (value(l, gib(b)), hold::icon(l, icons::DELETE, t!("Segure para apagar (os pacotes são baixados de novo quando precisar)", "Hold to delete (packages are downloaded again when needed)"), p, Msg::HoldStart(t), Msg::HoldEnd))
                    } else {
                        (ui::caption(l, t!("Medindo…", "Measuring…")).into(), Space::new().width(kit::ICON_BUTTON).into())
                    };
                    size_row(l, name, v, Some(act))
                })
                .collect();
            if let Some(e) = c.error.as_ref().filter(|_| c.pack_error) {
                rows.push(crate::general::error_line(l, e));
            }
            let meta = list.iter().map(|(_, b)| *b).sum::<Option<u64>>().map(|b| kit::meta(l, gib(b)));
            kit::panel(l, kit::header(l, icons::APPS, t!("Caches de pacotes", "Package caches"), meta, None), rows)
        });

        // Docker: `system df` e limpar imagens soltas + cache de build (some sem Docker na máquina).
        let docker_body: Vec<Element<'_, Msg>> = if self.env.is_none() {
            // Ambiente ainda não lido: carregando (nada de "WSL desligado" que depois some).
            kit::skeleton_rows(l, self.phase(SHINE), 3, ui::METRIC_H)
        } else if !self.docker_ready() {
            vec![self.wsl_notice(l, t!("Ligue para ver o uso do Docker.", "Turn it on to see Docker's usage."))]
        } else {
            match &c.docker {
                None => kit::skeleton_rows(l, self.phase(SHINE), 3, ui::METRIC_H),
                Some(Err(e)) => vec![kit::notice(l, icons::WARNING, fmt(t!("Não deu para ler o {}", "Couldn't read {}"), &[&self.engine_name()]), ui::caption(l, e.as_str()).into(), retry())],
                Some(Ok(rows)) => {
                    let mut v: Vec<Element<'_, Msg>> = rows.iter().map(|r| size_row(l, r.kind, value(l, r.size.clone()), None)).collect();
                    if rows.is_empty() {
                        v.push(note(ui::caption(l, t!("Esta versão não informa os tamanhos.", "This version doesn't report sizes."))));
                    }
                    v.push(if job == Some(&Job::Prune) {
                        busy_line(t!("Limpando as imagens…", "Cleaning the images…"))
                    } else if self.eff.docker_cmd.as_ref().is_some_and(|c| c.engine == frog_devland_env::Engine::Podman) {
                        // O Podman não tem um cache de build à parte.
                        hold_btn(Target::Prune, t!("Segure para limpar imagens soltas", "Hold to clear dangling images"), t!("Imagens sem tag (containers e volumes ficam)", "Untagged images (containers and volumes stay)"))
                    } else {
                        hold_btn(
                            Target::Prune,
                            t!("Segure para limpar imagens soltas e build", "Hold to clear dangling images and build cache"),
                            t!("Imagens sem tag e cache de build (containers e volumes ficam)", "Untagged images and build cache (containers and volumes stay)"),
                        )
                    });
                    v
                }
            }
        };
        let docker = kit::panel(l, kit::header(l, icons::PACKAGE, self.engine_name(), None, None), docker_body);

        // Emuladores: tamanho e wipe (só parados).
        let emus: Vec<Element<'_, Msg>> = match (self.android.env.as_ref(), &c.avds) {
            (Some(e), _) if !e.sdk && e.avds.as_ref().is_ok_and(Vec::is_empty) => {
                vec![kit::notice(l, icons::WARNING, t!("Android SDK não encontrado", "Android SDK not found"), ui::caption(l, t!("Informe a pasta em android_sdk.", "Set the folder in android_sdk.")).into(), Some(crate::general::open_config(l)))]
            }
            (Some(crate::android::Env { avds: Err(err), .. }), _) => vec![kit::notice(l, icons::WARNING, t!("Não deu para ler os emuladores", "Couldn't read the emulators"), ui::caption(l, err.as_str()).into(), None)],
            (Some(crate::android::Env { avds: Ok(list), .. }), _) if list.is_empty() => {
                vec![kit::notice(l, icons::INFO, t!("Nenhum emulador", "No emulators"), ui::caption(l, t!("Crie um no Device Manager do Studio.", "Create one in Studio's Device Manager.")).into(), None)]
            }
            (Some(crate::android::Env { avds: Ok(list), .. }), Some(sizes)) => list
                .iter()
                .map(|a| {
                    let size = sizes.iter().find(|(n, _)| *n == a.name).map_or(0, |(_, b)| *b);
                    let on = self.android.running.iter().any(|r| r.name == a.name);
                    let wiping = matches!(job, Some(Job::Wipe(n)) if *n == a.name);
                    let (v, act): (Element<'_, Msg>, Element<'_, Msg>) = if wiping {
                        (kit::busy(l, t!("Apagando…", "Deleting…"), self.phase(SPIN)), Space::new().width(kit::ICON_BUTTON).into())
                    } else if on {
                        (value(l, gib(size)), kit::tip(l, kit::icon_button(l, icons::DELETE, l.text_secondary(), None), t!("Desligue o emulador para apagar os dados", "Turn off the emulator to wipe its data")))
                    } else {
                        let t = Target::Wipe(a.name.clone());
                        let p = hold::progress(self.hold.as_ref(), &t);
                        (value(l, gib(size)), hold::icon(l, icons::DELETE, t!("Segure para apagar os dados (wipe data)", "Hold to wipe data"), p, Msg::HoldStart(t), Msg::HoldEnd))
                    };
                    size_row(l, a.display.as_str(), v, Some(act))
                })
                .collect(),
            _ => kit::skeleton_rows(l, self.phase(SHINE), 2, ui::METRIC_H),
        };
        let emus = kit::panel(l, kit::header(l, icons::DEVICES, t!("Emuladores", "Emulators"), None, None), emus);

        // Claude Code: o resto (AppData órfão, WSL, serviços) com conversa e confirmação.
        let mut claude_body = vec![note(ui::caption(l, t!("AppData órfão, WSL e serviços, com confirmação a cada passo", "Orphaned AppData, WSL and services, confirming each step")))];
        claude_body.push(if c.caches.is_none() && c.claude.is_none() {
            // Ainda procurando o `claude.exe` (lido junto com o resto).
            kit::line(kit::skeleton(l, self.phase(SHINE), Length::Fill, ui::CONTROL_H), ui::CONTROL_H + ui::GAP)
        } else if c.claude.is_none() {
            kit::notice(l, icons::WARNING, t!("claude.exe não encontrado", "claude.exe not found"), ui::caption(l, t!("Instale o Claude Code ou informe o caminho em claude.", "Install Claude Code or set its path in claude.")).into(), Some(crate::general::open_config(l)))
        } else if c.opening {
            busy_line(t!("Abrindo o Claude Code…", "Opening Claude Code…"))
        } else {
            let (label, tip) = if self.wooglet {
                (t!("Pedir ao Wooglet", "Ask Wooglet"), t!("Manda /limpeza-pc para o Wooglet (Swamp Land)", "Sends /limpeza-pc to Wooglet (Swamp Land)"))
            } else {
                (t!("Limpar com o Claude", "Clean up with Claude"), t!("Abre o Claude Code com /limpeza-pc", "Opens Claude Code with /limpeza-pc"))
            };
            kit::line(kit::tip(l, action(l, icons::ROBOT, label, Some(Msg::Cleanup(cleanup::Msg::Claude)), true).width(Length::Fill), tip), ui::CONTROL_H + ui::GAP)
        });
        if c.skill_kept {
            claude_body.push(kit::tip(
                l,
                note(ui::caption(l, t!("A skill que você editou ficou; a nova está em SKILL.md.novo", "Your edited skill stayed; the new one is in SKILL.md.novo"))),
                r"%LOCALAPPDATA%\frog-devland\claude\.claude\skills\limpeza-pc",
            ));
        }
        if let Some(e) = &c.claude_error {
            // Texto inteiro na dica (a linha corta em janela estreita).
            claude_body.push(kit::tip(l, note(ui::caption(l, e.as_str()).color(l.critical())), e.as_str()));
        }
        let claude = kit::panel_ext(l, kit::header(l, icons::ROBOT, "Claude Code", None, None), claude_body, self.stretch);
        // Sem Docker (nenhum, ou o da distro não instalado): o cartão sai.
        let no_docker = (self.env.is_some() && self.eff.docker_cmd.is_none()) || self.docker.state == crate::docker::State::Failed(crate::docker::Error::Missing);
        // Sem Android nesta máquina: o cartão dos emuladores sai.
        let mut v = vec![disk, caches];
        v.extend(packs);
        if !no_docker {
            v.push(docker);
        }
        if !self.no_android() {
            v.push(emus);
        }
        v.push(claude);
        v
    }
}
