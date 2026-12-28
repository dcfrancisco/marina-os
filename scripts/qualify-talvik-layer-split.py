#!/usr/bin/env python3
"""Size a pinned layer split or experimental native MoE cache on a Unix GPU target."""

import argparse
import json
import os
import re
import runpy
import subprocess
import tempfile
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parent
ABI = runpy.run_path(str(SCRIPTS / "check-talvik-native-layout.py"))
EVIDENCE = runpy.run_path(str(SCRIPTS / "talvik-native-evidence.py"))
CPP = SCRIPTS.parent / "runtime/adapters/llama-cpp/sys/native/qualification-sizing.cpp"
LIMIT = (1 << 64) - 1
DEDICATED_PROBE_BACKENDS = {"cuda", "vulkan"}


def number(value, field, minimum=0, maximum=LIMIT):
    if type(value) is not int or not minimum <= value <= maximum:
        raise ValueError(f"invalid {field}")
    return value


def parse_plan(data):
    plan = data.get("layer_split_preview", data)
    if plan.get("status") != "estimated" or plan.get("execution_enabled") is not False:
        raise ValueError("expected a disabled, estimated layer-split preview")
    backend = plan.get("backend")
    if backend not in DEDICATED_PROBE_BACKENDS:
        raise ValueError("unsupported backend in layer-split preview")
    context = number(plan.get("context_tokens"), "context_tokens", 1, 65536)
    batch = number(plan.get("physical_batch_tokens"), "physical_batch_tokens", 1, min(context, 512))
    reserve = number(plan.get("device_safety_reserve_bytes"), "device_safety_reserve_bytes")
    params = plan["native_parameters"]
    if params.get("split_mode") != "layer":
        raise ValueError("expected pinned layer split mode")
    layers = number(params.get("n_gpu_layers"), "n_gpu_layers", 2, 4097)
    devices = plan["devices"]
    weights = params["tensor_split"]
    if not 2 <= len(devices) <= 16 or len(weights) != 16:
        raise ValueError("unexpected device count or native split width")

    seen = set()
    next_slot = 0
    ordered = []
    for index, device in enumerate(devices):
        name = device["device"]
        if not isinstance(name, str) or not name or name in seen or any(c in name for c in "\0\t\r\n"):
            raise ValueError("missing, invalid or duplicate device name")
        seen.add(name)
        start = number(device["first_slot"], "first_slot", 0, layers - 1)
        end = number(device["end_slot_exclusive"], "end_slot_exclusive", start + 1, layers)
        weight = number(weights[index], "tensor_split weight", 1, layers)
        if start != next_slot or end - start != weight or device.get("includes_output_slot") is not (end == layers):
            raise ValueError("device slot ranges conflict with the native split")
        next_slot = end
        ordered.append({
            "name": name, "slots": weight,
            "weight_bound_bytes": number(device["model_weight_bound_bytes"], "model weight bound"),
            "kv_bound_bytes": number(device["kv_bound_bytes"], "KV bound"),
            "required_free_bytes": number(device["required_free_bytes"], "required free bytes", reserve),
        })
    if next_slot != layers or any(number(weight, "unused split weight") != 0 for weight in weights[len(devices):]):
        raise ValueError("the split must cover every layer and output slot exactly once")
    return backend, context, batch, layers, reserve, ordered


def parse_moe_plan(plan):
    backend = plan.get("backend")
    name = plan.get("device")
    if backend not in DEDICATED_PROBE_BACKENDS or not isinstance(name, str) or not re.fullmatch(r"[\w.-]+", name):
        raise ValueError("expected a supported backend and a named dedicated GPU")
    context = number(plan.get("context_tokens"), "context_tokens", 1, 65536)
    batch = number(plan.get("physical_batch_tokens"), "physical_batch_tokens", 1, min(context, 512))
    reserve = number(plan.get("device_safety_reserve_bytes"), "device_safety_reserve_bytes")
    gpu = number(plan.get("gpu_budget_bytes"), "gpu_budget_bytes", reserve + 1)
    host = number(plan.get("host_budget_bytes"), "host_budget_bytes", 1)
    cache = number(plan.get("cache_bytes"), "cache_bytes", 1, gpu - reserve)
    return backend, context, batch, {"name": name, "slots": 1}, {"reserve": reserve, "gpu": gpu, "host": host, "cache": cache}


def parse_probe(output):
    def counters(fields):
        if len(fields) != 3:
            raise ValueError("invalid allocation counters")
        return {key: number(int(value), key) for key, value in zip(
            ("model_bytes", "context_bytes", "compute_bytes"), fields
        )}

    result = {"devices": []}
    for line in output.splitlines():
        kind, *fields = line.split("\t")
        if kind == "device" and len(fields) == 7:
            name, identity, free, total, *memory = fields
            result["devices"].append({
                "name": name, "identity": identity, "available_bytes": number(int(free), "free bytes"),
                "total_bytes": number(int(total), "total bytes", 1), **counters(memory),
            })
        elif kind in {"host", "unattributed"} and kind not in result:
            result[kind] = counters(fields)
        elif kind == "context" and kind not in result and len(fields) == 3:
            result[kind] = [number(int(value), kind, 1) for value in fields]
        else:
            raise ValueError("unexpected or repeated native sizing record")
    if not {"host", "unattributed", "context"} <= result.keys():
        raise ValueError("incomplete native sizing result")
    return result


def compare(measured, context, batch, reserve, planned):
    if [row["name"] for row in measured["devices"]] != [row["name"] for row in planned]:
        raise ValueError("native result did not preserve ordered device identities")
    identities = {row["identity"] for row in measured["devices"]}
    if "" in identities or len(identities) != len(planned):
        raise ValueError("native result does not identify distinct physical GPUs")
    if measured["context"] != [((context + 255) // 256) * 256, batch, batch]:
        raise ValueError("native context or batch sizing differs from the qualified plan")

    findings = []
    if any(measured["unattributed"].values()):
        findings.append("native sizing returned memory with no attributed device or host pool")
    for row, plan in zip(measured["devices"], planned):
        name = row["name"]
        if row["model_bytes"] > plan["weight_bound_bytes"]:
            findings.append(f"{name}: native model buffer exceeds its weight bound")
        if row["context_bytes"] > plan["kv_bound_bytes"]:
            findings.append(f"{name}: native context buffer exceeds its KV bound")
        demand = row["model_bytes"] + row["context_bytes"] + row["compute_bytes"] + reserve
        if demand > plan["required_free_bytes"]:
            findings.append(f"{name}: native total with safety reserve exceeds planned headroom")
        if min(row["available_bytes"], row["total_bytes"]) < plan["required_free_bytes"]:
            findings.append(f"{name}: current headroom is below the planned reservation")
    return findings


def compare_cache(baseline, cached, context, batch, device, budgets):
    expected_context = [((context + 255) // 256) * 256, batch, batch]
    findings = []
    for label, sizing in (("baseline", baseline), ("cache", cached)):
        if sizing["context"] != expected_context or [row["name"] for row in sizing["devices"]] != [device["name"]]:
            raise ValueError(f"{label}: unexpected native device, context or batch")
        row = sizing["devices"][0]
        for key in ("model_bytes", "context_bytes", "compute_bytes"):
            number(row[key], key)
            number(sizing["host"][key], key)
            number(sizing["unattributed"][key], key)
        for key in ("available_bytes", "total_bytes"):
            number(row[key], key)
        if any(set(sizing[pool]) != {"model_bytes", "context_bytes", "compute_bytes"} for pool in ("host", "unattributed")):
            raise ValueError(f"{label}: unexpected host or unattributed buffer counters")
        if any(sizing["unattributed"].values()):
            findings.append(f"{label}: unassigned native buffers")
        if sum(sizing["host"].values()) > budgets["host"]:
            findings.append(f"{label}: host sizing exceeds operator budget")
        required = row["model_bytes"] + row["context_bytes"] + row["compute_bytes"] + budgets["reserve"]
        if required > min(budgets["gpu"], row["available_bytes"], row["total_bytes"]):
            findings.append(f"{label}: GPU sizing exceeds device headroom or operator budget")
    before, after = baseline["devices"][0], cached["devices"][0]
    if not before["identity"] or before["identity"] != after["identity"]:
        raise ValueError("physical device identity changed between sizing runs")
    if before["model_bytes"] != after["model_bytes"] or baseline["host"]["model_bytes"] != cached["host"]["model_bytes"]:
        raise ValueError("model weight placement changed between cache sizing runs")
    delta = after["context_bytes"] - before["context_bytes"]
    if not 0 < delta <= budgets["cache"]:
        findings.append("native sizing did not establish a positive device cache within the requested budget")
    return delta, findings


def verify_moe_sizing(report, receipt, model_sha256, plan, identity):
    backend, context, batch, device, budgets = plan
    expected = {
        "mode": "native_no_alloc_moe_cache_sizing",
        "native_build_evidence": receipt,
        "source_revision": receipt["source_revision"],
        "model_sha256": model_sha256,
        "backend": backend,
        "host_expert_override": True,
        "context_tokens": context,
        "physical_batch_tokens": batch,
        "device_safety_reserve_bytes": budgets["reserve"],
        "planned_devices": [device],
        "budgets": budgets,
        "findings": [],
    }
    if report.get("execution_enabled") is not False:
        raise ValueError("expected a sizing-only report")
    for field, value in expected.items():
        if report.get(field) != value:
            raise ValueError(f"MoE sizing evidence differs in {field}")
    delta, findings = compare_cache(report["baseline"], report["sizing"], context, batch, device, budgets)
    if findings or delta != number(report.get("device_context_delta_bytes"), "cache context delta", 1):
        raise ValueError("MoE sizing evidence does not establish bounded cache sizing")
    if not identity or report["sizing"]["devices"][0]["identity"] != identity:
        raise ValueError("MoE sizing evidence belongs to a different physical device")


def qualify(args):
    if args.verify_moe_sizing is not None and (args.moe_plan is None or not args.device_identity):
        raise ValueError("--verify-moe-sizing requires --moe-plan and --device-identity")
    source = args.source.resolve(strict=True)
    libraries = args.libraries.resolve(strict=True)
    receipt = json.loads(args.expect.read_text(encoding="utf-8"))
    candidate = EVIDENCE["collect"](source, libraries)
    if candidate["source_revision"] != ABI["PIN"] or candidate != receipt:
        raise ValueError("staged libraries or source differ from the trusted b12060 build receipt")
    model = args.model.resolve(strict=True)
    if not model.is_file() or not re.fullmatch(r"[a-f0-9]{64}", args.model_sha256):
        raise ValueError("expected a regular model file and its trusted lowercase SHA-256")
    def artifact_state():
        stat = model.stat()
        return stat.st_dev, stat.st_ino, stat.st_size, stat.st_mtime_ns, stat.st_ctime_ns

    inspected = artifact_state()
    if EVIDENCE["sha256"](model) != args.model_sha256 or artifact_state() != inspected:
        raise ValueError("model bytes differ from the supplied digest")
    moe = args.moe_plan is not None
    if moe:
        moe_plan = parse_moe_plan(json.loads(args.moe_plan.read_text(encoding="utf-8")))
        backend, context, batch, device, budgets = moe_plan
        if args.verify_moe_sizing is not None:
            report = json.loads(args.verify_moe_sizing.read_text(encoding="utf-8"))
            verify_moe_sizing(report, candidate, args.model_sha256, moe_plan, args.device_identity)
            print(json.dumps({
                "mode": "moe_sizing_evidence_verified", "execution_enabled": False,
                "physical_device_identity": args.device_identity,
                "model_sha256": args.model_sha256,
                "source_revision": candidate["source_revision"],
            }, indent=2))
            return False
        layers, reserve, devices = 1, budgets["reserve"], [device]
    else:
        backend, context, batch, layers, reserve, devices = parse_plan(json.loads(args.plan.read_text(encoding="utf-8")))
    with tempfile.TemporaryDirectory(prefix="talvik-qualification-sizing-") as temporary:
        probe = Path(temporary) / "qualification-sizing"
        subprocess.run(
            [args.cxx, "-std=c++17", "-Wall", "-Wextra", "-Werror",
             *(f"-I{source / subdir}" for subdir in ("include", "ggml/include", "src")),
             CPP, "-L", libraries, "-lllama", "-lggml", "-lggml-base", "-o", probe],
            check=True, timeout=60,
        )
        env = {k: v for k, v in os.environ.items() if not k.startswith(("LD_", "DYLD_", "GGML_"))}
        env.update(LD_LIBRARY_PATH=str(libraries), DYLD_LIBRARY_PATH=str(libraries))
        def measure(cache):
            if artifact_state() != inspected:
                raise ValueError("model changed before native sizing")
            output = subprocess.check_output(
                [probe, libraries, model, backend, str(context), str(batch), str(layers), cache,
                 *(arg for item in devices for arg in (item["name"], str(item["slots"])))],
                text=True, timeout=120, cwd=temporary, env=env,
            )
            if artifact_state() != inspected:
                raise ValueError("model changed during native sizing")
            return parse_probe(output)

        if moe:
            baseline = measure("0")
            measured = measure(str(budgets["cache"]))
            delta, findings = compare_cache(baseline, measured, context, batch, device, budgets)
        else:
            measured = measure("none")
            findings = compare(measured, context, batch, reserve, devices)
    report = {
        "source_revision": candidate["source_revision"], "model_sha256": args.model_sha256,
        "backend": backend, "mode": "native_no_alloc_sizing", "execution_enabled": False,
        "sizing_threads": 1,
        "device_safety_reserve_bytes": reserve, "planned_devices": devices,
        "sizing": measured, "findings": findings,
    }
    if moe:
        report.update(
            mode="native_no_alloc_moe_cache_sizing", host_expert_override=True,
            native_build_evidence=candidate, context_tokens=context, physical_batch_tokens=batch,
            budgets=budgets, baseline=baseline, device_context_delta_bytes=delta,
        )
    print(json.dumps(report, indent=2))
    return bool(findings)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ("source", "libraries", "expect", "model"):
        parser.add_argument("--" + option, type=Path, required=True)
    plan = parser.add_mutually_exclusive_group(required=True)
    plan.add_argument("--plan", type=Path, help="saved dense Qwen3 layer split preview")
    plan.add_argument("--moe-plan", type=Path, help="operator budgets for the pinned MoE cache probe")
    parser.add_argument("--verify-moe-sizing", type=Path, help="verify prior sizing evidence without invoking the native probe")
    parser.add_argument("--device-identity", help="independently observed current physical device identity")
    parser.add_argument("--model-sha256", required=True)
    parser.add_argument("--cxx", default="c++")
    try:
        raise SystemExit(qualify(parser.parse_args()))
    except (KeyError, OSError, TypeError, ValueError, subprocess.SubprocessError) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
