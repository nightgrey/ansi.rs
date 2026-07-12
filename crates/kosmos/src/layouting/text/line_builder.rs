use crate::{CellWidth, TextFragment, TextLayout, TextLine};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Default)]
pub struct LineBuilder {
    fragments: Vec<TextFragment>,
    lines: Vec<TextLine>,
    /// Index into `fragments` where the current line begins.
    line_start: usize,
    /// Pen position, including placed trailing whitespace.
    pub x: u16,
    /// Pen position after the last *visible* cluster on the current line.
    visible: u16,
    /// Fragment currently being extended.
    open: Option<TextFragment>,
}

impl LineBuilder {
    pub fn line_is_empty(&self) -> bool {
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
        self.lines.push(TextLine {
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
                self.open = Some(TextFragment {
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
        if !self.line_is_empty() {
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
