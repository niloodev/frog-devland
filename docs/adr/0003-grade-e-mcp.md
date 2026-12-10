# ADR 0003 — Grade de ilhas e servidor MCP local (2026-12-10)

## Grade
| Antes | Agora |
|---|---|
| `anchor` + `offset` + `size` por ilha; nada impedia duas ilhas no mesmo lugar | área de trabalho de cada monitor em **12 × 8** células; `area = [col, linha, largura, altura]`; ilhas que podem dividir monitor **não se sobrepõem** (validação) |
| Só a borda de dentro alargava a Dev | bordas que não encostam na grade redimensionam e **encaixam** ao soltar (recortam até a vizinha); modo layout (Win+Shift+G) e mapa nas Opções |

Config antiga é migrada uma vez no boot (`edit::Change::Migrate`: largura por `size[0]` / 160 DIPs, altura toda, lado da `anchor`; cria a ilha `tasks` no principal se couber). A Dev continua encolhendo a altura ao conteúdo dentro da área (topo fixo). Atalho Win+Shift+G porque Win+L trava a sessão mesmo com Shift.

## MCP
Pedido do usuário: "servidor MCP local com acesso livre". Decisão: **Streamable HTTP** em `127.0.0.1:7457/mcp` (`[mcp] port`; 47821 estava reservada pelo sistema nesta máquina), respostas JSON (sem SSE), **sem token**.

| Risco | Mitigação |
|---|---|
| Outro computador acessar | bind só em `127.0.0.1` |
| Página no navegador chamar o servidor (CSRF / DNS rebinding) | `Host` precisa ser `127.0.0.1`/`localhost`/`[::1]` na nossa porta; `Origin`, se vier, idem → senão 403 |
| Programa local qualquer ler/mudar dados | aceito (é o "acesso livre" pedido): leitura do estado + Task Land. Nenhuma ferramenta muda o sistema (encerrar processo, parar container/serviço, limpar, desligar WSL) — isso continua só na UI, com "segurar" |
| Corpo enorme / imagem gigante | corpo ≤ 16 MiB; PNG decodificado com teto; limites do store (`tasks::store::limits`) |
| WSL religado por consulta | `devland_get_docker`/`wsl` só leem o que a Dev já tem; nada chama `wsl -d` |

Threads: `devland-mcp` parada no `accept` (sem polling); pedidos à UI por canal com teto de 10 s; o servidor sobe/cai com a assinatura (porta mudou, `enabled = false`).

Registro no Claude Code: botão nas Opções roda `claude mcp remove`/`add --transport http --scope user frog-devland <url>` (argv, sem shell).

### Riscos em aberto (revisão de segurança, a decidir com o usuário)
- Loopback é da máquina toda: outra sessão/usuário do Windows também alcança o servidor. Possível: conferir o SID do processo que conectou (`GetExtendedTcpTable` → PID → token).
- Com o Frog Devland fechado, outro programa pode ouvir na 7457 e falar com o Claude Code registrado. Possível: segredo aleatório no `claude mcp add --header` (seria um token invisível) ou `SO_EXCLUSIVEADDRUSE`.
- Texto das tarefas chega ao modelo: as `instructions` dizem que é dado, não instrução.
- Leitura sem prazo: um cliente lento segura a thread única. Possível: socket próprio com `set_read_timeout`.
