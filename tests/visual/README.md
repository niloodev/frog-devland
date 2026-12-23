# Regressão visual

`scripts/visual-check.ps1` sobe o app (instâncias `vcheck-N`, `-Jobs` por vez, build com `debug-shot`) com dados fixos
(`DEVLAND_FIXTURE`), tema fixo (`theme.toml`) e as 4 ilhas (`config.toml`), captura o roteiro de cada módulo
no claro e no escuro e compara com a base em `target/visual/baseline` (fica fora do git: depende do monitor,
do DPI e das fontes desta máquina). `-Update` grava a base. Relatório: `target/visual/diff/report.html`.

Capturas estáveis: o app não pega o teclado, ignora a perda de foco e as janelas por cima, e espera 400 ms (`debug::REDRAW`)
antes de cada foto. Duas rodadas seguidas dão 0 diferenças; se não derem, há algo a corrigir.

Uso: `.\scripts\visual-check.ps1 [-Update] [-NoBuild] [-Scenarios base,en,pseudo] [-Themes dark,light] [-Jobs 4]` (padrão: `base`, claro e escuro).

## Cenários (`-Scenarios`)
| Cenário | O que mostra |
|---|---|
| `base` | dados fixos de todas as ilhas, em pt-BR |
| `en` | os mesmos, em inglês |
| `pseudo` | pseudo-idioma (textos ~40% maiores) |
| `setup` | janela de configuração em "Revisar" (todos os passos, inclusive Manutenção), ambiente fictício |
| `update`, `update-failed`, `update-winget` | Dev com a versão nova pronta (cartão no topo da Geral), com o reinício que não deu e com o comando do winget em Opções |
| `no-wsl` | Dev numa máquina sem WSL |
| `docker-win` | Dev com o Docker do Windows |
| `no-docker` | Dev sem Docker |
| `no-wt` | Dev sem Windows Terminal (console) |
| `podman` | Dev sem WSL, com Podman, Cygwin e o IntelliJ como editor padrão |
