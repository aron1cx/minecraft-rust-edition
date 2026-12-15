use std::fmt;

/// Rolling frame timing counters. CPU/GPU values are milliseconds.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameTimingCounters {
    enabled: bool,
    frame_count: u64,
    cpu_last_ms: f64,
    cpu_avg_ms: f64,
    gpu_last_ms: Option<f64>,
    gpu_avg_ms: Option<f64>,
    gpu_samples: u64,
    log_every_frames: u64,
}

impl FrameTimingCounters {
    pub fn new(enabled: bool, log_every_frames: u64) -> Self {
        Self {
            enabled,
            frame_count: 0,
            cpu_last_ms: 0.0,
            cpu_avg_ms: 0.0,
            gpu_last_ms: None,
            gpu_avg_ms: None,
            gpu_samples: 0,
            log_every_frames: log_every_frames.max(1),
        }
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn record_cpu_ms(&mut self, cpu_ms: f64) {
        if !self.enabled {
            return;
        }
        self.frame_count += 1;
        self.cpu_last_ms = cpu_ms;
        // Rolling average over all frames (simple, deterministic).
        let n = self.frame_count as f64;
        self.cpu_avg_ms += (cpu_ms - self.cpu_avg_ms) / n;
    }

    pub fn record_gpu_ms(&mut self, gpu_ms: f64) {
        if !self.enabled {
            return;
        }
        self.gpu_last_ms = Some(gpu_ms);
        self.gpu_samples += 1;
        let n = self.gpu_samples as f64;
        let prev = self.gpu_avg_ms.unwrap_or(0.0);
        self.gpu_avg_ms = Some(prev + (gpu_ms - prev) / n);
    }

    pub fn should_log(&self) -> bool {
        self.enabled
            && self.frame_count > 0
            && self.frame_count.is_multiple_of(self.log_every_frames)
    }

    pub fn frame_count(&self) -> u64 {
        self.frame_count
    }

    pub fn cpu_last_ms(&self) -> f64 {
        self.cpu_last_ms
    }

    pub fn cpu_avg_ms(&self) -> f64 {
        self.cpu_avg_ms
    }

    pub fn gpu_last_ms(&self) -> Option<f64> {
        self.gpu_last_ms
    }

    pub fn gpu_avg_ms(&self) -> Option<f64> {
        self.gpu_avg_ms
    }
}

impl fmt::Display for FrameTimingCounters {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.gpu_last_ms, self.gpu_avg_ms) {
            (Some(gpu_last), Some(gpu_avg)) => write!(
                f,
                "frames={} cpu_ms(last={:.3} avg={:.3}) gpu_ms(last={:.3} avg={:.3})",
                self.frame_count, self.cpu_last_ms, self.cpu_avg_ms, gpu_last, gpu_avg
            ),
            _ => write!(
                f,
                "frames={} cpu_ms(last={:.3} avg={:.3}) gpu_ms=unavailable",
                self.frame_count, self.cpu_last_ms, self.cpu_avg_ms
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::FrameTimingCounters;

    #[test]
    fn disabled_counters_ignore_records() {
        let mut c = FrameTimingCounters::new(false, 60);
        c.record_cpu_ms(5.0);
        c.record_gpu_ms(2.0);
        assert_eq!(c.frame_count(), 0);
        assert_eq!(c.cpu_last_ms(), 0.0);
        assert_eq!(c.gpu_last_ms(), None);
        assert!(!c.should_log());
    }

    #[test]
    fn cpu_average_is_rolling_mean() {
        let mut c = FrameTimingCounters::new(true, 60);
        c.record_cpu_ms(10.0);
        c.record_cpu_ms(20.0);
        c.record_cpu_ms(30.0);
        assert_eq!(c.frame_count(), 3);
        assert!((c.cpu_last_ms() - 30.0).abs() < 1e-9);
        assert!((c.cpu_avg_ms() - 20.0).abs() < 1e-9);
    }

    #[test]
    fn gpu_average_tracks_samples() {
        let mut c = FrameTimingCounters::new(true, 60);
        c.record_cpu_ms(1.0);
        c.record_gpu_ms(4.0);
        c.record_cpu_ms(1.0);
        c.record_gpu_ms(6.0);
        assert_eq!(c.gpu_last_ms(), Some(6.0));
        assert!((c.gpu_avg_ms().unwrap() - 5.0).abs() < 1e-9);
    }

    #[test]
    fn should_log_on_interval() {
        let mut c = FrameTimingCounters::new(true, 2);
        c.record_cpu_ms(1.0);
        assert!(!c.should_log());
        c.record_cpu_ms(1.0);
        assert!(c.should_log());
        c.record_cpu_ms(1.0);
        assert!(!c.should_log());
    }

    #[test]
    fn display_reports_unavailable_gpu() {
        let mut c = FrameTimingCounters::new(true, 60);
        c.record_cpu_ms(1.5);
        let s = c.to_string();
        assert!(s.contains("cpu_ms(last=1.500 avg=1.500)"));
        assert!(s.contains("gpu_ms=unavailable"));
    }
}
