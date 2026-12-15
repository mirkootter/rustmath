use super::Node;
use crate::{common::Glyph, mathlist::GridKind};

impl<G: Glyph> Node<G> {
    pub(crate) fn new_grid(
        rows: Vec<Vec<Self>>,
        kind: GridKind,
        em: f32,
        axis_height: f32,
    ) -> Self {
        if rows.is_empty() {
            return Self::new_hbox(Vec::new());
        }

        let mut widths = vec![0.0_f32; rows.iter().map(Vec::len).max().unwrap_or(0)];
        let mut row_extents = Vec::with_capacity(rows.len());
        for row in &rows {
            // Keep a minimum row size even for short entries or empty cells.
            let mut height = 0.7 * em;
            let mut depth = 0.3 * em;
            for (column, cell) in row.iter().enumerate() {
                widths[column] = widths[column].max(cell.advance(false));
                height = height.max(cell.height(false));
                depth = depth.max(cell.depth());
            }
            row_extents.push((height, depth));
        }

        let mut offsets = Vec::with_capacity(widths.len());
        let mut advance = 0.0;
        for (column, width) in widths.iter().enumerate() {
            if column > 0 && (!matches!(kind, GridKind::Aligned) || column % 2 == 0) {
                advance += em;
            }
            offsets.push(advance);
            advance += width;
        }

        let row_gap = 0.2 * em;
        let total_height =
            row_extents.iter().map(|(h, d)| h + d).sum::<f32>() + row_gap * (rows.len() - 1) as f32;
        let top = axis_height + total_height / 2.0;
        let mut row_top = top;
        let mut children = Vec::new();
        for (row, (height, depth)) in rows.into_iter().zip(row_extents) {
            let baseline = row_top - height;
            for (column, cell) in row.into_iter().enumerate() {
                let slack = widths[column] - cell.advance(false);
                let offset = match kind {
                    GridKind::Matrix(_) => slack / 2.0,
                    GridKind::Aligned if column % 2 == 0 => slack,
                    GridKind::Aligned => 0.0,
                };
                children.push((offsets[column] + offset, baseline, cell));
            }
            row_top = baseline - depth - row_gap;
        }

        Self::Positioned {
            children,
            height: top.max(0.0),
            depth: (total_height - top).max(0.0),
            advance,
            accent_attachment: advance / 2.0,
        }
    }
}
