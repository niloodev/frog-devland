# ADR 0006: config v2 e idiomas (2026-12-17)

Parte da v1.0.0 (tarefa #194): o app passa a valer para outras pessoas, em pt-BR e inglês, e a config precisa crescer sem quebrar a de quem já usa.

## Config v2
| Antes (0.7.x) | Agora |
|---|---|
| `deny_unknown_fields`: chave nova ou antiga derrubava a config inteira | chave desconhecida vira **aviso** no log (`Loaded.warnings`); versões futuras (e, a partir da 1.0, a volta para uma anterior) não apagam as ilhas |
| `[nilo]` (nome do autor), `module = "nilo"`/`"claude"` | `[dev]`, `module = "dev"`/`"agents"`; os nomes antigos continuam aceitos (o código interno não mudou) |
| sem versão | `version = 2`, `language`, `setup` (assistente), `[dev] wsl/docker/terminal`, `[agents]`, `[swamp] home` |

- Migração única no boot (`edit::Change::MigrateV2`): backup `config.toml.antes-v1`, `[nilo]` vira `[dev]` no mesmo lugar, valores e comentários ficam, `setup = 1` (quem já usa não cai no assistente). Testada com a config real de um usuário da 0.7.2 (nomes trocados).
- Voltar para a 0.7.x: restaurar `config.toml.antes-v1` (a 0.7.x não aceita as chaves novas).

## Idiomas
| Opção | Decisão |
|---|---|
| Arquivos de catálogo com chaves (Fluent, gettext) | não: chave e texto saem de sincronia, e é mais uma dependência na RAM (ADR 0001) |
| **Texto nos dois idiomas lado a lado** (`t!("Ligar", "Turn on")`) | sim: o compilador garante as duas versões; quem escreve tela nova já escreve as duas |

- `language = "auto"` segue o idioma da interface do Windows (`GetUserDefaultUILanguage`; sem leitura, inglês): `pt*` = pt-BR, o resto = inglês; acompanha a troca ao reiniciar o app.
- Pseudo-idioma (`Pseudo`, só capturas: cenário `pseudo` do `visual-check`) acha corte e quebra antes da tradução.
- Desde a v1.3, o que vai ao modelo segue o idioma da interface (`m!`): persona e lar do Wooglet, hooks de memória, skills embutidas, o `CLAUDE.md` da pasta da Limpeza, respostas de cartão, descrições, `instructions` e erros do MCP. Não se traduz: `[[humor]]`, nomes de skills, ferramentas, campos e arquivos (`NOTAS.md`, `memoria/`), nem os logs.
- Trocar o idioma: o MCP muda na próxima lista de ferramentas, o Wooglet na próxima sessão, a `/tarefas` instalada na hora e a `/limpeza-pc` da Dev na próxima vez que for aberta. Texto editado pela pessoa nunca é trocado: ao instalar, a nossa versão vai para `.novo`; na troca de idioma, a `/tarefas` editada só fica como está. Notas, memória e quadros mantêm o idioma e os nomes de seção que já têm.
- Valores que o MCP copia do estado da tela (ex.: "Última limpeza", motivo de erro do Docker, erros de validação da Task Land, nomes padrão de quadro e colunas) seguem o idioma da tela; a skill `/tarefas` acha a coluna de concluídas pelo `done: true`, não pelo nome.
