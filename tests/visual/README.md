# Regressão visual

`scripts/visual-check.ps1` sobe o app (instância `vcheck`, build com `debug-shot`) com dados fixos
(`DEVLAND_FIXTURE`), tema fixo (`theme.toml`) e as 4 ilhas (`config.toml`), captura o roteiro de cada módulo
no claro e no escuro e compara com a base em `target/visual/baseline` (fica fora do git: depende do monitor,
do DPI e das fontes desta máquina). `-Update` grava a base. Relatório: `target/visual/diff/report.html`.
