<p align="center">
  <img src="./docs/assets/frog-devland-banner.png" alt="Frog Devland: ilhas no desktop para quem desenvolve no Windows 11" width="100%">
</p>

<h4 align="center">"Ilhas" flutuantes no desktop para quem desenvolve no Windows 11: sistema, WSL, Docker, emuladores Android, projetos, tarefas, seus agentes de IA e limpeza do PC, em janelas nativas leves no visual Fluent. Feito em Rust com <a href="https://iced.rs/" target="_blank">iced</a>.</h4>

<p align="center"><a href="./README.md">Read in English</a></p>

## O que é

- **Ilha Dev**: Geral (CPU, GPU, memória, portas), Desenvolvimento (WSL e Windows), Docker (Docker, Podman ou Rancher no Windows, ou o Docker dentro do WSL), Projetos (uma ou duas pastas), Processos, Limpeza e Opções.
- **Task Land**: quadros kanban com Markdown, imagens coladas, etiquetas, prioridade, entrega e checklist; cada tarefa tem uma chave curta (`F-12`) e as concluídas podem ser arquivadas em arquivos Markdown.
- **Agent Land**: limites de uso e sessões dos seus agentes de IA (Claude Code, Codex, Copilot CLI e opencode), com fixar, renomear e "Retomar" no terminal.
- **Swamp Land**: o Wooglet, um sapinho de pixel que conversa com um Claude Code headless.
- **Assistente de configuração** na primeira execução (idioma, o que existe na máquina, pastas, agentes e ilhas). Nada é gravado antes do "Aplicar".
- **Servidor MCP local** (só nesta máquina, com token em instalação nova) e uma ponte para agentes dentro do WSL, registrada pelo assistente (Opções › Revisar configuração › Agentes de IA) com a distro rodando.
- Leve e nativo (~25 MB de RAM no renderizador padrão), sem polling, segue o claro/escuro e a cor de destaque do Windows. Interface em **português e inglês**.

## Instalar

1. Baixe o `frog-devland-<versão>-windows-x64.zip` da [última release](https://github.com/niloodev/frog-devland/releases/latest).
2. Extraia os quatro `.exe` numa pasta sua (ex.: `%LOCALAPPDATA%\Programs\frog-devland\`), juntos.
3. Abra o `frog-devland.exe`: o assistente aparece. Dá para voltar a ele em **Dev › Opções › Revisar configuração** (lá também estão Reparar integrações, Remover integrações e Exportar diagnóstico).
4. **Atualizações** (desligadas por padrão; escolha no assistente ou em **Dev › Opções › Geral**): *Avisar* avisa e só baixa se você pedir; *Automático* baixa a versão nova do GitHub, confere a assinatura e pede para reiniciar (sem clique, a troca é na próxima abertura). Se a nova não abrir, a anterior volta. À mão: feche o app e troque os quatro arquivos. A config em `%APPDATA%\frog-devland` sempre fica.

## Requisitos

| | |
|---|---|
| Windows 11 x64 | Suporte oficial. Windows 10 funciona em "melhor esforço". |
| WSL 2, Docker/Podman/Rancher, Windows Terminal, editor, Android SDK | Opcionais: o app usa o que encontrar e esconde o resto. |
| Claude Code / Codex | Opcionais. MCP, skill `/tarefas`, sessões e limites para os dois (Windows e WSL); o Wooglet usa o Claude Code. |
| Copilot CLI / Antigravity / opencode | Opcionais, no Windows: MCP e skill `/tarefas`; sessões e "Retomar" do Copilot e do opencode (o Antigravity só lista as dele com login). Sem limites de uso. |

## Vindo da 0.7.x

A config é migrada uma vez (valores e comentários mantidos) e a antiga fica em `config.toml.antes-v1`. Para voltar para a 0.7.x, restaure esse arquivo. O lar do Wooglet escolhido em `[swamp] home` precisa ficar dentro da sua pasta de usuário.

Mais detalhes (arquitetura, build, regressão visual) no [README em inglês](./README.md) e no [`CHANGELOG.md`](./CHANGELOG.md).

**made by niloodev | Ezequiel Nilo** · Licença **MIT**
