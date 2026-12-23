# ADR 0008: atualização pelo app (2026-12-22)

Pedido do usuário (F-16): "quero update automático pelo app". Antes, o app só avisava por toast e a troca dos quatro exes era à mão. Muda a invariante "o app nunca baixa nada".

## Decisões do usuário
| Tema | Decisão |
|---|---|
| Quando troca | baixa e confere em segundo plano e **pede ok** ("Reiniciar"); sem clique, entra na próxima abertura (também a baixada a pedido; no Desligado, só com clique); nada fecha sozinho |
| Onde aparece | aviso no topo da Dev › Geral ("Reiniciar" / "Depois", que some até a próxima abertura), toast e Opções › Geral |
| Confiança | sem certificado pago de código: assinatura própria do projeto |

## Como funciona
1. **Release**: `scripts/sign-update.ps1` gera `update.json` (versão, tamanho e SHA-256 do zip e de cada exe) e `update.json.sig` (ECDSA P-256). A chave privada só existe no secret `UPDATE_SIGNING_KEY` e na cópia do autor; a pública vai em `crates/updater/update-key.hex`. Compilar e assinar são jobs separados: dependências e testes nunca veem a chave. Sem o secret, com a chave errada ou com a tag diferente da versão, a release falha.
2. **Consulta** (`devland-update`): ao abrir, em "Procurar" e ao desbloquear a tela com mais de 24 h da última. Sem timer.
3. **Conferir antes de baixar**: assinatura, app, arquitetura e versão **maior** que a atual. Só então baixa para `%LOCALAPPDATA%\<app>\update\<versão>`, com o tamanho do manifesto como teto; confere o zip, extrai só os quatro nomes (`System32\tar.exe`) e confere cada exe.
4. **Troca** (`--apply-update`): o exe **novo** roda da pasta de preparo e avisa que está vivo; só então o app grava as tarefas pendentes e fecha. O aplicador espera, segura o mutex da instância, renomeia os atuais para `.old` e põe os novos na mesma pasta (status line, início com o Windows e ponte do MCP seguem certos).
5. **Volta atrás**: o aplicador abre o app novo e espera ele abrir uma janela (60 s). Se não abrir, os `.old` voltam, a versão antiga reabre e aquela versão não é tentada de novo. Queda no meio: a próxima abertura desfaz ou, se o app já é o novo, dá a troca por concluída; volta incompleta continua na partida seguinte. Falha de disco: na 3ª seguida, a versão é deixada de lado.

## Config
`updates` (já existia) continua só avisando; `auto_update = true` junto dela liga o download. São duas chaves, e não um valor novo em `updates`, porque a 1.2 recusaria a config inteira se alguém voltasse para ela. Quem tinha `updates = true` aceitou "nada é baixado" e fica assim até escolher.

## Quando não se aplica
| Caso | O que acontece |
|---|---|
| Versão que já não deu certo aqui | Opções › Geral diz isso e oferece a página das releases |
| Instalado pelo winget | aviso com `winget upgrade`; quem troca é ele |
| Pasta sem escrita, exe compilado aqui, aberto do zip | aviso com a página das releases |
| Instância de teste e capturas | não consulta (exceto com a feature `test-update`) |

## Riscos
| Risco | Mitigação |
|---|---|
| Release ou conta do GitHub comprometida | sem a chave privada, o app recusa; quem controlar o repositório **e** o secret ainda consegue publicar |
| Perder a chave | as versões instaladas deixam de aceitar atualização (troca à mão): a cópia fora do GitHub é obrigatória |
| Voltar para uma versão antiga com falha | só aceita versão maior |
| Alguém com acesso à conta do Windows trocar o preparo | hashes reconferidos na hora da troca; quem já escreve no perfil do usuário não precisa do atualizador |
| SmartScreen | o download pelo app não marca o arquivo como vindo da internet; a primeira instalação, à mão, continua com o aviso |

Teste: `scripts/test-update.ps1` (exes de verdade, pasta e chave descartáveis, 12 casos).
