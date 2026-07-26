//! End-to-end and per-stage benchmarks for the kosmos frame pipeline:
//! buffer ops → text layout → document layout (taffy) → paint → present.

use criterion::{Criterion, criterion_group, criterion_main};
use geometry::{Point, Rect};
use kosmos::*;
use std::hint::black_box;
use std::io;
use std::time::Duration;

const LOREM: &str = "Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do \
eiusmod tempor incididunt ut labore et dolore magna aliqua. Ut enim ad minim veniam, \
quis nostrud exercitation ullamco laboris nisi ut aliquip ex ea commodo consequat. \
Duis aute irure dolor in reprehenderit in voluptate velit esse cillum dolore eu \
fugiat nulla pariatur. Excepteur sint occaecat cupidatat non proident, sunt in culpa \
qui officia deserunt mollit anim id est laborum.";

const UNICODE: &str = "肏 The quick 🦊 jumps über the lazy 🐕 — naïve café résumé \
👨\u{200D}👩\u{200D}👦 家族 with 中文字符 and emoji ✨🎉 sprinkled through années 🚀";

fn ascii_row(width: usize) -> String {
    "abcdefghij".chars().cycle().take(width).collect()
}

// ---------------------------------------------------------------- buffer --

fn bench_buffer(c: &mut Criterion) {
    let mut g = c.benchmark_group("buffer");
    g.warm_up_time(Duration::from_millis(300));
    g.measurement_time(Duration::from_secs(1));

    g.bench_function("new_120x40", |b| b.iter(|| Buffer::new(120, 40)));

    let mut buf = Buffer::new(120, 40);
    g.bench_function("clear_120x40", |b| b.iter(|| black_box(&mut buf).clear()));

    let base = Buffer::new(120, 40);
    g.bench_function("resize_120x40_to_100x40", |b| {
        b.iter_batched(
            || base.clone(),
            |mut buf| {
                buf.resize(100, 40);
                buf
            },
            criterion::BatchSize::SmallInput,
        )
    });

    let mut arena = Graphemes::new();
    let row = ascii_row(120);
    let mut buf = Buffer::new(120, 40);
    // NB: `arena.clear()` per iteration is load-bearing — `Cells::write`
    // arena-allocates every grapheme (even ASCII) and nothing ever frees
    // them, so without the clear the arena hits its 16 MiB cap and panics.
    g.bench_function("set_line_ascii_120", |b| {
        b.iter(|| {
            arena.clear();
            buf.set_line((0u16, 0u16), black_box(row.as_str()), None, &mut arena)
        })
    });

    g.bench_function("set_line_unicode", |b| {
        b.iter(|| {
            arena.clear();
            buf.set_line((0u16, 0u16), black_box(UNICODE), None, &mut arena)
        })
    });

    g.finish();
}

// ----------------------------------------------------------- text layout --

fn bench_text_layout(c: &mut Criterion) {
    let mut g = c.benchmark_group("text_layout");
    g.warm_up_time(Duration::from_millis(300));
    g.measurement_time(Duration::from_secs(1));

    g.bench_function("lorem_wrap80", |b| {
        b.iter(|| TextLayout::new(black_box(&[LOREM]), TextWrap::Width(80), 4))
    });
    g.bench_function("lorem_min_content", |b| {
        b.iter(|| TextLayout::new(black_box(&[LOREM]), TextWrap::MinContent, 4))
    });
    g.bench_function("lorem_no_wrap", |b| {
        b.iter(|| TextLayout::new(black_box(&[LOREM]), TextWrap::None, 4))
    });
    g.bench_function("unicode_wrap40", |b| {
        b.iter(|| TextLayout::new(black_box(&[UNICODE]), TextWrap::Width(40), 4))
    });

    // Multi-run paragraph: 12 styled words as separate runs.
    let words: Vec<&str> = LOREM.split_inclusive(' ').take(12).collect();
    g.bench_function("multi_run_12_wrap40", |b| {
        b.iter(|| TextLayout::new(black_box(&words), TextWrap::Width(40), 4))
    });

    g.finish();
}

// --------------------------------------------------------------- drawing --

fn bench_drawing(c: &mut Criterion) {
    let mut g = c.benchmark_group("drawing");
    g.warm_up_time(Duration::from_millis(300));
    g.measurement_time(Duration::from_secs(1));

    let row = ascii_row(120);

    let mut buf = Buffer::new(120, 40);
    let mut arena = Graphemes::new();
    g.bench_function("text_ascii_row_120", |b| {
        let mut ctx = BufferDrawingContext::new(&mut buf, &mut arena);
        b.iter(|| ctx.line(Point::new(0, 0), black_box(row.as_str())))
    });

    let mut buf = Buffer::new(120, 40);
    let mut arena = Graphemes::new();
    g.bench_function("text_unicode_row", |b| {
        let mut ctx = BufferDrawingContext::new(&mut buf, &mut arena);
        b.iter(|| ctx.line(Point::new(0, 0), black_box(UNICODE)))
    });

    let mut buf = Buffer::new(120, 40);
    let mut arena = Graphemes::new();
    g.bench_function("rect_fill_120x40", |b| {
        let mut ctx = BufferDrawingContext::new(&mut buf, &mut arena);
        b.iter(|| ctx.rect(black_box(Rect::bounds(0, 0, 120, 40))).map(|_| ()).unwrap())
    });

    // Full screen of text through the drawing context, 40 rows.
    let mut buf = Buffer::new(120, 40);
    let mut arena = Graphemes::new();
    g.bench_function("text_full_screen_120x40", |b| {
        let mut ctx = BufferDrawingContext::new(&mut buf, &mut arena);
        b.iter(|| {
            for y in 0..40u16 {
                ctx.line(Point::new(0, y), black_box(row.as_str())).unwrap();
            }
        })
    });

    g.finish();
}

// ------------------------------------------------------ document / taffy --

/// A dashboard-ish document: `rows` flex rows, each with `cols` bordered
/// cells containing a short paragraph. Returns the ids of every span.
fn build_document(document: &mut Document<'static>, rows: usize, cols: usize) -> Vec<ElementId> {
    let root = document.root_id();
    document.map(root, |root| root.flex().flex_col());
    let mut spans = Vec::new();

    for r in 0..rows {
        let row = document.insert(Element::Div().flex().flex_row().gap(1));
        for c in 0..cols {
            let cell = document.insert_at(
                Element::Div()
                    .flex()
                    .flex_col()
                    .border(Border::Solid)
                    .padding((0, 1)),
                tree::At::Child(row),
            );
            let text: String = LOREM
                .split(' ')
                .cycle()
                .skip(r * cols + c)
                .take(8)
                .collect::<Vec<_>>()
                .join(" ");
            spans.push(document.insert_at(
                Element::Span(text).color(ansi::Color::White),
                tree::At::Child(cell),
            ));
        }
    }

    spans
}

fn bench_document(c: &mut Criterion) {
    let mut g = c.benchmark_group("document");
    g.warm_up_time(Duration::from_millis(300));
    g.measurement_time(Duration::from_secs(2));

    g.bench_function("build_5x4", |b| {
        b.iter(|| {
            let mut document = Document::new();
            build_document(&mut document, 5, 4);
            document
        })
    });

    let space = Space::from(geometry::Size::new(120, 40));

    // Cold layout: every cache cleared, full taffy pass.
    let mut document = Document::new();
    build_document(&mut document, 5, 4);
    g.bench_function("layout_cold_5x4_120x40", |b| {
        b.iter(|| {
            document.invalidate();
            document.compute_layout(space);
        })
    });

    // Warm layout: nothing dirty — pure cache-hit traversal.
    let mut document = Document::new();
    build_document(&mut document, 5, 4);
    document.compute_layout(space);
    g.bench_function("layout_warm_5x4_120x40", |b| {
        b.iter(|| document.compute_layout(black_box(space)))
    });

    // Incremental: dirty one span (ancestor chain invalidated), relayout.
    let mut document = Document::new();
    let spans = build_document(&mut document, 5, 4);
    document.compute_layout(space);
    let target = spans[spans.len() / 2];
    g.bench_function("layout_incremental_one_span_5x4", |b| {
        let mut flip = false;
        b.iter(|| {
            flip = !flip;
            document.set(
                target,
                Element::Span(if flip { "changed text here" } else { "other text now" })
                    .color(ansi::Color::White),
            );
            document.compute_layout(space);
        })
    });

    // Bigger tree for scaling behavior.
    let mut document = Document::new();
    build_document(&mut document, 10, 8);
    g.bench_function("layout_cold_10x8_240x80", |b| {
        let space = Space::from(geometry::Size::new(240, 80));
        b.iter(|| {
            document.invalidate();
            document.compute_layout(space);
        })
    });

    g.finish();
}

// ----------------------------------------------------------------- paint --

fn bench_paint(c: &mut Criterion) {
    let mut g = c.benchmark_group("paint");
    g.warm_up_time(Duration::from_millis(300));
    g.measurement_time(Duration::from_secs(2));

    let mut document = Document::new();
    build_document(&mut document, 5, 4);
    document.compute_layout(Space::from(geometry::Size::new(120, 40)));

    let mut buf = Buffer::new(120, 40);
    let mut arena = Graphemes::new();
    g.bench_function("paint_5x4_120x40", |b| {
        b.iter(|| {
            buf.clear();
            document.prepare_paint();
            document
                .paint(&mut BufferDrawingContext::new(&mut buf, &mut arena))
                .unwrap();
        })
    });

    let mut document = Document::new();
    build_document(&mut document, 10, 8);
    document.compute_layout(Space::from(geometry::Size::new(240, 80)));
    let mut buf = Buffer::new(240, 80);
    let mut arena = Graphemes::new();
    g.bench_function("paint_10x8_240x80", |b| {
        b.iter(|| {
            buf.clear();
            document.prepare_paint();
            document
                .paint(&mut BufferDrawingContext::new(&mut buf, &mut arena))
                .unwrap();
        })
    });

    g.finish();
}

// --------------------------------------------------------------- present --

/// A back buffer full of text rows, styled stripes every other row.
fn filled_buffer(width: u16, height: u16, arena: &mut Graphemes) -> Buffer {
    let mut buf = Buffer::new(width, height);
    let row = ascii_row(width as usize);
    for y in 0..height {
        let style = if y % 2 == 0 {
            Some(ansi::Style::default().foreground(ansi::Color::Rgb(200, 200, 0)))
        } else {
            None
        };
        buf.set_line((0u16, y), row.as_str(), style, arena);
    }
    buf
}

fn bench_present(c: &mut Criterion) {
    let mut g = c.benchmark_group("present");
    g.warm_up_time(Duration::from_millis(300));
    g.measurement_time(Duration::from_secs(2));

    let mut arena = Graphemes::new();

    // Full-frame change: blank front, full back.
    let back = filled_buffer(120, 40, &mut arena);
    let front = Buffer::new(120, 40);
    g.bench_function("full_frame_120x40", |b| {
        let mut presenter = Presenter::new(120, 40, io::sink());
        b.iter_batched(
            || front.clone(),
            |mut front| {
                presenter.present(&mut front, &back, &arena).unwrap();
                front
            },
            criterion::BatchSize::SmallInput,
        )
    });

    // One-cell change.
    let front = filled_buffer(120, 40, &mut arena);
    let mut back = front.clone();
    back[(60u16, 20u16)] = Cell::new('X');
    g.bench_function("one_cell_120x40", |b| {
        let mut presenter = Presenter::new(120, 40, io::sink());
        b.iter_batched(
            || front.clone(),
            |mut front| {
                presenter.present(&mut front, &back, &arena).unwrap();
                front
            },
            criterion::BatchSize::SmallInput,
        )
    });

    // No change at all — pure diff scan.
    let front = filled_buffer(120, 40, &mut arena);
    let back = front.clone();
    g.bench_function("no_change_120x40", |b| {
        let mut presenter = Presenter::new(120, 40, io::sink());
        b.iter_batched(
            || front.clone(),
            |mut front| {
                presenter.present(&mut front, &back, &arena).unwrap();
                front
            },
            criterion::BatchSize::SmallInput,
        )
    });

    // Scroll by one row: back is front shifted up one, new bottom row.
    let front = filled_buffer(120, 40, &mut arena);
    let mut back = front.clone();
    let width = 120usize;
    back.copy_within(width.., 0);
    let last = back.len() - width;
    let row = ascii_row(width);
    back.set_line((0u16, 39u16), row.as_str(), None, &mut arena);
    let _ = last;
    g.bench_function("scroll_one_row_120x40", |b| {
        let mut presenter = Presenter::new(120, 40, io::sink());
        b.iter_batched(
            || front.clone(),
            |mut front| {
                presenter.present(&mut front, &back, &arena).unwrap();
                front
            },
            criterion::BatchSize::SmallInput,
        )
    });

    g.finish();
}

// ------------------------------------------------------------ end-to-end --

fn bench_e2e(c: &mut Criterion) {
    let mut g = c.benchmark_group("e2e");
    g.warm_up_time(Duration::from_millis(300));
    g.measurement_time(Duration::from_secs(2));

    // Steady-state frame with no content change: warm layout + full paint +
    // empty diff. This is the floor for "app is idle but redraws".
    let mut runtime: DocumentRuntime<'static, _> = Renderer::new(120, 40, io::sink());
    build_document(runtime.document_mut(), 5, 4);
    runtime.render().unwrap();
    g.bench_function("render_unchanged_5x4_120x40", |b| {
        b.iter(|| runtime.render().unwrap())
    });

    // Typical interactive frame: one span's text changes, then render.
    let mut runtime: DocumentRuntime<'static, _> = Renderer::new(120, 40, io::sink());
    let spans = build_document(runtime.document_mut(), 5, 4);
    runtime.render().unwrap();
    let target = spans[spans.len() / 2];
    g.bench_function("render_one_span_change_5x4_120x40", |b| {
        let mut flip = false;
        b.iter(|| {
            flip = !flip;
            runtime.document_mut().set(
                target,
                Element::Span(if flip { "changed text here" } else { "other text now" })
                    .color(ansi::Color::White),
            );
            runtime.render().unwrap();
        })
    });

    // Bigger screen + tree.
    let mut runtime: DocumentRuntime<'static, _> = Renderer::new(240, 80, io::sink());
    let spans = build_document(runtime.document_mut(), 10, 8);
    runtime.render().unwrap();
    let target = spans[spans.len() / 2];
    g.bench_function("render_one_span_change_10x8_240x80", |b| {
        let mut flip = false;
        b.iter(|| {
            flip = !flip;
            runtime.document_mut().set(
                target,
                Element::Span(if flip { "changed text here" } else { "other text now" })
                    .color(ansi::Color::White),
            );
            runtime.render().unwrap();
        })
    });

    g.finish();
}

criterion_group!(
    benches,
    bench_buffer,
    bench_text_layout,
    bench_drawing,
    bench_document,
    bench_paint,
    bench_present,
    bench_e2e
);
criterion_main!(benches);
