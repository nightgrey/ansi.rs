//! Benchmarks for SGR escape emission — the hot path of the present encoder,
//! which emits `SelectGraphicRendition::Diff` on every style run boundary.

use ansi::{Attribute, Color, Escape, SelectGraphicRendition, Style};
use criterion::{Criterion, criterion_group, criterion_main};
use std::hint::black_box;
use std::time::Duration;

fn rgb_styles() -> Vec<Style> {
    (0u16..64)
        .map(|i| {
            let i = i as u8;
            Style {
                attributes: if i % 3 == 0 {
                    Attribute::Bold
                } else {
                    Attribute::None
                },
                foreground: Color::Rgb(i.wrapping_mul(37), 100 + i, 255 - i),
                background: Color::Rgb(13, i.wrapping_mul(11), 128),
            }
        })
        .collect()
}

fn named_styles() -> Vec<Style> {
    let palette = [
        Color::Red,
        Color::Green,
        Color::BrightBlue,
        Color::White,
        Color::BrightBlack,
        Color::BrightMagenta,
    ];
    let attrs = [
        Attribute::None,
        Attribute::Bold,
        Attribute::Italic | Attribute::Underline,
        Attribute::None,
    ];
    (0..64)
        .map(|i| Style {
            attributes: attrs[i % attrs.len()],
            foreground: palette[i % palette.len()],
            background: palette[(i + 3) % palette.len()],
        })
        .collect()
}

fn indexed_styles() -> Vec<Style> {
    (0u16..64)
        .map(|i| {
            let i = i as u8;
            Style {
                attributes: Attribute::None,
                foreground: Color::Index(16 + i),
                background: Color::Index(230u8.wrapping_sub(i)),
            }
        })
        .collect()
}

fn bench_sgr(c: &mut Criterion) {
    let mut group = c.benchmark_group("sgr_escape");
    group
        .warm_up_time(Duration::from_millis(500))
        .measurement_time(Duration::from_secs(2));

    let scenarios: [(&str, Vec<Style>); 3] = [
        ("rgb", rgb_styles()),
        ("named", named_styles()),
        ("indexed", indexed_styles()),
    ];

    for (name, styles) in &scenarios {
        group.bench_function(format!("diff/{name}"), |b| {
            let mut out = Vec::with_capacity(8192);
            b.iter(|| {
                out.clear();
                let mut previous = Style::None;
                for &style in black_box(styles) {
                    SelectGraphicRendition::Diff(previous, style)
                        .escape(&mut out)
                        .unwrap();
                    previous = style;
                }
                black_box(out.len())
            })
        });

        group.bench_function(format!("set/{name}"), |b| {
            let mut out = Vec::with_capacity(8192);
            b.iter(|| {
                out.clear();
                for &style in black_box(styles) {
                    SelectGraphicRendition::Set(style).escape(&mut out).unwrap();
                }
                black_box(out.len())
            })
        });
    }

    group.finish();
}

criterion_group!(benches, bench_sgr);
criterion_main!(benches);
