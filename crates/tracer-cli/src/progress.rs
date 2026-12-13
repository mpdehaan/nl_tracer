// tracer: a physically based renderer driven by natural-language scene files
// Copyright (C) 2026  Michael DeHaan
// SPDX-License-Identifier: GPL-3.0-or-later

//! A progress bar for a render, drawn on standard error while the renderer
//! counts finished rows: "[######------]  45%  12.0s, about 14.6s left".
//! Drawn only in a terminal, so logs and pipes get no bar.

use std::io::{IsTerminal, Write};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// Characters in the bar between its brackets.
const WIDTH: usize = 30;
/// How often the bar is redrawn.
const TICK: Duration = Duration::from_millis(200);

/// Runs `work`, giving it a row counter, while a bar shows `rows_done` out of
/// `rows`. Returns what `work` returns.
pub fn with_bar<T: Send>(rows: usize, work: impl FnOnce(&AtomicUsize) -> T + Send) -> T {
    let done = AtomicUsize::new(0);
    let finished = AtomicBool::new(false);
    if !std::io::stderr().is_terminal() {
        return work(&done);
    }
    let start = Instant::now();
    std::thread::scope(|s| {
        s.spawn(|| {
            while !finished.load(Ordering::Relaxed) {
                draw(done.load(Ordering::Relaxed), rows, start.elapsed());
                std::thread::sleep(TICK);
            }
            // Clear the line for what is printed next.
            eprint!("\r{}\r", " ".repeat(WIDTH + 40));
        });
        let result = work(&done);
        finished.store(true, Ordering::Relaxed);
        result
    })
}

fn draw(done: usize, rows: usize, elapsed: Duration) {
    eprint!("\r{}   ", line(done, rows, elapsed));
    let _ = std::io::stderr().flush();
}

/// The bar's text: how much is done, the time so far and an estimate of
/// the time left.
fn line(done: usize, rows: usize, elapsed: Duration) -> String {
    let fraction = if rows == 0 {
        1.0
    } else {
        (done as f64 / rows as f64).min(1.0)
    };
    let filled = (fraction * WIDTH as f64).round() as usize;
    let seconds = elapsed.as_secs_f64();
    let left = if fraction >= 1.0 {
        "  removing grain".to_string()
    } else if fraction > 0.02 {
        format!(", about {:.1}s left", seconds * (1.0 - fraction) / fraction)
    } else {
        String::new()
    };
    format!(
        "[{}{}] {:>3.0}%  {seconds:.1}s{left}",
        "#".repeat(filled),
        "-".repeat(WIDTH - filled),
        fraction * 100.0
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_shows_what_is_done_and_estimates_what_is_left() {
        let l = line(45, 100, Duration::from_secs(9));
        assert!(
            l.starts_with(&format!("[{}{}]", "#".repeat(14), "-".repeat(16))),
            "{l}"
        );
        assert!(
            l.contains(" 45%") && l.contains("9.0s") && l.contains("about 11.0s left"),
            "{l}"
        );
        assert!(line(100, 100, Duration::from_secs(20)).ends_with("removing grain"));
    }
}
