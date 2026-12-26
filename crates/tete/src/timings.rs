//! How long frames took, for `--timings`.

use std::fmt;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy)]
pub struct Frame {
    pub draw: Duration,
    pub encode: Duration,
    pub write: Duration,
    pub bytes: usize,
}

#[derive(Debug)]
pub struct Timings {
    launched: Instant,
    first: Option<Duration>,
    frames: Vec<Frame>,
}

impl Timings {
    pub fn new(launched: Instant) -> Self {
        Self { launched, first: None, frames: Vec::new() }
    }

    pub fn record(&mut self, frame: Frame) {
        self.first.get_or_insert_with(|| self.launched.elapsed());
        self.frames.push(frame);
    }
}

fn ms(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

impl fmt::Display for Timings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let n = self.frames.len();
        writeln!(f, "first frame after {:.1} ms", self.first.map_or(0.0, ms))?;
        writeln!(f, "{n} frames in {:.1} s", self.launched.elapsed().as_secs_f64())?;
        if n == 0 {
            return Ok(());
        }
        let mut line = |name: &str, pick: fn(&Frame) -> f64, unit: &str| {
            let mut values: Vec<f64> = self.frames.iter().map(pick).collect();
            values.sort_by(f64::total_cmp);
            let mean = values.iter().sum::<f64>() / n as f64;
            let (p95, worst) = (values[n * 95 / 100], values[n - 1]);
            writeln!(f, "{name:<8} mean {mean:>7.2}  95% {p95:>7.2}  worst {worst:>7.2} {unit}")
        };
        line("draw", |t| ms(t.draw), "ms")?;
        line("encode", |t| ms(t.encode), "ms")?;
        line("write", |t| ms(t.write), "ms")?;
        line("size", |t| t.bytes as f64 / 1024.0, "KB")
    }
}
