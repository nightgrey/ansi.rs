use std::collections::HashMap;
use std::io::BufReader;
use std::sync::{Mutex, OnceLock};

use parley::{FontContext, layout::{Alignment, Layout, LineBreakPolicy}, LayoutContext, TextStyle, InlineBoxKind, InlineBox, FontWidth, FontWeight};
use rapidhash::fast::{RandomState, RapidHasher};
use smallvec::SmallVec;
use taffy::style::AvailableSpace;
use taffy::{Size};
use tree::Tree;
use crate::{Element, ElementId, ElementKind, TextAlign};

fn layout_ctx() -> &'static Mutex<LayoutContext> {
    static LAYOUT_CTX: OnceLock<Mutex<LayoutContext>> = OnceLock::new();

    LAYOUT_CTX.get_or_init(|| Mutex::new(LayoutContext::new()))
}

fn font_ctx() -> &'static Mutex<FontContext> {
    static FONT_CTX: OnceLock<Mutex<FontContext>> = OnceLock::new();

    FONT_CTX.get_or_init(|| Mutex::new(FontContext::new()))
}

// ---------------------------------------------------------------------------
// Public entry point – mirrors the original `TextLayout::new`
// ---------------------------------------------------------------------------
pub fn measure_inline(
    tree: &Tree<ElementId, Element>,
    id: ElementId,
    known: taffy::Size<Option<f32>>,
    available: taffy::Size<taffy::AvailableSpace>,
) -> taffy::Size<f32> {
    // Build Parley layout.
    let mut font_ctx = font_ctx().lock().unwrap();
    let mut layout_ctx = layout_ctx().lock().unwrap();
  
    let mut builder = layout_ctx.tree_builder(&mut font_ctx, 1.0, true, &TextStyle::default());
    let element_style = &tree[id].style;
    for child in tree.children(id) {
        let child = &tree[child];

        if let ElementKind::Span(text) = child.kind {
            builder.push_text(text.as_ref());
        }
    }
    // Configure wrapping.
    let wrap = match (known.width, available.width) {
        (Some(width), _) => crate::TextWrap::Width(width.floor().max(0.0) as u16),
        (None, taffy::AvailableSpace::Definite(width)) => {
            crate::TextWrap::Width(width.floor().max(0.0) as u16)
        }
        (None, taffy::AvailableSpace::MinContent) => crate::TextWrap::MinContent,
        (None, taffy::AvailableSpace::MaxContent) => crate::TextWrap::None,
    };

    let limit = match wrap {
        crate::TextWrap::Width(limit) => Some(limit),
        _ => None,
    };
    let  (mut layout, s) = builder.build();
    layout.break_all_lines(limit.map(|v| v as f32));
    match  element_style.text_align {
        Some(align) => layout.align(match align {
            TextAlign::Start => parley::Alignment::Start,
            TextAlign::Center => parley::Alignment::Center,
            TextAlign::End => parley::Alignment::End,
        }, parley::AlignmentOptions::default()),
        None => {},
    };
    
    (layout, s)
}

// ---------------------------------------------------------------------------
// Helper: convert Parley layout to taffy Size.
// ---------------------------------------------------------------------------
fn to_size(layout: &Layout<f32>, font_units_per_cell: f32) -> Size<f32> {
    let width = layout
        .lines()
        .map(|line| line.advance())
        .fold(0.0_f32, f32::max);
    let height = layout.lines().len() as f32 * layout.font_metrics().line_gap;
    Size { width: width / font_units_per_cell, height: height / font_units_per_cell }
}

// Re‑export the original enum for convenience.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TextWrap {
    None,
    Width(u16),
    MinContent,
}
