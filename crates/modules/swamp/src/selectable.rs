//! Falas selecionáveis: o texto do iced não se seleciona, então cada fala vira um `text_editor` só de leitura
//! (arrastar, duplo clique, Ctrl+A, Ctrl+C; Ctrl+clique abre o link). O Markdown do Wooglet vira "Markdown leve": texto corrido com
//! negrito, itálico, código em Cascadia Mono e links coloridos, aplicados por um `Highlighter` por linha.
//! Tabelas e títulos ficam simples (título = negrito; célula separada por " · ").
use iced::advanced::text::Highlighter;
use iced::advanced::text::highlighter::Format;
use iced::widget::text_editor::{self, Content};
use iced::{Font, Theme};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use std::ops::Range;
use std::sync::Arc;

/// Fonte de código (falas e plano).
pub const MONO: Font = Font::with_name("Cascadia Mono");

/// Estilo de um trecho.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Bold,
    Italic,
    Mono,
    Link,
}

/// Marcas de uma linha (faixas em bytes dentro dela).
pub type LineMarks = Vec<(Range<usize>, Mark)>;

/// Marcas por linha (faixas em bytes dentro da linha), compartilhadas com o `Highlighter`.
#[derive(Debug, Clone, Default)]
pub struct Marks(Arc<Vec<LineMarks>>);

// Identidade, não conteúdo: o iced compara as settings do `Highlighter` a cada layout; uma `Sel` nova traz um
// `Arc` novo (repinta), a mesma não repinta (comparar o conteúdo custaria a cada quadro).
impl PartialEq for Marks {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// Uma fala pronta para selecionar.
pub struct Sel {
    pub content: Content,
    pub marks: Marks,
    /// Largura natural (a linha mais longa, nas fontes do editor), medida uma vez: o editor sozinho ocuparia
    /// a largura toda.
    pub natural: f32,
    /// Links do Markdown: faixa em bytes no texto inteiro e destino.
    links: Links,
    /// Texto de origem da fala do usuário (para saber se o índice ainda é a mesma fala, sem refazer nada).
    src: String,
}

impl Sel {
    /// Texto simples (fala do usuário).
    pub fn plain(text: &str) -> Self {
        let flat = clean(text);
        let flat = flat.trim_end();
        let natural = measure(&[(flat.to_owned(), None)]);
        Self { content: Content::with_text(flat), marks: Marks::default(), natural, links: Links::new(), src: text.to_owned() }
    }

    /// Foi feita deste texto de usuário (para não refazer a que já está certa). Falas do Wooglet não têm origem.
    pub fn same_source(&self, text: &str) -> bool {
        self.src == text
    }

    /// Markdown do Wooglet, achatado.
    pub fn markdown(md: &str) -> Self {
        let (flat, marks, links) = flatten(&clean(md));
        let natural = measure(&pieces(&flat, &marks));
        Self { content: Content::with_text(&flat), marks, natural, links, src: String::new() }
    }

    /// Ação do editor: só seleção e movimento (editar não existe numa fala).
    pub fn perform(&mut self, a: text_editor::Action) {
        if !matches!(a, text_editor::Action::Edit(_)) {
            self.content.perform(a);
        }
    }

    /// Endereço sob o cursor de texto (logo depois de um clique): o destino do link ou uma URL escrita na fala.
    pub fn url_at_cursor(&self) -> Option<String> {
        let at = self.content.cursor().position;
        url_at(&self.content.text(), &self.links, at.line, at.column)
    }
}

/// Links de uma fala: faixa em bytes no texto e destino.
pub type Links = Vec<(Range<usize>, String)>;

/// URL na linha `line`, byte `col`: a do link que cobre o ponto ou a palavra `http(s)://` em volta dele. O fim
/// da faixa não conta (o clique no vazio depois do texto cai ali). Destino com invisível não vale. Puro.
pub fn url_at(text: &str, links: &Links, line: usize, col: usize) -> Option<String> {
    let start: usize = text.split('\n').take(line).map(|l| l.len() + 1).sum();
    let row = text.split('\n').nth(line)?;
    let at = start + col;
    let url = if let Some((_, u)) = links.iter().find(|(r, _)| r.contains(&at)) {
        u.as_str()
    } else {
        let (a, b) = (row.get(..col)?, row.get(col..)?);
        let edge = |c: char| c.is_whitespace() || matches!(c, '(' | ')' | '<' | '>' | '"' | '\'' | '`');
        let (s, e) = (a.rfind(edge).map_or(0, |i| i + a[i..].chars().next().map_or(1, char::len_utf8)), col + b.find(edge).unwrap_or(b.len()));
        let word = row[s..e].trim_end_matches(['.', ',', ';', ':', '!', '?']);
        if col >= s + word.len() {
            return None;
        }
        word
    };
    (frog_devland_win::launch::web_url_ok(url) && crate::chat::visible(url).0 == url).then(|| url.to_owned())
}

/// Largura da linha mais longa dos pedaços, sem quebrar (o mesmo motor de texto do editor).
fn measure(pieces: &[(String, Option<Mark>)]) -> f32 {
    use iced::advanced::text::{Alignment, LineHeight, Paragraph as _, Shaping, Span, Text, Wrapping};
    type P = <iced::Renderer as iced::advanced::text::Renderer>::Paragraph;
    let spans: Vec<Span<'_, (), Font>> = pieces.iter().map(|(t, m)| Span::new(t.as_str()).font(font_of(*m))).collect();
    let p = P::with_spans(Text {
        content: spans.as_slice(),
        bounds: iced::Size::INFINITE,
        size: iced::Pixels(frog_devland_ui::BODY.0),
        line_height: LineHeight::Absolute(frog_devland_ui::BODY.1.into()),
        font: frog_devland_ui::FONT,
        align_x: Alignment::Default,
        align_y: iced::alignment::Vertical::Top,
        shaping: Shaping::Advanced,
        wrapping: Wrapping::None,
    });
    p.min_width()
}

/// Teto do que vai para o editor (uma fala enorme não trava a ilha; o resto vira "…").
pub const MAX_SEL: usize = 32 * 1024;

/// Texto do agente pronto para mostrar e copiar: quebras `\r` viram `\n`, invisíveis e bidi aparecem escapados
/// (como nos cartões: o que se copia é o que se vê) e o tamanho tem teto. Puro.
pub fn clean(s: &str) -> String {
    let s = s.replace("\r\n", "\n").replace('\r', "\n");
    let (mut v, _) = crate::chat::visible(&s);
    if v.len() > MAX_SEL {
        let mut cut = MAX_SEL;
        while !v.is_char_boundary(cut) {
            cut -= 1;
        }
        v.truncate(cut);
        v.push_str("\n…");
    }
    v
}

/// Texto + marcas por linha → pedaços contínuos com a marca de cada um (as quebras de linha ficam no texto). Puro.
pub fn pieces(text: &str, marks: &Marks) -> Vec<(String, Option<Mark>)> {
    let mut out: Vec<(String, Option<Mark>)> = Vec::new();
    let push = |s: &str, m: Option<Mark>, out: &mut Vec<(String, Option<Mark>)>| {
        if s.is_empty() {
            return;
        }
        match out.last_mut() {
            Some((t, last)) if *last == m => t.push_str(s),
            _ => out.push((s.to_owned(), m)),
        }
    };
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            push("\n", None, &mut out);
        }
        let mut at = 0;
        for (r, m) in marks.0.get(i).map(Vec::as_slice).unwrap_or_default() {
            if r.start < at || r.end > line.len() {
                continue;
            }
            push(&line[at..r.start], None, &mut out);
            push(&line[r.clone()], Some(*m), &mut out);
            at = r.end;
        }
        push(&line[at..], None, &mut out);
    }
    out
}

/// Markdown → texto corrido + marcas por linha. Puro.
pub fn flatten(md: &str) -> (String, Marks, Links) {
    let mut out = String::with_capacity(md.len());
    let mut spans: Vec<(Range<usize>, Mark)> = Vec::new();
    // Marcas abertas: (início em `out`, estilo).
    let mut open: Vec<(usize, Mark)> = Vec::new();
    // Listas abertas: `Some(n)` numerada (próximo número), `None` com marcador.
    let mut lists: Vec<Option<u64>> = Vec::new();
    let mut code_block = false;
    // Tabela: a 1ª célula da linha não leva o separador.
    let mut first_cell = true;
    // Links abertos: (início do texto, destino). O destino vai entre parênteses depois do texto: dá para ver
    // aonde o Ctrl+clique leva, e o endereço vai junto no Ctrl+C.
    let mut found = Links::new();
    let mut links: Vec<(usize, String)> = Vec::new();
    let block_gap = |out: &mut String| {
        if !out.is_empty() && !out.ends_with("\n\n") {
            if !out.ends_with('\n') {
                out.push('\n');
            }
            out.push('\n');
        }
    };
    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_TABLES);
    opts.insert(Options::ENABLE_STRIKETHROUGH);
    for ev in Parser::new_ext(md, opts) {
        match ev {
            // Dentro de item de lista, o parágrafo continua na linha do marcador.
            Event::Start(Tag::Paragraph) if lists.is_empty() => block_gap(&mut out),
            Event::Start(Tag::Heading { .. }) => {
                block_gap(&mut out);
                open.push((out.len(), Mark::Bold));
            }
            Event::End(TagEnd::Heading(_)) => close(&mut open, &mut spans, out.len(), Mark::Bold),
            Event::Start(Tag::Strong) => open.push((out.len(), Mark::Bold)),
            Event::End(TagEnd::Strong) => close(&mut open, &mut spans, out.len(), Mark::Bold),
            Event::Start(Tag::Emphasis) => open.push((out.len(), Mark::Italic)),
            Event::End(TagEnd::Emphasis) => close(&mut open, &mut spans, out.len(), Mark::Italic),
            Event::Start(Tag::Link { dest_url, .. }) => {
                links.push((out.len(), dest_url.into_string()));
                open.push((out.len(), Mark::Link));
            }
            Event::End(TagEnd::Link) => {
                close(&mut open, &mut spans, out.len(), Mark::Link);
                if let Some((s, dest)) = links.pop()
                    && !dest.is_empty()
                {
                    let text = s..out.len();
                    if out[s..] != *dest {
                        out.push_str(" (");
                        out.push_str(&dest);
                        out.push(')');
                    }
                    found.push((text, dest));
                }
            }
            Event::Start(Tag::CodeBlock(_)) => {
                block_gap(&mut out);
                code_block = true;
                open.push((out.len(), Mark::Mono));
            }
            Event::End(TagEnd::CodeBlock) => {
                while out.ends_with('\n') {
                    out.pop();
                }
                close(&mut open, &mut spans, out.len(), Mark::Mono);
                code_block = false;
            }
            Event::Start(Tag::List(first)) => {
                if lists.is_empty() {
                    block_gap(&mut out);
                } else if !out.ends_with('\n') {
                    out.push('\n');
                }
                lists.push(first);
            }
            Event::End(TagEnd::List(_)) => {
                lists.pop();
            }
            Event::Start(Tag::Item) => {
                if !out.is_empty() && !out.ends_with('\n') {
                    out.push('\n');
                }
                let depth = lists.len().saturating_sub(1);
                out.push_str(&"   ".repeat(depth));
                match lists.last_mut() {
                    Some(Some(n)) => {
                        out.push_str(&format!("{n}. "));
                        *n += 1;
                    }
                    _ => out.push_str("• "),
                }
            }
            Event::End(TagEnd::Item) => {}
            Event::Start(Tag::BlockQuote(_)) => {
                block_gap(&mut out);
                out.push_str("│ ");
            }
            Event::Start(Tag::Table(_)) => block_gap(&mut out),
            Event::Start(Tag::TableHead) => {
                first_cell = true;
                open.push((out.len(), Mark::Bold));
            }
            Event::End(TagEnd::TableHead) => {
                close(&mut open, &mut spans, out.len(), Mark::Bold);
                out.push('\n');
            }
            Event::Start(Tag::TableRow) => first_cell = true,
            Event::End(TagEnd::TableRow) => out.push('\n'),
            Event::Start(Tag::TableCell) => {
                if !std::mem::replace(&mut first_cell, false) {
                    out.push_str(" · ");
                }
            }
            Event::Text(t) => {
                if code_block {
                    out.push_str(&t);
                } else {
                    out.push_str(&t.replace('\n', " "));
                }
            }
            Event::Code(t) => {
                let s = out.len();
                out.push_str(&t);
                spans.push((s..out.len(), Mark::Mono));
            }
            Event::SoftBreak => out.push(' '),
            Event::HardBreak => out.push('\n'),
            Event::Rule => {
                block_gap(&mut out);
                out.push_str("───");
            }
            Event::TaskListMarker(done) => out.push_str(if done { "☑ " } else { "☐ " }),
            Event::Html(h) | Event::InlineHtml(h) => out.push_str(&h),
            _ => {}
        }
    }
    // Sobras abertas (Markdown ainda chegando): fecham no fim.
    let end = out.trim_end().len();
    for (s, m) in open.drain(..) {
        if s < end {
            spans.push((s..end, m));
        }
    }
    out.truncate(out.trim_end().len());
    let fixed = fix_spans(&spans, &out);
    let marks = Marks(Arc::new(per_line(&out, &fixed)));
    (out, marks, found)
}

fn close(open: &mut Vec<(usize, Mark)>, spans: &mut Vec<(Range<usize>, Mark)>, at: usize, m: Mark) {
    if let Some(i) = open.iter().rposition(|(_, x)| *x == m) {
        let (s, _) = open.remove(i);
        if s < at {
            spans.push((s..at, m));
        }
    }
}

/// Corta o que passou do fim (o texto perde os brancos finais) e alinha em fronteira de caractere.
fn fix_spans(spans: &[(Range<usize>, Mark)], out: &str) -> Vec<(Range<usize>, Mark)> {
    let len = out.len();
    spans
        .iter()
        .filter_map(|(r, m)| {
            let mut s = r.start.min(len);
            let mut e = r.end.min(len);
            while s < len && !out.is_char_boundary(s) {
                s += 1;
            }
            while e > s && !out.is_char_boundary(e) {
                e -= 1;
            }
            (s < e).then_some((s..e, *m))
        })
        .collect()
}

/// Faixas globais → por linha (o editor pinta linha a linha).
fn per_line(text: &str, spans: &[(Range<usize>, Mark)]) -> Vec<LineMarks> {
    let mut lines = Vec::new();
    let mut start = 0;
    for line in text.split('\n') {
        let end = start + line.len();
        let mut v: Vec<(Range<usize>, Mark)> = spans
            .iter()
            .filter(|(r, _)| r.start < end && r.end > start)
            .map(|(r, m)| (r.start.max(start) - start..r.end.min(end) - start, *m))
            .filter(|(r, _)| !r.is_empty())
            .collect();
        v.sort_by_key(|(r, _)| r.start);
        lines.push(v);
        start = end + 1;
    }
    lines
}

/// Pinta as marcas de cada linha.
pub struct Painter {
    marks: Marks,
    line: usize,
}

impl Highlighter for Painter {
    type Settings = Marks;
    type Highlight = Mark;
    type Iterator<'a> = std::vec::IntoIter<(Range<usize>, Mark)>;

    fn new(settings: &Marks) -> Self {
        Self { marks: settings.clone(), line: 0 }
    }

    fn update(&mut self, new_settings: &Marks) {
        self.marks = new_settings.clone();
        self.line = 0;
    }

    fn change_line(&mut self, line: usize) {
        self.line = self.line.min(line);
    }

    fn highlight_line(&mut self, _line: &str) -> Self::Iterator<'_> {
        let v = self.marks.0.get(self.line).cloned().unwrap_or_default();
        self.line += 1;
        v.into_iter()
    }

    fn current_line(&self) -> usize {
        self.line
    }
}

/// Fonte de um pedaço (a mesma que o editor usa na marca).
pub fn font_of(m: Option<Mark>) -> Font {
    match m {
        Some(Mark::Bold) => frog_devland_ui::FONT_STRONG,
        Some(Mark::Italic) => Font { style: iced::font::Style::Italic, ..frog_devland_ui::FONT },
        Some(Mark::Mono) => MONO,
        Some(Mark::Link) | None => frog_devland_ui::FONT,
    }
}

/// Fonte e cor de cada marca (ponteiro de função: o editor guarda o endereço).
pub fn format(m: &Mark, theme: &Theme) -> Format<Font> {
    match m {
        Mark::Link => Format { color: Some(theme.palette().primary), font: None },
        _ => Format { color: None, font: Some(font_of(Some(*m))) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marks_of(md: &str) -> (String, Vec<LineMarks>) {
        let (t, m, _) = flatten(md);
        (t, (*m.0).clone())
    }

    #[test]
    fn bold_code_and_lists_become_light_text() {
        let (t, m) = marks_of("Oi **sapo**, roda `ls`.\n\n- um\n- dois\n\n1. a\n2. b");
        assert_eq!(t, "Oi sapo, roda ls.\n\n• um\n• dois\n\n1. a\n2. b");
        assert_eq!(m[0], vec![(3..7, Mark::Bold), (14..16, Mark::Mono)]);
        assert!(m.iter().skip(1).all(Vec::is_empty));
    }

    #[test]
    fn code_block_keeps_lines_in_mono() {
        let (t, m) = marks_of("Veja:\n\n```sh\nls -la\ncd x\n```\nfim");
        assert_eq!(t, "Veja:\n\nls -la\ncd x\n\nfim");
        assert_eq!(m[2], vec![(0..6, Mark::Mono)]);
        assert_eq!(m[3], vec![(0..4, Mark::Mono)]);
        assert!(m[5].is_empty());
    }

    #[test]
    fn headings_tables_and_unfinished_markdown() {
        let (t, m) = marks_of("# Título\ntexto");
        assert_eq!(t, "Título\n\ntexto");
        assert_eq!(m[0], vec![(0.."Título".len(), Mark::Bold)]);
        let (t, _) = marks_of("| a | b |\n|---|---|\n| 1 | 2 |");
        assert_eq!(t, "a · b\n1 · 2");
        // Chegando aos pedaços: o negrito aberto vai até o fim, sem quebrar em fronteira de caractere.
        let (t, m) = marks_of("é **negrito ainda");
        assert_eq!(t, "é **negrito ainda");
        assert!(m[0].iter().all(|(r, _)| t.is_char_boundary(r.start) && t.is_char_boundary(r.end)));
    }

    #[test]
    fn painter_follows_change_line() {
        let (_, marks, _) = flatten("**a**\nb\n\n`c`");
        let mut p = Painter::new(&marks);
        let first: Vec<_> = p.highlight_line("a").collect();
        assert_eq!(first, vec![(0..1, Mark::Bold)]);
        p.change_line(0);
        assert_eq!(p.current_line(), 0);
        assert_eq!(p.highlight_line("a").count(), 1);
    }

    #[test]
    fn links_keep_their_address() {
        let (t, m) = marks_of("Veja [a doc](https://x.dev/a) e <https://y.dev>.");
        assert_eq!(t, "Veja a doc (https://x.dev/a) e https://y.dev.");
        assert_eq!(m[0][0], (5..10, Mark::Link), "só o texto do link fica colorido");
    }

    #[test]
    fn ctrl_click_finds_the_address() {
        let (t, _, l) = flatten("Olá\n\nVeja [a doc](https://x.dev/a), https://z.dev/b. e [x](file:///c)");
        assert_eq!(t, "Olá\n\nVeja a doc (https://x.dev/a), https://z.dev/b. e x (file:///c)");
        let at = |col| url_at(&t, &l, 2, col);
        assert_eq!(at(4), None, "o espaço antes do link");
        assert_eq!(at(5).as_deref(), Some("https://x.dev/a"));
        assert_eq!(at(9).as_deref(), Some("https://x.dev/a"));
        assert_eq!(at(10), None, "logo depois do link");
        assert_eq!(at(14).as_deref(), Some("https://x.dev/a"), "o endereço entre parênteses");
        let b = t.lines().nth(2).unwrap().find("https://z").unwrap();
        assert_eq!(at(b).as_deref(), Some("https://z.dev/b"), "URL solta, sem o ponto final");
        assert_eq!(at(b + "https://z.dev/b".len()), None);
        assert_eq!(at(t.lines().nth(2).unwrap().find("x (file").unwrap()), None, "só http(s)");
        assert_eq!(url_at(&t, &l, 0, 0), None);
        assert_eq!(url_at(&t, &l, 9, 0), None);
        let (t, _, l) = flatten("[x](https://a.dev/&#x202E;b)");
        assert_eq!(url_at(&t, &l, 0, 0), None, "endereço com invisível não abre");
        // Clique no vazio: o cursor cai no fim da linha.
        let (t, _, l) = flatten("[x](https://a.dev)  \nfim [y](https://a.dev)");
        assert_eq!(url_at(&t, &l, 1, t.lines().nth(1).unwrap().len()), None);
    }

    #[test]
    fn agent_text_is_cleaned_before_copy() {
        assert_eq!(clean("a\r\nb\rc"), "a\nb\nc", "\\r vira \\n (o editor e as marcas cortam no mesmo lugar)");
        assert_eq!(clean("rm\u{202E}x"), "rm\\u{202E}x", "bidi aparece escapado: o que se copia é o que se vê");
        let big = "é".repeat(MAX_SEL);
        let c = clean(&big);
        assert!(c.len() <= MAX_SEL + 4 && c.ends_with("\n…"));
    }

    #[test]
    fn editing_actions_are_ignored() {
        let mut s = Sel::plain("oi");
        s.perform(text_editor::Action::Edit(text_editor::Edit::Insert('x')));
        assert_eq!(s.content.text().trim_end(), "oi");
        s.perform(text_editor::Action::SelectAll);
        assert_eq!(s.content.selection().as_deref(), Some("oi"));
    }
}
