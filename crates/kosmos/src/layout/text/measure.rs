use crate::layout::{TextLayout, TextWrap};

/// Adapts [`TextLayout::new`] to taffy's measure contract: a known or definite
/// width wraps to it, min-/max-content map to [`TextWrap::MinContent`] /
/// [`TextWrap::None`].
pub fn measure_inline(
    runs: &[&str],
    known: taffy::Size<Option<f32>>,
    available: taffy::Size<taffy::AvailableSpace>,
) -> taffy::Size<f32> {
    let wrap = match (known.width, available.width) {
        (Some(width), _) => TextWrap::Width(width.floor().max(0.0) as u16),
        (None, taffy::AvailableSpace::Definite(width)) => {
            TextWrap::Width(width.floor().max(0.0) as u16)
        }
        (None, taffy::AvailableSpace::MinContent) => TextWrap::MinContent,
        (None, taffy::AvailableSpace::MaxContent) => TextWrap::None,
    };

    let layout = TextLayout::new(runs, wrap, DEFAULT_TAB_WIDTH);

    taffy::Size {
        width: f32::from(layout.width),
        height: f32::from(layout.height),
    }
}

pub const DEFAULT_TAB_WIDTH: u16 = 4;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measure_runs_maps_available_space() {
        let known = taffy::Size {
            width: None,
            height: None,
        };

        let max = measure_inline(
            &["Hello wonderful world"],
            known,
            taffy::Size {
                width: taffy::AvailableSpace::MaxContent,
                height: taffy::AvailableSpace::MaxContent,
            },
        );
        assert_eq!((max.width, max.height), (21.0, 1.0));

        let min = measure_inline(
            &["Hello wonderful world"],
            known,
            taffy::Size {
                width: taffy::AvailableSpace::MinContent,
                height: taffy::AvailableSpace::MaxContent,
            },
        );
        assert_eq!((min.width, min.height), (9.0, 3.0));

        let definite = measure_inline(
            &["Hello wonderful world"],
            known,
            taffy::Size {
                width: taffy::AvailableSpace::Definite(9.0),
                height: taffy::AvailableSpace::MaxContent,
            },
        );
        assert_eq!((definite.width, definite.height), (9.0, 3.0));
    }
}
