# Swamp Land: spike F0 (`claude -p` headless no Windows)

Feito em 2026-12-17 com o Claude Code 2.1.352 no Windows 11 e o login da assinatura, sem `ANTHROPIC_API_KEY`. Os testes usaram o modelo `haiku` para gastar pouco.

## Comando
```
claude -p --input-format stream-json --output-format stream-json --verbose
       --include-partial-messages --permission-prompt-tool stdio [--resume <id>]
```
- **cwd**: o lar do Wooglet. O CLI carrega o `CLAUDE.md` de lá; a config do app (settings, MCP, persona) entra por `--settings`, `--mcp-config` e `--append-system-prompt-file`, de fora do cwd (ADR 0004).
- **stdin**: uma linha JSON por mensagem: `{"type":"user","message":{"role":"user","content":"..."}}`.

## Resultado
| Item | Resultado | Evidência |
|---|---|---|
| Vários turnos num processo | ✅ Um `result` por turno, com o mesmo `session_id`. Mensagens que chegam com o turno em andamento **são juntadas** no turno seguinte | 2ª pergunta lembrou a 1ª |
| Deltas de texto | ✅ `stream_event` → `content_block_delta` com `text_delta`. O pensamento chega como `thinking_delta` | |
| Assinatura | ✅ Sem API key. O CLI emite `rate_limit_event` com `unifiedWindows.five_hour/seven_day.{utilization, resetsAt}` | Pode alimentar a Claude Land |
| Hooks em `-p` | ✅ `SessionStart` (`startup` e `compact`) roda, e o stdout entra no contexto. Os eventos `system/hook_started` e `hook_response` chegam no stream | O modelo leu a palavra injetada |
| `/compact` em `-p` | ✅ Basta mandar `/compact <foco>` como mensagem. Chega `system/compact_boundary` (`trigger`, `pre_tokens`, `post_tokens`), e depois o `SessionStart:compact` reinjeta o contexto | 53,7K → 19,1K tokens |
| Aprovação na UI | ✅ Com `--permission-prompt-tool stdio`, o CLI pede `{"type":"control_request","request_id":…,"request":{"subtype":"can_use_tool","tool_name","input","description","permission_suggestions","tool_use_id"}}` | O arquivo foi criado depois do "sim" |
| Responder a aprovação | ✅ `{"type":"control_response","response":{"subtype":"success","request_id":…,"response":{"behavior":"allow","updatedInput":{…}}}}`. Negar usa `{"behavior":"deny","message":"…"}` | |
| Sem `--permission-prompt-tool` | Chega `system/permission_denied`, e o modelo explica que não teve permissão | Fallback |
| Interromper | ✅ `{"type":"control_request","request_id":"x","request":{"subtype":"interrupt"}}` → `control_response` com sucesso; o turno termina em `result` com `subtype:"error_during_execution"`, e o processo continua vivo para a próxima mensagem | "voltei" depois da interrupção |
| Fim | Fechar o stdin encerra o processo depois do último turno | |

## Decisões
- **Aprovação** pelo stdio (`can_use_tool`), mostrada como cartão com botões pela ação ("Rodar" / "Não rodar", "Editar" / "Não editar"…). O servidor MCP do Devland não é necessário para isso.
- **Interromper** por `control_request interrupt`; nada de matar o processo.
- **Uso do plano**: o `rate_limit_event` pode alimentar a Claude Land quando ela estiver aberta (opcional, fora do escopo da I10).
- **Mensagem com turno em andamento**: a UI segura a mensagem nova até o `result` chegar, para cada fala do usuário ter a sua resposta.
- Etiqueta de humor e persona: via `--append-system-prompt-file` (em uso desde o B1).

## F0b: o chat completo (2026-12-17)
Testado com um driver em Perl (JSON::PP) sobre o mesmo comando.

| Item | Resultado |
|---|---|
| `initialize` | `control_request {subtype:"initialize"}` devolve `commands` (comandos e skills, com `argumentHint`), `models` (com `supportedEffortLevels`), `account`, `current_permission_mode`, `available_output_styles`, `agents`. Isso alimenta o menu de `/` e o seletor de modelo |
| Modo | `set_permission_mode` com `default`, `acceptEdits`, `plan` ou `auto` → sucesso + `system/status {permissionMode}`. `bypassPermissions` dá erro `bypass_not_launched` (o processo não sobe com a flag; o Wooglet não oferece esse modo) |
| Modelo | `set_model {model:"sonnet"}` → `{model:"claude-sonnet-5-5"}`; o turno seguinte usa o modelo novo |
| Pergunta (AskUserQuestion) | Chega como `can_use_tool` com `tool_name:"AskUserQuestion"`, `input.questions[] {question, header, options[{label, description}], multiSelect}` e `requires_user_interaction:true`. Resposta: `allow` com `updatedInput` = o input + `answers: {"<pergunta>": "<rótulo>"}`. Para multiSelect, rótulos separados por vírgula (padrão do SDK) |
| Plano (ExitPlanMode) | Chega como `can_use_tool` com `input.plan` (Markdown) e `planFilePath`. `allow` aprova o plano: chega `system/status {permissionMode:"default"}` e o trabalho segue. `deny` com mensagem devolve o pedido de ajuste |
| Lista de tarefas | `TodoWrite`/`Task*` chegam como `tool_use` nos `assistant`, sem pedir aprovação; a UI lê o `input` para desenhar a lista |

## Versões conferidas (`cargo run -p swamp --example probe`)
| Versão | Data | Resultado |
|---|---|---|
| 2.1.352 | 2026-12-17 | ✅ 89 comandos, 14 modelos, modos ok, processo no job |
