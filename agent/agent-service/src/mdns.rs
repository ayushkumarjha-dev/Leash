//! mDNS (`_laptopcontrol._tcp.local.`) advertisement for zero-config LAN & hotspot discovery.
//!
//! Hardening (`SEC-19`):
//! - Sanitizes both the hostname label and service instance name.
//! - Supports dynamic start/stop controlled by `mdns_enabled && !paused`.

use mdns_sd::{ServiceDaemon, ServiceInfo};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tracing::{info, warn};

pub const SERVICE_TYPE: &str = "_laptopcontrol._tcp.local.";

pub struct MdnsHandle {
    daemon: ServiceDaemon,
    fullname: String,
}

impl Drop for MdnsHandle {
    fn drop(&mut self) {
        let _ = self.daemon.unregister(&self.fullname);
        let _ = self.daemon.shutdown();
    }
}

#[derive(Clone)]
pub struct MdnsController {
    laptop_name: String,
    port: u16,
    cert_fingerprint: String,
    handle: Arc<Mutex<Option<MdnsHandle>>>,
}

impl MdnsController {
    pub fn new(laptop_name: String, port: u16, cert_fingerprint: String) -> Self {
        Self {
            laptop_name,
            port,
            cert_fingerprint,
            handle: Arc::new(Mutex::new(None)),
        }
    }

    /// Starts or stops mDNS advertising according to `active`.
    pub fn set_active(&self, active: bool) {
        let mut guard = self.handle.lock().unwrap_or_else(|e| e.into_inner());
        if active {
            if guard.is_none() {
                *guard = start_advertising(&self.laptop_name, self.port, &self.cert_fingerprint);
            }
        } else if let Some(h) = guard.take() {
            drop(h);
            info!("Stopped mDNS advertisement");
        }
    }
}

/// Starts advertising `_laptopcontrol._tcp.local.` on `port`.
/// Fails gracefully with a warning if mDNS multicast is blocked on the host.
pub fn start_advertising(laptop_name: &str, port: u16, cert_fingerprint: &str) -> Option<MdnsHandle> {
    let daemon = match ServiceDaemon::new() {
        Ok(d) => d,
        Err(err) => {
            warn!("mDNS daemon unavailable (local auto-discovery disabled): {err}");
            return None;
        }
    };

    let safe_instance = sanitize_instance_name(laptop_name);
    let host_label = format!("{}.local.", sanitize_label(laptop_name));
    let mut props = HashMap::new();
    props.insert("fp".to_string(), cert_fingerprint.to_string());
    props.insert("proto".to_string(), "https".to_string());

    let info = match ServiceInfo::new(
        SERVICE_TYPE,
        &safe_instance,
        &host_label,
        "",
        port,
        props,
    ) {
        Ok(i) => i.enable_addr_auto(),
        Err(err) => {
            warn!("failed to build mDNS ServiceInfo: {err}");
            return None;
        }
    };
    let fullname = info.get_fullname().to_string();

    if let Err(err) = daemon.register(info) {
        warn!("failed to register mDNS service: {err}");
        return None;
    }

    info!("Advertising mDNS service {SERVICE_TYPE} on port {port}");
    Some(MdnsHandle { daemon, fullname })
}

pub fn sanitize_label(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '-'
            }
        })
        .take(63)
        .collect();
    let trimmed = cleaned.trim_matches('-');
    if trimmed.is_empty() {
        "leash-laptop".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn sanitize_instance_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_' || *c == ' ')
        .take(63)
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "Leash-Laptop".to_string()
    } else {
        trimmed.to_string()
    }
}
