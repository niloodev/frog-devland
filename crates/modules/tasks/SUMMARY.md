# tasks — resumo (ilha Task Land)
`module = "tasks"`. Quadros kanban no visual Fluent da Dev (colunas esticadas, cada uma rolando; tarefa num painel lateral). Sem `unsafe`, sem timer (só `window::frames` enquanto segura "excluir").

| Item | Forma | Nota |
|---|---|---|
| `store::Store` | `{ version, next_id, active, boards: [Board{ id, name, emoji, columns: [Column{ id, name, tone, done, tasks }], labels }] }` | ordem = ordem dos `Vec`; ids únicos no store; `fix_ids` ao ler |
| `store::Task` | `{ id, title, body (Markdown), labels, priority, due: Date, checklist, created, updated }` | imagens no corpo: `![](img/<16 hex>.png)` |
| `Column::is_done()` | `done` ou, sem ele, o nome "Feito"/"Done" | concluídas nunca são atrasadas (cartão, painel, filtro, MCP); renomear mantém; quadro novo nasce com `done` na 3ª coluna |
| `store::split_title` | `"Cliente - Tarefa"` → (cliente, tarefa) | só exibição no cartão; prefixo ≤ 24 caracteres |
| `store::Op` | `CreateBoard…DeleteCheck` (serde `op` = snake_case) | única forma de mudar; a UI e o MCP usam as mesmas; limites em `store::limits` |
| `Tasks::configure(dir)` | lê `<dir>\tasks\tasks.json` em `devland-io` | ≤ 32 MiB; inválido/grande/ids ≥ 2⁵³ → guardado como `tasks.json.bad-<hora>`, começa do zero (aviso); erro de leitura → só leitura (nunca grava por cima do que não leu) |
| `Tasks::{keyboard_wanted, keyboard_lost}` | campo aberto (nome, título, item, etiqueta, pesquisa, descrição) | perder o teclado (ou abrir outro campo) grava o que houver, também nos "novo …" (nesses, Esc descarta; nos demais, Esc também grava). Rascunho do topo (`draft`) intocado some ao fechar |
| `Tasks::{update, view, subscription, set_visible, set_dark, set_width, store, data_dir, debug_steps, debug_step, fixture}` | contrato de módulo (`MODULES.md`) | capturas: `debug_step` (4 telas); `fixture` (feature): quadro fictício em memória, hoje = 2026-12-12, leitura do disco ignorada, nada gravado |
| `Tasks::apply_external` / `mcp::{tools, owns, call, image_name, append_image}` | MCP | `tasks_*` (ver `frog-devland-mcp`); imagens lidas/gravadas pelo app fora da UI (`read_png`, `store_png`) |
| `io` | `load`, `save` (tmp + rename), `store_rgba`/`store_png` (PNG; MCP grava os bytes originais), `load_rgba` (descrição no painel ≤ 1600 px e ~3 Mpx), `delete_images` (também as `.thumb.png` antigas), `paste` | só `img\` com nome `[0-9a-f]{1,32}.png`; `symlink_metadata` (não segue link); PNG ≤ 32 MiB e ≤ 16 Mpx (recusado antes de alocar) |
| Textos | `t!` (pt-BR/inglês, `frog-devland-i18n`) | nomes padrão (quadro, colunas, "Sem título") nascem no idioma de agora; ferramentas do MCP, skill e o quadro do `fixture` ficam em pt-BR |
| `assets/tarefas/SKILL.md` | skill global `/tarefas` | instalada pelo assistente (`setup`) nos agentes marcados (a instância de teste não instala); o fluxo de colunas está na própria skill |

## Telas
- **Quadro** (`board.rs`): visual em `docs/DESIGN.md` › Task Land; `col_width` divide a largura (260–480; menos que isso rola na horizontal), cada coluna rola na vertical; hover do cartão por `widget::hover` (sem mensagem); "+ Nova tarefa" (link) vira cartão no lugar.
- **Arrastar** (`drag.rs`): apertar arma; 4 px ativa (só sem pesquisa/filtro); zonas antes/depois por cartão/coluna; vãos fixos onde a linha de 3 px só acende; fantasma sem sombra via `ui::follow` (sem mensagem por movimento; durante o arrasto só a soltura vira mensagem); soltar = `MoveTask`/`MoveColumn`; apertar e soltar = abrir.
- **Painel** (`panel.rs`, `panel_width`: 45% da ilha, 420–720; o quadro encolhe ao lado): cabeçalho fixo com status (menu ⌄), "segure para excluir" (0,9 s) e ✕; título `TITLE`, propriedades (Prioridade/Etiquetas = menus nativos com marca; Entrega = calendário com Hoje/Amanhã/Próx. semana/Limpar; Criada), checklist com barra, descrição: Markdown renderizado (`md.rs`, parse no `update`), clique/✎ = `text_editor`; Ctrl+V com imagem cola `![](img/…)`; links `http(s)` abrem no navegador.
- **Menus** (`menus.rs`): quadro (trocar, novo, renomear, ícone, excluir com confirmação), filtro (etiquetas, prioridades, atrasadas), coluna (renomear, cor, coluna de concluídas, mover, excluir — com tarefas pede confirmação), propriedades.

## Invariantes
- Campo e descrição gravam na tarefa em que abriram (`body_of`), antes de trocar de tarefa ou quadro (trocar de quadro, também pelo MCP, fecha o painel). Sem mudança no campo, nada é gravado; descrição mudada por fora durante a edição: junta ou ficam as duas versões, com aviso (`merge_body`).
- Store só na UI; disco em `devland-io`; gravação 400 ms depois da última mudança (uma por vez; falha tenta de novo).
- Imagens decodificadas uma por vez (sem paralelo), só da tarefa aberta (painel); falha não é tentada de novo até a descrição mudar; o resto é solto.
- Limites totais: 5000 tarefas e 16 MiB de descrições no store (abaixo do teto de leitura).
- Excluir tarefa/coluna/quadro (ou tirar a imagem do texto) apaga os PNG que ninguém mais cita.
