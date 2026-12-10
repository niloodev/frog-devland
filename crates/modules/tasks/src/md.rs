//! Descrição renderizada: `iced::widget::markdown` com os tokens do Fluent e imagens locais
//! (`img/<n>.png`, decodificadas em `devland-io`; carregando = bloco cinza).
use crate::Msg;
use frog_devland_ui::{self as ui, Look};
use iced::widget::markdown::{self, Settings, Style, Viewer};
use iced::widget::{Space, container, image};
use iced::{Background, Border, Color, Element, Length, Padding, Pixels};
use std::collections::HashMap;

/// Visualizador com as imagens já decodificadas.
pub struct Md<'a> {
    /// `img/<n>.png` → imagem.
    pub images: &'a HashMap<String, image::Handle>,
    /// Fundo do bloco de imagem carregando.
    pub track: Color,
}

impl<'a> Viewer<'a, Msg> for Md<'a> {
    fn on_link_click(url: markdown::Uri) -> Msg {
        Msg::Link(url)
    }

    fn image(&self, _: Settings, url: &'a markdown::Uri, _: &'a str, _: &markdown::Text) -> Element<'a, Msg> {
        let key = url.trim_start_matches("./").to_owned();
        match self.images.get(&key) {
            Some(h) => container(image(h.clone()).width(Length::Shrink).content_fit(iced::ContentFit::ScaleDown).border_radius(ui::RADIUS_CARD)).width(Length::Fill).into(),
            None => {
                let c = self.track;
                container(Space::new().width(Length::Fill).height(120)).style(move |_| container::Style { background: Some(Background::Color(c)), border: Border { radius: ui::RADIUS_CARD.into(), ..Border::default() }, ..Default::default() }).into()
            }
        }
    }
}

/// Configuração do Markdown com os tokens (Segoe UI Variable, destaque nos links).
pub fn settings(l: &Look) -> Settings {
    let mut s = Settings::with_text_size(Pixels(ui::BODY.0), Style {
        font: ui::FONT,
        inline_code_padding: Padding { top: 0.0, right: 4.0, bottom: 0.0, left: 4.0 },
        inline_code_highlight: markdown::Highlight { background: Background::Color(l.track()), border: Border { radius: 4.0.into(), ..Border::default() } },
        inline_code_color: l.text(),
        inline_code_font: iced::Font::with_name("Cascadia Mono"),
        code_block_font: iced::Font::with_name("Cascadia Mono"),
        link_color: l.accent,
    });
    // Rampa do Fluent: abaixo do `TITLE` (28) do painel.
    s.h1_size = Pixels(ui::SUBTITLE.0);
    s.h2_size = Pixels(18.0);
    s.h3_size = Pixels(16.0);
    s.h4_size = Pixels(ui::BODY.0);
    s.h5_size = Pixels(ui::BODY.0);
    s.h6_size = Pixels(ui::BODY.0);
    s.code_size = Pixels(ui::CAPTION.0 + 1.0);
    s.spacing = Pixels(ui::GAP + ui::SPACE_XS);
    s
}
