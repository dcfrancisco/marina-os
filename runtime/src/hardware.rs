//! Platform-neutral hardware discovery service.

use oid_model_runner::DeviceCapability;
use oid_shared::{EventBus, RuntimeEvent};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// Capacity and currently available bytes for one resource pool.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct MemoryCapacity {
    /// Total pool capacity when reported.
    pub total_bytes: Option<u64>,
    /// Available capacity when reported, including an observed zero.
    pub available_bytes: Option<u64>,
}

/// Filesystem capacity for the configured model store.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModelStorageCapacity {
    /// Filesystem capacity available to this caller.
    pub capacity: MemoryCapacity,
    /// Whether sysfs positively identifies the direct backing device as `NVMe`.
    pub nvme_detected: bool,
}

impl HardwareSnapshot {
    /// Host memory is the authoritative pool for CPU and shared accelerators.
    #[must_use]
    pub const fn host_memory(&self) -> MemoryCapacity {
        MemoryCapacity {
            total_bytes: self.installed_ram_bytes,
            available_bytes: self.available_ram_bytes,
        }
    }
}

/// Inspect only the supplied model-store directory, without opening artifacts.
/// On Linux, `NVMe` identification is limited to direct sysfs block ancestry.
#[must_use]
pub fn model_storage_capacity(path: &Path) -> Option<ModelStorageCapacity> {
    #[cfg(target_os = "linux")]
    {
        use rustix::fs::{major, minor, stat, statvfs, FileType};
        let metadata = stat(path).ok()?;
        if FileType::from_raw_mode(metadata.st_mode) != FileType::Directory {
            return None;
        }
        let stats = statvfs(path).ok()?;
        let device = format!(
            "/sys/dev/block/{}:{}",
            major(metadata.st_dev),
            minor(metadata.st_dev)
        );
        let nvme_detected = fs::canonicalize(device).is_ok_and(|path| {
            path.components()
                .any(|component| component.as_os_str() == "nvme")
        });
        Some(ModelStorageCapacity {
            capacity: filesystem_capacity(stats.f_frsize, stats.f_blocks, stats.f_bavail),
            nvme_detected,
        })
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = path;
        None
    }
}

#[cfg(target_os = "linux")]
fn filesystem_capacity(block_bytes: u64, total: u64, available: u64) -> MemoryCapacity {
    MemoryCapacity {
        total_bytes: block_bytes.checked_mul(total).filter(|_| block_bytes > 0),
        available_bytes: block_bytes
            .checked_mul(available)
            .filter(|_| block_bytes > 0 && available <= total),
    }
}

/// Normalized hardware inventory exposed to runtime clients.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HardwareSnapshot {
    /// Operating-system identifier.
    pub operating_system: String,
    /// Target architecture identifier.
    pub architecture: String,
    /// Stable machine variant used by backend/model selection.
    pub machine_variant: String,
    /// Human-readable CPU description.
    pub cpu: String,
    /// Number of logical CPU cores.
    pub logical_cores: usize,
    /// Number of physical CPU cores when discoverable.
    pub physical_cores: Option<usize>,
    /// Installed system RAM in bytes when discoverable.
    pub installed_ram_bytes: Option<u64>,
    /// Available system RAM in bytes when discoverable.
    pub available_ram_bytes: Option<u64>,
    /// Current Talvik process resident memory, when supported.
    pub process_memory_bytes: Option<u64>,
    /// Safe, normalized SIMD capability names.
    pub simd_capabilities: Vec<String>,
    /// GPU discovery remains a placeholder in this milestone.
    pub gpu: Option<String>,
    /// Devices initialized by the linked inference runtime. This is distinct
    /// from a GPU merely installed in the host.
    pub accelerator_devices: Vec<DeviceCapability>,
    /// NPU discovery remains a placeholder in this milestone.
    pub npu: Option<String>,
}

/// Conservative model fit assessment; support requires independent backend evidence.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModelSuitability {
    /// supported, unsupported, unknown, or `resource_constrained`.
    pub status: &'static str,
    /// Estimated weights plus context reservation and safety margin.
    pub estimated_required_bytes: Option<u64>,
}

/// Assess a model against available RAM using caller-validated storage and KV facts.
/// Backend compatibility must be observed independently; available disk is irrelevant.
#[must_use]
pub fn assess_model_suitability(
    hardware: &HardwareSnapshot,
    weights: Option<u64>,
    kv_per_token: Option<u64>,
    context: u32,
    backend_compatible: Option<bool>,
) -> ModelSuitability {
    let required = weights.and_then(|weights| {
        kv_per_token?
            .max(16 * 1024)
            .checked_mul(u64::from(context))?
            .checked_add(weights)?
            .checked_add(512 * 1_048_576)
    });
    let status = if backend_compatible == Some(false) {
        "unsupported"
    } else if required
        .zip(hardware.available_ram_bytes)
        .is_some_and(|(need, available)| need > available)
    {
        "resource_constrained"
    } else if required.is_some()
        && hardware.available_ram_bytes.is_some()
        && backend_compatible == Some(true)
    {
        "supported"
    } else {
        "unknown"
    };
    ModelSuitability {
        status,
        estimated_required_bytes: required,
    }
}

/// Provider interface for runtime hardware consumers.
pub trait HardwareProvider: Send + Sync {
    /// Return the current hardware snapshot.
    fn snapshot(&self) -> HardwareSnapshot;
}

/// Hardware service with platform-specific discovery isolated internally.
#[derive(Clone, Debug)]
pub struct HardwareService {
    snapshot: HardwareSnapshot,
    refresh_on_read: bool,
}

impl HardwareService {
    /// Detect portable hardware facts and publish a completion event.
    #[must_use]
    pub fn detect(bus: &EventBus) -> Self {
        let service = Self {
            snapshot: detect_snapshot(),
            refresh_on_read: true,
        };
        bus.publish(&RuntimeEvent::HardwareDetected);
        service
    }

    /// Return the normalized snapshot.
    #[must_use]
    pub fn snapshot(&self) -> HardwareSnapshot {
        if self.refresh_on_read {
            detect_snapshot()
        } else {
            self.snapshot.clone()
        }
    }

    #[cfg(test)]
    pub(crate) fn from_snapshot(snapshot: HardwareSnapshot) -> Self {
        Self {
            snapshot,
            refresh_on_read: false,
        }
    }
}

impl HardwareProvider for HardwareService {
    fn snapshot(&self) -> HardwareSnapshot {
        self.snapshot()
    }
}

/// Empty provider retained for lower-level runtime tests.
#[derive(Clone, Debug, Default)]
pub struct UnavailableHardware;

impl HardwareProvider for UnavailableHardware {
    fn snapshot(&self) -> HardwareSnapshot {
        HardwareSnapshot {
            operating_system: "unknown".to_owned(),
            architecture: "unknown".to_owned(),
            machine_variant: "unknown".to_owned(),
            ..HardwareSnapshot::default()
        }
    }
}

fn detect_snapshot() -> HardwareSnapshot {
    let logical_cores = std::thread::available_parallelism().map_or(1, usize::from);
    let (cpu, physical_cores) =
        linux_cpu_details().unwrap_or_else(|| ("unknown CPU".to_owned(), None));
    let (installed_ram_bytes, available_ram_bytes) = if std::env::consts::OS == "macos" {
        mac_memory_details()
    } else if std::env::consts::OS == "windows" {
        windows_memory_details()
    } else {
        linux_memory_details()
    };
    let simd_capabilities = simd_capabilities();
    let machine_variant = machine_variant(&simd_capabilities);
    let process_memory_bytes = process_memory_bytes();
    let accelerator_devices = crate::LlamaCppAdapter::devices();
    let gpu = accelerator_devices
        .iter()
        .find(|device| device.backend != oid_model_runner::ExecutionBackend::Cpu)
        .map(|device| device.name.clone());
    HardwareSnapshot {
        operating_system: std::env::consts::OS.to_owned(),
        architecture: std::env::consts::ARCH.to_owned(),
        machine_variant,
        cpu,
        logical_cores,
        physical_cores: physical_cores.or(Some(logical_cores)),
        installed_ram_bytes,
        available_ram_bytes,
        process_memory_bytes,
        simd_capabilities,
        gpu,
        accelerator_devices,
        npu: None,
    }
}

fn process_memory_bytes() -> Option<u64> {
    let mut system = sysinfo::System::new();
    let pid = sysinfo::get_current_pid().ok()?;
    system.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
    system
        .process(pid)
        .map(sysinfo::Process::memory)
        .filter(|memory| *memory > 0)
}

fn machine_variant(simd: &[String]) -> String {
    let platform = format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH);
    let hardware_model = if std::env::consts::OS == "macos" {
        command_output("sysctl", &["-n", "hw.model"])
    } else if std::env::consts::OS == "linux" {
        fs::read_to_string("/sys/devices/virtual/dmi/id/product_name")
            .ok()
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
    } else {
        None
    };
    let accelerator = if std::env::consts::OS == "macos"
        && (std::env::consts::ARCH == "aarch64" || std::env::consts::ARCH == "arm64")
    {
        "metal"
    } else if simd.iter().any(|capability| capability == "avx2") {
        "cpu-avx2"
    } else if simd.iter().any(|capability| capability == "avx") {
        "cpu-avx"
    } else {
        "cpu"
    };
    hardware_model.map_or_else(
        || format!("{platform}-{accelerator}"),
        |model| format!("{platform}-{accelerator}-{model}"),
    )
}

fn command_output(program: &str, arguments: &[&str]) -> Option<String> {
    std::process::Command::new(program)
        .args(arguments)
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

fn linux_cpu_details() -> Option<(String, Option<usize>)> {
    let contents = fs::read_to_string("/proc/cpuinfo").ok()?;
    let mut cpu = None;
    let mut pairs = BTreeSet::new();
    let mut physical_id = None;
    let mut core_id = None;
    for line in contents.lines() {
        if let Some(value) = line.strip_prefix("model name\t: ") {
            cpu.get_or_insert_with(|| value.to_owned());
        }
        if let Some(value) = line.strip_prefix("physical id\t: ") {
            physical_id = value.parse::<usize>().ok();
        }
        if let Some(value) = line.strip_prefix("core id\t\t: ") {
            core_id = value.parse::<usize>().ok();
        }
        if line.is_empty() {
            if let (Some(physical), Some(core)) = (physical_id.take(), core_id.take()) {
                pairs.insert((physical, core));
            }
        }
    }
    if let (Some(physical), Some(core)) = (physical_id, core_id) {
        pairs.insert((physical, core));
    }
    Some((
        cpu.unwrap_or_else(|| "unknown CPU".to_owned()),
        (!pairs.is_empty()).then_some(pairs.len()),
    ))
}

fn linux_memory_details() -> (Option<u64>, Option<u64>) {
    let Ok(contents) = fs::read_to_string("/proc/meminfo") else {
        return (None, None);
    };
    let mut total = None;
    let mut available = None;
    for line in contents.lines() {
        let mut parts = line.split_whitespace();
        let Some(name) = parts.next() else { continue };
        let Some(value) = parts.next().and_then(|value| value.parse::<u64>().ok()) else {
            continue;
        };
        let bytes = value.saturating_mul(1024);
        match name {
            "MemTotal:" => total = Some(bytes),
            "MemAvailable:" => available = Some(bytes),
            _ => {}
        }
    }
    (total, available)
}

fn mac_memory_details() -> (Option<u64>, Option<u64>) {
    let installed =
        command_output("sysctl", &["-n", "hw.memsize"]).and_then(|value| value.parse::<u64>().ok());
    let page_size = command_output("sysctl", &["-n", "hw.pagesize"])
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(4096);
    let available = command_output("vm_stat", &[]).and_then(|output| {
        let pages = output
            .lines()
            .filter_map(|line| {
                let (name, value) = line.split_once(':')?;
                let value = value.trim().trim_end_matches('.').parse::<u64>().ok()?;
                matches!(
                    name.trim(),
                    "Pages free" | "Pages inactive" | "Pages speculative"
                )
                .then_some(value)
            })
            .sum::<u64>();
        (pages > 0).then_some(pages.saturating_mul(page_size))
    });
    (installed, available)
}

#[cfg(windows)]
fn windows_memory_details() -> (Option<u64>, Option<u64>) {
    let mut system = sysinfo::System::new();
    system.refresh_memory();
    let total = (system.total_memory() > 0).then_some(system.total_memory());
    let available = (system.available_memory() > 0).then_some(system.available_memory());
    (total, available)
}

#[cfg(not(windows))]
fn windows_memory_details() -> (Option<u64>, Option<u64>) {
    (None, None)
}

fn simd_capabilities() -> Vec<String> {
    let mut capabilities = Vec::new();
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    {
        if std::is_x86_feature_detected!("sse2") {
            capabilities.push("sse2".to_owned());
        }
        if std::is_x86_feature_detected!("avx") {
            capabilities.push("avx".to_owned());
        }
        if std::is_x86_feature_detected!("avx2") {
            capabilities.push("avx2".to_owned());
        }
    }
    capabilities
}

#[cfg(test)]
mod tests {
    use super::HardwareService;
    use oid_shared::EventBus;

    #[cfg(target_os = "linux")]
    #[test]
    fn filesystem_capacity_distinguishes_zero_available_from_unknown() {
        let capacity = super::filesystem_capacity(4096, 2, 0);
        assert_eq!(capacity.total_bytes, Some(8192));
        assert_eq!(capacity.available_bytes, Some(0));
        assert_eq!(super::filesystem_capacity(4096, 2, 3).available_bytes, None);
        assert_eq!(super::filesystem_capacity(u64::MAX, 2, 2).total_bytes, None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn model_storage_probe_reports_the_filesystem_of_a_directory() {
        let directory = std::env::temp_dir();
        let storage = super::model_storage_capacity(&directory).expect("temporary filesystem");
        assert!(storage.capacity.total_bytes.is_some());
        assert!(storage.capacity.available_bytes.is_some());
        assert!(super::model_storage_capacity(std::path::Path::new("/proc/self/status")).is_none());
    }

    #[test]
    fn suitability_requires_memory_and_backend_evidence() {
        let hardware = super::HardwareSnapshot {
            available_ram_bytes: Some(1_073_741_824),
            ..Default::default()
        };
        let assess = |weights, kv, backend| {
            super::assess_model_suitability(&hardware, weights, kv, 512, backend).status
        };
        assert_eq!(assess(Some(1024), Some(12288), Some(true)), "supported");
        assert_eq!(assess(Some(1024), None, Some(true)), "unknown");
        assert_eq!(assess(Some(1024), Some(12288), None), "unknown");
        assert_eq!(
            assess(Some(1_073_741_824), Some(12288), Some(true)),
            "resource_constrained"
        );
        assert_eq!(assess(Some(1024), Some(12288), Some(false)), "unsupported");
        assert_eq!(assess(Some(u64::MAX), Some(12288), Some(true)), "unknown");
    }

    #[test]
    fn detects_portable_snapshot_without_accelerator_requirements() {
        let service = HardwareService::detect(&EventBus::new());
        let snapshot = service.snapshot();
        assert_ne!(snapshot.operating_system, "");
        assert_ne!(snapshot.architecture, "");
        assert_ne!(snapshot.machine_variant, "");
        assert!(snapshot.logical_cores > 0);
    }
}
