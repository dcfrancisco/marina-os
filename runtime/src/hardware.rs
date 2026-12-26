//! Platform-neutral hardware discovery service.

use oid_model_runner::DeviceCapability;
use oid_shared::{EventBus, RuntimeEvent};
use std::collections::BTreeSet;
use std::fs;
use std::io::Read;
use std::path::Path;

#[cfg(target_os = "linux")]
mod linux_limits;
pub mod machine;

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

    /// Available RAM for admission after applying observed process-scope limits.
    #[must_use]
    pub fn admission_available_bytes(&self) -> Option<u64> {
        let host = self.available_ram_bytes?;
        match self.memory_scope {
            Some(scope) if scope.limit_bytes.is_some() => {
                scope.available_bytes.map(|bytes| host.min(bytes))
            }
            _ => Some(host),
        }
    }
}

/// Visible Linux cgroup-v2 memory constraint.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MemoryScope {
    /// Tightest finite ceiling in the visible hierarchy.
    pub limit_bytes: Option<u64>,
    /// Minimum headroom across observed finite ceilings.
    pub available_bytes: Option<u64>,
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
    /// CPU vendor identifier reported by the operating system, when available.
    pub cpu_vendor: Option<String>,
    /// CPU packages when the visible topology supplies package identifiers.
    pub cpu_packages: Option<usize>,
    /// Number of logical CPU cores.
    pub logical_cores: usize,
    /// Number of physical CPU cores when discoverable.
    pub physical_cores: Option<usize>,
    /// Online NUMA nodes when reported by the platform.
    pub numa_nodes: Option<u32>,
    /// Operating-system kernel release when observed.
    pub kernel_release: Option<String>,
    /// Installed system RAM in bytes when discoverable.
    pub installed_ram_bytes: Option<u64>,
    /// Available system RAM in bytes when discoverable.
    pub available_ram_bytes: Option<u64>,
    /// Process memory scope when the visible Linux hierarchy can be read.
    pub memory_scope: Option<MemoryScope>,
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
    let available_bytes = hardware.admission_available_bytes();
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
        .zip(available_bytes)
        .is_some_and(|(need, available)| need > available)
    {
        "resource_constrained"
    } else if required.is_some() && available_bytes.is_some() && backend_compatible == Some(true) {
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
    #[cfg(target_os = "linux")]
    memory_scope: Option<linux_limits::ScopePath>,
}

impl HardwareService {
    /// Detect portable hardware facts and publish a completion event.
    #[must_use]
    pub fn detect(bus: &EventBus) -> Self {
        let mut service = Self {
            snapshot: HardwareSnapshot::default(),
            refresh_on_read: true,
            #[cfg(target_os = "linux")]
            memory_scope: linux_limits::ScopePath::detect(),
        };
        service.snapshot = service.snapshot();
        bus.publish(&RuntimeEvent::HardwareDetected);
        service
    }

    /// Return the normalized snapshot.
    #[must_use]
    pub fn snapshot(&self) -> HardwareSnapshot {
        if self.refresh_on_read {
            let snapshot = detect_snapshot();
            #[cfg(target_os = "linux")]
            let snapshot = HardwareSnapshot {
                memory_scope: self
                    .memory_scope
                    .as_ref()
                    .and_then(linux_limits::ScopePath::sample),
                ..snapshot
            };
            snapshot
        } else {
            self.snapshot.clone()
        }
    }

    #[cfg(test)]
    pub(crate) fn from_snapshot(snapshot: HardwareSnapshot) -> Self {
        Self {
            snapshot,
            refresh_on_read: false,
            #[cfg(target_os = "linux")]
            memory_scope: None,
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
    let topology = read_probe("/proc/cpuinfo", 512 * 1024)
        .as_deref()
        .map(parse_cpu_topology)
        .unwrap_or_default();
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
        cpu: topology.name.unwrap_or_else(|| "unknown CPU".to_owned()),
        cpu_vendor: topology.vendor,
        cpu_packages: topology.packages,
        logical_cores,
        physical_cores: topology.cores,
        numa_nodes: read_probe("/sys/devices/system/node/online", 4096)
            .and_then(|nodes| count_online_nodes(&nodes)),
        kernel_release: read_probe("/proc/sys/kernel/osrelease", 4096)
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty()),
        installed_ram_bytes,
        available_ram_bytes,
        memory_scope: None,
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

#[derive(Default)]
struct CpuTopology {
    name: Option<String>,
    vendor: Option<String>,
    packages: Option<usize>,
    cores: Option<usize>,
}

fn read_probe(path: impl AsRef<Path>, limit: u64) -> Option<String> {
    let mut contents = String::new();
    fs::File::open(path)
        .ok()?
        .take(limit + 1)
        .read_to_string(&mut contents)
        .ok()?;
    (contents.len() as u64 <= limit).then_some(contents)
}

fn parse_cpu_topology(contents: &str) -> CpuTopology {
    let mut topology = CpuTopology::default();
    let mut packages = BTreeSet::new();
    let mut cores = BTreeSet::new();
    let mut complete = true;
    let mut seen = false;
    for record in contents.split("\n\n") {
        let mut processor = false;
        let mut package = None;
        let mut core = None;
        for (key, value) in record.lines().filter_map(|line| line.split_once(':')) {
            let value = value.trim();
            match key.trim() {
                "processor" => processor = value.parse::<u32>().is_ok(),
                "model name" if !value.is_empty() => {
                    topology.name.get_or_insert_with(|| value.to_owned());
                }
                "vendor_id" | "CPU implementer" if !value.is_empty() => {
                    topology.vendor.get_or_insert_with(|| value.to_owned());
                }
                "physical id" => package = value.parse::<u32>().ok(),
                "core id" => core = value.parse::<u32>().ok(),
                _ => {}
            }
        }
        if processor {
            seen = true;
            match (package, core) {
                (Some(package), Some(core)) => {
                    packages.insert(package);
                    cores.insert((package, core));
                }
                _ => complete = false,
            }
        }
    }
    if seen && complete {
        topology.packages = Some(packages.len());
        topology.cores = Some(cores.len());
    }
    topology
}

fn count_online_nodes(raw: &str) -> Option<u32> {
    let mut previous_end = None;
    let mut count = 0_u32;
    for part in raw.trim().split(',') {
        let (start, end) = part.split_once('-').unwrap_or((part, part));
        let start = start.parse::<u32>().ok()?;
        let end = end.parse::<u32>().ok()?;
        if start > end || previous_end.is_some_and(|previous| previous >= start) {
            return None;
        }
        count = count.checked_add(end.checked_sub(start)?.checked_add(1)?)?;
        previous_end = Some(end);
    }
    Some(count)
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
        macro_rules! report_x86 {
            ($($feature:tt),+) => {
                $(if std::is_x86_feature_detected!($feature) {
                    capabilities.push($feature.to_owned());
                })+
            };
        }
        report_x86!(
            "sse2", "sse3", "ssse3", "sse4.1", "sse4.2", "avx", "avx2", "fma", "f16c", "bmi2"
        );
    }
    #[cfg(target_arch = "aarch64")]
    if std::arch::is_aarch64_feature_detected!("neon") {
        capabilities.push("neon".to_owned());
    }
    capabilities
}

#[cfg(test)]
mod tests {
    use super::HardwareService;
    use oid_shared::EventBus;

    #[test]
    fn topology_reports_legacy_vendor_and_never_invents_physical_counts() {
        let partial = super::parse_cpu_topology(
            "processor: 0\nvendor_id : AuthenticAMD\nmodel name : Phenom II\n",
        );
        assert_eq!(partial.vendor.as_deref(), Some("AuthenticAMD"));
        assert_eq!(partial.name.as_deref(), Some("Phenom II"));
        assert_eq!(partial.cores, None);
        let smt = super::parse_cpu_topology("processor: 0\nphysical id: 0\ncore id: 2\n\nprocessor: 1\nphysical id: 0\ncore id: 2\n");
        assert_eq!((smt.packages, smt.cores), (Some(1), Some(1)));
        assert_eq!(super::count_online_nodes("0-2,5\n"), Some(4));
        assert_eq!(super::count_online_nodes("0-2,2"), None);
    }

    #[test]
    fn admission_uses_observed_process_headroom_and_fails_closed_on_missing_usage() {
        let mut hardware = super::HardwareSnapshot {
            available_ram_bytes: Some(1000),
            memory_scope: Some(super::MemoryScope {
                limit_bytes: Some(500),
                available_bytes: Some(0),
            }),
            ..Default::default()
        };
        assert_eq!(hardware.admission_available_bytes(), Some(0));
        assert_eq!(hardware.host_memory().available_bytes, Some(1000));
        hardware.memory_scope.as_mut().unwrap().available_bytes = None;
        assert_eq!(hardware.admission_available_bytes(), None);
        hardware.memory_scope = None;
        assert_eq!(hardware.admission_available_bytes(), Some(1000));
    }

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
