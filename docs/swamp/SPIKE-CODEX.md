# Swamp Land: spike do Codex (`codex app-server` no Windows)

Feito em 2026-12-22 com o `codex-cli` 0.179.0 (pacote npm oficial, integridade conferida), num `CODEX_HOME` descartável e **sem login**: um servidor local fazia o papel do modelo e pedia os comandos de teste. Pergunta: o Codex pode ser o cérebro do Wooglet sem quebrar as regras do [ADR 0004](../adr/0004-mascote-e-claude-headless.md)?

**Veredito:** as regras se cumprem, **só** com a configuração abaixo. **Decisão (2026-12-22): fora da 1.3**, até os termos do login dizerem se um app novo pode usá-lo; retomar daqui, pelos testes com login real.

## Regras do ADR 0004
| Regra | Cumpre? | Evidência |
|---|---|---|
| Nada roda sem aprovação | ✅ com `approvalPolicy: "untrusted"` | `git status`, `ls`, leitura e escrita: um `item/commandExecution/requestApproval` por comando, inclusive repetido e com um subagente aberto. Patch: `item/fileChange/requestApproval` |
| idem, no padrão `on-request` | ❌ | Com `workspace-write`, reescreveu o `AGENTS.md` e um arquivo **fora** do lar sem perguntar |
| Config plantada no lar não ganha execução | ✅ com a pasta `untrusted` | Com `danger-full-access`, o `thread/start` grava sozinho `trust_level = "trusted"`, e uma regra `allow` em `lar/.codex/rules` fez o comando rodar **sem perguntar**. Com `config.projects.<lar em minúsculas>.trust_level = "untrusted"` no `thread/start`, tudo voltou a pedir |
| O modelo não edita instruções nem config | 🟡 | Patch: chega como pedido, e o app recusa pelos caminhos. Shell: um perfil de permissão com o arquivo em `read` nega a escrita mesmo depois do "sim"; só passa com `require_escalated`, que é outro pedido, marcado |
| `memoria/` gravável | ✅ | `write` só nela, no perfil de permissão |
| MCP pede aprovação | ✅ com `default_tools_approval_mode = "prompt"` | Sem isso, a ferramenta que se declara `readOnlyHint` roda direto. O pedido chega em `mcpServer/elicitation/request` |
| O `~/.codex` do usuário não vaza | ✅ com `CODEX_HOME` próprio | Custo: um login separado, no fluxo do próprio Codex (`account/login/start`); o app não toca em tokens |
| Persona e memória | ✅ por `developerInstructions` | Com a pasta `untrusted`, o `AGENTS.md` do lar **não** é lido (`instructionSources` vazio): o texto vai pela thread |
| Nada vira "sempre" sozinho | ✅ por desenho | O protocolo oferece a escolha a cada pedido; o app nunca responde `acceptForSession` nem `acceptWithExecpolicyAmendment` |

Rules `forbidden` não bastam como barreira: valem pelo começo do comando, e outro jeito de escrever o mesmo arquivo não casa.

## Riscos
| Risco | Mitigação |
|---|---|
| A documentação só cita `on-request` e `never`; o `untrusted` está no esquema do binário, mas pode sair | O `thread/start` devolve a política em vigor: diferente de `untrusted` = o Wooglet não conversa e diz por quê |
| O comportamento muda entre versões | `examples/probe` repete estes casos, como já faz com o Claude Code |

## Termos do login (o que segura a entrega)
A [página do app-server](https://learn.chatgpt.com/docs/app-server) diz:
- "App-server authentication has never been permitted for commercial or hosted services."
- quem já fez um app local ou de código aberto com esse login "can continue using it", com a recomendação de migrar para o "Sign in with ChatGPT".

Não diz se um app local, gratuito e de código aberto **novo** pode usar.

## Falta (com login real)
- Deltas de texto, `thread/resume`, `turn/interrupt` e limites do plano.
- Conversas efêmeras: apagar o dia anterior por `thread/delete`.
