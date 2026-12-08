# Patch Frog Devland sobre iced_wgpu 0.14.0
Busque por `DEVLAND PATCH`.

| Arquivo | Mudança | Motivo |
|---|---|---|
| `src/window/compositor.rs` | `Dx12SwapchainKind::DxgiFromVisual` | HWND puro = alpha só `Opaque`; DComp = PreMultiplied |
| `src/window/compositor.rs` | alpha `PreMultiplied` antes de `PostMultiplied` | DXGI recusa STRAIGHT em composição; o iced já mistura premultiplicado |
| `Cargo.toml` | dep `wgpu-types` | `Dx12SwapchainKind` não é reexportado pelo `wgpu` 27 |
| `src/settings.rs` | `Backends::DX12` no Windows | Vulkan custa ~2× de RAM (ADR 0001) |
| `src/image/atlas.rs` | `DEFAULT_SIZE` 2048 → 512 | atlas por janela: 16 MB → 1 MB (ícones de até 64 px) |

Ao atualizar o iced, reaplique ou remova o patch se o upstream já expuser essas opções.
