# Patch Frog Devland sobre iced_tiny_skia 0.14.1
Busque por `DEVLAND PATCH`.

| Arquivo | Mudança | Motivo |
|---|---|---|
| `src/layer.rs` (`Layer::damage`) | região danificada do texto com `.expand(1.0)` (quads e imagens já tinham) | glifo que encosta na borda da caixa (checkbox do Segoe Fluent Icons) passava 1 px de antialias para fora e deixava uma linha clara ao rolar (Task Land › checklist) |

Ao atualizar o iced, reaplique ou remova o patch se o upstream já corrigir.
