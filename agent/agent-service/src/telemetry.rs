//! Live system telemetry reader (CPU, RAM, battery, temperature, uptime).
//!
//! If a sensor (e.g., CPU temperature on Windows without LibreHardwareMonitor)
//! is unavailable, it is reported as `None` — never a fake zero.

use serde::Serialize;
use std::sync::{Arc, Mutex};
use sysinfo::{Components, System};
use tokio::sync::broadcast;

#[derive(Debug, Clone, Serialize)]
pub struct BatteryReading {
    pub percent: u8,
    pub is_charging: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SensorAvailability {
    pub cpu: bool,
    pub ram: bool,
    pub battery: bool,
    pub temperature: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct TelemetrySample {
    pub timestamp_unix: i64,
    pub cpu_percent: f32,
    pub ram_percent: f32,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub uptime_seconds: u64,
    pub battery: Option<BatteryReading>,
    pub temperature_celsius: Option<f32>,
}

impl TelemetrySample {
    pub fn sensors(&self) -> SensorAvailability {
        SensorAvailability {
            cpu: true,
            ram: true,
            battery: self.battery.is_some(),
            temperature: self.temperature_celsius.is_some(),
        }
    }
}

#[derive(Clone)]
pub struct TelemetryHub {
    latest: Arc<Mutex<TelemetrySample>>,
    tx: broadcast::Sender<TelemetrySample>,
}

impl TelemetryHub {
    pub fn start() -> Self {
        let mut sys = System::new_all();
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        let mut components = Components::new_with_refreshed_list();

        let initial = read_sample(&mut sys, &mut components);
        let (tx, _) = broadcast::channel(32);
        let latest = Arc::new(Mutex::new(initial));

        let hub = Self {
            latest: latest.clone(),
            tx: tx.clone(),
        };

        tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(2));
            loop {
                interval.tick().await;
                sys.refresh_cpu_usage();
                sys.refresh_memory();
                components.refresh();
                let sample = read_sample(&mut sys, &mut components);
                let mut guard = latest.lock().unwrap_or_else(|e| e.into_inner());
                *guard = sample.clone();
                drop(guard);
                let _ = tx.send(sample);
            }
        });

        hub
    }

    pub fn latest(&self) -> TelemetrySample {
        self.latest.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn subscribe(&self) -> broadcast::Receiver<TelemetrySample> {
        self.tx.subscribe()
    }
}

fn read_sample(sys: &mut System, components: &mut Components) -> TelemetrySample {
    let cpu_percent = sys.global_cpu_usage().clamp(0.0, 100.0);
    let total_bytes = sys.total_memory();
    let used_bytes = sys.used_memory();
    let bytes_per_gib = 1024.0_f64 * 1024.0 * 1024.0;
    let ram_total_gb = (total_bytes as f64 / bytes_per_gib) as f32;
    let ram_used_gb = (used_bytes as f64 / bytes_per_gib) as f32;
    let ram_percent = if total_bytes > 0 {
        ((used_bytes as f64 / total_bytes as f64) * 100.0) as f32
    } else {
        0.0
    };

    let temperature_celsius = components
        .iter()
        .filter(|c| {
            let label = c.label().to_ascii_lowercase();
            label.contains("cpu") || label.contains("core") || label.contains("package")
        })
        .map(|c| c.temperature())
        .find(|t| *t > 1.0 && *t < 130.0);

    TelemetrySample {
        timestamp_unix: chrono::Utc::now().timestamp(),
        cpu_percent: (cpu_percent * 10.0).round() / 10.0,
        ram_percent: (ram_percent * 10.0).round() / 10.0,
        ram_used_gb: (ram_used_gb * 10.0).round() / 10.0,
        ram_total_gb: (ram_total_gb * 10.0).round() / 10.0,
        uptime_seconds: System::uptime(),
        battery: read_battery(),
        temperature_celsius,
    }
}

#[cfg(target_os = "windows")]
fn read_battery() -> Option<BatteryReading> {
    #[repr(C)]
    #[derive(Default)]
    struct SystemPowerStatus {
        ac_line_status: u8,
        battery_flag: u8,
        battery_life_percent: u8,
        system_status_flag: u8,
        battery_life_time: u32,
        battery_full_life_time: u32,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemPowerStatus(lp_system_power_status: *mut SystemPowerStatus) -> i32;
    }

    let mut status = SystemPowerStatus::default();
    let ok = unsafe { GetSystemPowerStatus(&mut status) };
    if ok == 0 || status.battery_life_percent == 255 || (status.battery_flag & 128) != 0 {
        return None;
    }
    Some(BatteryReading {
        percent: status.battery_life_percent.min(100),
        is_charging: status.ac_line_status == 1 || (status.battery_flag & 8) != 0,
    })
}

#[cfg(not(target_os = "windows"))]
fn read_battery() -> Option<BatteryReading> {
    None
}
