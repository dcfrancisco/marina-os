//! Versioned observations for Talvik hardware adaptation.

use super::HardwareSnapshot;
use crate::backends::BackendMemoryCapabilities;
use oid_model_runner::ExecutionBackend;
use serde_json::{json, Value};

/// Schema of the recorded machine observations.
pub const PROFILE_SCHEMA_VERSION: u32 = 2;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct PciAccelerator {
    class: &'static str,
    vendor: String,
    driver: Option<String>,
    driver_version: Option<String>,
}

impl PciAccelerator {
    #[cfg(any(target_os = "linux", test))]
    fn from_registers(class: &str, vendor: &str) -> Option<Self> {
        let class = match u32::from_str_radix(class.trim().strip_prefix("0x")?, 16).ok()? >> 16 {
            0x03 => "display",
            0x12 => "processing_accelerator",
            _ => return None,
        };
        let vendor = u16::from_str_radix(vendor.trim().strip_prefix("0x")?, 16).ok()?;
        Some(Self {
            class,
            vendor: format!("{vendor:04x}"),
            driver: None,
            driver_version: None,
        })
    }

    fn json(&self) -> Value {
        json!({
            "class": self.class,
            "vendor_id": self.vendor,
            "bound_driver": self.driver,
            "driver_version": self.driver_version
        })
    }
}

#[cfg(target_os = "linux")]
fn pci_accelerators() -> Option<Vec<PciAccelerator>> {
    const MAX_ENTRIES: usize = 256;
    let mut devices = Vec::new();
    for (index, entry) in std::fs::read_dir("/sys/bus/pci/devices").ok()?.enumerate() {
        if index == MAX_ENTRIES {
            return None;
        }
        let path = entry.ok()?.path();
        let class = super::read_probe(path.join("class"), 32)?;
        let vendor = super::read_probe(path.join("vendor"), 32)?;
        if let Some(mut device) = PciAccelerator::from_registers(&class, &vendor) {
            device.driver = std::fs::read_link(path.join("driver"))
                .ok()
                .and_then(|value| value.file_name()?.to_str().map(str::to_owned))
                .filter(|name| {
                    !name.is_empty()
                        && name.bytes().all(|value| {
                            value.is_ascii_alphanumeric() || matches!(value, b'_' | b'-')
                        })
                });
            device.driver_version = device.driver.as_ref().and_then(|driver| {
                super::read_probe(
                    std::path::Path::new("/sys/module")
                        .join(driver)
                        .join("version"),
                    128,
                )
                .map(|version| version.trim().to_owned())
                .filter(|value| !value.is_empty())
            });
            devices.push(device);
        }
    }
    devices.sort_unstable();
    Some(devices)
}

#[cfg(not(target_os = "linux"))]
fn pci_accelerators() -> Option<Vec<PciAccelerator>> {
    None
}

fn backend_readiness(
    backend: ExecutionBackend,
    snapshot: &HardwareSnapshot,
    native: Option<bool>,
    pci: Option<&[PciAccelerator]>,
) -> (&'static str, &'static str) {
    if snapshot
        .accelerator_devices
        .iter()
        .any(|device| device.backend == backend && device.compiled && device.available)
    {
        return (
            "available",
            "linked runtime reports a usable device; model qualification is separate",
        );
    }
    if native == Some(false) {
        return (
            "unavailable",
            "this build has no linked native execution backend",
        );
    }
    if backend == ExecutionBackend::Cuda
        && pci.is_some_and(|devices| {
            devices
                .iter()
                .any(|device| device.class == "display" && device.vendor == "10de")
        })
    {
        return ("unavailable", "NVIDIA display hardware is visible but the linked runtime reports no usable CUDA device");
    }
    if native == Some(true) {
        return (
            "undetected",
            "linked runtime did not report a usable device for this route",
        );
    }
    (
        "unknown",
        "no native execution capability report is available",
    )
}

/// Collect bounded, read-only adapter and driver evidence for diagnostics.
#[must_use]
pub fn adaptation_inventory(
    snapshot: &HardwareSnapshot,
    backend: Option<&BackendMemoryCapabilities>,
) -> Value {
    let pci = pci_accelerators();
    let native = backend
        .filter(|backend| backend.id == "llama.cpp")
        .map(|_| crate::LlamaCppAdapter::native_available());
    let mut routes = [
        ExecutionBackend::Cpu,
        ExecutionBackend::Cuda,
        ExecutionBackend::Vulkan,
        ExecutionBackend::Metal,
    ]
    .into_iter()
    .map(|route| {
        let (status, reason) = backend_readiness(route, snapshot, native, pci.as_deref());
        json!({"route": route.as_str(), "status": status, "reason": reason})
    })
    .collect::<Vec<_>>();
    routes.push(json!({
        "route": "optimized_cpu", "status": "unknown",
        "reason": "instruction sets are observed separately; no optimized executable profile is qualified by this probe"
    }));
    for route in ["rocm", "sycl", "npu"] {
        routes.push(json!({
            "route": route, "status": "unsupported",
            "reason": "this adapter exposes no execution contract for this route"
        }));
    }
    json!({
        "schema_version": PROFILE_SCHEMA_VERSION,
        "pci_accelerators": pci.map(|devices| devices.iter().map(PciAccelerator::json).collect::<Vec<_>>()),
        "backend_routes": routes
    })
}

/// Compose a diagnostic profile from stable observations. It is never read as
/// an operator configuration or reused as a performance qualification.
#[must_use]
pub fn profile(
    host: &HardwareSnapshot,
    backend: Option<&BackendMemoryCapabilities>,
    native_library_version: Option<&str>,
    build: &Value,
) -> Value {
    let mut devices = host
        .accelerator_devices
        .iter()
        .map(|device| {
            (
                device.backend.as_str(),
                device.name.as_str(),
                device.compiled,
                device.available,
                device.total_memory_bytes,
                device.shared_memory,
            )
        })
        .collect::<Vec<_>>();
    devices.sort_unstable();
    let automatic = oid_model_runner::execution_config::plan_threads(
        u32::try_from(host.logical_cores).ok(),
        None,
        None,
    );
    json!({
        "schema_version": PROFILE_SCHEMA_VERSION,
        "machine": {
            "operating_system": host.operating_system,
            "kernel_release": host.kernel_release,
            "architecture": host.architecture,
            "machine_variant": host.machine_variant,
            "cpu": host.cpu,
            "cpu_vendor": host.cpu_vendor,
            "cpu_packages": host.cpu_packages,
            "logical_processors_available": host.logical_cores,
            "physical_cores": host.physical_cores,
            "numa_nodes": host.numa_nodes,
            "instruction_sets": host.simd_capabilities,
            "host_ram_bytes": host.installed_ram_bytes,
            "memory_scope": host.memory_scope.map(|scope| json!({"limit_bytes": scope.limit_bytes})),
            "native_devices": devices.into_iter().map(|(backend, name, compiled, available, total, shared)| {
                json!({"backend": backend, "name": name, "compiled": compiled,
                    "available": available, "total_memory_bytes": total, "shared_memory": shared})
            }).collect::<Vec<_>>()
        },
        "build": build,
        "native_library_version": native_library_version,
        "execution_evidence": adaptation_inventory(host, backend),
        "automatic_defaults": {
            "threads_before_operator_settings": automatic.threads,
            "reason": automatic.reason,
            "text_prompt_batch_limit_before_operator_settings": oid_model_runner::execution_config::PORTABLE_TEXT_PROMPT_BATCH_LIMIT
        },
        "optimization": "unqualified"
    })
}

/// Replace the last diagnostic profile when its schema or observations change.
///
/// # Errors
///
/// Returns an I/O error for an inaccessible or unsafe profile destination.
pub fn record_profile(registry: &std::path::Path, document: &Value) -> std::io::Result<bool> {
    use std::io::{self, Write};
    use std::sync::atomic::{AtomicU64, Ordering};

    static SEQUENCE: AtomicU64 = AtomicU64::new(0);

    let mut filename = registry.as_os_str().to_owned();
    filename.push(".machine-profile.json");
    let destination = std::path::PathBuf::from(filename);
    match std::fs::symlink_metadata(&destination) {
        Ok(metadata) if !metadata.is_file() => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "machine profile destination is not a regular file",
            ));
        }
        Ok(_) => {
            if super::read_probe(&destination, 256 * 1024)
                .and_then(|data| serde_json::from_str::<Value>(&data).ok())
                .as_ref()
                == Some(document)
            {
                return Ok(false);
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    if let Some(parent) = destination
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)?;
    }
    let mut name = destination.as_os_str().to_owned();
    name.push(format!(
        ".{}.{}.tmp",
        std::process::id(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));
    let temporary = std::path::PathBuf::from(name);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&temporary)?;
    let write_result = (|| {
        serde_json::to_writer(&mut file, document)?;
        file.write_all(b"\n")?;
        file.sync_all()?;
        Ok::<_, io::Error>(())
    })();
    drop(file);
    let result = write_result.and_then(|()| std::fs::rename(&temporary, destination));
    if result.is_err() {
        let _ = std::fs::remove_file(temporary);
    }
    result.map(|()| true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use oid_model_runner::DeviceCapability;

    #[test]
    fn profile_replaces_stale_schema_and_automatic_settings_as_observations_change() {
        let root = std::env::temp_dir().join(format!(
            "talvik-machine-profile-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let registry = root.join("models.registry");
        let previous = json!({"schema_version": PROFILE_SCHEMA_VERSION - 1, "optimization": "old"});
        assert!(record_profile(&registry, &previous).unwrap());
        let first = json!({"schema_version": PROFILE_SCHEMA_VERSION, "machine": {"host_ram_bytes": 64}, "optimization": "unqualified"});
        assert!(record_profile(&registry, &first).unwrap());
        assert!(!record_profile(&registry, &first).unwrap());
        let observed_change = json!({"schema_version": PROFILE_SCHEMA_VERSION, "machine": {"host_ram_bytes": 128}, "optimization": "unqualified"});
        assert!(record_profile(&registry, &observed_change).unwrap());
        let bytes = std::fs::read(root.join("models.registry.machine-profile.json")).unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&bytes).unwrap(),
            observed_change
        );
        assert!(!registry.exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    fn gpu(backend: ExecutionBackend, shared: bool) -> DeviceCapability {
        DeviceCapability {
            backend,
            name: "fixture GPU".to_owned(),
            compiled: true,
            available: true,
            free_memory_bytes: None,
            total_memory_bytes: Some(1024),
            shared_memory: Some(shared),
        }
    }

    #[test]
    fn observed_pci_hardware_without_a_runtime_device_does_not_enable_cuda() {
        let card = PciAccelerator::from_registers("0x030200", "0x10de").unwrap();
        assert!(card.driver.is_none());
        assert!(PciAccelerator::from_registers("0x020000", "0x10de").is_none());
        let empty = HardwareSnapshot::default();
        assert_eq!(
            backend_readiness(ExecutionBackend::Cuda, &empty, Some(true), Some(&[card])).0,
            "unavailable"
        );
        assert_eq!(
            backend_readiness(ExecutionBackend::Vulkan, &empty, Some(true), None).0,
            "undetected"
        );
        assert_eq!(
            backend_readiness(ExecutionBackend::Metal, &empty, None, None).0,
            "unknown"
        );
        assert_eq!(
            backend_readiness(ExecutionBackend::Cpu, &empty, Some(false), None).0,
            "unavailable"
        );
    }

    #[test]
    fn discrete_and_shared_native_devices_are_usable_routes_not_model_qualification() {
        let snapshot = HardwareSnapshot {
            accelerator_devices: vec![
                gpu(ExecutionBackend::Cuda, false),
                gpu(ExecutionBackend::Metal, true),
            ],
            ..HardwareSnapshot::default()
        };
        assert_eq!(
            backend_readiness(ExecutionBackend::Cuda, &snapshot, Some(true), None).0,
            "available"
        );
        assert_eq!(
            backend_readiness(ExecutionBackend::Metal, &snapshot, Some(true), None).0,
            "available"
        );
        let cpu_only = HardwareSnapshot {
            accelerator_devices: vec![gpu(ExecutionBackend::Cpu, true)],
            ..HardwareSnapshot::default()
        };
        let inventory = adaptation_inventory(&cpu_only, None);
        assert_eq!(inventory["backend_routes"][0]["status"], "available");
        assert_eq!(inventory["backend_routes"][5]["status"], "unsupported");
    }
}
