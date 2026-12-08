# ADR 0001 — Stack de GUI
Status: **aceito** · 2026-12-04. Stack (iced + wgpu DX12/DComp) e orçamento seguem valendo; visual e escopo revistos pelo ADR 0002 (ilhas, Fluent, Mica). Medições abaixo são do escopo antigo (barra).

## Decisão
- `iced` 0.14 `daemon` (multi-window) com **wgpu DX12 + DirectComposition** (alpha real).
- **Orçamento de RAM revisto pelo usuário:** ≤ 200 MB sob estresse. O motivo são shaders e animações nos módulos futuros.
- O tiny-skia continua compilado como fallback (`ICED_BACKEND=tiny-skia`).
- O `iced_wgpu` recebe um patch (`vendor/iced_wgpu/DEVLAND_PATCH.md`): DX12 forçado, `DxgiFromVisual`, alpha `PreMultiplied` e atlas de imagem 512 (era 2048 = 16 MB por janela).

## Medição (spike M0, release, idle, `scripts/measure-idle.ps1`)
Máquina: RTX 5080, Win11 26200.

| Renderer | Surfaces | Private MB | WS MB | CPU % | Threads |
|---|---|---|---|---|---|
| wgpu Vulkan (auto, sem patch) | 3 | 240–268 | 182–205 | ~0 | 48–52 |
| **wgpu DX12 + DComp (patch)** | 1 | **122** | **93** | 0,01 | 19 |
| **wgpu DX12 + DComp (patch)** | 3 | **124** | **96** | 0,02–0,04 | 19 |
| tiny-skia | 3 | 3 | 15 | 0 | 6 |
| **wgpu DX12 + DComp (M2, config)** | 3 | **124** | **96** | 0,003 | 21 |
| **wgpu DX12 + DComp (M2, estresse = `MAX_SURFACES`)** | 16 | **165** | **119** | 0,003 | 21 |
| wgpu + imagem (atlas 2048, sem patch), M3 | 3 | 178 | 105 | 0,07 | 25 |
| **wgpu + imagem (atlas 512, patch), M3 com `core.windows` pós-review** | 3 | **124** | **98** | 0,007 | 26 |
| **M4: `core.windows` + `core.launcher`** | 3 | **126** | **99** | ~0 | 25 |
| **M5a: + `core.start` + `core.clock`** | 3 | **127** | **100** | ~0 | 26 |

Cada surface extra custa ~3 MB (M2: 3 → 16 = +41 MB), então 16 surfaces ficam dentro do teto de 200 MB. O `dwm.exe` fica em ~0,3% de CPU com Mica ou Acrylic.

## Por quê
- Shaders, animações e alpha por pixel real só existem no wgpu.
- O iced é retido/reativo (redraw só por `Message`), ao contrário do egui (imediato).
- O DX12 custa metade do Vulkan.
- O wgpu do iced sem patch usa `DxgiFromHwnd`, que só oferece alpha `Opaque`, ou seja, sem transparência.

## Riscos
| Risco | Mitigação |
|---|---|
| Patch vendorizado diverge do upstream | o patch tem 5 pontos (`DEVLAND_PATCH.md`); reaplicar ao atualizar |
| Sem RenderDoc com DComp | `WGPU_DX12_PRESENTATION_SYSTEM` não é lido; para depurar, reverter o patch localmente |
| Baseline do driver muda com a GPU | medir de novo em cada milestone |

## Backdrop (validação visual, M0)
| Achado | Decisão |
|---|---|
| Mica = cor sólida tingida pelo wallpaper (quase preta no dark) | M0: padrão Acrylic. **M3: padrão `none`** (referência rudo: painel próprio com raio 20; o DWM limita o raio a 8). Acrylic/Mica opcionais |
| O DWM só desenha backdrop em janela ativa, e surface é `NOACTIVATE` | subclass `WM_NCACTIVATE`→TRUE (`style::keep_backdrop_active`) |
| Frame estendido + "ativa" faz o DWM desenhar o botão ✕ | remover `WS_CAPTION/SYSMENU/MIN/MAXBOX` |
| Alpha real confirmado (pixel com `backdrop = "none"` = desktop) | ✅ tinta própria por cima do Acrylic (`color.<modo>.tint`, M2); sem backdrop a tinta fica opaca |
