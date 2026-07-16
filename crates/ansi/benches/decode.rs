//! Benchmarks for the terminal input decoder — bytes → `Event`.
//!
//! Exercises `ansi::decode` (the primitive) and the `Decoding` batch
//! iterator across representative input mixes: plain text, UTF-8, legacy
//! CSI/SS3 keys, SGR mouse, and kitty keyboard sequences.

use ansi::{DecoderFlags, Decoding, decode};
use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use std::hint::black_box;
use std::time::Duration;
use utils::Incremental;

/// ASCII typing plus UTF-8 — the common case where most bytes are printable.
fn text_input() -> Vec<u8> {
    let mut buf = Vec::new();
    let line = "The quick brown fox — jumps over café résumé naïve 🦀🚀 ";
    for _ in 0..64 {
        buf.extend_from_slice(line.as_bytes());
    }
    buf
}

/// A stream of legacy/SS3 key sequences: arrows, function keys, editing keys.
fn key_input() -> Vec<u8> {
    let keys: &[&[u8]] = &[
        b"\x1b[A",
        b"\x1b[B",
        b"\x1b[C",
        b"\x1b[D", // arrows
        b"\x1bOP",
        b"\x1bOQ",
        b"\x1bOR",
        b"\x1bOS", // F1-F4 (SS3)
        b"\x1b[15~",
        b"\x1b[17~",
        b"\x1b[18~", // F5-F7
        b"\x1b[H",
        b"\x1b[F",
        b"\x1b[3~",
        b"\x1b[5~",
        b"\x1b[6~", // home/end/del/pgup/pgdn
        b"\x1b[1;5A",
        b"\x1b[1;2C",
        b"\x1b[1;3D", // modified arrows
    ];
    let mut buf = Vec::new();
    for i in 0..512 {
        buf.extend_from_slice(keys[i % keys.len()]);
    }
    buf
}

/// SGR (1006) mouse reports — press/drag/release across a grid of cells.
fn mouse_input() -> Vec<u8> {
    let mut buf = Vec::new();
    for i in 0u16..512 {
        let x = (i % 200) + 1;
        let y = (i % 50) + 1;
        let kind = if i % 3 == 0 { 'M' } else { 'm' };
        let button = i % 3;
        buf.extend_from_slice(format!("\x1b[<{button};{x};{y}{kind}").as_bytes());
    }
    buf
}

/// Kitty keyboard protocol: `CSI unicode ; modifiers : event u`.
fn kitty_input() -> Vec<u8> {
    let mut buf = Vec::new();
    for i in 0u32..512 {
        let code = 97 + (i % 26);
        let mods = 1 + (i % 8);
        let event = 1 + (i % 3); // press/repeat/release
        buf.extend_from_slice(format!("\x1b[{code};{mods}:{event}u").as_bytes());
    }
    buf
}

/// Everything interleaved — closest to a real paste/replay burst.
fn mixed_input() -> Vec<u8> {
    let text = text_input();
    let keys = key_input();
    let mouse = mouse_input();
    let kitty = kitty_input();
    let sources = [&text, &keys, &mouse, &kitty];
    let mut buf = Vec::new();
    for chunk in 0..256 {
        let src = sources[chunk % sources.len()];
        let start = (chunk * 7) % src.len();
        let end = (start + 32).min(src.len());
        buf.extend_from_slice(&src[start..end]);
    }
    buf
}

fn bench_decode(c: &mut Criterion) {
    let mut group = c.benchmark_group("decode");
    group
        .warm_up_time(Duration::from_millis(500))
        .measurement_time(Duration::from_secs(3));

    let scenarios: [(&str, Vec<u8>); 5] = [
        ("text", text_input()),
        ("keys", key_input()),
        ("mouse", mouse_input()),
        ("kitty", kitty_input()),
        ("mixed", mixed_input()),
    ];

    for (name, buf) in &scenarios {
        group.throughput(Throughput::Bytes(buf.len() as u64));

        // The ergonomic batch tier: iterate every decoded event.
        group.bench_function(format!("iter/{name}"), |b| {
            let mut decoder = Decoding::new(black_box(buf));
            b.iter(|| {
                let mut n = 0usize;
                for event in &mut decoder {
                    black_box(&event);
                    n += 1;
                }
                black_box(n)
            })
        });

        // The primitive tier: drive `decode` directly, counting bytes
        // consumed regardless of whether they yielded an event.
        group.bench_function(format!("primitive/{name}"), |b| {
            b.iter(|| {
                let mut rest: &[u8] = black_box(buf);
                let mut events = 0usize;
                while !rest.is_empty() {
                    match decode(rest, DecoderFlags::None, false) {
                        Incremental::Ok(event, len) => {
                            black_box(&event);
                            events += 1;
                            rest = &rest[len..];
                        }
                        Incremental::Advance(len) => {
                            if len > 0 {
                                rest = &rest[len..]
                            } else {
                                break;
                            }
                        }
                    }
                }
                black_box(events)
            })
        });
    }

    group.finish();
}

criterion_group!(benches, bench_decode);
criterion_main!(benches);
