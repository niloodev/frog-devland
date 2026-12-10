//! Grade das ilhas: a área de trabalho de cada monitor dividida em `COLS × ROWS` células. Cada ilha
//! ocupa um retângulo de células (`area = [col, linha, largura, altura]`, 0-based) e nenhuma se sobrepõe.

/// Colunas da grade.
pub const COLS: u8 = 12;
/// Linhas da grade.
pub const ROWS: u8 = 8;

/// Retângulo de células.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Cells {
    /// Coluna inicial.
    pub x: u8,
    /// Linha inicial.
    pub y: u8,
    /// Largura (colunas).
    pub w: u8,
    /// Altura (linhas).
    pub h: u8,
}

impl Cells {
    /// De `[x, y, w, h]`.
    pub fn from_arr([x, y, w, h]: [u8; 4]) -> Self {
        Self { x, y, w, h }
    }

    /// Para `[x, y, w, h]`.
    pub fn arr(self) -> [u8; 4] {
        [self.x, self.y, self.w, self.h]
    }

    /// Cabe na grade e tem ao menos uma célula.
    pub fn valid(self) -> bool {
        self.w >= 1 && self.h >= 1 && u16::from(self.x) + u16::from(self.w) <= u16::from(COLS) && u16::from(self.y) + u16::from(self.h) <= u16::from(ROWS)
    }

    /// Divide alguma célula com `o`.
    pub fn overlaps(self, o: Self) -> bool {
        let (ax2, ay2, bx2, by2) = (u16::from(self.x) + u16::from(self.w), u16::from(self.y) + u16::from(self.h), u16::from(o.x) + u16::from(o.w), u16::from(o.y) + u16::from(o.h));
        u16::from(self.x) < bx2 && u16::from(o.x) < ax2 && u16::from(self.y) < by2 && u16::from(o.y) < ay2
    }

    /// Contém a célula `(cx, cy)`.
    pub fn contains(self, cx: u8, cy: u8) -> bool {
        (self.x..self.x.saturating_add(self.w)).contains(&cx) && (self.y..self.y.saturating_add(self.h)).contains(&cy)
    }
}

/// Retângulo `(x, y, w, h)` das células `c` numa área `(w, h)` com `gap` na borda e entre células
/// (mesma conta do posicionamento em px, aqui em DIPs para desenhar a grade). Puro.
pub fn rect(area: (f32, f32), gap: f32, c: Cells) -> (f32, f32, f32, f32) {
    let cw = ((area.0 - gap * (f32::from(COLS) + 1.0)) / f32::from(COLS)).max(1.0);
    let ch = ((area.1 - gap * (f32::from(ROWS) + 1.0)) / f32::from(ROWS)).max(1.0);
    let x = gap + f32::from(c.x) * (cw + gap);
    let y = gap + f32::from(c.y) * (ch + gap);
    (x, y, f32::from(c.w) * cw + f32::from(c.w.saturating_sub(1)) * gap, f32::from(c.h) * ch + f32::from(c.h.saturating_sub(1)) * gap)
}

/// Célula sob o ponto `(px, py)` (DIPs) na área `(w, h)`; fora da área, a da borda. Puro.
pub fn cell_at(area: (f32, f32), p: (f32, f32)) -> (u8, u8) {
    let cx = (p.0 / area.0.max(1.0) * f32::from(COLS)).floor().clamp(0.0, f32::from(COLS - 1)) as u8;
    let cy = (p.1 / area.1.max(1.0) * f32::from(ROWS)).floor().clamp(0.0, f32::from(ROWS - 1)) as u8;
    (cx, cy)
}

/// Células mais próximas de um retângulo `(x, y, w, h)` (DIPs) na área `(w, h)`. Puro.
pub fn snap(area: (f32, f32), r: (f32, f32, f32, f32)) -> Cells {
    let (fw, fh) = (area.0.max(1.0) / f32::from(COLS), area.1.max(1.0) / f32::from(ROWS));
    let x0 = (r.0 / fw).round().clamp(0.0, f32::from(COLS - 1)) as u8;
    let y0 = (r.1 / fh).round().clamp(0.0, f32::from(ROWS - 1)) as u8;
    let x1 = ((r.0 + r.2) / fw).round().clamp(f32::from(x0) + 1.0, f32::from(COLS)) as u8;
    let y1 = ((r.1 + r.3) / fh).round().clamp(f32::from(y0) + 1.0, f32::from(ROWS)) as u8;
    Cells { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }
}

/// Maior retângulo dentro de `want` (preso a um dos 4 cantos) que não sobrepõe `others`. `None` se nem
/// uma célula couber. Puro.
pub fn fit(want: Cells, others: &[Cells]) -> Option<Cells> {
    if !others.iter().any(|o| o.overlaps(want)) {
        return Some(want);
    }
    // Tenta encolher pela direita/baixo e pela esquerda/cima; fica com a maior área.
    let mut best: Option<Cells> = None;
    for w in (1..=want.w).rev() {
        for h in (1..=want.h).rev() {
            for (dx, dy) in [(0, 0), (want.w - w, 0), (0, want.h - h), (want.w - w, want.h - h)] {
                let c = Cells { x: want.x + dx, y: want.y + dy, w, h };
                if !others.iter().any(|o| o.overlaps(c)) && best.is_none_or(|b| u16::from(b.w) * u16::from(b.h) < u16::from(w) * u16::from(h)) {
                    best = Some(c);
                }
            }
        }
    }
    best
}

/// Lado em que `o` está em relação a `old` (horizontal tem prioridade; diagonal conta como horizontal).
#[derive(Clone, Copy)]
enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

fn side(old: Cells, o: Cells) -> Option<Side> {
    if o.x + o.w <= old.x {
        Some(Side::Left)
    } else if o.x >= old.x + old.w {
        Some(Side::Right)
    } else if o.y + o.h <= old.y {
        Some(Side::Top)
    } else if o.y >= old.y + old.h {
        Some(Side::Bottom)
    } else {
        None
    }
}

/// Redimensiona `old` para `want` empurrando as vizinhas (`others`) pelo lado compartilhado: cada uma
/// encolhe até no mínimo `min` células (ou o que já tinha, se for menos) e `want` para aí. Devolve a área
/// final e as vizinhas (mesma ordem; as não tocadas, iguais). Se empurrar não resolver, cai no [`fit`]
/// sem mexer nas vizinhas. Puro.
pub fn push(old: Cells, want: Cells, others: &[Cells], min: u8) -> Option<(Cells, Vec<Cells>)> {
    let fallback = || fit(want, others).map(|c| (c, others.to_vec()));
    let mut w = want;
    // 1º: limita `want` para cada vizinha manter o mínimo.
    for &o in others {
        if !o.overlaps(w) {
            continue;
        }
        let keep_w = min.min(o.w);
        let keep_h = min.min(o.h);
        match side(old, o) {
            Some(Side::Left) => {
                let right = w.x + w.w;
                w.x = w.x.max(o.x + keep_w).min(right.saturating_sub(1));
                w.w = right - w.x;
            }
            Some(Side::Right) => w.w = (o.x + o.w - keep_w).saturating_sub(w.x).max(1).min(w.w),
            Some(Side::Top) => {
                let bottom = w.y + w.h;
                w.y = w.y.max(o.y + keep_h).min(bottom.saturating_sub(1));
                w.h = bottom - w.y;
            }
            Some(Side::Bottom) => w.h = (o.y + o.h - keep_h).saturating_sub(w.y).max(1).min(w.h),
            None => return fallback(),
        }
    }
    // 2º: encolhe as vizinhas que ainda encostam na área nova.
    let mut out = others.to_vec();
    for o in out.iter_mut().filter(|o| o.overlaps(w)) {
        match side(old, *o) {
            Some(Side::Left) => o.w = w.x - o.x,
            Some(Side::Right) => {
                let end = o.x + o.w;
                o.x = w.x + w.w;
                o.w = end.saturating_sub(o.x);
            }
            Some(Side::Top) => o.h = w.y - o.y,
            Some(Side::Bottom) => {
                let end = o.y + o.h;
                o.y = w.y + w.h;
                o.h = end.saturating_sub(o.y);
            }
            None => return fallback(),
        }
    }
    let ok = w.valid() && out.iter().all(|o| o.valid() && !o.overlaps(w)) && out.iter().enumerate().all(|(i, a)| out.iter().skip(i + 1).all(|b| !a.overlaps(*b)));
    if ok { Some((w, out)) } else { fallback() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_shrinks_neighbor() {
        let (dev, tasks) = (Cells { x: 9, y: 0, w: 3, h: 8 }, Cells { x: 0, y: 0, w: 9, h: 8 });
        // A Dev cresce 2 colunas para a esquerda: a Task Land encolhe 2.
        let (me, out) = push(dev, Cells { x: 7, w: 5, ..dev }, &[tasks], 2).unwrap();
        assert_eq!(me, Cells { x: 7, y: 0, w: 5, h: 8 });
        assert_eq!(out, vec![Cells { w: 7, ..tasks }]);
        // Até o mínimo de 2 colunas da vizinha.
        let (me, out) = push(dev, Cells { x: 0, w: 12, ..dev }, &[tasks], 2).unwrap();
        assert_eq!((me.x, out[0].w), (2, 2));
        // A Task Land cresce para a direita: a Dev encolhe.
        let (me, out) = push(tasks, Cells { w: 10, ..tasks }, &[dev], 2).unwrap();
        assert_eq!((me.w, out[0]), (10, Cells { x: 10, y: 0, w: 2, h: 8 }));
        // Encolher não mexe em ninguém; sem vizinha, fica como pedido.
        assert_eq!(push(dev, Cells { x: 10, w: 2, ..dev }, &[tasks], 2).unwrap().1, vec![tasks]);
        assert_eq!(push(dev, Cells { x: 5, w: 7, ..dev }, &[], 2).unwrap().0, Cells { x: 5, y: 0, w: 7, h: 8 });
    }

    #[test]
    fn push_vertical() {
        let (top, bottom) = (Cells { x: 0, y: 0, w: 12, h: 4 }, Cells { x: 0, y: 4, w: 12, h: 4 });
        let (me, out) = push(top, Cells { h: 6, ..top }, &[bottom], 2).unwrap();
        assert_eq!((me.h, out[0]), (6, Cells { x: 0, y: 6, w: 12, h: 2 }));
    }

    #[test]
    fn overlap_and_bounds() {
        let a = Cells { x: 0, y: 0, w: 9, h: 8 };
        let b = Cells { x: 9, y: 0, w: 3, h: 8 };
        assert!(a.valid() && b.valid() && !a.overlaps(b));
        assert!(a.overlaps(Cells { x: 8, y: 7, w: 1, h: 1 }));
        assert!(!Cells { x: 10, y: 0, w: 3, h: 1 }.valid());
        assert!(!Cells { x: 0, y: 0, w: 0, h: 1 }.valid());
        assert!(b.contains(11, 7) && !b.contains(8, 0));
    }

    #[test]
    fn rect_and_snap_round_trip() {
        let area = (1920.0, 1040.0);
        let c = Cells { x: 9, y: 0, w: 3, h: 8 };
        let r = rect(area, 16.0, c);
        assert!((r.0 + r.2 - (1920.0 - 16.0)).abs() < 0.01, "encosta na margem direita");
        assert_eq!(snap(area, r), c);
        assert_eq!(cell_at(area, (1919.0, 1039.0)), (11, 7));
    }

    #[test]
    fn fit_avoids_neighbors() {
        let dev = Cells { x: 9, y: 0, w: 3, h: 8 };
        let want = Cells { x: 0, y: 0, w: 11, h: 8 };
        assert_eq!(fit(want, &[dev]), Some(Cells { x: 0, y: 0, w: 9, h: 8 }));
        assert_eq!(fit(dev, &[dev]), None);
    }
}
