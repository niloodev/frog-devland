//! View da aba Limpeza: Disco C:, Caches, Docker, Emuladores e Claude Code, no padrão de painéis.
use crate::cleanup::{self, GROUPS, Job};
use crate::general::action;
use crate::hold::{self, Target};
use crate::{Msg, Nilo, SHINE, SPIN, frac, gib};
use frog_devland_ui::{self as ui, Look, icons, kit};
use iced::widget::text::Wrapping;
use iced::widget::{Row, Space, container};
use iced::{Alignment, Element, Length};

/// Coluna dos valores (GB), alinhada à direita em todos os painéis.
const VALUE_W: f32 = 168.0;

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
    kit::tip(l, kit::icon_button(l, icons::REFRESH, l.text_secondary(), Some(Msg::Cleanup(cleanup::Msg::Refresh))), "Atualizar")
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
        let retry = || Some(action(l, icons::REFRESH, "Tentar de novo", Some(Msg::Cleanup(cleanup::Msg::Refresh)), false).width(kit::BUTTON_WIDE_W).into());

        // Disco C:: livre × total (cor pelo nível, como a Memória) e o último ganho.
        let mut disk: Vec<Element<'_, Msg>> = Vec::new();
        match c.space {
            Some((free, total)) => {
                let f = frac(total.saturating_sub(free), total);
                let r = Row::new()
                    .push(Space::new().width(ui::LIST_LEAD))
                    .push(ui::body(l, format!("{} livres de {}", gib(free), gib(total))).wrapping(Wrapping::None))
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
        if let Some(e) = &c.error {
            disk.push(note(ui::caption(l, e.as_str()).color(l.critical())));
        }
        let disk = kit::panel(l, kit::header(l, icons::DISK, "Disco C:", None, Some(refresh(l))), disk);

        // Caches: o que dá para apagar por grupo e "segure para limpar".
        let mut caches: Vec<Element<'_, Msg>> = Vec::new();
        let meta = c.caches.as_ref().map(|v| kit::meta(l, gib(v.iter().sum())));
        match &c.caches {
            None => caches.extend(kit::skeleton_rows(l, self.phase(SHINE), GROUPS.len(), ui::METRIC_H)),
            Some(v) => caches.extend(GROUPS.iter().zip(v).map(|(g, b)| size_row(l, g.label, value(l, gib(*b)), None))),
        }
        caches.push(if job == Some(&Job::Caches) {
            busy_line("Limpando os caches…")
        } else {
            hold_btn(Target::Caches, "Segure para limpar os caches", "Apaga o conteúdo dessas pastas (Temp: só o que tem mais de 1 dia; o que estiver em uso fica)")
        });
        let caches = kit::panel(l, kit::header(l, icons::FOLDER, "Caches", meta, None), caches);

        // Docker: `system df` e limpar imagens soltas + cache de build.
        let docker_body: Vec<Element<'_, Msg>> = if !self.wsl_ready() {
            vec![self.wsl_notice(l, "Ligue para ver o uso do Docker.")]
        } else {
            match &c.docker {
                None => kit::skeleton_rows(l, self.phase(SHINE), 3, ui::METRIC_H),
                Some(Err(e)) => vec![kit::notice(l, icons::WARNING, "Não deu para ler o Docker", ui::caption(l, e.as_str()).into(), retry())],
                Some(Ok(rows)) => {
                    let mut v: Vec<Element<'_, Msg>> = rows.iter().map(|r| size_row(l, r.kind, value(l, r.size.clone()), None)).collect();
                    v.push(if job == Some(&Job::Prune) {
                        busy_line("Limpando o Docker…")
                    } else {
                        hold_btn(Target::Prune, "Segure para limpar imagens soltas e build", "Imagens sem tag e cache de build (containers e volumes ficam)")
                    });
                    v
                }
            }
        };
        let docker = kit::panel(l, kit::header(l, icons::PACKAGE, "Docker", None, None), docker_body);

        // Emuladores: tamanho e wipe (só parados).
        let emus: Vec<Element<'_, Msg>> = match (self.android.env.as_ref(), &c.avds) {
            (Some(e), _) if !e.sdk && e.avds.as_ref().is_ok_and(Vec::is_empty) => {
                vec![kit::notice(l, icons::WARNING, "Android SDK não encontrado", ui::caption(l, "Informe a pasta em android_sdk.").into(), Some(crate::general::open_config(l)))]
            }
            (Some(crate::android::Env { avds: Err(err), .. }), _) => vec![kit::notice(l, icons::WARNING, "Não deu para ler os emuladores", ui::caption(l, err.as_str()).into(), None)],
            (Some(crate::android::Env { avds: Ok(list), .. }), _) if list.is_empty() => {
                vec![kit::notice(l, icons::INFO, "Nenhum emulador", ui::caption(l, "Crie um no Device Manager do Studio.").into(), None)]
            }
            (Some(crate::android::Env { avds: Ok(list), .. }), Some(sizes)) => list
                .iter()
                .map(|a| {
                    let size = sizes.iter().find(|(n, _)| *n == a.name).map_or(0, |(_, b)| *b);
                    let on = self.android.running.iter().any(|r| r.name == a.name);
                    let wiping = matches!(job, Some(Job::Wipe(n)) if *n == a.name);
                    let (v, act): (Element<'_, Msg>, Element<'_, Msg>) = if wiping {
                        (kit::busy(l, "Apagando…", self.phase(SPIN)), Space::new().width(kit::ICON_BUTTON).into())
                    } else if on {
                        (value(l, gib(size)), kit::tip(l, kit::icon_button(l, icons::DELETE, l.text_secondary(), None), "Desligue o emulador para apagar os dados"))
                    } else {
                        let t = Target::Wipe(a.name.clone());
                        let p = hold::progress(self.hold.as_ref(), &t);
                        (value(l, gib(size)), hold::icon(l, icons::DELETE, "Segure para apagar os dados (wipe data)", p, Msg::HoldStart(t), Msg::HoldEnd))
                    };
                    size_row(l, a.display.as_str(), v, Some(act))
                })
                .collect(),
            _ => kit::skeleton_rows(l, self.phase(SHINE), 2, ui::METRIC_H),
        };
        let emus = kit::panel(l, kit::header(l, icons::DEVICES, "Emuladores", None, None), emus);

        // Claude Code: o resto (AppData órfão, WSL, serviços) com conversa e confirmação.
        let mut claude_body = vec![note(ui::caption(l, "AppData órfão, WSL e serviços, com confirmação a cada passo"))];
        claude_body.push(if c.caches.is_none() && c.claude.is_none() {
            // Ainda procurando o `claude.exe` (lido junto com o resto).
            kit::line(kit::skeleton(l, self.phase(SHINE), Length::Fill, ui::CONTROL_H), ui::CONTROL_H + ui::GAP)
        } else if c.claude.is_none() {
            kit::notice(l, icons::WARNING, "claude.exe não encontrado", ui::caption(l, "Instale o Claude Code ou informe o caminho em claude.").into(), Some(crate::general::open_config(l)))
        } else if c.opening {
            busy_line("Abrindo o Claude Code…")
        } else {
            let (label, tip) = if self.wooglet { ("Pedir ao Wooglet", "Manda /limpeza-pc para o Wooglet (Swamp Land)") } else { ("Limpar com o Claude", "Abre o Claude Code com /limpeza-pc") };
            kit::line(kit::tip(l, action(l, icons::ROBOT, label, Some(Msg::Cleanup(cleanup::Msg::Claude)), true).width(Length::Fill), tip), ui::CONTROL_H + ui::GAP)
        });
        if let Some(e) = &c.claude_error {
            // Texto inteiro na dica (a linha corta em janela estreita).
            claude_body.push(kit::tip(l, note(ui::caption(l, e.as_str()).color(l.critical())), e.as_str()));
        }
        let claude = kit::panel_ext(l, kit::header(l, icons::ROBOT, "Claude Code", None, None), claude_body, self.stretch);
        vec![disk, caches, docker, emus, claude]
    }
}
