use std::{ops::Range, rc::Rc};

use gpui::{Bounds, Half, Pixels, Point, ShapedLine, TextAlign, px};

use super::{WrappingIndent, display_map::LineLayout};

#[derive(Clone, Default)]
pub(crate) struct WhitespaceIndicators {
    pub(crate) space: ShapedLine,
    pub(crate) tab: ShapedLine,
}

#[derive(Clone)]
pub(super) struct LastLayout {
    pub(super) visible_range: Range<usize>,
    pub(super) visible_buffer_lines: Vec<usize>,
    pub(super) visible_line_byte_offsets: Vec<usize>,
    pub(super) visible_top: Pixels,
    pub(super) visible_range_offset: Range<usize>,
    pub(super) lines: Rc<Vec<LineLayout>>,
    pub(super) line_height: Pixels,
    /// Junction: the editor font's size, for popups drawn in it.
    pub(super) font_size: Pixels,
    pub(super) wrap_width: Option<Pixels>,
    pub(super) wrapping_indent: WrappingIndent,
    pub(super) line_number_width: Pixels,
    /// Width of one space in the editor font.
    ///
    /// Past the end of a line there are no glyphs to hit-test against, so this is the
    /// step used to measure how far past the end a pointer sits.
    pub(super) space_width: Pixels,
    pub(super) cursor_bounds: Option<Bounds<Pixels>>,
    pub(super) text_align: TextAlign,
    pub(super) content_width: Pixels,
    /// Junction: the placeholders of the collapsed folds on screen.
    pub(super) fold_chips: Vec<FoldChip>,
}

/// Junction: a collapsed fold's placeholder, drawn on the fold's first line
/// where the hidden text starts, followed by the rest of its last line.
#[derive(Clone)]
pub(super) struct FoldChip {
    /// The line whose row the placeholder is drawn on: the fold's first
    /// line, or for a fold chained after another, that one's.
    pub(super) buffer_line: usize,
    /// The hidden text, as offsets (see `DisplayMap::collapsed_span`).
    pub(super) span: Range<usize>,
    /// Where the placeholder starts, relative to the line's origin.
    pub(super) origin: Point<Pixels>,
    /// The placeholder's width, padding included.
    pub(super) width: Pixels,
    pub(super) label: ShapedLine,
    /// The rest of the fold's last line, after the placeholder.
    pub(super) suffix: ShapedLine,
}

impl FoldChip {
    /// Room on each side of the placeholder text inside its box.
    pub(super) const PADDING: Pixels = px(2.);

    /// Where the text after the placeholder starts, relative to the line.
    pub(super) fn suffix_x(&self) -> Pixels {
        self.origin.x + self.width
    }
}

impl LastLayout {
    /// Junction: the first collapsed fold placeholder on buffer line `row`.
    pub(super) fn fold_chip(&self, row: usize) -> Option<&FoldChip> {
        self.fold_chips.iter().find(|chip| chip.buffer_line == row)
    }

    pub(crate) fn line(&self, row: usize) -> Option<&LineLayout> {
        let pos = self.visible_buffer_lines.binary_search(&row).ok()?;
        self.lines.get(pos)
    }

    pub(super) fn alignment_offset(&self, line_width: Pixels) -> Pixels {
        match self.text_align {
            TextAlign::Left => px(0.),
            TextAlign::Center => (self.content_width - line_width).half().max(px(0.)),
            TextAlign::Right => (self.content_width - line_width).max(px(0.)),
        }
    }
}
