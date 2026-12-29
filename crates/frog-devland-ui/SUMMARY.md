# frog-devland-ui — resumo
Visual Windows 11 (Fluent compacto). Toda cor/raio/tipografia/medida das views sai daqui. Estado: só a flag do renderizador (`set_cpu_renderer`/`cpu_renderer`, no boot antes da 1ª `Look`; lida pelas Opções). Sem `unsafe`.
Iced com `web-colors`: transparência misturada em sRGB (como XAML/DWM), então as opacidades do Fluent valem como estão. `follow`/`smooth` são widgets próprios via `iced::advanced` (feature `advanced` no workspace).

| Item | Forma | Token |
|---|---|---|
| `SystemColors` | `{ dark, accent, accent_light, accent_dark, transparency }` | vem de `frog-devland-win::display::SystemTheme` |
| `Look::new(&Theme, Option<SystemColors>)` | `{ dark, backdrop, accent, on_accent, tint }` | destaque = AccentLight2 (escuro) / AccentDark1 (claro), texto preto/branco (Fluent); `backdrop` resolvido (`System` → Acrylic/None pela transparência; sempre `None` com `set_cpu_renderer(true)`, janela sem alpha) |
| `Look::{text, text_secondary, text_tertiary, selection}` | `Color` | Fluent: 100% / 79% / 55% (escuro); terciário do claro a 56% (o do Fluent não passa de 4,5:1); `selection` = destaque a 35% (texto selecionado) |
| `Look::{window_bg, card, card_stroke, card_stroke_hover, card_selected, control_fill, subtle_fill, accent_disabled, stroke, track}` | `Color` | fundo #202020/#F3F3F3 (a `tint` com material); cartão preto 28% / branco 70%, contorno 6% (hover 9%/16%); `card_selected` (segmentado); `subtle_fill` (hover); AccentFillDisabled |
| `Look::{raised, shadow(lifted), flyout}` | `Color` / `Shadow` | cartão elevado sólido (0x2C2C2C / branco) com sombra curta; nenhuma sombra na CPU, nem de flyout (o tiny-skia não recorta); `shadow(true)` = sombra longa de flyout (calendário, aviso, lista do `select`); `flyout` = superfície flutuante (dica, calendário, barra do modo layout) |
| `Look::{tone(i), tone_tag(i), tone_text}` | `Color` | paleta do Notion (cinza, marrom, laranja, amarelo, verde, azul, roxo, rosa, vermelho; claro/escuro): bolinha/ícone, fundo de chip, texto do chip |
| `Look::{success, caution, critical, level(frac)}` | `Color` | uso ≥ 80% atenção, ≥ 95% crítico; `success` não é usado nas views: estado ativo usa o destaque (`docs/DESIGN.md`) |
| `base(&Look)` | `iced::Theme` | paleta do Look |
| `FONT` / `FONT_STRONG` | Segoe UI Variable Text (semibold) | `default_font` do daemon |
| `caption` / `body` / `strong` / `subtitle` / `title` (`CAPTION`/`BODY`/`SUBTITLE`/`TITLE` = tamanho, altura) | `Text` | 12/16, 14/20, 14/20 semibold, 20/28 semibold, 28/36 semibold |
| `window` / `card` | `Container` | raiz (margem `WIN_PAD` 8, fundo `window_bg`) / cartão raio 8 + contorno (padding `PAD`; `kit::panel` usa `PANEL_INSET`) |
| `button_accent` / `button_subtle(danger)` | estilo de botão | raio 4; perigo = vermelho translúcido |
| `control_surface(l, danger)`, `fill_progress(frac, c)`, `indeterminate(l, phase)` | estilo / `Element` | fundo de controle; preenchimento do "segure"; barra animada |
| `dot`, `meter`, `sparkline(SPARK_POINTS = 60)` | `Element` | bolinha; barra 4 px; gráfico 0..100% sobre área de fundo, corre da direita |
| `icons::{init, icon, …}` | `Text` | fonte do sistema (Segoe Fluent / MDL2), família escolhida no boot; codepoints em `icons.rs` |
| `RADIUS_CARD` 8, `RADIUS_CONTROL` 4, `GAP` 8, `PAD` 12, `SPACE_XXS` 2, `SPACE_XS` 4, `ICON` 16, `ICON_SM` 12, `ICON_MD` 20, `ICON_LG` 24, `DOT` 8, `CONTROL_H` 28, `SPARK_H` 20, `WIN_PAD` 8, `PANEL_INSET` 4, `ROW_PAD` 8, `LIST_INSET` 12 (= `PANEL_INSET + ROW_PAD`), `LIST_LEAD` 16, `HEADER_H` 32, `ROW_H_1` 32, `ROW_H_2` 40, `ROW_H_3` 48, `METRIC_H` 28, `RAIL_W` 36, `RAIL_ITEM` 32 | `f32` | grade Fluent compacta |
| `COPIED_FOR` | `Duration` (1,5 s) | quanto o "Copiado" (✓ no destaque) fica, em todas as ilhas |
| `kit::{rail(items, footer, sel, pos, on), rail_height(n, footer), panel, panel_ext(extra), header(meta, trailing), meta, status, line, subheader, divider}` | `Element` | trilho NavigationView compacto (itens 32, selo `Badge::{None, Dot}`, dica à direita, indicador 3×16 animável na borda esquerda do trilho (x = 0, fora do botão), últimos `footer` itens separados no rodapé); painel = cartão (margem 4) + cabeçalho 32 + linhas (recuo 8); subcabeçalho 24; fio 1 px; estado sempre como `status` (bolinha + estado) logo depois do título, a direita só para ações; `panel_ext` estica o último painel até a base do trilho |
| `kit::notice_tinted` | `Element` | o `notice` com o ícone na cor do tom (destaque, `caution`, `critical`): avisos da Swamp Land |
| `kit::{skeleton, skeleton_rows → Vec, notice, busy, hover_veil, segmented, selector_bar, bar, select, search_box, row_style, link_style, link, icon_button, tip, chip, scroll, scroll_style}`, `icons::glyph`, `ICON_BUTTON` 28, `BUTTON_W` 88, `BUTTON_WIDE_W` 144 | `Element` / estilo | esqueleto e aviso (linha de 2 textos com ícone na caixa `LIST_LEAD`; cresce se o texto quebrar) dentro do painel, na altura das linhas; segmentado; `selector_bar` = SelectorBar do Fluent (texto, ativo semibold + pílula 16×3 de destaque); `bar` = barrinha de 2 sem canvas (listas longas); `hover_veil` = realce para botões de segurar; `select` = ComboBox das Opções; `search_box` = pesquisa de altura `CONTROL_H` (botão até clicar; `text_input` só digitando); hover sutil; `link` = ação "+ …" sem caixa (texto e `glyph` secundário → primário no hover); `scroll_style` = a barra fina do `scroll` para `scrollable`s montados à mão; tooltip 500 ms; rolagem fina (preenche a altura, barra só se não couber, flutuante: não tira largura do conteúdo) |
| `kit::action(l, icon, label, msg, accent)` | `Button` | botão compacto (ícone + rótulo, `CONTROL_H`): principal no destaque, senão sutil; `None` = desabilitado (Dev e Agent Land) |
| `icons::{GAUGE, HISTORY, PIN, PINNED}` | `Icon` | limites, sessões, fixar / fixada (Agent Land) |
| `icons::{SEND, MOON, BOLT}` | `Icon` | enviar, dormindo, modo Auto (Swamp Land) |
| `hold::{Hold<T>, HOLD, progress, framed, icon, wide}` | estado / `Element` | "segure para…" (0,9 s; o alvo é do módulo): Dev (`nilo::hold::Target`) e Swamp Land (comando perigoso) |
| `METRIC_LABEL_W` 76, `METRIC_VALUE_W` 96 | `f32` | colunas da linha de métrica (Dev › Sistema, Agent Land › Limites) |
| `follow::follow(content, grab, at)` | `Element` | camada que segue o cursor (fantasma do arrasto): o movimento só pede redesenho, sem mensagem/`view`; sem cursor, desenha em `at` |
| `smooth::smooth(root)` | `Element` | raiz de cada janela: cada dente da roda vira ~150 ms de rolagem em pixels (só redesenho); roda vertical que ninguém consumiu é repetida na horizontal (quadro da Task Land) e segue lateral até a roda parar por 400 ms |

Padrão de layout: conteúdo e ícones começam a 12 da borda do cartão (`LIST_INSET`) e as ações terminam a 12 — mesma coluna em cabeçalhos e linhas de todas as abas. Quando usar cada peça: `docs/DESIGN.md`.
