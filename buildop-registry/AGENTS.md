<!-- SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0 -->
<!-- Attribution & License: https://github.com/1337farm/licensing -->

# Agent Playbook (`buildop-registry/`)

1. Read `INDEX.json` first — **never** scan or read all `packs/**` or `diffs/**` ledgers.
2. Read only the single committed pre-built spec you need: `dist/<profile>.spec.json`.
3. If you need a non-`latest`/`main` snapshot, generate it locally to `/tmp/`:
   `rattle_wasm_opt --registry-build buildop-registry --profile <name> --out /tmp/<name>.spec.json`
4. When updating a pack: keep `facts.json`/`rules.json` pure declarative JSON, preserve `overrides.json`, update `fixtures/expect.json` with positive + negative cases, never delete removed facts (mark `status: "removed"`), then run `--registry-check` and `--registry-build`.
5. Use logical URIs (`antt://...`, `upstream://...`), never fragile `../../` links outside a pack.
