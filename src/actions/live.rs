//! Live keys (clock, CPU, RAM, network…): a background sampler refreshes the values
//! once per second and keeps a short history for the chart display.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Samples kept per series (one per second).
pub const HISTORY: usize = 90;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LiveData {
    pub clock: String,
    pub date: String,
    pub cpu: f32,
    pub ram: f32,
    pub disk: f32,
    /// Bytes per second.
    pub net_down: f64,
    pub net_up: f64,
    pub uptime: u64,
    pub cpu_hist: VecDeque<f32>,
    pub ram_hist: VecDeque<f32>,
    pub down_hist: VecDeque<f32>,
    pub up_hist: VecDeque<f32>,
    pub audio: Option<crate::platform::audio::AudioState>,
    pub camera: Option<bool>,
}

/// Live actions whose value is shown as text.
pub const ACTIONS: &[&str] = &[
    "live.clock",
    "live.date",
    "live.cpu",
    "live.ram",
    "live.disk",
    "live.net_down",
    "live.net_up",
    "live.uptime",
    "live.camera",
];

fn rate(bytes: f64) -> String {
    let kb = bytes / 1024.0;
    if kb >= 1024.0 * 10.0 {
        format!("{:.0} MB/s", kb / 1024.0)
    } else if kb >= 1024.0 {
        format!("{:.1} MB/s", kb / 1024.0)
    } else {
        format!("{kb:.0} kB/s")
    }
}

impl LiveData {
    /// Text shown on a live key, `None` for other actions.
    pub fn value(&self, action: &str) -> Option<String> {
        match action {
            "live.clock" => Some(self.clock.clone()),
            "live.date" => Some(self.date.clone()),
            "live.cpu" => Some(format!("{:.0}%", self.cpu)),
            "live.ram" => Some(format!("{:.0}%", self.ram)),
            "live.disk" => Some(format!("{:.0}%", self.disk)),
            "live.net_down" => Some(rate(self.net_down)),
            "live.net_up" => Some(rate(self.net_up)),
            "live.camera" => self.camera.map(|on| crate::i18n::tr(if on { "live.camera_on" } else { "live.camera_off" }).to_owned()),
            "live.uptime" => {
                let h = self.uptime / 3600;
                Some(if h >= 24 { format!("{}d {}h", h / 24, h % 24) } else { format!("{h}h {:02}m", self.uptime / 60 % 60) })
            }
            _ => None,
        }
    }

    /// Level of `app` for the app volume keys: "40%", muted, or a dash when it is silent.
    pub fn app_level(&self, app: &str) -> String {
        match self.audio.as_ref().and_then(|a| a.app(app)) {
            Some(a) if a.muted => "0%".into(),
            Some(a) => format!("{:.0}%", a.volume * 100.0),
            None => crate::i18n::tr("live.app_idle").to_owned(),
        }
    }

    /// Chart samples for `action`, scaled to 0–100 (newest last), `None` if it has no chart.
    pub fn series(&self, action: &str) -> Option<Vec<u8>> {
        let (hist, max) = match action {
            "live.cpu" => (&self.cpu_hist, 100.0),
            "live.ram" => (&self.ram_hist, 100.0),
            "live.net_down" => (&self.down_hist, 0.0),
            "live.net_up" => (&self.up_hist, 0.0),
            _ => return None,
        };
        // Network: scale to the largest value shown (at least 64 kB/s, so idle stays flat).
        let max = if max > 0.0 { max } else { hist.iter().copied().fold(64.0 * 1024.0, f32::max) };
        Some(hist.iter().map(|v| (v / max * 100.0).clamp(0.0, 100.0).round() as u8).collect())
    }
}

/// Whether `action` can be shown as a chart.
pub fn has_chart(action: &str) -> bool {
    matches!(action, "live.cpu" | "live.ram" | "live.net_down" | "live.net_up")
}

fn push(h: &mut VecDeque<f32>, v: f32) {
    if h.len() >= HISTORY {
        h.pop_front();
    }
    h.push_back(v);
}

#[derive(Clone, Default)]
pub struct Live(Arc<Mutex<LiveData>>);

impl Live {
    /// Start sampling; `wake` is called whenever a value changes.
    pub fn spawn(wake: impl Fn() + Send + 'static) -> Self {
        let live = Live::default();
        let shared = live.0.clone();
        std::thread::Builder::new()
            .name("bismuth-live".into())
            .spawn(move || {
                use sysinfo::{CpuRefreshKind, Disks, MemoryRefreshKind, Networks, RefreshKind, System};
                let kind = RefreshKind::nothing()
                    .with_cpu(CpuRefreshKind::nothing().with_usage())
                    .with_memory(MemoryRefreshKind::nothing().with_ram());
                let mut sys = match System::new_with_specifics(kind) {
                    Ok(s) => s,
                    Err(e) => {
                        log::warn!("system info unavailable: {e}");
                        return;
                    }
                };
                let Ok(mut nets) = Networks::new_with_refreshed_list() else { return };
                let Ok(mut disks) = Disks::new_with_refreshed_list() else { return };
                let mut last = Instant::now();
                let mut tick = 0u32;
                loop {
                    std::thread::sleep(Duration::from_secs(1));
                    sys.refresh_cpu_usage();
                    sys.refresh_memory();
                    nets.refresh(true);
                    let secs = last.elapsed().as_secs_f64().max(0.1);
                    last = Instant::now();
                    let (rx, tx) = nets
                        .iter()
                        .fold((0u64, 0u64), |(r, t), (_, n)| (r + n.received(), t + n.transmitted()));
                    if tick.is_multiple_of(30) {
                        disks.refresh(true);
                    }
                    tick = tick.wrapping_add(1);
                    // System drive (the one holding the OS), else the largest.
                    let disk = disks
                        .iter()
                        .find(|d| {
                            let m = d.mount_point().to_string_lossy();
                            m == "/" || m.eq_ignore_ascii_case("C:\\")
                        })
                        .or_else(|| disks.iter().max_by_key(|d| d.total_space()))
                        .map_or(0.0, |d| {
                            let t = d.total_space().max(1) as f64;
                            ((t - d.available_space() as f64) / t * 100.0) as f32
                        });
                    let ram = if sys.total_memory() > 0 {
                        sys.used_memory() as f32 * 100.0 / sys.total_memory() as f32
                    } else {
                        0.0
                    };
                    let mut cur = shared.lock().unwrap_or_else(|e| e.into_inner());
                    let mut next = LiveData {
                        clock: chrono::Local::now().format("%H:%M").to_string(),
                        date: chrono::Local::now().format("%d.%m.").to_string(),
                        cpu: sys.global_cpu_usage(),
                        ram,
                        disk,
                        net_down: rx as f64 / secs,
                        net_up: tx as f64 / secs,
                        uptime: System::uptime().unwrap_or(0),
                        cpu_hist: std::mem::take(&mut cur.cpu_hist),
                        ram_hist: std::mem::take(&mut cur.ram_hist),
                        down_hist: std::mem::take(&mut cur.down_hist),
                        up_hist: std::mem::take(&mut cur.up_hist),
                        audio: crate::platform::audio::snapshot(),
                        camera: if tick.is_multiple_of(2) { crate::platform::audio::camera_in_use() } else { cur.camera },
                    };
                    push(&mut next.cpu_hist, next.cpu);
                    push(&mut next.ram_hist, next.ram);
                    push(&mut next.down_hist, next.net_down as f32);
                    push(&mut next.up_hist, next.net_up as f32);
                    // Compare what is shown (rounded) so keys are only redrawn when needed;
                    // the histories move every second, which charts need anyway.
                    let changed = cur.audio != next.audio
                        || cur.camera != next.camera
                        || ACTIONS.iter().any(|a| cur.value(a) != next.value(a))
                        || ["live.cpu", "live.ram", "live.net_down", "live.net_up"]
                            .iter()
                            .any(|a| cur.series(a) != next.series(a));
                    *cur = next;
                    drop(cur);
                    if changed {
                        wake();
                    }
                }
            })
            .expect("spawn live thread");
        live
    }

    pub fn get(&self) -> LiveData {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn series_scales_and_formats() {
        let mut d = LiveData::default();
        for v in [0.0, 50.0, 100.0, 140.0] {
            push(&mut d.cpu_hist, v);
        }
        assert_eq!(d.series("live.cpu").unwrap(), vec![0, 50, 100, 100]);
        assert!(d.series("live.clock").is_none());
        d.net_down = 3.5 * 1024.0 * 1024.0;
        assert_eq!(d.value("live.net_down").unwrap(), "3.5 MB/s");
        d.uptime = 26 * 3600;
        assert_eq!(d.value("live.uptime").unwrap(), "1d 2h");
    }
}
