//! Live keys (clock, CPU, RAM): a background sampler refreshes the values once per second.

use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LiveData {
    pub clock: String,
    pub date: String,
    pub cpu: f32,
    pub ram: f32,
}

impl LiveData {
    /// Text shown on a live key, `None` for other actions.
    pub fn value(&self, action: &str) -> Option<String> {
        match action {
            "live.clock" => Some(self.clock.clone()),
            "live.date" => Some(self.date.clone()),
            "live.cpu" => Some(format!("{:.0}%", self.cpu)),
            "live.ram" => Some(format!("{:.0}%", self.ram)),
            _ => None,
        }
    }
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
                use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};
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
                loop {
                    std::thread::sleep(Duration::from_secs(1));
                    sys.refresh_cpu_usage();
                    sys.refresh_memory();
                    let ram = if sys.total_memory() > 0 {
                        sys.used_memory() as f32 * 100.0 / sys.total_memory() as f32
                    } else {
                        0.0
                    };
                    let next = LiveData {
                        clock: chrono::Local::now().format("%H:%M").to_string(),
                        date: chrono::Local::now().format("%d.%m.").to_string(),
                        cpu: sys.global_cpu_usage(),
                        ram,
                    };
                    let mut cur = shared.lock().unwrap_or_else(|e| e.into_inner());
                    // Compare what is shown (rounded), so keys are only redrawn when needed.
                    let changed = ["live.clock", "live.date", "live.cpu", "live.ram"]
                        .iter()
                        .any(|a| cur.value(a) != next.value(a));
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
