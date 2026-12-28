"""Synthetic subprocess for the Rust worker supervisor tests. No native dependencies."""

import json
import os
import resource
import signal
import struct
import sys
import time

resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
mode = sys.argv[1]


def read():
    head = sys.stdin.buffer.read(4)
    if not head:
        raise EOFError
    return json.loads(sys.stdin.buffer.read(struct.unpack(">I", head)[0]))


def raw(payload, length=None):
    sys.stdout.buffer.write(struct.pack(">I", len(payload) if length is None else length))
    sys.stdout.buffer.write(payload)
    sys.stdout.buffer.flush()


def send(sequence, body):
    raw(json.dumps({"sequence": sequence, "body": body}).encode())


hello = read()["body"]["Hello"]
if mode == "startup-timeout":
    time.sleep(10)
if mode == "startup-malformed":
    raw(b"{")
if mode == "startup-oversized":
    raw(b"", 64 * 1024 * 1024 + 1)
if mode == "startup-truncated":
    raw(b"{", 20)
if mode in ("startup-malformed", "startup-oversized", "startup-truncated"):
    sys.exit(12)
send(0, {"Ready": {
    "pid": os.getpid(),
    "model": hello["model"],
    "version": 2 if mode == "startup-wrong-version" else 1,
}})
weight = {
    "model_id": hello["model"], "memory_bytes": 1048576,
    "host_memory_bytes": None, "gpu_memory_bytes": None,
    "placement": None, "load_duration_ms": None,
}
while True:
    try:
        frame = read()
    except EOFError:
        break
    sequence, body = frame["sequence"], frame["body"]
    if body == "Shutdown":
        send(sequence, "Ack")
        break
    if body == "Reset":
        send(sequence, "Ack")
    if not isinstance(body, dict):
        continue
    if "Load" in body:
        send(sequence, {"Loaded": {
            "model": weight, "profile": None, "tools": {"supported": False, "reason": "fixture"},
        }})
    if "Generate" not in body:
        continue
    behavior = body["Generate"]["input"] if mode == "backend" else mode
    send(sequence, {"Token": "owned chunk"})
    if behavior == "exit":
        sys.exit(19)
    if behavior == "panic":
        raise RuntimeError("synthetic worker exception")
    if behavior == "abort":
        os.abort()
    if behavior == "foreign":
        send(sequence + 1, {"Token": "foreign chunk"})
    if behavior == "ignore":
        signal.signal(signal.SIGTERM, signal.SIG_IGN)
        time.sleep(10)
    if behavior == "cancel":
        cancellation = read()
        if cancellation != {"sequence": sequence, "body": "Cancel"}:
            sys.exit(37)
        send(sequence, {"Error": "Cancelled"})
        continue
    send(sequence, {"Completed": {
        "prompt_tokens": 1, "generated_tokens": 1, "tokens_per_second": 1.0,
        "latency_ms": 25, "inference_time_ms": 20, "context_tokens": 2,
        "metrics_known": True, "termination": "Stop", "cache_hit": False,
        "reused_prompt_tokens": 0,
    }})
