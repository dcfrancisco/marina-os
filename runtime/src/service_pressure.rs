use crate::api::{MemoryPressure, PressurePool, ResourcePressure};
use crate::{HardwareSnapshot, ResourcePolicy};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

const REFRESH_INTERVAL: Duration = Duration::from_millis(250);
const DEFAULT_HYSTERESIS_BYTES: u64 = 128 * 1_048_576;
const DEFAULT_COOLDOWN: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug)]
struct Reading {
    available: Option<u64>,
    last_known: Option<Instant>,
    pressured: bool,
}

impl Reading {
    fn update(
        previous: Option<Self>,
        now: Instant,
        available: Option<u64>,
        low: u64,
        gap: u64,
    ) -> Self {
        let pressured = available.map_or_else(
            || previous.is_some_and(|reading| reading.pressured),
            |bytes| {
                bytes < low
                    || (previous.is_some_and(|reading| reading.pressured)
                        && bytes < low.saturating_add(gap))
            },
        );
        Self {
            available,
            last_known: if available.is_some() {
                Some(now)
            } else {
                previous.and_then(|reading| reading.last_known)
            },
            pressured,
        }
    }

    fn report(self, now: Instant) -> PressurePool {
        PressurePool {
            available_bytes: self.available,
            status: match self.available {
                Some(_) if self.pressured => MemoryPressure::Pressured,
                Some(_) => MemoryPressure::Normal,
                None if self.last_known.is_some() => MemoryPressure::Stale,
                None => MemoryPressure::Unknown,
            },
            last_known_age_ms: self
                .last_known
                .map(|then| now.saturating_duration_since(then).as_millis()),
        }
    }
}

#[derive(Debug)]
pub(crate) struct PressureState {
    sampled_at: Option<Instant>,
    host: Option<Reading>,
    devices: BTreeMap<(usize, String, String), Reading>,
    last_reclaim: Option<Instant>,
    last_decision: Option<String>,
    reclaim_in_progress: bool,
    hysteresis_bytes: u64,
    pub(crate) cooldown: Duration,
    pub(crate) reclaim_idle_contexts: bool,
}

impl Default for PressureState {
    fn default() -> Self {
        Self {
            sampled_at: None,
            host: None,
            devices: BTreeMap::new(),
            last_reclaim: None,
            last_decision: None,
            reclaim_in_progress: false,
            hysteresis_bytes: DEFAULT_HYSTERESIS_BYTES,
            cooldown: DEFAULT_COOLDOWN,
            reclaim_idle_contexts: false,
        }
    }
}

impl PressureState {
    pub(crate) fn from_environment() -> Self {
        let setting = |name| {
            std::env::var(name)
                .ok()
                .and_then(|value| value.parse().ok())
        };
        Self {
            hysteresis_bytes: setting("TALVIK_PRESSURE_HYSTERESIS_BYTES")
                .unwrap_or(DEFAULT_HYSTERESIS_BYTES),
            cooldown: setting("TALVIK_PRESSURE_COOLDOWN_SECONDS")
                .map_or(DEFAULT_COOLDOWN, Duration::from_secs),
            reclaim_idle_contexts: std::env::var("TALVIK_RECLAIM_IDLE_CONTEXTS")
                .is_ok_and(|value| value == "1" || value.eq_ignore_ascii_case("true")),
            ..Self::default()
        }
    }

    pub(crate) fn observe(
        &mut self,
        now: Instant,
        hardware: &HardwareSnapshot,
        policy: &ResourcePolicy,
    ) {
        if self
            .sampled_at
            .is_some_and(|then| now.saturating_duration_since(then) < REFRESH_INTERVAL)
        {
            // A newly missing observation gets reported promptly. The cached
            // numeric value is never promoted to a current measurement.
            if let (None, Some(host)) = (hardware.admission_available_bytes(), self.host.as_mut()) {
                host.available = None;
            }
            for ((index, backend, name), reading) in &mut self.devices {
                if !hardware
                    .accelerator_devices
                    .get(*index)
                    .is_some_and(|device| {
                        device.backend.as_str() == backend
                            && &device.name == name
                            && device.available
                            && device.compiled
                            && device.shared_memory == Some(false)
                            && device.free_memory_bytes.is_some()
                    })
                {
                    reading.available = None;
                }
            }
            return;
        }
        self.sampled_at = Some(now);
        self.host = Some(Reading::update(
            self.host,
            now,
            hardware.admission_available_bytes(),
            policy
                .safety_margin_bytes
                .saturating_add(policy.runtime_overhead_bytes),
            self.hysteresis_bytes,
        ));
        let mut previous = std::mem::take(&mut self.devices);
        for device in hardware
            .accelerator_devices
            .iter()
            .enumerate()
            .filter(|(_, device)| {
                device.available && device.compiled && device.shared_memory == Some(false)
            })
            .take(64)
        {
            let (index, device) = device;
            let key = (
                index,
                device.backend.as_str().to_owned(),
                device.name.clone(),
            );
            let reading = Reading::update(
                previous.remove(&key),
                now,
                device.free_memory_bytes,
                policy.vram_reserve_bytes,
                self.hysteresis_bytes,
            );
            self.devices.insert(key, reading);
        }
    }

    pub(crate) fn may_reclaim(&self, now: Instant, same_recovery: bool) -> bool {
        !self.reclaim_in_progress
            && (same_recovery
                || self
                    .last_reclaim
                    .is_none_or(|then| now.saturating_duration_since(then) >= self.cooldown))
    }

    pub(crate) fn begin_reclaim(&mut self) {
        self.reclaim_in_progress = true;
    }

    pub(crate) fn finish_reclaim(&mut self, now: Instant, succeeded: bool, decision: String) {
        self.reclaim_in_progress = false;
        if succeeded {
            self.last_reclaim = Some(now);
        }
        self.decision(decision);
    }

    pub(crate) fn decision(&mut self, decision: String) {
        self.last_decision = Some(decision);
    }

    pub(crate) fn report(&self, now: Instant) -> ResourcePressure {
        ResourcePressure {
            host: self
                .host
                .map_or(PressurePool::default(), |sample| sample.report(now)),
            dedicated_devices: self
                .devices
                .iter()
                .map(|((index, backend, device), reading)| {
                    (*index, backend.clone(), device.clone(), reading.report(now))
                })
                .collect(),
            cooldown_remaining_ms: self.last_reclaim.map_or(0, |then| {
                self.cooldown
                    .saturating_sub(now.saturating_duration_since(then))
                    .as_millis()
            }),
            last_decision: self.last_decision.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pressure_hysteresis_and_missing_observations_do_not_invent_headroom() {
        let now = Instant::now();
        let sample = Reading::update(None, now, Some(9), 10, 4);
        assert_eq!(sample.report(now).status, MemoryPressure::Pressured);
        let sample = Reading::update(Some(sample), now, Some(12), 10, 4);
        assert_eq!(sample.report(now).status, MemoryPressure::Pressured);
        let missing = Reading::update(Some(sample), now, None, 10, 4);
        assert_eq!(missing.report(now).status, MemoryPressure::Stale);
        assert_eq!(missing.report(now).available_bytes, None);
        let clear = Reading::update(Some(missing), now, Some(14), 10, 4);
        assert_eq!(clear.report(now).status, MemoryPressure::Normal);
        assert_eq!(
            Reading::update(None, now, None, 10, 4).report(now).status,
            MemoryPressure::Unknown
        );
    }

    #[test]
    fn pressure_refresh_and_reclamation_are_bounded() {
        let now = Instant::now();
        let policy = ResourcePolicy {
            safety_margin_bytes: 10,
            ..ResourcePolicy::default()
        };
        let mut hardware = HardwareSnapshot {
            available_ram_bytes: Some(8),
            ..HardwareSnapshot::default()
        };
        let mut state = PressureState {
            hysteresis_bytes: 4,
            ..PressureState::default()
        };
        state.observe(now, &hardware, &policy);
        hardware.available_ram_bytes = Some(14);
        state.observe(now, &hardware, &policy);
        assert_eq!(state.report(now).host.status, MemoryPressure::Pressured);
        hardware.available_ram_bytes = None;
        state.observe(now, &hardware, &policy);
        assert_eq!(state.report(now).host.status, MemoryPressure::Stale);
        assert_eq!(state.report(now).host.available_bytes, None);
        hardware.available_ram_bytes = Some(14);
        state.observe(now + REFRESH_INTERVAL, &hardware, &policy);
        assert_eq!(
            state.report(now + REFRESH_INTERVAL).host.status,
            MemoryPressure::Normal
        );
        state.begin_reclaim();
        assert!(!state.may_reclaim(now, true));
        state.finish_reclaim(now, true, "fixture eviction".to_owned());
        assert!(!state.may_reclaim(now + Duration::from_secs(1), false));
        assert!(state.may_reclaim(now + Duration::from_secs(1), true));
        assert!(state.may_reclaim(now + DEFAULT_COOLDOWN, false));
    }

    #[test]
    fn pressure_keeps_identical_dedicated_devices_and_excludes_shared_memory() {
        use oid_model_runner::{DeviceCapability, ExecutionBackend};

        let device = DeviceCapability {
            backend: ExecutionBackend::Cuda,
            name: "fixture GPU".to_owned(),
            compiled: true,
            available: true,
            free_memory_bytes: Some(1),
            total_memory_bytes: Some(32),
            shared_memory: Some(false),
        };
        let mut hardware = HardwareSnapshot {
            accelerator_devices: vec![
                device.clone(),
                DeviceCapability {
                    free_memory_bytes: Some(16),
                    ..device.clone()
                },
                DeviceCapability {
                    shared_memory: Some(true),
                    ..device
                },
            ],
            ..HardwareSnapshot::default()
        };
        let policy = ResourcePolicy {
            vram_reserve_bytes: 8,
            ..ResourcePolicy::default()
        };
        let now = Instant::now();
        let mut state = PressureState::default();
        state.observe(now, &hardware, &policy);
        let report = state.report(now);
        assert_eq!(report.dedicated_devices.len(), 2);
        assert_eq!(
            report.dedicated_devices[0].3.status,
            MemoryPressure::Pressured
        );
        assert_eq!(report.dedicated_devices[1].3.status, MemoryPressure::Normal);
        hardware.accelerator_devices[0].free_memory_bytes = None;
        state.observe(now + REFRESH_INTERVAL, &hardware, &policy);
        let report = state.report(now + REFRESH_INTERVAL);
        assert_eq!(report.dedicated_devices[0].3.status, MemoryPressure::Stale);
        assert_eq!(report.dedicated_devices[0].3.available_bytes, None);
    }
}
