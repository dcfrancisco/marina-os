//! Static estimates for the b12060 contiguous layer split. Never applied at load.

use serde_json::{json, Value};

const NATIVE_DEVICE_LIMIT: usize = 16;

pub(crate) struct DeviceBudget<'a> {
    pub name: &'a str,
    pub available_bytes: u64,
    pub total_bytes: u64,
    pub resident_bound: u64,
}

pub(crate) struct SplitInput<'a> {
    pub layer_weights: &'a [u64],
    pub output_weight_bound: u64,
    pub kv_per_layer: u64,
    pub peak_percent: u64,
    pub reserve: u64,
    pub runtime_overhead: u64,
    pub aggregate_headroom: u64,
}

pub(crate) fn rejected(reason: &str) -> Value {
    json!({"status": "rejected", "execution_enabled": false, "reason": reason})
}

/// Try the canonical device order with independent headroom and one aggregate
/// operator ceiling. Output is an additional slot and has no KV allocation.
pub(crate) fn preview(
    input: &SplitInput<'_>,
    devices: &[DeviceBudget<'_>],
) -> Result<Value, &'static str> {
    if !(2..=NATIVE_DEVICE_LIMIT).contains(&devices.len()) {
        return Err(
            "need two to sixteen uniquely identified dedicated devices with known capacity",
        );
    }
    let slots = input.layer_weights.len() + 1;
    let mut next = 0;
    let mut aggregate = input.aggregate_headroom;
    let mut placements = Vec::new();
    let mut split = [0_u32; NATIVE_DEVICE_LIMIT];
    for device in devices {
        let first = next;
        let mut weight = 0_u64;
        let mut kv = 0_u64;
        let mut required = 0;
        let physical = device
            .available_bytes
            .min(device.total_bytes.saturating_sub(device.resident_bound));
        let headroom = physical.min(aggregate);
        while next < slots {
            let repeating = next < input.layer_weights.len();
            let add = input
                .layer_weights
                .get(next)
                .copied()
                .unwrap_or(input.output_weight_bound);
            let candidate_weight = weight
                .checked_add(add)
                .ok_or("layer weight accounting overflow")?;
            let candidate_kv = kv
                .checked_add(if repeating { input.kv_per_layer } else { 0 })
                .ok_or("KV accounting overflow")?;
            let demand = candidate_weight
                .checked_add(candidate_kv)
                .and_then(|bytes| bytes.checked_add(input.runtime_overhead))
                .and_then(|bytes| bytes.checked_mul(input.peak_percent))
                .map(|bytes| bytes.div_ceil(100))
                .and_then(|bytes| bytes.checked_add(input.reserve))
                .ok_or("device peak allocation estimate overflow")?;
            if demand > headroom {
                break;
            }
            weight = candidate_weight;
            kv = candidate_kv;
            required = demand;
            next += 1;
        }
        if first != next {
            aggregate -= required;
            split[placements.len()] = u32::try_from(next - first).map_err(|_| "too many layers")?;
            placements.push(json!({
                "device": device.name,
                "first_slot": first,
                "end_slot_exclusive": next,
                "includes_output_slot": next == slots,
                "model_weight_bound_bytes": weight,
                "kv_bound_bytes": kv,
                "resident_bound_bytes": device.resident_bound,
                "required_free_bytes": required,
                "observed_available_bytes": device.available_bytes,
            }));
        }
    }
    if next != slots {
        return Err("the ordered split exceeds independent headroom or the aggregate GPU budget");
    }
    if placements.len() < 2 {
        return Err("a single device fits this estimate");
    }
    Ok(json!({
        "status": "estimated",
        "execution_enabled": false,
        "device_safety_reserve_bytes": input.reserve,
        "native_parameters": {
            "split_mode": "layer",
            "n_gpu_layers": slots,
            "tensor_split": split,
        },
        "devices": placements,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(name: &str, headroom: u64, resident_bound: u64) -> DeviceBudget<'_> {
        DeviceBudget {
            name,
            available_bytes: headroom,
            total_bytes: headroom,
            resident_bound,
        }
    }

    #[test]
    fn split_preview_counts_output_and_per_device_kv() {
        let input = SplitInput {
            layer_weights: &[20, 10, 10],
            output_weight_bound: 15,
            kv_per_layer: 5,
            peak_percent: 100,
            reserve: 2,
            runtime_overhead: 3,
            aggregate_headroom: 80,
        };
        let plan = preview(&input, &[device("one", 50, 5), device("two", 35, 0)]).unwrap();
        let params = &plan["native_parameters"];
        assert_eq!(params["n_gpu_layers"], 4);
        assert_eq!(params["tensor_split"][0], 2);
        assert_eq!(params["tensor_split"][1], 2);
        assert_eq!(
            params["tensor_split"].as_array().unwrap().len(),
            NATIVE_DEVICE_LIMIT
        );
        assert_eq!(plan["devices"][0]["kv_bound_bytes"], 10);
        assert_eq!(plan["devices"][0]["required_free_bytes"], 45);
        assert_eq!(plan["devices"][1]["kv_bound_bytes"], 5);
        assert_eq!(plan["devices"][1]["required_free_bytes"], 35);
        assert_eq!(plan["devices"][1]["includes_output_slot"], true);
        assert_eq!(plan["execution_enabled"], false);
        assert!(preview(
            &SplitInput {
                aggregate_headroom: 79,
                ..input
            },
            &[device("one", 50, 5), device("two", 35, 0),]
        )
        .is_err());
    }

    #[test]
    fn split_preview_does_not_pool_unusable_capacity() {
        let input = SplitInput {
            layer_weights: &[6, 6, 6],
            output_weight_bound: 5,
            kv_per_layer: 1,
            peak_percent: 100,
            reserve: 0,
            runtime_overhead: 0,
            aggregate_headroom: 100,
        };
        assert!(preview(&input, &[device("small", 5, 0), device("two", 14, 0)]).is_err());
        let plan = preview(
            &input,
            &[
                device("small", 5, 0),
                device("two", 14, 0),
                device("three", 12, 0),
            ],
        )
        .unwrap();
        assert_eq!(plan["devices"][0]["device"], "two");
        assert_eq!(plan["devices"][1]["device"], "three");
        assert!(preview(&input, &[device("one", 30, 0), device("two", 30, 0)]).is_err());
    }
}
