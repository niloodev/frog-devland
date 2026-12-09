# Roadmap

Escopo atual: ilhas flutuantes no desktop, visual Windows 11 (ADR 0002). M0–M5c (substituir a barra) foram encerrados e o código removido; histórico em `docs/VALIDAR.md` e no ADR 0002. Cada etapa termina com o workflow dos 4 agentes (`CLAUDE.md`).

| # | Entrega | Critério | Status |
|---|---|---|---|
| I0 | Remover barra/dock/fail-safe/módulos de status | compila, testes verdes, barra do Windows intocada | ✅ |
| I1 | Tema Windows 11: claro/escuro e destaque do sistema ao vivo, Mica/Acrylic, Segoe UI Variable, ícones Segoe Fluent | trocar o tema do Windows muda a ilha sem reiniciar | ✅ (validar) |
| I2 | Multi-monitor: `monitor = "primary" \| "all"`, reage a conectar/desconectar | cópia aparece/some com o monitor | ✅ (validar) |
| I3 | Ilha Dev: WSL (status, RAM, Terminal, desligar segurando 0,9 s), CPU/RAM/GPU/VRAM com gráficos | dados batem com o Gerenciador de Tarefas | ✅ |
| I4 | Dev v2: abas Geral/Docker/Android/Projetos; MSYS; containers (parar segurando), emuladores (ligar/desligar), Android Studio, pastas Windows/WSL (VS Code, Terminal, Explorer) | containers/emuladores/pastas batem com `docker ps`, Device Manager e Explorer; WSL desligado nunca é religado sozinho | ✅ (validar) |
| I4.1 | Dev v3: trilho lateral, densidade compacta, altura pelo conteúdo | nada pula ao trocar de aba ou ao carregar; rola acima de `size[1]` | ✅ (validar) |
| I4.2 | Dev v4: Geral (Sistema + Portas), Desenvolvimento (WSL + Windows·MSYS, disco e compactar), Docker (todos, iniciar/reiniciar/logs, compose), Projetos (branch; Terminal no WSL já na pasta), Opções (⚙), Win+Shift+D, largura pela borda, notificações | Opções gravam e o hot-reload aplica; portas/versões batem com `netstat -ano` / `--version` | ✅ (validar) |
| I4.3 | Desenvolvimento com sub-abas WSL | Windows; Android dentro de Windows; disco (arquivo × em uso); compactar consertado (esparso via `fstrim`); ⚙ junto do trilho; ferramentas e infos do WSL em grade | Compactar reduz o ocupado no Windows; nada some do que existia | ✅ (validar) |
| I4.4 | Aba Limpeza: Disco C: + histórico, caches da skill `limpeza-pc`, Docker (imagens soltas + cache de build), wipe de emulador, Claude Code com a skill `limpeza-pc` embutida (pasta própria + `NOTAS.md` da máquina) | tamanhos batem com o Explorer; segurar limpa e o livre do C: sobe | ✅ (validar) |
| I4.5 | Passada de RAM: renderizador CPU (tiny-skia) como padrão, GPU opcional em Opções; Android em 2 cartões; Projetos sem Recentes | ≤ 30 MB privados em idle (medido 25,5 vs 183 MB no wgpu; ADR 0001) | ✅ (validado: renderizador) |
| I4.6 | Aba Processos: Apps (janelas + bandeja; menu nativo), Processos (todos, CPU/Memória, segurar encerra), Serviços (▷ / segurar, UAC se preciso), pesquisa com teclado só enquanto digita; seletor de sub-abas padronizado (`docs/DESIGN.md`) | números batem com o Gerenciador de Tarefas; listas por evento ou só com a sub-aba à vista | ✅ (validar) |
| I5 | Próximas ilhas | a definir com o usuário | — |
| I6 | Autostart (HKCU Run), na aba Opções | aparece em Configurações › Apps › Inicialização | ✅ (validar) |
| I7 | Menu de opções para customizar as ilhas (monitor etc.); corrigir `monitor = "all"`: o estado é um só (o "segurar" e a aba mudam em todas as cópias) | pedido do usuário | ◐ menu feito (I4.2); falta o estado por cópia em `all` |
