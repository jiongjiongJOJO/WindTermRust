//! Reproducible parser benchmark. Each timed feed receives 128 complete lines.
use std::{hint::black_box, time::Instant};
use windterm_terminal::{Terminal, TerminalOptions};

fn main() {
    let mut args = std::env::args().skip(1);
    let lines: usize = args.next().map_or(1_000_000, |s| s.parse().unwrap());
    let history = args.next().map_or(20_000, |s| s.parse().unwrap());
    let kind = args.next().unwrap_or_else(|| "ascii".into());
    let mut terminal = Terminal::new(TerminalOptions::new(120, 36, history).unwrap());
    let mut seed = 42u32;
    let mut data = Vec::new();
    for _ in 0..128 {
        match kind.as_str() {
            "ascii" => {
                for _ in 0..78 {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    data.push(32 + ((seed >> 16) % 95) as u8);
                }
            }
            "mixed" => data.extend_from_slice(
                "\x1b[32m编译\x1b[m 🦀 e\u{301} \u{e0b0} [123] example output".as_bytes(),
            ),
            _ => panic!("expected ascii or mixed"),
        }
        data.extend_from_slice(b"\r\n");
    }
    let mut samples = Vec::new();
    let start = Instant::now();
    for i in (0..lines).step_by(128) {
        let n = (lines - i).min(128) * data.len() / 128;
        let now = Instant::now();
        terminal.feed(black_box(&data[..n]));
        samples.push(now.elapsed().as_nanos());
    }
    let elapsed = start.elapsed();
    assert_eq!(
        terminal.screen().line_range().end,
        (lines + 1).max(36) as u64
    );
    samples.sort_unstable();
    let mib = lines as f64 * data.len() as f64 / (128. * 1048576.);
    let percentile = |p| samples[samples.len() * p / 100] as f64 / 1000.;
    println!(
        "{kind} lines={lines} history={history} elapsed={:.3}s MiB/s={:.2} p50={:.2}us p99={:.2}us",
        elapsed.as_secs_f64(),
        mib / elapsed.as_secs_f64(),
        percentile(50usize),
        percentile(99usize)
    );
}
