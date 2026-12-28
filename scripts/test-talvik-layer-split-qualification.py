#!/usr/bin/env python3
"""Offline fixtures for qualification plans and native sizing reports."""

import copy
import runpy
import unittest
from pathlib import Path

PROBE = runpy.run_path(str(Path(__file__).with_name("qualify-talvik-layer-split.py")))

PLAN = {
    "status": "estimated", "execution_enabled": False, "backend": "cuda",
    "context_tokens": 4096, "physical_batch_tokens": 128, "device_safety_reserve_bytes": 16,
    "native_parameters": {"split_mode": "layer", "n_gpu_layers": 4, "tensor_split": [2, 2] + [0] * 14},
    "devices": [
        {"device": "CUDA0", "first_slot": 0, "end_slot_exclusive": 2, "includes_output_slot": False,
         "model_weight_bound_bytes": 50, "kv_bound_bytes": 20, "required_free_bytes": 100},
        {"device": "CUDA1", "first_slot": 2, "end_slot_exclusive": 4, "includes_output_slot": True,
         "model_weight_bound_bytes": 30, "kv_bound_bytes": 10, "required_free_bytes": 60},
    ],
}

MEASURED = """context\t4096\t128\t128
device\tCUDA0\t0000:01:00.0\t300\t400\t50\t20\t10
device\tCUDA1\t0000:02:00.0\t200\t400\t30\t10\t4
host\t99\t10\t15
unattributed\t0\t0\t0
"""


class ProbeEvidenceTest(unittest.TestCase):
    def test_matches_layer_and_output_slots_and_preserves_safety_reserve(self):
        backend, context, batch, layers, margin, devices = PROBE["parse_plan"]({"layer_split_preview": PLAN})
        self.assertEqual((backend, layers), ("cuda", 4))
        self.assertEqual([d["slots"] for d in devices], [2, 2])
        measured = PROBE["parse_probe"](MEASURED)
        self.assertEqual(PROBE["compare"](measured, context, batch, margin, devices), [])

    def test_rejects_bad_slots_or_unrelated_execution_mode(self):
        for change in (
            {"execution_enabled": True},
            {"backend": "metal"},
            {"native_parameters": {**PLAN["native_parameters"], "split_mode": "tensor"}},
            {"native_parameters": {**PLAN["native_parameters"], "tensor_split": [3, 1] + [0] * 14}},
            {"native_parameters": {**PLAN["native_parameters"], "tensor_split": [2, 2, 1] + [0] * 13}},
            {"physical_batch_tokens": True},
        ):
            with self.assertRaises(ValueError):
                PROBE["parse_plan"]({**PLAN, **change})
        duplicate = copy.deepcopy(PLAN)
        duplicate["devices"][1]["device"] = "CUDA0"
        with self.assertRaises(ValueError):
            PROBE["parse_plan"](duplicate)

    def test_reports_excessive_allocation_and_device_identity_failures(self):
        _, context, batch, _, margin, devices = PROBE["parse_plan"](PLAN)
        measured = PROBE["parse_probe"](MEASURED)
        measured["devices"][1]["compute_bytes"] += 1
        measured["unattributed"]["context_bytes"] = 1
        findings = PROBE["compare"](measured, context, batch, margin, devices)
        self.assertEqual(len(findings), 2)
        self.assertIn("safety reserve", findings[1])
        measured["devices"].reverse()
        with self.assertRaisesRegex(ValueError, "ordered"):
            PROBE["compare"](measured, context, batch, margin, devices)
        measured["devices"].reverse()
        measured["devices"][1]["identity"] = measured["devices"][0]["identity"]
        with self.assertRaisesRegex(ValueError, "distinct physical"):
            PROBE["compare"](measured, context, batch, margin, devices)
        with self.assertRaisesRegex(ValueError, "incomplete"):
            PROBE["parse_probe"](MEASURED.split("unattributed")[0])

    def test_moe_sizes_cache_against_host_and_device_budgets(self):
        spec = {
            "backend": "cuda", "device": "CUDA0", "context_tokens": 4096, "physical_batch_tokens": 128,
            "cache_bytes": 12, "host_budget_bytes": 150, "gpu_budget_bytes": 108, "device_safety_reserve_bytes": 16,
        }
        _, context, batch, device, budgets = PROBE["parse_moe_plan"](spec)
        baseline = PROBE["parse_probe"](MEASURED)
        baseline["devices"].pop()
        cache = copy.deepcopy(baseline)
        cache["devices"][0]["context_bytes"] += 12
        cache["host"]["context_bytes"] += 1
        delta, findings = PROBE["compare_cache"](baseline, cache, context, batch, device, budgets)
        self.assertEqual((delta, findings), (12, []))

        cache["devices"][0]["context_bytes"] += 1
        cache["host"]["compute_bytes"] += 100
        _, findings = PROBE["compare_cache"](baseline, cache, context, batch, device, budgets)
        self.assertTrue(any("host sizing" in item for item in findings))
        self.assertTrue(any("GPU sizing" in item for item in findings))
        self.assertTrue(any("cache within" in item for item in findings))
        _, findings = PROBE["compare_cache"](baseline, baseline, context, batch, device, budgets)
        self.assertTrue(any("positive device cache" in item for item in findings))
        with self.assertRaises(ValueError):
            PROBE["parse_moe_plan"]({**spec, "cache_bytes": 100})
        with self.assertRaises(ValueError):
            PROBE["parse_moe_plan"]({**spec, "backend": "metal"})

    def test_binds_cache_sizing_to_library_model_device_and_exact_configuration(self):
        plan = PROBE["parse_moe_plan"]({
            "backend": "cuda", "device": "CUDA0", "context_tokens": 4096, "physical_batch_tokens": 128,
            "cache_bytes": 12, "host_budget_bytes": 150, "gpu_budget_bytes": 108, "device_safety_reserve_bytes": 16,
        })
        baseline = PROBE["parse_probe"](MEASURED)
        baseline["devices"].pop()
        cached = copy.deepcopy(baseline)
        cached["devices"][0]["context_bytes"] += 12
        receipt = {"source_revision": "pinned", "library_sha256": {"libllama.so": "candidate"}}
        report = {
            "mode": "native_no_alloc_moe_cache_sizing", "execution_enabled": False,
            "native_build_evidence": receipt, "source_revision": "pinned",
            "model_sha256": "model", "backend": "cuda", "host_expert_override": True,
            "context_tokens": 4096, "physical_batch_tokens": 128,
            "device_safety_reserve_bytes": 16, "planned_devices": [plan[3]], "budgets": plan[4],
            "findings": [], "device_context_delta_bytes": 12, "baseline": baseline, "sizing": cached,
        }
        verify = PROBE["verify_moe_sizing"]
        identity = "0000:01:00.0"
        verify(report, receipt, "model", plan, identity)
        for field, value in (
            ("mode", "native_no_alloc_sizing"), ("execution_enabled", True),
            ("native_build_evidence", {**receipt, "library_sha256": {"libllama.so": "other"}}),
            ("model_sha256", "other"), ("physical_batch_tokens", 64),
            ("budgets", {**plan[4], "host": 149}), ("findings", ["failed sizing"]),
            ("device_context_delta_bytes", 11),
        ):
            with self.subTest(field=field), self.assertRaises(ValueError):
                verify({**report, field: value}, receipt, "model", plan, identity)
        with self.assertRaisesRegex(ValueError, "physical device"):
            verify(report, receipt, "model", plan, "0000:02:00.0")
        cached["host"]["compute_bytes"] = -1
        with self.assertRaises(ValueError):
            verify(report, receipt, "model", plan, identity)


if __name__ == "__main__":
    unittest.main()
