# Swamp Land: pesquisa de ASCII e animação (Wooglet)

> Referência da pesquisa. O contrato do sapo é a `BIBLIA.md` (vale ela onde os números divergirem).

Resumo do que guia as rodadas. Fontes no fim.

## Estilo
| Técnica | Uso no Wooglet |
|---|---|
| Line art (`( ) / \ _ - . '`) | Contorno do corpo: o mais expressivo em tamanho pequeno, com qualquer fonte |
| Kaomoji (`‿ ω ᴗ ^ > <`) | Rosto: uma expressão inteira em 1 a 3 células |
| Block elements (`▀ ▄ █`) | Só os olhos da marca. Desenhados como retângulos, para não abrir fresta entre linhas |
| Braille, rampas de densidade | Fora do corpo. Braille só em efeito (bolhas, partículas) |
| Box drawing (`╭─╮`) | Balão de fala |

- **Grade**: a célula tem cerca de 1:2, então um pixel quadrado é meio bloco. Os olhos 16 × 16 da marca viram cerca de 4 colunas × 2 linhas cada.
- **Glifos**: todos de largura 1 garantida, sem os de largura ambígua (`◕ ○ ●`). Cada um tem que existir na Cascadia Mono.

## Animação
- **Híbrido**: corpo fixo com slots (olhos, boca, bochecha, efeito, acessório) e sequências por frame para entradas, saídas e as raras.
- **Timing pelos holds** (como o ASCIImation): 0 fps no ocioso, 3 a 6 fps em estado ativo, 8 a 12 fps em transições de até 0,5 s.
- **Piscar**: a cada 2 a 10 s, aleatório, com 120 ms fechado e 10% de chance de duplo. Às vezes um olho pisca 1 frame antes do outro.
- **Ocioso por pesos com cooldown** (Shimeji):
  - comum: 4 a 12 s;
  - incomum: 2 a 5 min;
  - raro: menos de 1% por minuto.
  - Decai depois de 3 min sem uso (só piscar) e de 10 min (parado).
- **Prioridades**:
  - Ordem: erro > aprovação > ouvindo > ferramenta > falando > pensando > terminou > ocioso > dormindo.
  - Uma prioridade maior corta a atual. Uma igual ou menor espera o frame acabar.
  - Histerese de 400 ms: uma ferramenta rápida não dispara entrada.
- **Um elemento se mexe por vez.** Enquanto responde, o Wooglet fica mais quieto, não mais animado.
- **Fala**: boca em 2 frames a ~5 fps enquanto chegam deltas; para 300 ms depois do último.
- **Nunca interrompe**: o Wooglet reflete o estado e responde ao usuário, mas não abre balão sozinho (lição do Clippy).
- **Movimento reduzido** (`SPI_GETCLIENTAREAANIMATION` do Windows):
  - uma pose estática por estado, com troca seca;
  - o estado também em texto.

## Fofura
- Kindchenschema: olhos grandes, altos e afastados; boca de 1 glifo; bochecha em cor suave; patinhas curtas. Um sapo já é quase só cabeça.
- Expressões negativas leves e curtas: o bravinho é fofo, não agressivo. Um erro de rotina não vira drama.

## Formato dos sprites
Texto no estilo do formato 3a, com a máscara de papéis do asciiquarium. Diff legível e a mesma fonte para o app e para a página das rodadas.

## Fontes
- Alex Harri, ASCII rendering: https://alexharri.com/blog/ascii-rendering
- GitHub Copilot CLI, banner animado: https://github.blog/engineering/from-pixels-to-characters-the-engineering-behind-github-copilot-clis-animated-ascii-banner/
- asciiquarium (máscaras): https://raw.githubusercontent.com/cmatsuoka/asciiquarium/master/asciiquarium
- Formato 3a: https://raw.githubusercontent.com/asciimoth/3a/main/3a.md
- ASCIImation FAQ: https://asciimation.co.nz/asciimation/ascii_faq.html
- Neko/oneko: https://en.wikipedia.org/wiki/Neko_(software) · Shimeji-ee: https://github.com/gil/shimeji-ee
- Cascadia (blocos e octantes): https://devblogs.microsoft.com/commandline/?p=9795
- Piscar humano: https://bionumbers.hms.harvard.edu/bionumber.aspx?id=100706
- Kindchenschema: https://pmc.ncbi.nlm.nih.gov/articles/PMC8786738
- Movimento reduzido no Windows: https://learn.microsoft.com/en-gb/windows/win32/winauto/client-area-animation
- WCAG 2.2.2: https://www.w3.org/WAI/WCAG22/Understanding/pause-stop-hide
