//! Ícones como fonte: a do próprio Windows (Segoe Fluent Icons no 11; Segoe MDL2 Assets no 10, mesmos
//! codepoints). Nada embutido. Ícone novo: codepoint da Segoe Fluent Icons (docs da Microsoft).
use iced::alignment::{Horizontal, Vertical};
use iced::widget::text::{LineHeight, Shaping};
use iced::widget::{Text, text};
use iced::{Color, Font, Length};

/// Ícone: codepoint na fonte de ícones do sistema.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Icon(&'static str);

/// Terminal (prompt).
pub const TERMINAL: Icon = Icon("\u{E756}");
/// Desligar.
pub const POWER: Icon = Icon("\u{E7E8}");
/// Configurações.
pub const SETTINGS: Icon = Icon("\u{E713}");
/// Iniciar / ligar.
pub const PLAY: Icon = Icon("\u{E768}");
/// Monitor de atividade (cartão "Sistema").
pub const ACTIVITY: Icon = Icon("\u{E9D9}");
/// Processador.
pub const CHIP: Icon = Icon("\u{E950}");
/// Memória.
pub const MEMORY: Icon = Icon("\u{E964}");
/// Placa de vídeo.
pub const GPU: Icon = Icon("\u{F211}");
/// Memória de vídeo.
pub const VRAM: Icon = Icon("\u{EEA1}");
/// Temperatura.
pub const THERMO: Icon = Icon("\u{E9CA}");
/// Pacote (Docker, containers).
pub const PACKAGE: Icon = Icon("\u{E7B8}");
/// Celular (Android, emulador).
pub const PHONE: Icon = Icon("\u{E8EA}");
/// Ferramentas de desenvolvedor (Android Studio).
pub const DEV_TOOLS: Icon = Icon("\u{EC7A}");
/// Pasta.
pub const FOLDER: Icon = Icon("\u{E8B7}");
/// Pasta aberta (Explorer).
pub const FOLDER_OPEN: Icon = Icon("\u{E838}");
/// Código (VS Code).
pub const CODE: Icon = Icon("\u{E943}");
/// Voltar.
pub const BACK: Icon = Icon("\u{E72B}");
/// Seta para a direita (entrar).
pub const CHEVRON_RIGHT: Icon = Icon("\u{E76C}");
/// Seta para baixo (expandido).
pub const CHEVRON_DOWN: Icon = Icon("\u{E70D}");
/// Seta para cima (bandeja do Windows, ordem crescente).
pub const CHEVRON_UP: Icon = Icon("\u{E70E}");
/// Pesquisar (lupa).
pub const SEARCH: Icon = Icon("\u{E721}");
/// Fechar/limpar (×).
pub const CLOSE: Icon = Icon("\u{E711}");
/// Atualizar.
pub const REFRESH: Icon = Icon("\u{E72C}");
/// Parar.
pub const STOP: Icon = Icon("\u{E71A}");
/// Início (raiz da trilha).
pub const HOME: Icon = Icon("\u{E80F}");
/// Aviso.
pub const WARNING: Icon = Icon("\u{E7BA}");
/// Informação (estados vazios).
pub const INFO: Icon = Icon("\u{E946}");
/// Dispositivos (cabeçalho dos emuladores).
pub const DEVICES: Icon = Icon("\u{E772}");
/// Biblioteca (cabeçalho de projetos).
pub const LIBRARY: Icon = Icon("\u{E8F1}");
/// Rede / navegador (portas).
pub const GLOBE: Icon = Icon("\u{E774}");
/// Copiar.
pub const COPY: Icon = Icon("\u{E8C8}");
/// Confirmado.
pub const CHECK: Icon = Icon("\u{E73E}");
/// Cadeado (token, acesso).
pub const LOCK: Icon = Icon("\u{E72E}");
/// Disco rígido.
pub const DISK: Icon = Icon("\u{EDA2}");
/// Windows.
pub const WINDOWS: Icon = Icon("\u{E7F4}");
/// Aplicativos (grade).
pub const APPS: Icon = Icon("\u{E71D}");
/// Documento (config, logs).
pub const DOC: Icon = Icon("\u{E8A5}");
/// Reiniciar.
pub const RESTART: Icon = Icon("\u{E777}");
/// Paleta (aparência).
pub const PALETTE: Icon = Icon("\u{E790}");
/// Lista (variáveis).
pub const LIST: Icon = Icon("\u{E8FD}");
/// Chave inglesa (opções gerais, ferramentas).
pub const WRENCH: Icon = Icon("\u{E90F}");
/// Lixeira (aba Limpeza, caches).
pub const DELETE: Icon = Icon("\u{E74D}");
/// Robô (Claude Code).
pub const ROBOT: Icon = Icon("\u{E99A}");
/// Lista de tarefas (ilha Task Land).
pub const TASKS: Icon = Icon("\u{E9D5}");
/// Mais (criar).
pub const ADD: Icon = Icon("\u{E710}");
/// Reticências (menu).
pub const MORE: Icon = Icon("\u{E712}");
/// Calendário (data de entrega).
pub const CALENDAR: Icon = Icon("\u{E787}");
/// Etiqueta.
pub const TAG: Icon = Icon("\u{E8EC}");
/// Bandeira (prioridade).
pub const FLAG: Icon = Icon("\u{E7C1}");
/// Lápis (editar).
pub const EDIT: Icon = Icon("\u{E70F}");
/// Foto (imagem).
pub const IMAGE: Icon = Icon("\u{EB9F}");
/// Caixa marcada.
pub const CHECKBOX_ON: Icon = Icon("\u{E73D}");
/// Caixa vazia.
pub const CHECKBOX: Icon = Icon("\u{E739}");
/// Funil (filtro).
pub const FILTER: Icon = Icon("\u{E71C}");
/// Grade (layout das ilhas).
pub const GRID: Icon = Icon("\u{F0E2}");
/// Servidor (MCP).
pub const SERVER: Icon = Icon("\u{E968}");
/// Seta à esquerda (mover).
pub const ARROW_LEFT: Icon = Icon("\u{E72B}");
/// Seta à direita (mover).
pub const ARROW_RIGHT: Icon = Icon("\u{E72A}");
/// Velocímetro (limites de uso).
pub const GAUGE: Icon = Icon("\u{EC4A}");
/// Histórico (sessões).
pub const HISTORY: Icon = Icon("\u{E81C}");
/// Enviar (Swamp Land).
pub const SEND: Icon = Icon("\u{E724}");
/// Dormindo (Swamp Land).
pub const MOON: Icon = Icon("\u{E708}");
/// Modo Auto do Claude Code (Swamp Land).
pub const BOLT: Icon = Icon("\u{E945}");
/// Alfinete (fixar).
pub const PIN: Icon = Icon("\u{E718}");
/// Alfinete cheio (fixada).
pub const PINNED: Icon = Icon("\u{E841}");

static FAMILY: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();

/// Escolhe a família no boot (fora do `view`): Segoe Fluent Icons (11) se `SegoeIcons.ttf` existe na
/// pasta de fontes do Windows (`windows_dir`, vinda da API), senão Segoe MDL2 Assets (10). Devolve a escolhida.
pub fn init(windows_dir: Option<&std::path::Path>) -> &'static str {
    FAMILY.get_or_init(|| {
        let fluent = windows_dir.map(|w| w.join("Fonts").join("SegoeIcons.ttf"));
        if fluent.is_some_and(|p| p.exists()) { "Segoe Fluent Icons" } else { "Segoe MDL2 Assets" }
    })
}

/// Família escolhida em [`init`] (sem `init`: Segoe Fluent Icons).
fn family() -> &'static str {
    FAMILY.get().copied().unwrap_or("Segoe Fluent Icons")
}

/// Glifo sem cor própria: herda a cor de texto do botão em volta (estados de hover do estilo).
pub fn glyph<'a>(i: Icon, side: f32) -> Text<'a> {
    text(i.0)
        .font(Font::with_name(family()))
        .size(side)
        .line_height(LineHeight::Absolute(side.into()))
        .shaping(Shaping::Basic)
        .width(Length::Fixed(side))
        .height(Length::Fixed(side))
        .align_x(Horizontal::Center)
        .align_y(Vertical::Center)
}

/// Glifo em `color`, centrado numa caixa `side`² (a fonte do Windows desenha em todo o em).
pub fn icon<'a>(i: Icon, side: f32, color: Color) -> Text<'a> {
    text(i.0)
        .font(Font::with_name(family()))
        .size(side)
        .line_height(LineHeight::Absolute(side.into()))
        .shaping(Shaping::Basic)
        .color(color)
        .width(Length::Fixed(side))
        .height(Length::Fixed(side))
        .align_x(Horizontal::Center)
        .align_y(Vertical::Center)
}
