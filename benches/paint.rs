use ansi::{Color, PartialStyled};
use criterion::{Criterion, criterion_group, criterion_main};
use kosmos::mono::{Mono, Padding, Styled, VStack};
use kosmos::*;
use std::time::Duration;
use geometry::Size;

fn bench_paint(c: &mut Criterion) {
    let mut g = c.benchmark_group("paint");
    g.warm_up_time(Duration::from_millis(300));
    g.measurement_time(Duration::from_secs(2));

    let mut buffer = Buffer::new(120, 40);
    let mut arena = Arena::new();
    let layout = VStack::new([
        Styled::new(Padding::new("Hello").with(1))
            .background(Color::Black)
            .foreground(Color::White)]).with([Styled::new(()).background(Color::White)]);

    g.bench_function("paint_120x40", |b| {
        b.iter(|| {
            buffer.clear();
            layout
                .paint(&mut Painter::new(BufferSurface::new(&mut buffer, &mut arena)))
                .unwrap();
        })
    });
    let mut buffer = Buffer::new(800, 600);

    g.bench_function("paint_800x600", |b| {
        b.iter(|| {
            buffer.clear();
            layout
                .paint(&mut Painter::new(BufferSurface::new(&mut buffer, &mut arena)))
                .unwrap();
        })
    });

    g.finish();
}
criterion_group!(benches, bench_paint,);
criterion_main!(benches);
