#!/bin/sh
# Zero-Python Plan Integrity Gate (12 Checks) for docs/rant-self-hosting/
# Uses only POSIX sh, jq, tsort, grep, awk (0 Python).
# Emits 0 bytes on stdout and stderr when all 12 checks pass.
set -eu

REPO_ROOT="${1:-.}"
PLAN_DIR="$REPO_ROOT/docs/rant-self-hosting"
GRAPH="$PLAN_DIR/canonical_tasks.json"

fail() {
  printf 'PLAN_GATE_FAIL: %s\n' "$1" >&2
  exit 1
}

command -v jq >/dev/null 2>&1 || fail "jq is required"
command -v tsort >/dev/null 2>&1 || fail "tsort is required"
test -f "$GRAPH" || fail "missing $GRAPH"

TMP_DIR=$(mktemp -d)
TMP_EDGES="$TMP_DIR/edges"
trap 'rm -rf "$TMP_DIR"' EXIT

# 1. Full TASK_GRAPH_SCHEMA.md §2 conformance (top-level keys, enums, regexes, additionalProperties, unique IDs)
jq -e '
  (keys | sort) == ["base_sha","schema_version","sizing_policy","tasks","total_tasks"] and
  .schema_version == "1.0.0" and
  (.base_sha | test("^[0-9a-f]{40}$")) and
  (.tasks | type == "array") and
  (.tasks | length) == .total_tasks and
  ((.tasks | map(.id) | unique | length) == .total_tasks) and
  (.tasks | all(
    (keys | sort) == ["acceptance_criteria","depends_on","exclusive_write_paths","id","inputs","outputs","phase","status","team","tier","title","verification_cmd","wp"] and
    (.id | test("^(F-(M|S|T|C|P)[0-9]{2}|W([1-467]|5[a-p])-(A|D|I|B|T|DOC|R)[0-9]{2}|(DE|AG|NC|RE|AR)-[0-9]{2})$")) and
    (.wp | test("^(F|WP-[1-467]|WP-5[a-p]|ADD-(DE|AG|NC|RE)|AR)$")) and
    (.phase | IN("foundation","core_ports","expansion","kernels","fixpoint","addendum","remediation")) and
    (.tier | IN("F0","T0","T1","T2","T3","T4","T5","T6")) and
    (.team | IN("foundation","systems-arch","sec-verif","compiler-a","compiler-b","compiler-c","compiler-d","compiler-e","compiler-f","qa","ledger-owner")) and
    (.status | IN("not_started","in_progress","blocked","completed")) and
    (.exclusive_write_paths | length >= 1) and
    (.outputs | length >= 1) and
    (.acceptance_criteria | length >= 1) and
    (.acceptance_criteria | all(
      (keys | sort) == ["denominator_expr","id","metric","numerator_expr","operator","threshold","zero_output_required"] and
      (.metric | IN("unit_line_cov","property_cov","fuzz_branch_cov","chaos_fault_cov","variant_cov","mutation_kill_rate","antt_proof_discharged","zero_warnings","zero_errors","zero_stdout_stderr","byte_identical","artifact_exists_sha256","exit_code")) and
      (.operator | IN("==",">=","<=")) and
      (.zero_output_required | type == "boolean")
    ))
  ))
' "$GRAPH" >/dev/null || fail "Check 1: canonical_tasks.json schema, enum, regex, or unique ID check failed"

# 2. 0 dangling depends_on IDs
DANGLING=$(jq -r '
  (.tasks | map(.id) | INDEX(.)) as $ids |
  .tasks[] | .id as $t | .depends_on[] | select($ids[.] == null) | "\($t) -> \(.)"
' "$GRAPH")
if [ -n "$DANGLING" ]; then
  printf '%s\n' "$DANGLING" >&2
  fail "Check 2: dangling depends_on task IDs found"
fi

# 3. 0 DAG cycles via tsort
jq -r '.tasks[] | .id as $t | .depends_on[] | "\(.),\($t)"' "$GRAPH" | tr ',' ' ' > "$TMP_EDGES"
if [ -s "$TMP_EDGES" ]; then
  tsort "$TMP_EDGES" >/dev/null 2>&1 || fail "Check 3: cycle detected in canonical_tasks.json dependency DAG"
fi

# 4. 0 exclusive_write_paths prefix collisions between distinct teams (including per-task receipt paths)
COLLISIONS=$(jq -r '
  [ .tasks[] | {team, paths: .exclusive_write_paths} ] |
  group_by(.team) |
  map({team: .[0].team, paths: (map(.paths[]) | unique)}) as $by_team |
  [
    range(0; ($by_team | length)) as $i |
    range($i + 1; ($by_team | length)) as $j |
    $by_team[$i] as $a | $by_team[$j] as $b |
    $a.paths[] as $pa | $b.paths[] as $pb |
    select(
      $pa == $pb or
      ($pb | startswith(($pa | rtrimstr("/")) + "/")) or
      ($pa | startswith(($pb | rtrimstr("/")) + "/"))
    ) |
    "\($a.team):\($pa) <-> \($b.team):\($pb)"
  ] | .[]
' "$GRAPH")
if [ -n "$COLLISIONS" ]; then
  printf '%s\n' "$COLLISIONS" >&2
  fail "Check 4: exclusive_write_paths collision across teams"
fi

# 5. 100% outputs subset of exclusive_write_paths AND every task owns exact self-receipt path
BAD_OUT=$(jq -r '
  .tasks[] |
  .id as $id |
  .exclusive_write_paths as $wp |
  (if ($wp | index("artifacts/receipts/\($id).json")) == null then "\($id): missing self-receipt path" else empty end),
  (.outputs[] | . as $o |
    if ($wp | any(. == $o or (endswith("/") and ($o | startswith(.))))) then empty
    else "\($id): output \($o) outside exclusive_write_paths"
    end
  )
' "$GRAPH")
if [ -n "$BAD_OUT" ]; then
  printf '%s\n' "$BAD_OUT" >&2
  fail "Check 5: output outside exclusive_write_paths or missing self-receipt path"
fi

# 6. 0 Python in verification_cmd AND all zero-output cargo commands wrapped by scripts/quiet_gate.sh
BAD_CMD=$(jq -r '
  .tasks[] |
  (if (.verification_cmd | test("\\bpython3?\\b"; "i")) then "\(.id): python in verification_cmd" else empty end),
  (if ((.verification_cmd | test("\\bcargo (test|build)\\b")) and (.acceptance_criteria | any(.zero_output_required == true)) and ((.verification_cmd | startswith("./scripts/quiet_gate.sh ")) | not))
   then "\(.id): unwrapped cargo command with zero_output_required=true"
   else empty end)
' "$GRAPH")
if [ -n "$BAD_CMD" ]; then
  printf '%s\n' "$BAD_CMD" >&2
  fail "Check 6: Python or unwrapped zero-output cargo verification_cmd"
fi

# 7. 0 generic boilerplate titles and 0 .rt-title/.rs-output extension mismatches
BAD_TITLES=$(jq -r '
  .tasks[] |
  (if (.title | test("(Analysis|Design|Implementation|Documentation|Review|Bootstrap) item [0-9]{2}$")) then "\(.id): boilerplate title: \(.title)" else empty end),
  (if ((.title | contains(".rt")) and (.outputs | any(endswith(".rs")))) then "\(.id): .rt title with .rs output" else empty end)
' "$GRAPH")
if [ -n "$BAD_TITLES" ]; then
  printf '%s\n' "$BAD_TITLES" >&2
  fail "Check 7: boilerplate task title or .rt/.rs output mismatch"
fi

# 8. 0 timeline/velocity leaks across all active plan docs & canonical_tasks.json
ACTIVE_DOCS=""
ACTIVE_ALL="$GRAPH"
for f in "$PLAN_DIR"/*.md; do
  case "$(basename "$f")" in
    WAVE_PLAN_RANT_REMEDIATED.md) continue ;;
    *) ACTIVE_DOCS="$ACTIVE_DOCS $f"; ACTIVE_ALL="$ACTIVE_ALL $f" ;;
  esac
done

# shellcheck disable=SC2086
if grep -rnEi '\b(week|weeks|month|months|sprint|sprints|daily standup|weekly summary|estimated_completion|Daily Status|Duration:|Team velocity|Velocity estimates|\[Period\])\b' $ACTIVE_ALL >/dev/null 2>&1; then
  # shellcheck disable=SC2086
  grep -rnEi '\b(week|weeks|month|months|sprint|sprints|daily standup|weekly summary|estimated_completion|Daily Status|Duration:|Team velocity|Velocity estimates|\[Period\])\b' $ACTIVE_ALL >&2
  fail "Check 8: timeline or velocity leak detected"
fi

# 9. 0 forbidden patterns / N/A cells / unfixed stubs / dangling example IDs in active docs
# shellcheck disable=SC2086
if grep -rnE '"F-0[123]"|"W[1-7]-01"|"W7-A01"|"W1-I01-[A-D]"|serde_json::to_string_pretty|cargo coverage|arena_epoch: u32|\b(arena\.rs|published\.rs|reservation\.rs)\b|/workspace/rattle/|\[To be assigned\]|/\* simulate|\| N/A \||crate::json_codec::encode_' $ACTIVE_DOCS >/dev/null 2>&1; then
  # shellcheck disable=SC2086
  grep -rnE '"F-0[123]"|"W[1-7]-01"|"W7-A01"|"W1-I01-[A-D]"|serde_json::to_string_pretty|cargo coverage|arena_epoch: u32|\b(arena\.rs|published\.rs|reservation\.rs)\b|/workspace/rattle/|\[To be assigned\]|/\* simulate|\| N/A \||crate::json_codec::encode_' $ACTIVE_DOCS >&2
  fail "Check 9: forbidden stub, N/A cell, or dangling reference detected"
fi

# 10. Every fenced ```json block across ALL active docs/rant-self-hosting/*.md must parse cleanly via jq
for md in $ACTIVE_DOCS; do
  bname=$(basename "$md")
  awk '
    /^```json/ { in_json=1; idx++; next }
    /^```/ && in_json { in_json=0; next }
    in_json { print > (dir "/" b "_" idx ".json") }
  ' dir="$TMP_DIR" b="$bname" "$md"
done
for jf in "$TMP_DIR"/*.json; do
  [ -e "$jf" ] || continue
  jq -e . "$jf" >/dev/null || fail "Check 10: invalid fenced JSON block ($jf)"
done

# 11. Verify all 26 pinned primary-source paths exist in repo
for req_path in \
  "scripts/quiet_gate.sh" \
  "tools/rattle-build/Cargo.toml" \
  "tools/rattle-build/src/json_codec.rs" \
  "tools/rattle-build/proofs/Lib.antt" \
  "tools/rattle-build/proofs/FormalInvariants.antt" \
  "tools/rattle-build/docs/RANT_KERNEL_PORT_SPEC.md" \
  "tools/rattle-build/docs/BARE_METAL_TOOLCHAIN_SPEC.md" \
  "tools/rattle-build/docs/RFC2_MASTER_EXECUTION_LEDGER.md" \
  "tools/rattle-build/docs/upstream_3237c1496_contract.md" \
  "rattle/bootstrap/steps.sh" \
  "rattle/bootstrap/image/main.rs" \
  "rattle/bootstrap/image/Cargo.toml" \
  "rattle/bootstrap/image/allocator.rs" \
  "rattle/bootstrap/image/memory.rs" \
  "rattle/bootstrap/recheck/recheck.sh" \
  "rattle/bootstrap/recheck/README.md" \
  "rattle/compiler/antt-facade/src/lib.rs" \
  "antt/Cargo.toml" \
  "antt/crates/antt-appendvec/src/lib.rs" \
  "antt/crates/antt-appendvec/src/index.rs" \
  "antt/crates/antt-appendvec/src/reserve.rs" \
  "antt/crates/antt-appendvec/src/sha_ni.rs" \
  "antt/kernels/judge/Cargo.toml" \
  "antt/kernels/proved/Cargo.toml" \
  "antt/kernels/proved/kernel/Cargo.toml" \
  "antt/kernels/proved/store/Cargo.toml" \
  "antt/kernels/proved/wide/Cargo.toml"; do
  test -e "$REPO_ROOT/$req_path" || fail "Check 11: missing primary-source path: $req_path"
done

# 12. WP-7 must include mandatory KERNEL=both recheck.sh AND rattle-build verify-fixpoint commands
jq -e '
  ([.tasks[] | select(.wp == "WP-7" and (.verification_cmd | contains("KERNEL=both")) and (.verification_cmd | contains("recheck.sh")))] | length) >= 1 and
  ([.tasks[] | select(.wp == "WP-7" and (.verification_cmd | contains("verify-fixpoint")))] | length) >= 1
' "$GRAPH" >/dev/null || fail "Check 12: WP-7 missing KERNEL=both recheck.sh or verify-fixpoint verification_cmd"

exit 0
