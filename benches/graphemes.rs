//! The text→handle stage: classification, minting, segmentation, interning.
//!
//! This is everything upstream of a `Cell`. It is separated from `pipeline.rs`
//! because the costs here are per-*grapheme* and tiny — tens of nanoseconds —
//! so they only show up against a per-frame budget when multiplied by the
//! ~5k cells of a screen. A 120×40 frame repainted at 60fps is 288k
//! classifications a second, which is why a single avoidable atomic load or
//! table indirection in `classify` is worth naming.

use ansi::{Attribute, Color, Style};
use criterion::{Criterion, criterion_group, criterion_main};
use kosmos::{
    Arena, Buffer, CellsExt, Classifiable, Grapheme, GraphemeContext, GraphemeContextMut,
    GraphemeSegmentation, IntoSources, Source,
};
use std::hint::black_box;
use std::time::Duration;

/// A row of plain ASCII — the overwhelmingly common case, and the one whose
/// cost the whole encoding exists to keep flat.
const ASCII_ROW: &str = "The quick brown fox jumps over the lazy dog, and then does it again \
just to be sure that the row is a realistic 120 columns wide.";

/// Mixed scripts and clusters: wide CJK, combining marks, a ZWJ family, a flag.
const UNICODE_ROW: &str = "肏 The quick 🦊 jumps über the lazy 🐕 — naïve café résumé \
👨\u{200D}👩\u{200D}👦 家族 with 中文字符 and emoji ✨🎉 sprinkled through années 🚀";

/// Clusters that must intern, i.e. every one is multi-scalar.
const EXTENDED: [&str; 6] = [
    "e\u{0301}",
    "👨\u{200D}👩\u{200D}👧",
    "👍\u{1F3FD}",
    "🇩🇪",
    "☺\u{FE0F}",
    "a\u{0300}\u{0301}",
];
fn bench_write(c: &mut Criterion) {
    let mut g = c.benchmark_group("classify");
    g.warm_up_time(Duration::from_millis(200));
    g.measurement_time(Duration::from_millis(800));

    // A whole row, which is the unit an actual frame pays in.
    g.bench_function("ascii", |b| {
        let mut arena = Arena::new();
        let mut buffer = Buffer::new(1000, 1000);

        b.iter(|| {
            &mut buffer[..].write(black_box(ASCII_ROW.graphemes().context(&mut arena)), None);
        })
    });

    g.bench_function("unicode", |b| {
        let mut arena = Arena::new();
        let mut buffer = Buffer::new(1000, 1000);

        b.iter(|| {
            &mut buffer[..].write(black_box(UNICODE_ROW.graphemes().context(&mut arena)), None);
        })
    });

    g.bench_function("aunicode_styled", |b| {
        let mut arena = Arena::new();
        let mut buffer = Buffer::new(1000, 1000);

        b.iter(|| {
            &mut buffer[..].write(
                black_box(UNICODE_ROW.graphemes().context(&mut arena)),
                Some(
                    Style::new()
                        .background(Color::Blue)
                        .with(Attribute::Bold | Attribute::Underline),
                ),
            );
        })
    });

    g.bench_function("ascii_styled", |b| {
        let mut arena = Arena::new();
        let mut buffer = Buffer::new(1000, 1000);

        b.iter(|| {
            &mut buffer[..].write(
                black_box(ASCII_ROW.graphemes().context(&mut arena)),
                Some(
                    Style::new()
                        .background(Color::Blue)
                        .with(Attribute::Bold | Attribute::Underline),
                ),
            );
        })
    });
    g.finish();
}

/// [`Source::class`] per shape. The ASCII arm is the hot one: it decides a
/// byte's width and class, and everything else in the pipeline is downstream of
/// its answer.
fn bench_classify(c: &mut Criterion) {
    let mut g = c.benchmark_group("classify");
    g.warm_up_time(Duration::from_millis(200));
    g.measurement_time(Duration::from_millis(800));

    g.bench_function("ascii_byte", |b| b.iter(|| black_box(b'x').class()));
    g.bench_function("ascii_char", |b| b.iter(|| black_box('x').class()));
    g.bench_function("latin1_char", |b| b.iter(|| black_box('é').class()));
    g.bench_function("cjk_char", |b| b.iter(|| black_box('中').class()));
    g.bench_function("emoji_char", |b| b.iter(|| black_box('🎉').class()));
    g.bench_function("combining_char", |b| {
        b.iter(|| black_box('\u{0301}').class())
    });

    // Grapheme classification: the single-scalar fast path vs. the real walk.
    g.bench_function("cluster_single_scalar", |b| {
        b.iter(|| black_box("a").class())
    });
    g.bench_function("cluster_combining", |b| {
        b.iter(|| black_box("e\u{0301}").class())
    });
    g.bench_function("cluster_zwj_family", |b| {
        b.iter(|| black_box("👨\u{200D}👩\u{200D}👧").class())
    });
    g.bench_function("cluster_flag", |b| b.iter(|| black_box("🇩🇪").class()));

    // Straight at the classifier, bypassing the `Source` dispatch, so the
    // enum's overhead is visible as the difference.
    g.bench_function("classifier_direct_ascii", |b| {
        b.iter(|| (black_box(b'x')).class())
    });
    g.bench_function("classifier_direct_char", |b| {
        b.iter(|| (black_box('中')).class())
    });

    // A whole row, which is the unit an actual frame pays in.
    g.bench_function("row_ascii_120", |b| {
        b.iter(|| {
            let mut total = 0u32;
            for ch in black_box(ASCII_ROW).chars() {
                total += ch.class().display_width() as u32;
            }
            total
        })
    });

    g.finish();
}

// ----------------------------------------------------------------- mint --

/// Building a [`Grapheme`] handle. `from_ascii` is `const` and table-free;
/// the others go through the classifier.
fn bench_mint(c: &mut Criterion) {
    let mut g = c.benchmark_group("mint");
    g.warm_up_time(Duration::from_millis(200));
    g.measurement_time(Duration::from_millis(800));

    g.bench_function("from_ascii", |b| b.iter(|| Grapheme::from(black_box(b'x'))));
    g.bench_function("from_char_ascii", |b| {
        b.iter(|| Grapheme::from(black_box('x')))
    });
    g.bench_function("from_char_cjk", |b| {
        b.iter(|| Grapheme::from(black_box('中')))
    });
    g.bench_function("try_from_str_single", |b| {
        b.iter(|| Grapheme::try_from(black_box("a")))
    });
    g.bench_function("try_from_str_multi", |b| {
        b.iter(|| Grapheme::try_from(black_box("e\u{0301}")))
    });

    g.finish();
}

// ------------------------------------------------------------- segment --

/// Splitting a string into clusters — UAX #29 segmentation, plus the two
/// filtered tiers layered on it.
fn bench_segmentation(c: &mut Criterion) {
    let mut g = c.benchmark_group("segment");
    g.warm_up_time(Duration::from_millis(200));
    g.measurement_time(Duration::from_millis(800));

    g.bench_function("ascii", |b| {
        b.iter(|| black_box(ASCII_ROW).clusters().count())
    });
    g.bench_function("unicode", |b| {
        b.iter(|| black_box(UNICODE_ROW).clusters().count())
    });

    g.finish();
}

// ------------------------------------------------------------- handles --

/// Clusters *and* minting — what a row of text costs on its way to cells.
fn bench_iter(c: &mut Criterion) {
    let mut g = c.benchmark_group("iter");
    g.warm_up_time(Duration::from_millis(200));
    g.measurement_time(Duration::from_millis(800));

    g.bench_function("ascii", |b| {
        b.iter(|| black_box(ASCII_ROW).graphemes().count())
    });

    let mut arena = Arena::new();
    g.bench_function("ascii_with_context", |b| {
        b.iter(|| black_box(ASCII_ROW).graphemes().context(&mut arena).count())
    });

    let mut arena = Arena::new();
    g.bench_function("unicode_with_context", |b| {
        b.iter(|| {
            black_box(UNICODE_ROW)
                .graphemes()
                .context(&mut arena)
                .count()
        })
    });

    let mut arena = Arena::new();
    g.bench_function("threading/ascii/context_into_loose", |b| {
        b.iter(|| black_box(ASCII_ROW).context(&mut arena).loose().count())
    });
    let mut arena = Arena::new();
    g.bench_function("threading/ascii/strict_context_loose", |b| {
        b.iter(|| {
            black_box(ASCII_ROW)
                .strict()
                .context(&mut arena)
                .loose()
                .count()
        })
    });

    g.bench_function("threading/ascii/strict_loose_context_loose", |b| {
        b.iter(|| {
            black_box(ASCII_ROW)
                .strict()
                .loose()
                .context(&mut arena)
                .loose()
                .count()
        })
    });

    g.bench_function("threading/ascii/strict_loose", |b| {
        b.iter(|| black_box(ASCII_ROW).strict().loose().count())
    });

    let mut arena = Arena::new();
    g.bench_function("threading/ascii/extreme", |b| {
        b.iter(|| {
            black_box(ASCII_ROW)
                .context(&mut arena)
                .strict()
                .loose()
                .strict()
                .loose()
                .columns()
                .limit(1000)
                .loose()
                .strict()
                .count()
        })
    });

    let mut arena = Arena::new();
    g.bench_function("threading/unicode/context_into_loose", |b| {
        b.iter(|| black_box(UNICODE_ROW).context(&mut arena).loose().count())
    });
    let mut arena = Arena::new();
    g.bench_function("threading/unicode/strict_context_loose", |b| {
        b.iter(|| {
            black_box(UNICODE_ROW)
                .strict()
                .context(&mut arena)
                .loose()
                .count()
        })
    });

    g.bench_function("threading/unicode/strict_loose_context_loose", |b| {
        b.iter(|| {
            black_box(UNICODE_ROW)
                .strict()
                .loose()
                .context(&mut arena)
                .loose()
                .count()
        })
    });

    g.bench_function("threading/unicode/strict_loose", |b| {
        b.iter(|| black_box(UNICODE_ROW).strict().loose().count())
    });

    let mut arena = Arena::new();
    g.bench_function("threading/unicode/extreme", |b| {
        b.iter(|| {
            black_box(UNICODE_ROW)
                .context(&mut arena)
                .strict()
                .loose()
                .strict()
                .loose()
                .columns()
                .limit(1000)
                .loose()
                .strict()
                .count()
        })
    });

    g.finish();
}

// --------------------------------------------------------------- arena --

/// Interning. The dedup path is the one that matters: a repaint re-interns the
/// same clusters every frame, and the arena is append-only, so a miss that
/// should have been a hit is unbounded growth as well as wasted work.
fn bench_arena(c: &mut Criterion) {
    let mut g = c.benchmark_group("arena");
    g.warm_up_time(Duration::from_millis(200));
    g.measurement_time(Duration::from_millis(800));

    // Steady state: everything is already interned, so every insert is a
    // hash + index probe + byte compare that returns an existing slot.
    let mut arena = Arena::new();
    for cluster in EXTENDED {
        arena.allocate(cluster);
    }
    g.bench_function("insert_dedup", |b| {
        b.iter(|| arena.try_insert(black_box("👨\u{200D}👩\u{200D}👧")))
    });

    // Single scalars must never reach the arena at all — this is the check
    // that the inline fast path stays in front of the hash.
    g.bench_function("insert_inline", |b| {
        b.iter(|| arena.try_insert(black_box('中')))
    });

    // Cold: a fresh arena per batch, so each cluster is a genuine append.
    g.bench_function("insert_allocate", |b| {
        b.iter_batched(
            Arena::new,
            |mut arena| {
                for cluster in EXTENDED {
                    arena.allocate(cluster);
                }
                arena
            },
            criterion::BatchSize::SmallInput,
        )
    });

    // Resolution, the other arena boundary.
    let mut arena = Arena::new();
    let handle = arena.insert("👨\u{200D}👩\u{200D}👧");
    let inline = arena.insert('中');
    g.bench_function("get_extended", |b| b.iter(|| arena.get(black_box(handle))));
    g.bench_function("get_inline", |b| b.iter(|| arena.get(black_box(inline))));

    g.finish();
}

criterion_group!(
    benches,
    // bench_write,
    // bench_classify,
    // bench_mint,
    // bench_segmentation,
    bench_iter,
    // bench_arena,
);
criterion_main!(benches);
