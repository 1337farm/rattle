#!/bin/sh
# Zero-Python Plan Integrity Gate for docs/rant-self-hosting/
# Uses only POSIX sh, jq, tsort, grep, awk, sort, comm (0 Python).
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

# 1. Valid JSON & exact total_tasks parity & 0 duplicate IDs
jq -e '
  .schema_version == "1.0.0" and
  (.tasks | type == "array") and
  (.tasks | length) == .total_tasks and
  ((.tasks | map(.id) | unique | length) == .total_tasks)
' "$GRAPH" >/dev/null || fail "canonical_tasks.json schema, total_tasks, or unique ID check failed"

# 2. 0 dangling depends_on IDs
DANGLING=$(jq -r '
  (.tasks | map(.id) | INDEX(.)) as $ids |
  .tasks[] | .id as $t | .depends_on[] | select($ids[.] == null) | "\($t) -> \(.)"
' "$GRAPH")
if [ -n "$DANGLING" ]; then
  printf '%s\n' "$DANGLING" >&2
  fail "dangling depends_on task IDs found"
fi

# 3. 0 DAG cycles via tsort
TMP_DIR=$(mktemp -d)
TMP_EDGES="$TMP_DIR/edges"
trap 'rm -rf "$TMP_DIR"' EXIT
jq -r '.tasks[] | .id as $t | .depends_on[] | "\(.),\($t)"' "$GRAPH" | tr ',' ' ' > "$TMP_EDGES"
if [ -s "$TMP_EDGES" ]; then
  tsort "$TMP_EDGES" >/dev/null 2>&1 || fail "cycle detected in canonical_tasks.json dependency DAG"
fi

# 4. 0 exclusive_write_paths prefix collisions between distinct teams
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
  fail "exclusive_write_paths collision across teams"
fi

# 5. 0 Python in verification_cmd
PY_CMDS=$(jq -r '.tasks[] | select(.verification_cmd | test("\\bpython3?\\b"; "i")) | .id' "$GRAPH")
if [ -n "$PY_CMDS" ]; then
  printf '%s\n' "$PY_CMDS" >&2
  fail "Python command found in verification_cmd"
fi

# 6. 0 timeline leaks across all active plan docs & canonical_tasks.json
ACTIVE_ALL="$GRAPH"
for f in "$PLAN_DIR"/*.md; do
  case "$(basename "$f")" in
    WAVE_PLAN_RANT_REMEDIATED.md) continue ;;
    *) ACTIVE_ALL="$ACTIVE_ALL $f" ;;
  esac
done
# shellcheck disable=SC2086
if grep -rnEi '\b(week|weeks|month|months|sprint|sprints|daily standup|weekly summary|estimated_completion|Daily Status|Duration:|Team velocity|Velocity estimates|\[Period\])\b' $ACTIVE_ALL >/dev/null 2>&1; then
  # shellcheck disable=SC2086
  grep -rnEi '\b(week|weeks|month|months|sprint|sprints|daily standup|weekly summary|estimated_completion|Daily Status|Duration:|Team velocity|Velocity estimates|\[Period\])\b' $ACTIVE_ALL >&2
  fail "timeline leak detected"
fi

# 7. 0 forbidden patterns / N/A cells / unfixed stubs / dangling example IDs in active docs
ACTIVE_DOCS=""
for f in "$PLAN_DIR"/*.md; do
  case "$(basename "$f")" in
    WAVE_PLAN_RANT_REMEDIATED.md) continue ;;
    *) ACTIVE_DOCS="$ACTIVE_DOCS $f" ;;
  esac
done

# shellcheck disable=SC2086
if grep -rnE '"F-0[123]"|"W[1-7]-01"|"W7-A01"|"W1-I01-[A-D]"|serde_json::to_string_pretty|cargo coverage|arena_epoch: u32|\b(arena\.rs|published\.rs|reservation\.rs)\b|/workspace/rattle/|\[To be assigned\]|/\* simulate|\| N/A \|' $ACTIVE_DOCS >/dev/null 2>&1; then
  # shellcheck disable=SC2086
  grep -rnE '"F-0[123]"|"W[1-7]-01"|"W7-A01"|"W1-I01-[A-D]"|serde_json::to_string_pretty|cargo coverage|arena_epoch: u32|\b(arena\.rs|published\.rs|reservation\.rs)\b|/workspace/rattle/|\[To be assigned\]|/\* simulate|\| N/A \|' $ACTIVE_DOCS >&2
  fail "forbidden stub, N/A cell, or dangling reference detected"
fi

# 8. Every fenced JSON block in AI_AGENT_REMEDIATION_PLAN.md must parse cleanly via jq
awk '
  /^```json/ { in_json=1; idx++; next }
  /^```/ && in_json { in_json=0; next }
  in_json { print > (dir "/ai_json_block_" idx ".json") }
' dir="$TMP_DIR" "$PLAN_DIR/AI_AGENT_REMEDIATION_PLAN.md"
for jf in "$TMP_DIR"/ai_json_block_*.json; do
  [ -e "$jf" ] || continue
  jq -e . "$jf" >/dev/null || fail "invalid JSON block in AI_AGENT_REMEDIATION_PLAN.md ($jf)"
done

# 9. Verify pinned primary-source paths exist in repo
for req_path in \
  "tools/rattle-build/Cargo.toml" \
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
  test -e "$REPO_ROOT/$req_path" || fail "missing primary-source path: $req_path"
done

exit 0
