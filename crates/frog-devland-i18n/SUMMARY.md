# frog-devland-i18n — resumo
Idioma da interface e do que vai ao modelo (ADR 0006). Os dois idiomas ficam lado a lado no código: nenhuma chave para sair de sincronia, nenhum texto sem tradução. Sem `unsafe`, sem dependências.

| Item | Forma | Nota |
|---|---|---|
| `m!("pt", "en")`, `for_model(idioma, pt, en)` | `-> &'static str` | texto que vai ao modelo ou ao MCP; pseudo = português |
| `t!("pt", "en")` | `-> &'static str` | texto no idioma atual; `Pseudo` alonga ~40% e acentua (só capturas de teste) |
| `set(Lang)` / `lang()` | `Lang::{PtBr, En, Pseudo}` | global (atômico); o app chama ao carregar a config e no hot-reload |
| `resolve(config, sistema)` | `"auto" \| "pt-BR" \| "en"` | `auto`: `pt*` do Windows = pt-BR, o resto = inglês; o `Pseudo` só entra por `set` (capturas) |
| `pseudo_of(texto)` | `-> String` | puro: a pseudo-tradução (`pick` é o auxiliar do `t!`) |
| `fmt(modelo, &[args])` | `-> String` | troca cada `{}` em ordem (o texto traduzido não é literal do `format!`) |
| `decimal(v, casas)` | `-> String` | `13,5` em pt-BR, `13.5` em inglês |
