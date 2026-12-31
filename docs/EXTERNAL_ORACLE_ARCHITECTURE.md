# External DDC Oracle Architecture (`F-S08`)

**Normative Reference:** `docs/rant-self-hosting/TECHNICAL_CONTRACTS.md` §2  
**JSON Schema:** `artifacts/foundation/schemas/oracle_ipc.schema.json`  
**Owner (Implementation):** `WP-2` (`sec-verif`) in standalone crate `rant-oracle/` (strictly outside `tools/rattle-build/Cargo.toml` and `antt/Cargo.lock`).

## 1. Transport & Process Isolation (DDC)

- **Primary Channel:** Parent-spawned anonymous `socketpair(AF_UNIX, SOCK_STREAM | SOCK_CLOEXEC, 0)` passed to the pinned upstream Rust `judge` oracle child on fd `3`.
- **Optional Local ACL:** Named `0600` Unix socket enforces `SO_PEERCRED.uid == geteuid()` as a local UID ACL only (never used for binary attestation).
- **Binary Attestation:** Client hashes the pinned upstream `judge` binary before exec and verifies `response.oracle_binary_sha256 == expected_sha256` on every response.
- **Framing:** 4-byte big-endian `u32` length prefix in `[1, 16_777_216]` followed by UTF-8 JSON conforming to `oracle_ipc.schema.json`.

## 2. Replay Protection, Timeouts & Fail-Closed Exit Table

- **Nonce Replay Table:** 256-bit CSPRNG lowercase hex `nonce` tracked in a bounded-capacity TTL table; duplicate or full-table condition fails closed with `ERR_REPLAY_NONCE` (exit `4`).
- **Timeout Enforcement:** `timeout_ms` clamped to `[100, 300000]` (mandatory on both `VERIFY` and `PING`); expiry returns `ERR_TIMEOUT` (exit `5`, `0` retries).
- **Canonical Receipt Digest:** `proof_receipt_sha256 = SHA-256(request_id + "\n" + nonce + "\n" + (payload_sha256 | "PING") + "\n" + verdict + "\n" + oracle_binary_sha256)`.
- **Exit Codes (`0..6`):** Only `0` (`ADMITTED` with `error_code: null` and `reason: null`) admits an obligation; codes `1..6` reject fail-closed with `0` stdout bytes and structured failure diagnostics on stderr only.
