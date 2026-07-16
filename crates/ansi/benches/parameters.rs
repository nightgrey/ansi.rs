//! Benchmarks for the CSI/DCS parameter storage and accumulator.
//!
//! Three storages share one `Param`-based API: the growable heap-backed
//! `Parameters`, the stack-allocated fixed-capacity `ParametersArray`, and
//! `ParametersAccumulator` (the decoder's hot path: ASCII digit/separator
//! bytes → parameters). Also covers the `FromStr` wire parser.

use ansi::parameterized::{NestedParameters, NestedParametersMut};
use ansi::{Parameters, ParametersAccumulator, ParametersArray, Separator};
use criterion::{Criterion, criterion_group, criterion_main};
use std::hint::black_box;
use std::str::FromStr;
use std::time::Duration;

/// Representative CSI parameter strings the accumulator sees in practice:
/// a bare SGR, simple numeric lists, a kitty key with a sub-parameter, and
/// a longer SGR true-color run with sub-parameters.
const PARAM_STRINGS: &[&str] = &[
    "0",             // CSI 0 m
    "1;5",           // modified key
    "38;2;255;10;0", // 24-bit fg, legacy `;`
    "38:2::255:10:0", // 24-bit fg, ITU `:` sub-params
    "97;5:3",        // kitty key with event type
    "1;2;3;4;5;6;7;8", // long main-param list
    ";4",            // leading omitted param
    "48;5;231",      // 256-color bg
];

/// Feed one parameter string through the accumulator the way the decoder
/// does: digits via `add`, `;`/`:` via `separate`, then `finish`.
#[inline]
fn accumulate(acc: &mut ParametersAccumulator, s: &str) {
    for &byte in s.as_bytes() {
        match byte {
            b'0'..=b'9' => acc.digit(byte),
            b';' => acc.separate(Separator::Main),
            b':' => acc.separate(Separator::Sub),
            _ => {}
        }
    }
    acc.finish();
}

fn bench_accumulator(c: &mut Criterion) {
    let mut group = c.benchmark_group("parameters/accumulator");
    group
        .warm_up_time(Duration::from_millis(500))
        .measurement_time(Duration::from_secs(2));

    // Per-string: reset + accumulate one sequence, then read it back — the
    // exact lifecycle inside `decode` for one CSI.
    group.bench_function("per_sequence", |b| {
        let mut acc = ParametersAccumulator::default();
        b.iter(|| {
            let mut total = 0usize;
            for &s in black_box(PARAM_STRINGS) {
                acc.clear();
                accumulate(&mut acc, s);
                total += acc.len() + usize::from(acc.has_any());
                black_box(acc.as_params());
            }
            black_box(total)
        })
    });

    group.finish();
}

fn bench_storage(c: &mut Criterion) {
    let mut group = c.benchmark_group("parameters/storage");
    group
        .warm_up_time(Duration::from_millis(500))
        .measurement_time(Duration::from_secs(2));

    // Push a fixed workload of main params + a sub-param group into each
    // storage. `Parameters` allocates; `ParametersArray` is stack-only.
    group.bench_function("array/push", |b| {
        b.iter(|| {
            let mut params = ParametersArray::<32>::new();
            for i in 0u16..24 {
                let _ = params.try_push(i);
            }
            let _ = params.try_extend(7u16);
            black_box(&params);
        })
    });

    group.bench_function("vec/push", |b| {
        b.iter(|| {
            let mut params = Parameters::<8>::new();
            for i in 0u16..24 {
                params.push(i);
            }
            params.extend(7u16);
            black_box(&params);
        })
    });

    group.finish();
}

fn bench_from_str(c: &mut Criterion) {
    let mut group = c.benchmark_group("parameters/from_str");
    group
        .warm_up_time(Duration::from_millis(500))
        .measurement_time(Duration::from_secs(2));

    group.bench_function("array", |b| {
        b.iter(|| {
            let mut total = 0usize;
            for &s in black_box(PARAM_STRINGS) {
                let params = ParametersArray::<32>::from_str(s).unwrap();
                total += params.len();
                black_box(&params);
            }
            black_box(total)
        })
    });

    group.bench_function("vec", |b| {
        b.iter(|| {
            let mut total = 0usize;
            for &s in black_box(PARAM_STRINGS) {
                let params = Parameters::<8>::from_str(s).unwrap();
                total += params.len();
                black_box(&params);
            }
            black_box(total)
        })
    });

    group.finish();
}

criterion_group!(benches, bench_accumulator, bench_storage, bench_from_str);
criterion_main!(benches);
