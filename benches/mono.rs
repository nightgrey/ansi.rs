//! The immediate-mode layout engine: building trees, measuring, resolving
//! rects, and painting frames.
//!
//! A frame pays each of these in turn — build the content, measure it against
//! the screen, resolve each child's rect, paint cells. The unit of cost here
//! is the *frame*, not the grapheme: a 120×40 repaint at 60fps is thousands of
//! `measure` calls and one full render pass a second, so a double dispatch or
//! a `SmallVec` heap spill per node only shows up multiplied by every node in
//! the tree.

use criterion::{Criterion, criterion_group, criterion_main};
use geometry::Axis;
use geometry::{Rect, Size};
use kosmos::mono::{
    AnyMono, Border, Flex, HStack, Mono, Padding, Text, VStack, distribute, layout,
};
use kosmos::{Align, Arena, Buffer, BufferSurface, Painter};
use std::hint::black_box;
use std::time::Duration;

/// The frame the whole module is measured against.
const COLS: u16 = 120;
const ROWS: u16 = 40;

/// Exactly 120 display columns of plain ASCII.
const ROW: &str = "the quick brown fox the quick brown fox the quick brown fox \
the quick brown fox the quick brown fox the quick brown fox";

/// A row of `n` short texts — the shape of a tag bar or button strip.
fn hstack_of(n: usize) -> HStack<'static> {
    HStack::new((0..n).map(|_| Text::new("ab cd")))
}

/// A realistic frame: `ROWS` rows, each a label next to a flex-filled body.
fn frame_tree() -> VStack<'static> {
    VStack::new((0..ROWS as usize).map(|_| {
        Box::new(
            HStack::new([Text::new("the quick brown fox the quick brown fox")])
                .with([Flex::new(Text::new(" "), 1)])
                .spacing(1),
        ) as AnyMono
    }))
}

// --------------------------------------------------------------- build --

/// Constructing the tree. In immediate mode the tree is rebuilt every frame,
/// so this is `Text::new` (one width scan), one `Box` per child, and the
/// stack's own children allocation.
fn bench_build(c: &mut Criterion) {
    let mut g = c.benchmark_group("build");
    g.warm_up_time(Duration::from_millis(200));
    g.measurement_time(Duration::from_millis(800));

    g.bench_function("text_row_120", |b| b.iter(|| Text::new(black_box(ROW))));
    g.bench_function("hstack_16", |b| b.iter(|| hstack_of(16)));
    g.bench_function("frame_tree", |b| b.iter(|| frame_tree()));

    g.finish();
}

// ------------------------------------------------------------- measure --

/// The sizing pass. `text_row_120` is the cached clamp — it should sit near
/// zero; `str_row_120_scanned` is the `&str` baseline it replaced, rescanning
/// every line through `unicode_width` on each call.
fn bench_measure(c: &mut Criterion) {
    let mut g = c.benchmark_group("measure");
    g.warm_up_time(Duration::from_millis(200));
    g.measurement_time(Duration::from_millis(800));

    let space = Size::new(COLS, ROWS);

    g.bench_function("text_row_120", |b| {
        let text = Text::new(ROW);
        b.iter(|| text.measure(black_box(space)))
    });
    g.bench_function("str_row_120_scanned", |b| {
        b.iter(|| black_box(ROW).measure(space))
    });
    g.bench_function("hstack_8", |b| {
        let stack = hstack_of(8);
        b.iter(|| stack.measure(black_box(space)))
    });
    g.bench_function("hstack_32", |b| {
        let stack = hstack_of(32);
        b.iter(|| stack.measure(black_box(space)))
    });
    g.bench_function("frame_tree", |b| {
        let tree = frame_tree();
        b.iter(|| tree.measure(black_box(space)))
    });

    g.finish();
}

// -------------------------------------------------------------- layout --

/// Resolving child rects at render time. `hstack_8` stays inside the inline
/// capacity; `hstack_32` spills every scratch `SmallVec` onto the heap, which
/// is the difference this group exists to keep visible.
fn bench_layout(c: &mut Criterion) {
    let mut g = c.benchmark_group("layout");
    g.warm_up_time(Duration::from_millis(200));
    g.measurement_time(Duration::from_millis(800));

    let rect = Rect::new(0, 0, COLS, ROWS);

    g.bench_function("hstack_8", |b| {
        let stack = hstack_of(8);
        let children: &[AnyMono] = &*stack;
        b.iter(|| layout(black_box(rect), children, 0, Align::Start, Axis::Horizontal))
    });
    g.bench_function("hstack_32", |b| {
        let stack = hstack_of(32);
        let children: &[AnyMono] = &*stack;
        b.iter(|| layout(black_box(rect), children, 0, Align::Start, Axis::Horizontal))
    });

    // Every other child flexes, so `distribute` runs its proportional pass
    // and remainder hand-off instead of bailing out.
    g.bench_function("flex_slack", |b| {
        let stack = HStack::new((0..8).map(|i| -> AnyMono<'static> {
            if i % 2 == 0 {
                Box::new(Flex::new(Text::new("ab"), 1)) as AnyMono
            } else {
                Box::new(Text::new("ab")) as AnyMono
            }
        }));
        let children: &[AnyMono] = &*stack;
        b.iter(|| layout(black_box(rect), children, 1, Align::Start, Axis::Horizontal))
    });

    // The flex solver on its own: 32 naturals, 16 weights, room to grow.
    g.bench_function("distribute_32", |b| {
        let sizes = [2u16; 32];
        let weights: Vec<u16> = (0..32).map(|i| (i % 2) as u16).collect();
        b.iter(|| {
            let mut s = sizes;
            distribute(&mut s, &weights, COLS, 1);
            s
        })
    });

    g.finish();
}

// -------------------------------------------------------------- render --

/// The paint pass: cells written through the `Painter`, graphemes interned
/// into the arena. The buffer and arena persist across iterations, the way a
/// repaint reuses them — the painter is the per-frame bit.
fn bench_render(c: &mut Criterion) {
    let mut g = c.benchmark_group("render");
    g.warm_up_time(Duration::from_millis(200));
    g.measurement_time(Duration::from_millis(800));

    let mut buffer = Buffer::new(COLS, ROWS);
    let mut arena = Arena::new();

    g.bench_function("text_row_120", |b| {
        let text = Text::new(ROW);
        b.iter(|| {
            let mut surface = BufferSurface::new(&mut buffer, &mut arena);
            let mut painter = Painter::new(&mut surface);
            text.render(&mut painter).unwrap();
        })
    });
    g.bench_function("hstack_16", |b| {
        let stack = hstack_of(16);
        b.iter(|| {
            let mut surface = BufferSurface::new(&mut buffer, &mut arena);
            let mut painter = Painter::new(&mut surface);
            stack.render(&mut painter).unwrap();
        })
    });
    g.bench_function("frame_tree", |b| {
        let tree = Border::new(Padding::new(frame_tree()).with(1));
        b.iter(|| {
            let mut surface = BufferSurface::new(&mut buffer, &mut arena);
            let mut painter = Painter::new(&mut surface);
            tree.render(&mut painter).unwrap();
        })
    });

    // The whole frame loop: measure, then paint — what one repaint costs.
    g.bench_function("frame_full", |b| {
        let tree = frame_tree();
        let space = Size::new(COLS, ROWS);
        b.iter(|| {
            let size = tree.measure(black_box(space));
            let mut surface = BufferSurface::new(&mut buffer, &mut arena);
            let mut painter = Painter::new(&mut surface);
            tree.render(&mut painter).unwrap();
            size
        })
    });

    g.finish();
}

criterion_group!(
    benches,
    bench_build,
    bench_measure,
    bench_layout,
    bench_render
);
criterion_main!(benches);
