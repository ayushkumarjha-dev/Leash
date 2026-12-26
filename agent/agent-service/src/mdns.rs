//! mDNS (`_laptopcontrol._tcp.local.`) advertisement for zero-config LAN & hotspot discovery.

use mdns_sd::{ServiceDaemon, ServiceInfo};
use std::collections::HashMap;
use tracing::{info, warn};

pub const SERVICE_TYPE: &str = "_laptopcontrol._tcp.local.";

pub struct MdnsHandle {
    _daemon: ServiceDaemon,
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

    let host_label = format!("{}.local.", sanitize_label(laptop_name));
    let mut props = HashMap::new();
    props.insert("fp".to_string(), cert_fingerprint.to_string());
    props.insert("proto".to_string(), "https".to_string());

    let info = match ServiceInfo::new(
        SERVICE_TYPE,
        laptop_name,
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

    if let Err(err) = daemon.register(info) {
        warn!("failed to register mDNS service: {err}");
        return None;
    }

    info!("Advertising mDNS service {SERVICE_TYPE} on port {port}");
    Some(MdnsHandle { _daemon: daemon })
}

fn sanitize_label(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' })
        .collect();
    if cleaned.is_empty() {
        "laptopcontrol".to_string()
    } else {
        cleaned
    }
}
