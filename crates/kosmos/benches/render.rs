//! The cells stage and above: buffer writes, the drawing context, document
//! paint.
//!
//! Where `graphemes.rs` measures per-cluster costs, everything here is measured
//! per *frame* — a 120×40 screen is 4800 cells, and a 60fps budget is 16.6ms, so
//! these numbers are the ones to read against a real deadline.

use criterion::{Criterion, criterion_group, criterion_main};
use geometry::{Point, Rect, Size};
use kosmos::*;
use std::hint::black_box;
use std::time::Duration;
use tree::At;

const LOREM: &str = "Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do \
eiusmod tempor incididunt ut labore et dolore magna aliqua. Ut enim ad minim veniam, \
quis nostrud exercitation ullamco laboris nisi ut aliquip ex ea commodo consequat.";

const UNICODE: &str = "肏 The quick 🦊 jumps über the lazy 🐕 — naïve café résumé \
👨\u{200D}👩\u{200D}👦 家族 with 中文字符 and emoji ✨🎉 sprinkled through années 🚀";

fn ascii_row(width: usize) -> String {
    "abcdefghij ".chars().cycle().take(width).collect()
}

// ---------------------------------------------------------------- buffer --

fn bench_buffer(c: &mut Criterion) {
    let mut g = c.benchmark_group("buffer");
    g.warm_up_time(Duration::from_millis(200));
    g.measurement_time(Duration::from_secs(1));

    g.bench_function("new_120x40", |b| b.iter(|| Buffer::new(120, 40)));

    let mut buf = Buffer::new(120, 40);
    g.bench_function("clear_120x40", |b| b.iter(|| black_box(&mut buf).clear()));

    let base = Buffer::new(120, 40);
    g.bench_function("resize_120x40_to_100x40", |b| {
        b.iter_batched(
            || base.clone(),
            |mut buf| {
                buf.resize(Size::new(100, 40));
                buf
            },
            criterion::BatchSize::SmallInput,
        )
    });

    let row = ascii_row(120);
    let mut arena = Arena::new();
    let mut buf = Buffer::new(120, 40);
    g.bench_function("set_line_ascii_120", |b| {
        b.iter(|| {
            buf.set_line(
                0,
                Graphemes::extended(black_box(row.as_str()), &mut arena),
                None,
            )
        })
    });

    g.bench_function("set_line_unicode", |b| {
        b.iter(|| buf.set_line(0, Graphemes::extended(black_box(UNICODE), &mut arena), None))
    });

    // A whole screen of text, row by row — the unit a full repaint pays.
    g.bench_function("set_screen_ascii_120x40", |b| {
        b.iter(|| {
            for y in 0..40 {
                buf.set_line(
                    y,
                    Graphemes::extended(black_box(row.as_str()), &mut arena),
                    None,
                );
            }
        })
    });

    g.finish();
}

// --------------------------------------------------------------- drawing --

fn bench_drawing(c: &mut Criterion) {
    let mut g = c.benchmark_group("drawing");
    g.warm_up_time(Duration::from_millis(200));
    g.measurement_time(Duration::from_secs(1));

    let row = ascii_row(120);

    let mut buf = Buffer::new(120, 40);
    let mut arena = Arena::new();
    let mut surface = BufferSurface::new(&mut buf, &mut arena);
    let mut ctx = PaintContext::new(&mut surface);
    g.bench_function("text_ascii_row_120", |b| {
        b.iter(|| {
            ctx.text(Point::new(0, 0), black_box(row.as_str()));
        })
    });

    let mut buf = Buffer::new(120, 40);
    let mut arena = Arena::new();
    let mut surface = BufferSurface::new(&mut buf, &mut arena);
    let mut ctx = PaintContext::new(&mut surface);

    g.bench_function("text_unicode_row", |b| {
        b.iter(|| {
            ctx.text(Point::new(0, 0), black_box(UNICODE));
        })
    });

    let mut buf = Buffer::new(120, 40);
    let mut arena = Arena::new();
    let mut surface = BufferSurface::new(&mut buf, &mut arena);
    let mut ctx = PaintContext::new(&mut surface);
    g.bench_function("put_ascii", |b| {
        b.iter(|| {
            ctx.put(Point::new(5, 5), black_box('x'));
        })
    });

    // Rect fill — every cell of the screen, one `set_grapheme` at a time.
    let mut buf = Buffer::new(120, 40);
    let mut arena = Arena::new();
    let mut surface = BufferSurface::new(&mut buf, &mut arena);
    let mut ctx = PaintContext::new(&mut surface);
    g.bench_function("rect_fill_120x40", |b| {
        b.iter(|| {
            ctx.fill(black_box(Rect::bounds(0, 0, 120, 40)), ' ');
        })
    });

    let mut buf = Buffer::new(120, 40);
    let mut arena = Arena::new();
    let mut surface = BufferSurface::new(&mut buf, &mut arena);
    let mut ctx = PaintContext::new(&mut surface);
    g.bench_function("text_full_screen_120x40", |b| {
        b.iter(|| {
            for y in 0..40u16 {
                ctx.text(Point::new(0, y), black_box(row.as_str()));
            }
        })
    });

    g.finish();
}

// ------------------------------------------------------ document / paint --

/// A dashboard-ish document: `rows` flex rows of `cols` bordered cells, each
/// holding a short span.
fn build_document(document: &mut Document<'static>, rows: usize, cols: usize) -> Vec<ElementId> {
    let root = document.root_id();
    document.map(root, |root| root.flex().flex_col());
    let mut spans = Vec::new();

    for r in 0..rows {
        let row = document.insert(Element::div().flex().flex_row().gap(1));
        for c in 0..cols {
            let cell = document.insert_at(
                Element::div()
                    .flex()
                    .flex_col()
                    .border(Border::Solid)
                    .py(1)
                    .bg(ansi::Color::Blue),
                At::Child(row),
            );
            let text: String = LOREM
                .split(' ')
                .cycle()
                .skip(r * cols + c)
                .take(4)
                .collect::<Vec<_>>()
                .join(" ");
            spans.push(
                document.insert_at(Element::span(text).fg(ansi::Color::White), At::Child(cell)),
            );
        }
    }

    spans
}

fn bench_document(c: &mut Criterion) {
    let mut g = c.benchmark_group("document");
    g.warm_up_time(Duration::from_millis(300));
    g.measurement_time(Duration::from_secs(2));

    let space = Spacing::new(Space::Value(120), Space::Value(40));

    g.bench_function("build_5x4", |b| {
        b.iter(|| {
            let mut document = Document::new();
            build_document(&mut document, 5, 4);
            document
        })
    });

    // Cold: every cache cleared, full taffy pass.
    let mut document = Document::new();
    build_document(&mut document, 5, 4);
    g.bench_function("measure_cold_5x4", |b| {
        b.iter(|| {
            document.invalidate_all();
            document.measure(black_box(space)).unwrap()
        })
    });

    // Warm: nothing dirty — pure cache-hit traversal.
    let mut document = Document::new();
    build_document(&mut document, 5, 4);
    document.measure(space).unwrap();
    g.bench_function("measure_warm_5x4", |b| {
        b.iter(|| document.measure(black_box(space)).unwrap())
    });

    g.finish();
}

fn bench_paint(c: &mut Criterion) {
    let mut g = c.benchmark_group("paint");
    g.warm_up_time(Duration::from_millis(300));
    g.measurement_time(Duration::from_secs(2));

    let space = Spacing::new(Space::Value(120), Space::Value(40));
    let mut document = Document::new();
    build_document(&mut document, 5, 4);
    document.measure(space).unwrap();

    let mut buf = Buffer::new(120, 40);
    let mut arena = Arena::new();
    g.bench_function("paint_5x4_120x40", |b| {
        b.iter(|| {
            buf.clear();
            document
                .paint(&mut PaintContext::new(&mut BufferSurface::new(
                    &mut buf, &mut arena,
                )))
                .unwrap();
        })
    });

    // Bigger screen and tree, for scaling.
    let space = Spacing::new(Space::Value(240), Space::Value(80));
    let mut document = Document::new();
    build_document(&mut document, 10, 8);
    document.measure(space).unwrap();
    let mut buf = Buffer::new(240, 80);
    let mut arena = Arena::new();
    g.bench_function("paint_10x8_240x80", |b| {
        b.iter(|| {
            buf.clear();
            document
                .paint(&mut PaintContext::new(&mut BufferSurface::new(
                    &mut buf, &mut arena,
                )))
                .unwrap();
        })
    });

    g.finish();
}

criterion_group!(
    benches,
    bench_buffer,
    bench_drawing,
    bench_document,
    bench_paint,
);
criterion_main!(benches);
