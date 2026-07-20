use std::borrow::Cow;
use unicode_linebreak::{BreakOpportunity, linebreaks};

use crate::{CellWidth, TextAlign};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Default)]
pub struct LineBuilder {
    fragments: Vec<Fragment>,
    lines: Vec<Line>,
    /// Index into `fragments` where the current line begins.
    line_start: usize,
    /// Pen position, including placed trailing whitespace.
    pub x: u16,
    /// Pen position after the last *visible* cluster on the current line.
    visible: u16,
    /// Fragment currently being extended.
    open: Option<Fragment>,
}

impl LineBuilder {
    pub fn is_empty(&self) -> bool {
        self.x == 0 && self.open.is_none() && self.fragments.len() == self.line_start
    }

    pub fn close_fragment(&mut self) {
        if let Some(fragment) = self.open.take() {
            self.fragments.push(fragment);
        }
    }

    /// `hard` (mandatory break / end of text) keeps explicit trailing
    /// whitespace in the line width; a soft wrap lets it hang.
    pub fn break_line(&mut self, hard: bool) {
        self.close_fragment();
        self.lines.push(Line {
            fragments: self.line_start..self.fragments.len(),
            width: if hard { self.x } else { self.visible },
        });
        self.line_start = self.fragments.len();
        self.x = 0;
        self.visible = 0;
    }

    pub fn place(
        &mut self,
        runs: &[&str],
        run_starts: &[usize],
        segment: Range<usize>,
        visible_until: usize,
        limit: Option<u16>,
        tab_width: u16,
    ) {
        for cluster in Cluster::iter(runs, run_starts, segment) {
            let visible = run_starts[cluster.run] + cluster.range.start < visible_until;

            // Emergency break: the segment alone is wider than the line, so
            // split at a grapheme boundary rather than dropping content. Only
            // visible clusters trigger it (trailing whitespace hangs), and a
            // single cluster wider than the line is placed overflowing rather
            // than split.
            if let Some(limit) = limit
                && visible
                && self.x > 0
            {
                let width = cluster.text.cell_width(self.x, tab_width);
                if width > 0 && self.x.saturating_add(width) > limit {
                    self.break_line(false);
                }
            }

            self.push(cluster, visible, tab_width);
        }

        self.close_fragment();
    }

    pub fn push(&mut self, cluster: Cluster<'_>, visible: bool, tab_width: u16) {
        let width = cluster.text.cell_width(self.x, tab_width);

        // Tabs advance the pen, other controls (`\n`, `\r`) advance nothing;
        // neither lands in a fragment.
        if cluster.text.contains(char::is_control) {
            self.close_fragment();
            self.x = self.x.saturating_add(width);
            return;
        }

        match &mut self.open {
            Some(fragment)
            if fragment.run == cluster.run && fragment.range.end == cluster.range.start =>
                {
                    fragment.range.end = cluster.range.end;
                    fragment.width = fragment.width.saturating_add(width);
                }
            _ => {
                self.close_fragment();
                self.open = Some(Fragment {
                    run: cluster.run,
                    range: cluster.range,
                    x: self.x,
                    width,
                });
            }
        }

        self.x = self.x.saturating_add(width);
        if visible {
            self.visible = self.x;
        }
    }

    pub fn finish(mut self) -> TextLayout {
        // `linebreaks` ends with a mandatory break, so the last line is
        // normally already closed; this catches the empty-iterator edge.
        if !self.is_empty() {
            self.break_line(true);
        }

        let width = self.lines.iter().map(|line| line.width).max().unwrap_or(0);
        let height = self.lines.len() as u16;

        TextLayout {
            fragments: self.fragments,
            lines: self.lines,
            width,
            height,
        }
    }
}

/// One grapheme cluster of a segment, addressed within its source run.
/// Clusters never span run boundaries: segmentation runs per run-slice, so a
/// combining sequence split across two runs breaks at the seam.
pub struct Cluster<'t> {
    pub run: usize,
    pub range: Range<usize>,
    pub text: &'t str,
}

impl Cluster<'_> {
    /// Grapheme clusters of the given global byte range, in order.
    pub fn iter<'a>(
        runs: &'a [&'a str],
        run_starts: &'a [usize],
        segment: Range<usize>,
    ) -> impl Iterator<Item = Cluster<'a>> {
        let (segment_start, segment_end) = (segment.start, segment.end);

        runs.iter().enumerate().flat_map(move |(run, text)| {
            let run_start = run_starts[run];
            let start = segment_start.saturating_sub(run_start).min(text.len());
            let end = segment_end.saturating_sub(run_start).min(text.len());

            text[start..end]
                .grapheme_indices(true)
                .map(move |(offset, cluster)| Cluster {
                    run,
                    range: (start + offset)..(start + offset + cluster.len()),
                    text: cluster,
                })
        })
    }
}


/// A slice of one input run placed on one line. Contains no control
/// characters and no tabs — the engine splits fragments around them — so a
/// fragment can be drawn with a single-row text primitive whose per-grapheme
/// advance agrees exactly with `width`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fragment {
    /// Index into the run slice handed to [`TextLayout::new`].
    pub run: usize,
    /// Byte range within that run.
    pub range: Range<usize>,
    /// Cell offset within the line, before alignment.
    pub x: u16,
    /// Width in display cells.
    pub width: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// Indices into [`TextLayout::fragments`].
    pub fragments: Range<usize>,
    /// Width in cells for sizing and alignment. Excludes whitespace hanging
    /// past a soft wrap, includes explicit trailing whitespace before a hard
    /// break (`Span(" ")` still measures one cell wide).
    pub width: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextLayout {
    pub fragments: Vec<Fragment>,
    pub lines: Vec<Line>,
    /// Widest line.
    pub width: u16,
    /// Number of lines.
    pub height: u16,
}

impl TextLayout {
    /// Lay `runs` out as one paragraph: UAX #14 segments greedily fill lines,
    /// fragments record where each placed slice of each run landed.
    pub fn new(runs: &[&str], wrap: TextWrap, tab_width: u16) -> Self {
        let joined: Cow<'_, str> = match runs {
            [] => return TextLayout::default(),
            [single] => Cow::Borrowed(*single),
            _ => Cow::Owned(runs.concat()),
        };

        if joined.is_empty() {
            return TextLayout::default();
        }

        let mut run_starts = Vec::with_capacity(runs.len());
        let mut offset = 0;
        for run in runs {
            run_starts.push(offset);
            offset += run.len();
        }

        let limit = match wrap {
            TextWrap::Width(limit) => Some(limit),
            _ => None,
        };

        let mut line_builder = LineBuilder::default();
        let mut previous = 0;

        // `linebreaks` yields the byte offset where the *next* line would start,
        // always ending with `(len, Mandatory)` — so a segment is the text
        // between opportunities, owning its trailing whitespace and any `\n`.
        for (end, opportunity) in linebreaks(&joined) {
            let segment = previous..end;
            previous = end;

            let visible_until = visible_until(runs, &run_starts, segment.clone());

            // Soft-wrap before the segment when its visible part cannot fit the
            // remainder of a non-empty line.
            if let Some(limit) = limit
                && !line_builder.is_empty()
                && visible_end(
                    runs,
                    &run_starts,
                    segment.clone(),
                    visible_until,
                    line_builder.x,
                    tab_width,
                ) > limit
            {
                line_builder.break_line(false);
            }

            line_builder.place(runs, &run_starts, segment, visible_until, limit, tab_width);

            match opportunity {
                BreakOpportunity::Mandatory => line_builder.break_line(true),
                BreakOpportunity::Allowed if wrap == TextWrap::MinContent => {
                    line_builder.break_line(false);
                }
                BreakOpportunity::Allowed => {}
            }
        }

        line_builder.finish()
    }
}

/// Global byte offset where a segment's trailing whitespace begins — the end
/// of its last cluster that is not spaces/tabs/controls.
pub fn visible_until(runs: &[&str], run_starts: &[usize], segment: Range<usize>) -> usize {
    let mut until = segment.start;

    for cluster in Cluster::iter(runs, run_starts, segment) {
        if !is_blank(cluster.text) {
            until = run_starts[cluster.run] + cluster.range.end;
        }
    }

    until
}

fn is_blank(cluster: &str) -> bool {
    cluster
        .chars()
        .all(|c| c == ' ' || c == '\t' || c.is_control())
}

/// Pen position after the segment's visible part when placed at `from`.
/// Not additive in general — tab widths depend on the starting column.
pub fn visible_end(
    runs: &[&str],
    run_starts: &[usize],
    segment: Range<usize>,
    visible_until: usize,
    from: u16,
    tab_width: u16,
) -> u16 {
    let mut x = from;

    for cluster in Cluster::iter(runs, run_starts, segment) {
        if run_starts[cluster.run] + cluster.range.start >= visible_until {
            break;
        }
        x = x.saturating_add(cluster.text.cell_width(x, tab_width));
    }

    x
}

/// The wrapping constraint a text layout pass runs under — the text analogue
/// of [`Available`](crate::layout::Available).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TextWrap {
    /// Never soft-wrap; only mandatory breaks (`\n`) end a line (max-content).
    None,
    /// Greedy-fill to the given width; an unbreakable chunk wider than the
    /// line splits at a grapheme boundary rather than losing content.
    Width(u16),
    /// Break at every opportunity: the result's width is the widest
    /// unbreakable chunk (min-content).
    MinContent,
}

impl TextAlign {
    /// Offset of a line's left edge within its content box:
    /// `(content_width - line_width)` scaled by the alignment, saturating at
    /// zero when the line overflows.
    #[must_use]
    pub fn offset(self, content_width: u16, line_width: u16) -> u16 {
        let slack = content_width.saturating_sub(line_width);

        match self {
            TextAlign::Start => 0,
            TextAlign::Center => slack / 2,
            TextAlign::End => slack,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(layout: &TextLayout) -> (u16, u16) {
        (layout.width, layout.height)
    }

    /// Reassemble the visible text of each line from its fragments.
    fn lines(runs: &[&str], layout: &TextLayout) -> Vec<String> {
        layout
            .lines
            .iter()
            .map(|line| {
                layout.fragments[line.fragments.clone()]
                    .iter()
                    .map(|f| &runs[f.run][f.range.clone()])
                    .collect()
            })
            .collect()
    }

    #[test]
    fn empty() {
        assert_eq!(
            TextLayout::new(&[], TextWrap::None, 4),
            TextLayout::default()
        );
        assert_eq!(
            TextLayout::new(&[""], TextWrap::None, 4),
            TextLayout::default()
        );
    }

    #[test]
    fn single_line() {
        let layout = TextLayout::new(&["Hello"], TextWrap::None, 4);
        assert_eq!(size(&layout), (5, 1));
        assert_eq!(lines(&["Hello"], &layout), ["Hello"]);
    }

    #[test]
    fn soft_wrap() {
        let runs = ["Hello world"];
        let layout = TextLayout::new(&runs, TextWrap::Width(6), 4);
        assert_eq!(lines(&runs, &layout), ["Hello ", "world"]);
        // The space hangs past the soft wrap: neither line width nor the
        // paragraph width counts it.
        assert_eq!(layout.lines[0].width, 5);
        assert_eq!(size(&layout), (5, 2));
    }

    #[test]
    fn wrap_width_exact_fit() {
        let runs = ["Hello world"];
        let layout = TextLayout::new(&runs, TextWrap::Width(11), 4);
        assert_eq!(size(&layout), (11, 1));
    }

    #[test]
    fn mandatory_break() {
        let runs = ["a\nb"];
        let layout = TextLayout::new(&runs, TextWrap::None, 4);
        assert_eq!(size(&layout), (1, 2));
        assert_eq!(lines(&runs, &layout), ["a", "b"]);
    }

    #[test]
    fn trailing_newline_closes_the_line_without_adding_one() {
        let layout = TextLayout::new(&["ab\n"], TextWrap::None, 4);
        assert_eq!(size(&layout), (2, 1));

        let layout = TextLayout::new(&["ab\n\n"], TextWrap::None, 4);
        assert_eq!(size(&layout), (2, 2));
    }

    #[test]
    fn crlf_is_one_break() {
        let layout = TextLayout::new(&["a\r\nb"], TextWrap::None, 4);
        assert_eq!(size(&layout), (1, 2));
    }

    #[test]
    fn explicit_trailing_space_is_kept_at_hard_breaks() {
        // A lone-space span is a 1-cell spacer, not a zero-size element.
        let layout = TextLayout::new(&[" "], TextWrap::None, 4);
        assert_eq!(size(&layout), (1, 1));

        let layout = TextLayout::new(&["ab \ncd"], TextWrap::None, 4);
        assert_eq!(layout.lines[0].width, 3);
    }

    #[test]
    fn wide_graphemes_wrap_without_splitting() {
        let runs = ["肏肏肏"];
        let layout = TextLayout::new(&runs, TextWrap::Width(4), 4);
        assert_eq!(lines(&runs, &layout), ["肏肏", "肏"]);
        assert_eq!(size(&layout), (4, 2));
    }

    #[test]
    fn overflowing_cluster_is_placed_not_split() {
        let layout = TextLayout::new(&["肏"], TextWrap::Width(1), 4);
        assert_eq!(size(&layout), (2, 1));
    }

    #[test]
    fn zwj_emoji_is_one_cluster() {
        let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F466}"; // 👨‍👩‍👦
        let runs = [family];
        let layout = TextLayout::new(&runs, TextWrap::Width(2), 4);
        assert_eq!(layout.lines.len(), 1);
        assert_eq!(layout.fragments.len(), 1);
        assert_eq!(&runs[0][layout.fragments[0].range.clone()], family);
    }

    #[test]
    fn emergency_break_splits_long_words_at_graphemes() {
        let runs = ["Hello"];
        let layout = TextLayout::new(&runs, TextWrap::Width(3), 4);
        assert_eq!(lines(&runs, &layout), ["Hel", "lo"]);
        assert_eq!(size(&layout), (3, 2));
    }

    #[test]
    fn tabs_advance_to_tab_stops() {
        let runs = ["a\tb"];
        let layout = TextLayout::new(&runs, TextWrap::None, 4);
        assert_eq!(size(&layout), (5, 1));
        // The tab is not part of any fragment; "b" starts at the tab stop.
        assert_eq!(layout.fragments.len(), 2);
        assert_eq!(&runs[0][layout.fragments[0].range.clone()], "a");
        assert_eq!(&runs[0][layout.fragments[1].range.clone()], "b");
        assert_eq!(layout.fragments[1].x, 4);

        let layout = TextLayout::new(&["abcd\te"], TextWrap::None, 4);
        assert_eq!(layout.fragments[1].x, 8);
    }

    #[test]
    fn min_content_is_the_widest_word() {
        let layout = TextLayout::new(&["Hello wonderful world"], TextWrap::MinContent, 4);
        assert_eq!(size(&layout), (9, 3));

        // Narrower than min-content: emergency breaks apply to Width only.
        let layout = TextLayout::new(&["Hello wonderful world"], TextWrap::Width(4), 4);
        assert!(layout.width <= 4);
    }

    #[test]
    fn max_content_is_the_widest_mandatory_line() {
        let layout = TextLayout::new(&["Hello wonderful\nworld"], TextWrap::None, 4);
        assert_eq!(size(&layout), (15, 2));
    }

    #[test]
    fn multi_run_fragments_map_back_to_their_runs() {
        let runs = ["Hello ", "world again"];
        let layout = TextLayout::new(&runs, TextWrap::Width(6), 4);
        assert_eq!(lines(&runs, &layout), ["Hello ", "world ", "again"]);

        for fragment in &layout.fragments {
            assert!(runs[fragment.run].get(fragment.range.clone()).is_some());
        }
        // The soft break between "world" and "again" falls inside run 1.
        assert_eq!(layout.fragments.last().unwrap().run, 1);
    }

    #[test]
    fn soft_break_across_run_boundary() {
        // No whitespace at the seam: "ab" + "cd" is one unbreakable segment
        // split across runs, so it wraps as a unit and emits two fragments.
        let runs = ["ab", "cd e"];
        let layout = TextLayout::new(&runs, TextWrap::Width(4), 4);
        // Line 1 carries the hanging space inside the second fragment.
        assert_eq!(lines(&runs, &layout), ["abcd ", "e"]);
        assert_eq!(layout.lines[0].width, 4);
        assert_eq!(layout.fragments[0].run, 0);
        assert_eq!(layout.fragments[1].run, 1);
        assert_eq!(layout.fragments[1].x, 2);
    }
}
