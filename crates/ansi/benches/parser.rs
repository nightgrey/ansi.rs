//! Benchmarks for `InlineParser` — the VT state machine driven one byte at
//! a time, yielding a `Transition` (prev/next state + action) per byte.

use ansi::parser::{Action, InlineParser, State};
use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use std::hint::black_box;
use std::time::Duration;

/// Mostly-printable text: every byte is a `Ground`→`Ground` Print action.
fn text_input() -> Vec<u8> {
    let mut buf = Vec::new();
    let line = "The quick brown fox jumps over the lazy dog 0123456789 ";
    for _ in 0..64 {
        buf.extend_from_slice(line.as_bytes());
    }
    buf
}

/// Dense escape sequences: CSI with parameters, SGR, and cursor moves —
/// the state machine churns through Escape/CsiEntry/CsiParam transitions.
fn escape_input() -> Vec<u8> {
    let seqs: &[&[u8]] = &[
        b"\x1b[1;31m",
        b"\x1b[38;2;10;20;30m",
        b"\x1b[2J",
        b"\x1b[10;20H",
        b"\x1b[?25l",
        b"\x1b[6n",
        b"\x1b]0;title\x07",
        b"\x1bP+q544e\x1b\\",
    ];
    let mut buf = Vec::new();
    for i in 0..256 {
        buf.extend_from_slice(seqs[i % seqs.len()]);
    }
    buf
}

/// Text and escapes interleaved — a realistic rendered frame.
fn mixed_input() -> Vec<u8> {
    let text = text_input();
    let esc = escape_input();
    let mut buf = Vec::new();
    for i in 0..128 {
        if i % 4 == 0 {
            let start = (i * 5) % esc.len();
            let end = (start + 16).min(esc.len());
            buf.extend_from_slice(&esc[start..end]);
        } else {
            let start = (i * 11) % text.len();
            let end = (start + 24).min(text.len());
            buf.extend_from_slice(&text[start..end]);
        }
    }
    buf
}

fn bench_parser(c: &mut Criterion) {
    let mut group = c.benchmark_group("inline_parser");
    group
        .warm_up_time(Duration::from_millis(500))
        .measurement_time(Duration::from_secs(2));

    let scenarios: [(&str, Vec<u8>); 3] = [
        ("text", text_input()),
        ("escapes", escape_input()),
        ("mixed", mixed_input()),
    ];

    for (name, buf) in &scenarios {
        group.throughput(Throughput::Bytes(buf.len() as u64));
        group.bench_function(name.to_string(), |b| {
            b.iter(|| {
                let mut prints = 0usize;
                let mut parser = InlineParser::new(buf);
                while let Some(transition) = parser.next() {
                    if transition.state == State::Ground {
                        parser.skip_ground();
                    }
                    if transition.action == Action::Print {
                        prints += 1;
                    }
                    black_box(&transition);
                }
                black_box((prints, parser.state))
            })
        });
    }

    group.finish();
}

criterion_group!(benches, bench_parser);
criterion_main!(benches);
