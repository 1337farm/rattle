# External DDC Oracle Threat Model (`F-S09`)

**Normative Reference:** `docs/rant-self-hosting/TECHNICAL_CONTRACTS.md` §2 & §3  
**Schema:** `artifacts/foundation/schemas/oracle_ipc.schema.json`

## Threat Vector Matrix (`TV-01..TV-08`)

| ID | Threat Vector | Concrete Attack | Normative Mitigation | Verification Gate |
|---|---|---|---|---|
| `TV-01` | Peer UID Spoofing | Unprivileged local process connects to named socket | Parent-spawned anonymous `socketpair` fd `3`; named `0600` socket checks `SO_PEERCRED.uid == geteuid()` | `WP-2` `EXIT_AUTH_FAILED` (`3`) |
| `TV-02` | Oracle Binary Substitution | Compromised or self-hosted binary impersonates trusted `judge` | Client pins upstream Rust `judge` SHA-256 pre-exec and verifies `oracle_binary_sha256` on every response | `WP-2` `EXIT_AUTH_FAILED` (`3`) |
| `TV-03` | Nonce Replay / Table Exhaustion | Replayed `ADMITTED` frame or nonce flood | 256-bit CSPRNG `nonce`, bounded TTL replay table, strict reject-on-full | `WP-2` `ERR_REPLAY_NONCE` (`4`) |
| `TV-04` | Payload / Receipt Tampering | Bit-flip in `obligation` or `verdict` | Mandatory `payload_sha256` and `proof_receipt_sha256` verification | `WP-2` `ERR_HASH_MISMATCH` / `ERR_RECEIPT_INVALID` (`4`) |
| `TV-05` | Framing DoS / OOM | Length `0`, `> 16 MiB`, or truncated frame | Strict `1 <= len <= 16_777_216` header check before allocation | `rattle-testkit::t11` + `WP-2` `EXIT_FRAMING` (`2`) |
| `TV-06` | Slowloris / Hang | Stalled oracle blocks compiler indefinitely | Hard `timeout_ms` in `[100, 300000]` + `0` retries on timeout | `rattle-testkit::t12` + `WP-2` `EXIT_TIMEOUT` (`5`) |
| `TV-07` | Stage-1 Sandbox Escape | Crafted `antt.shims` / `rattle.imports` bypasses Stage-1 isolation (`recheck/README.md:28`) | Mandatory Stage-1 shims/imports sanitizer (`W6-I39`) + negative tests (`W7-T15`) | `WP-6` + `WP-7` |
| `TV-08` | Single-Kernel Blindness | Bug shared by one kernel escapes fixpoint verification | Mandatory `KERNEL=both` on `recheck.sh` (`W7-B19`) + `judge`-vs-`proved` parity (`W6-I40`) | `WP-6` + `WP-7` |
