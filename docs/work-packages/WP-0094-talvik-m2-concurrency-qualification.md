# WP-0094: Talvik M2 Concurrent Inference Qualification

## Purpose

Evaluate, rather than assume, whether concurrent generation is safe and useful
for Talvik's llama.cpp context ownership and memory model.

## Scope

Measure one-active-generation and candidate parallel configurations for
throughput, time to first token, total latency, RAM, CPU, cancellation latency,
and model-load time. Implement concurrency only after resource reservations
and native context ownership are proven.

## Dependencies

WP-0058, WP-0091, WP-0093; ADR-0007, ADR-0011, ADR-0025.

## Acceptance criteria

- Representative native GGUF measurements exist for the supported platforms.
- No active native context can be invalidated by eviction or cancellation.
- A documented decision either keeps one active generation or implements a
  bounded, tested concurrency policy.

## Status

Deferred pending measurements; one active generation remains the M2 baseline.

The serialized path now promotes pending requests in FIFO order under the
existing admission gate. Promotion retains the same stream and cancellation
token. Direct starts and queued starts share the same active reservation
path. Synthetic tests cover an idle handoff, simultaneous arrivals, queue
capacity, expiry, and cancellation of a waiter while another request owns the
active slot. Parallel worker context ownership, bounded token buffering,
and comparative native measurements remain open.

The supervised Unix backend owns a process and context per admitted model.
The runtime reserves an estimated 64 MiB per resident worker separately from
model weights, KV and observed usage. The candidate reserve participates in
headroom and operator budget checks. The runtime releases the previous
worker's idle context before another model starts, preserving the one-idle-
context policy. Worker traffic has bounded directional backpressure. The
runtime still admits one active generation. Independent concurrent context
reservation, scheduler slots and native concurrency measurements remain open.
