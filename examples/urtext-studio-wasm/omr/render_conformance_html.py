#!/usr/bin/env python3
"""Urtext Studio OMR Conformance List — JSON Validator, CLI Updater & HTML Renderer.

Single source of truth: OMR_CONFORMANCE.json
Rendered output:        OMR_CONFORMANCE.html

Usage:
  # Render HTML from JSON (default paths in same directory):
  python3 render_conformance_html.py

  # Validate JSON schema & verify HTML is up to date (CI gate):
  python3 render_conformance_html.py --check

  # Update an item's status from CLI (for humans or AI agents) and re-render HTML:
  python3 render_conformance_html.py --set KEY-002 --status implemented --v2-runner implemented --notes "Wired detect_key_signature_auto into runner"
"""

from __future__ import annotations

import argparse
import datetime
import html
import json
import os
import sys
from typing import Any, Dict, List, Optional, Tuple

SCRIPT_DIR = os.path.dirname(os.path.abspath(__file__))
DEFAULT_JSON = os.path.join(SCRIPT_DIR, "OMR_CONFORMANCE.json")
DEFAULT_HTML = os.path.join(SCRIPT_DIR, "OMR_CONFORMANCE.html")

VALID_STATUSES = ("implemented", "partial", "gap")
VALID_SUBSTATUSES = ("implemented", "partial", "gap", "n/a")
VALID_TIERS = ("P0-core", "P1-pro", "P2-specialized", "P3-stretch")


def validate_conformance_data(data: Dict[str, Any]) -> List[str]:
    """Validate schema integrity of OMR_CONFORMANCE.json. Returns list of errors."""
    errors: List[str] = []
    for key in ("schema_version", "title", "updated_at", "categories"):
        if key not in data:
            errors.append(f"Missing top-level key: {key}")
    cats = data.get("categories", [])
    if not isinstance(cats, list) or not cats:
        errors.append("`categories` must be a non-empty list")
        return errors

    seen_cat_ids = set()
    seen_item_ids = set()
    for ci, cat in enumerate(cats):
        cid = cat.get("id", "")
        if not cid:
            errors.append(f"Category #{ci} missing `id`")
        elif cid in seen_cat_ids:
            errors.append(f"Duplicate category id: {cid}")
        seen_cat_ids.add(cid)
        if not cat.get("name"):
            errors.append(f"Category {cid} missing `name`")
        items = cat.get("items", [])
        if not isinstance(items, list) or not items:
            errors.append(f"Category {cid} must have non-empty `items`")
            continue
        for ii, it in enumerate(items):
            iid = it.get("id", "")
            if not iid:
                errors.append(f"Item #{ii} in {cid} missing `id`")
            elif iid in seen_item_ids:
                errors.append(f"Duplicate item id: {iid}")
            seen_item_ids.add(iid)
            if not it.get("name"):
                errors.append(f"Item {iid} missing `name`")
            if it.get("status") not in VALID_STATUSES:
                errors.append(f"Item {iid} invalid status={it.get('status')!r} (expected {VALID_STATUSES})")
            if it.get("tier") not in VALID_TIERS:
                errors.append(f"Item {iid} invalid tier={it.get('tier')!r} (expected {VALID_TIERS})")
            for subk in ("v2_runner", "training_gen"):
                if it.get(subk) not in VALID_SUBSTATUSES:
                    errors.append(f"Item {iid} invalid {subk}={it.get(subk)!r}")
    return errors


def compute_stats(data: Dict[str, Any]) -> Dict[str, Any]:
    total = 0
    by_status = {s: 0 for s in VALID_STATUSES}
    by_tier = {t: {"total": 0, "implemented": 0, "partial": 0, "gap": 0} for t in VALID_TIERS}
    cat_stats: List[Dict[str, Any]] = []

    for cat in data["categories"]:
        c_counts = {"implemented": 0, "partial": 0, "gap": 0}
        for it in cat["items"]:
            st = it["status"]
            ti = it["tier"]
            total += 1
            by_status[st] += 1
            c_counts[st] += 1
            by_tier[ti]["total"] += 1
            by_tier[ti][st] += 1
        c_tot = len(cat["items"])
        c_score = (c_counts["implemented"] + 0.5 * c_counts["partial"]) / max(1, c_tot)
        cat_stats.append({
            "id": cat["id"],
            "name": cat["name"],
            "total": c_tot,
            **c_counts,
            "score_pct": round(c_score * 100.0, 1),
        })

    overall_score = (by_status["implemented"] + 0.5 * by_status["partial"]) / max(1, total)
    return {
        "total": total,
        "by_status": by_status,
        "by_tier": by_tier,
        "categories": cat_stats,
        "overall_score_pct": round(overall_score * 100.0, 1),
    }


def _badge(status: str) -> str:
    cls_map = {
        "implemented": "b-impl",
        "partial": "b-part",
        "gap": "b-gap",
        "n/a": "b-na",
    }
    label_map = {
        "implemented": "Implemented",
        "partial": "Partial",
        "gap": "Gap",
        "n/a": "N/A",
    }
    return f'<span class="badge {cls_map.get(status, "b-na")}">{label_map.get(status, html.escape(status))}</span>'


def _tier_badge(tier: str) -> str:
    cls_map = {
        "P0-core": "t-p0",
        "P1-pro": "t-p1",
        "P2-specialized": "t-p2",
        "P3-stretch": "t-p3",
    }
    return f'<span class="tier {cls_map.get(tier, "")}">{html.escape(tier)}</span>'


def render_html(data: Dict[str, Any]) -> str:
    stats = compute_stats(data)
    esc = html.escape

    # Category quick-progress cards
    cat_cards_html: List[str] = []
    cat_options_html: List[str] = ['<option value="all">All Categories</option>']
    for cs in stats["categories"]:
        imp_w = (cs["implemented"] / max(1, cs["total"])) * 100.0
        part_w = (cs["partial"] / max(1, cs["total"])) * 100.0
        cat_options_html.append(
            f'<option value="{esc(cs["id"])}">{esc(cs["name"])} ({cs["total"]})</option>'
        )
        cat_cards_html.append(f"""
        <a class="cat-card" href="#cat-{esc(cs['id'])}" data-cat-jump="{esc(cs['id'])}">
          <div class="cat-card-top">
            <span class="cat-name">{esc(cs['name'])}</span>
            <span class="cat-count">{cs['implemented']}/{cs['total']}</span>
          </div>
          <div class="bar-track" title="Implemented: {cs['implemented']}, Partial: {cs['partial']}, Gap: {cs['gap']}">
            <div class="bar-impl" style="width:{imp_w:.1f}%"></div>
            <div class="bar-part" style="width:{part_w:.1f}%"></div>
          </div>
          <div class="cat-meta">
            <span class="m-impl">{cs['implemented']} impl</span> ·
            <span class="m-part">{cs['partial']} partial</span> ·
            <span class="m-gap">{cs['gap']} gap</span>
          </div>
        </a>""")

    # Tier breakdown chips
    tier_rows_html: List[str] = []
    for t in VALID_TIERS:
        td = stats["by_tier"][t]
        pct = ((td["implemented"] + 0.5 * td["partial"]) / max(1, td["total"])) * 100.0
        tier_rows_html.append(f"""
        <div class="tier-stat">
          {_tier_badge(t)}
          <span class="tier-nums"><strong>{td['implemented']}</strong> impl · <strong>{td['partial']}</strong> part · <strong>{td['gap']}</strong> gap / {td['total']} ({pct:.0f}%)</span>
        </div>""")

    # Category sections with semantic tables
    sections_html: List[str] = []
    for cat in data["categories"]:
        rows: List[str] = []
        for it in cat["items"]:
            smufl = esc(it.get("smufl", "—") or "—")
            notes = esc(it.get("notes", ""))
            search_blob = esc(
                f"{it['id']} {it['name']} {cat['name']} {it['status']} {it['tier']} {it.get('smufl', '')} {it.get('notes', '')}".lower()
            )
            rows.append(f"""
            <tr class="item-row"
                data-id="{esc(it['id'])}"
                data-status="{esc(it['status'])}"
                data-tier="{esc(it['tier'])}"
                data-category="{esc(cat['id'])}"
                data-search="{search_blob}">
              <td class="col-id"><code>{esc(it['id'])}</code></td>
              <td class="col-name"><strong>{esc(it['name'])}</strong><div class="item-notes">{notes}</div></td>
              <td class="col-tier">{_tier_badge(it['tier'])}</td>
              <td class="col-status">{_badge(it['status'])}</td>
              <td class="col-sub">{_badge(it['v2_runner'])}</td>
              <td class="col-sub">{_badge(it['training_gen'])}</td>
              <td class="col-smufl"><code>{smufl}</code></td>
            </tr>""")
        sections_html.append(f"""
        <section class="cat-section" id="cat-{esc(cat['id'])}" data-section-cat="{esc(cat['id'])}">
          <div class="sec-head">
            <h2>{esc(cat['name'])}</h2>
            <span class="sec-desc">{esc(cat.get('description', ''))}</span>
          </div>
          <div class="table-wrap">
            <table>
              <thead>
                <tr>
                  <th>ID</th>
                  <th>Feature / Notation Requirement &amp; Repo Audit Notes</th>
                  <th>Tier</th>
                  <th>Overall</th>
                      <th>v2 Runner</th>
                  <th>Synth Gen</th>
                  <th>SMuFL / Ref</th>
                </tr>
              </thead>
              <tbody>
                {"".join(rows)}
              </tbody>
            </table>
          </div>
        </section>""")

    title = esc(data.get("title", "Urtext Studio OMR Conformance & Feature List"))
    subtitle = esc(data.get("subtitle", ""))
    updated = esc(data.get("updated_at", ""))
    schema_v = esc(data.get("schema_version", "1.0.0"))
    audit_note = esc(data.get("audit_provenance", ""))
    bmp = data.get("baseline_model_provenance") or {}
    baseline_banner_html = ""
    if bmp.get("is_outdated_baseline"):
        bm_ver = esc(str(bmp.get("evaluated_model_version", "outdated-baseline")))
        bm_schema = esc(str(bmp.get("evaluated_against_schema", "v3.0.0-pre-expansion")))
        bm_target = esc(str(bmp.get("target_training_model_version", "urtext-omr-tree-v2.1")))
        bm_note = esc(str(bmp.get("note", "")))
        baseline_banner_html = (
            '<div class="baseline-warn" role="status">'
            f'<strong>Outdated Baseline Runtime Score ({stats["overall_score_pct"]:.1f}%):</strong> '
            f'Runtime statuses below reflect previously trained model <code>{bm_ver}</code> evaluated against '
            f'outdated schema <code>{bm_schema}</code>. Active training is locked to <code>{bm_target}</code> '
            f'on current schema <code>v{schema_v}</code> ({stats["total"]} items). {bm_note}'
            '</div>'
        )

    return f"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<title>{title}</title>
<style>
  :root {{
    --bg: #0f1117;
    --surface: #171a23;
    --surface2: #1e2230;
    --border: #2b3144;
    --text: #e7ebf3;
    --muted: #98a2b8;
    --impl: #22c55e;
    --impl-bg: rgba(34, 197, 94, 0.14);
    --part: #f59e0b;
    --part-bg: rgba(245, 158, 11, 0.15);
    --gap: #ef4444;
    --gap-bg: rgba(239, 68, 68, 0.14);
    --na: #64748b;
    --na-bg: rgba(100, 116, 139, 0.16);
    --accent: #60a5fa;
  }}
  @media (prefers-color-scheme: light) {{
    :root {{
      --bg: #f7f8fb;
      --surface: #ffffff;
      --surface2: #f1f4f9;
      --border: #dce2ee;
      --text: #141925;
      --muted: #525f7a;
      --impl: #15803d;
      --impl-bg: rgba(21, 128, 61, 0.12);
      --part: #b45309;
      --part-bg: rgba(180, 83, 9, 0.12);
      --gap: #b91c1c;
      --gap-bg: rgba(185, 28, 28, 0.11);
      --na: #475569;
      --na-bg: rgba(71, 85, 105, 0.12);
      --accent: #2563eb;
    }}
  }}
  * {{ box-sizing: border-box; }}
  body {{
    margin: 0;
    font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Inter, sans-serif;
    background: var(--bg);
    color: var(--text);
    line-height: 1.45;
  }}
  .wrap {{ max-width: 1420px; margin: 0 auto; padding: 24px 20px 64px; }}
  header {{
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 14px;
    padding: 22px 24px;
    margin-bottom: 18px;
  }}
  header h1 {{ margin: 0 0 6px; font-size: 1.65rem; letter-spacing: -0.02em; }}
  .sub {{ color: var(--muted); font-size: 0.94rem; margin: 0 0 12px; }}
  .meta-line {{ display: flex; flex-wrap: wrap; gap: 14px; font-size: 0.82rem; color: var(--muted); }}
  .meta-line code {{ background: var(--surface2); padding: 2px 6px; border-radius: 5px; color: var(--text); }}

  .kpi-grid {{
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(175px, 1fr));
    gap: 12px;
    margin-bottom: 16px;
  }}
  .kpi {{
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 14px 16px;
  }}
  .kpi .k-label {{ font-size: 0.78rem; text-transform: uppercase; letter-spacing: 0.05em; color: var(--muted); }}
  .kpi .k-val {{ font-size: 1.7rem; font-weight: 700; margin-top: 4px; }}
  .k-impl {{ color: var(--impl); }}
  .k-part {{ color: var(--part); }}
  .k-gap {{ color: var(--gap); }}

  .tier-bar {{
    display: flex;
    flex-wrap: wrap;
    gap: 10px 18px;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 12px 16px;
    margin-bottom: 18px;
    align-items: center;
  }}
  .tier-stat {{ display: flex; align-items: center; gap: 8px; font-size: 0.84rem; }}
  .tier-nums {{ color: var(--muted); }}
  .tier-nums strong {{ color: var(--text); }}

  .cat-grid {{
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(225px, 1fr));
    gap: 10px;
    margin-bottom: 20px;
  }}
  .cat-card {{
    display: block;
    text-decoration: none;
    color: inherit;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 11px 13px;
    transition: border-color 0.15s;
  }}
  .cat-card:hover {{ border-color: var(--accent); }}
  .cat-card-top {{ display: flex; justify-content: space-between; align-items: baseline; gap: 8px; font-size: 0.86rem; font-weight: 600; }}
  .cat-count {{ color: var(--muted); font-size: 0.8rem; font-variant-numeric: tabular-nums; }}
  .bar-track {{
    display: flex;
    height: 7px;
    background: var(--gap-bg);
    border-radius: 99px;
    overflow: hidden;
    margin: 7px 0 6px;
  }}
  .bar-impl {{ background: var(--impl); }}
  .bar-part {{ background: var(--part); }}
  .cat-meta {{ font-size: 0.76rem; color: var(--muted); }}
  .m-impl {{ color: var(--impl); }}
  .m-part {{ color: var(--part); }}
  .m-gap {{ color: var(--gap); }}

  .controls {{
    position: sticky;
    top: 0;
    z-index: 20;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 12px 14px;
    margin-bottom: 20px;
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    align-items: center;
    box-shadow: 0 6px 20px rgba(0,0,0,0.18);
  }}
  .controls input[type="search"] {{
    flex: 1 1 240px;
    padding: 8px 12px;
    border-radius: 8px;
    border: 1px solid var(--border);
    background: var(--surface2);
    color: var(--text);
    font-size: 0.9rem;
  }}
  .controls select {{
    padding: 8px 10px;
    border-radius: 8px;
    border: 1px solid var(--border);
    background: var(--surface2);
    color: var(--text);
    font-size: 0.86rem;
  }}
  .pill-group {{ display: flex; gap: 6px; flex-wrap: wrap; }}
  .pill {{
    border: 1px solid var(--border);
    background: var(--surface2);
    color: var(--text);
    padding: 6px 11px;
    border-radius: 999px;
    font-size: 0.82rem;
    cursor: pointer;
  }}
  .pill.active {{ background: var(--accent); border-color: var(--accent); color: #fff; font-weight: 600; }}
  .vis-count {{ font-size: 0.82rem; color: var(--muted); margin-left: auto; }}

  .cat-section {{ margin-bottom: 28px; }}
  .sec-head {{ display: flex; flex-wrap: wrap; align-items: baseline; gap: 12px; margin-bottom: 8px; }}
  .sec-head h2 {{ margin: 0; font-size: 1.18rem; }}
  .sec-desc {{ color: var(--muted); font-size: 0.86rem; }}

  .table-wrap {{
    overflow-x: auto;
    border: 1px solid var(--border);
    border-radius: 12px;
    background: var(--surface);
  }}
  table {{ width: 100%; border-collapse: collapse; font-size: 0.86rem; }}
  th, td {{ padding: 9px 11px; text-align: left; border-bottom: 1px solid var(--border); vertical-align: top; }}
  th {{
    background: var(--surface2);
    font-size: 0.76rem;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--muted);
    white-space: nowrap;
  }}
  tr:last-child td {{ border-bottom: none; }}
  .col-id {{ white-space: nowrap; width: 88px; }}
  .col-id code {{ font-size: 0.8rem; color: var(--accent); }}
  .col-name {{ min-width: 280px; }}
  .item-notes {{ color: var(--muted); font-size: 0.8rem; margin-top: 3px; }}
  .col-tier, .col-status, .col-sub {{ white-space: nowrap; }}
  .col-smufl {{ white-space: nowrap; font-size: 0.78rem; color: var(--muted); }}

  .badge {{
    display: inline-block;
    padding: 2px 8px;
    border-radius: 999px;
    font-size: 0.74rem;
    font-weight: 600;
  }}
  .b-impl {{ color: var(--impl); background: var(--impl-bg); }}
  .b-part {{ color: var(--part); background: var(--part-bg); }}
  .b-gap  {{ color: var(--gap); background: var(--gap-bg); }}
  .b-na   {{ color: var(--na); background: var(--na-bg); }}

  .tier {{
    display: inline-block;
    padding: 2px 7px;
    border-radius: 6px;
    font-size: 0.73rem;
    font-weight: 600;
    border: 1px solid var(--border);
    background: var(--surface2);
  }}
  .t-p0 {{ border-color: var(--accent); color: var(--accent); }}
  .t-p1 {{ border-color: var(--part); color: var(--part); }}
  .t-p2 {{ color: var(--muted); }}
  .t-p3 {{ color: var(--na); }}

  .ai-box {{
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 14px 18px;
    margin-bottom: 18px;
    font-size: 0.84rem;
  }}
  .ai-box pre {{
    margin: 8px 0 0;
    padding: 10px 12px;
    background: var(--surface2);
    border-radius: 8px;
    overflow-x: auto;
    font-size: 0.8rem;
  }}
  .baseline-warn {{
    background: rgba(245, 158, 11, 0.12);
    border: 1px solid rgba(245, 158, 11, 0.45);
    color: #fde68a;
    border-radius: 12px;
    padding: 12px 16px;
    margin-bottom: 18px;
    font-size: 0.86rem;
    line-height: 1.45;
  }}
  .baseline-warn code {{ color: #fef3c7; background: rgba(0,0,0,0.28); padding: 1px 5px; border-radius: 4px; }}
  .nav-links {{ display: flex; gap: 10px; flex-wrap: wrap; margin-top: 10px; }}
  .nav-links a {{
    display: inline-block; padding: 5px 10px; border-radius: 8px;
    border: 1px solid var(--border); background: var(--surface2);
    color: var(--accent); text-decoration: none; font-size: 0.82rem; font-weight: 600;
  }}
  .nav-links a:hover {{ border-color: var(--accent); }}
  .hidden {{ display: none !important; }}
</style>
</head>
<body>
<div class="wrap">
  <header>
    <h1>{title}</h1>
    <p class="sub">{subtitle}</p>
    <div class="meta-line">
      <span>Source of truth: <code>OMR_CONFORMANCE.json</code></span>
      <span>Schema: <code>v{schema_v}</code></span>
      <span>Updated: <code>{updated}</code></span>
      <span>Audit: {audit_note}</span>
    </div>
    <div class="nav-links">
      <a href="../index.html">Urtext Studio App</a>
      <a href="./tooling.html">OMR Tooling &amp; Generator Status</a>
    </div>
  </header>

  {baseline_banner_html}

  <div class="kpi-grid">
    <div class="kpi"><div class="k-label">Total Requirements</div><div class="k-val">{stats['total']}</div></div>
    <div class="kpi"><div class="k-label">Implemented (E2E)</div><div class="k-val k-impl">{stats['by_status']['implemented']}</div></div>
    <div class="kpi"><div class="k-label">Partial (Outdated Baseline)</div><div class="k-val k-part">{stats['by_status']['partial']}</div></div>
    <div class="kpi"><div class="k-label">Gaps</div><div class="k-val k-gap">{stats['by_status']['gap']}</div></div>
    <div class="kpi"><div class="k-label">Weighted Coverage</div><div class="k-val">{stats['overall_score_pct']:.1f}%</div></div>
  </div>

  <div class="tier-bar">
    {"".join(tier_rows_html)}
  </div>

  <div class="ai-box">
    <strong>Human &amp; AI Update Workflow:</strong> Edit <code>OMR_CONFORMANCE.json</code> (or use the CLI below) and re-render this file. Never hand-edit <code>OMR_CONFORMANCE.html</code> directly.
    <pre>python3 examples/urtext-studio-wasm/omr/render_conformance_html.py --set KEY-002 --status implemented --v2-runner implemented
python3 examples/urtext-studio-wasm/omr/render_conformance_html.py --check</pre>
  </div>

  <div class="cat-grid">
    {"".join(cat_cards_html)}
  </div>

  <div class="controls">
    <input id="q" type="search" placeholder="Search ID, symbol, key, meter, SMuFL, or notes..." />
    <div class="pill-group" id="status-pills">
      <button class="pill active" data-st="all">All</button>
      <button class="pill" data-st="implemented">Implemented</button>
      <button class="pill" data-st="partial">Partial</button>
      <button class="pill" data-st="gap">Gap</button>
    </div>
    <select id="tier-sel" aria-label="Filter by priority tier">
      <option value="all">All Tiers</option>
      <option value="P0-core">P0-core (v2.0 Gate)</option>
      <option value="P1-pro">P1-pro (Full Score)</option>
      <option value="P2-specialized">P2-specialized</option>
      <option value="P3-stretch">P3-stretch</option>
    </select>
    <select id="cat-sel" aria-label="Filter by category">
      {"".join(cat_options_html)}
    </select>
    <span class="vis-count" id="vis-count">Showing {stats['total']} / {stats['total']}</span>
  </div>

  <main id="conformance-main">
    {"".join(sections_html)}
  </main>
</div>

<script>
(function() {{
  const qEl = document.getElementById('q');
  const tierEl = document.getElementById('tier-sel');
  const catEl = document.getElementById('cat-sel');
  const pills = Array.from(document.querySelectorAll('#status-pills .pill'));
  const rows = Array.from(document.querySelectorAll('tr.item-row'));
  const sections = Array.from(document.querySelectorAll('section.cat-section'));
  const visEl = document.getElementById('vis-count');
  let activeStatus = 'all';

  function applyFilter() {{
    const q = (qEl.value || '').trim().toLowerCase();
    const tier = tierEl.value;
    const cat = catEl.value;
    let shown = 0;
    const catShown = {{}};
    for (const r of rows) {{
      const okSt = activeStatus === 'all' || r.dataset.status === activeStatus;
      const okTi = tier === 'all' || r.dataset.tier === tier;
      const okCa = cat === 'all' || r.dataset.category === cat;
      const okQ = !q || (r.dataset.search || '').includes(q);
      const vis = okSt && okTi && okCa && okQ;
      r.classList.toggle('hidden', !vis);
      if (vis) {{
        shown++;
        catShown[r.dataset.category] = (catShown[r.dataset.category] || 0) + 1;
      }}
    }}
    for (const s of sections) {{
      s.classList.toggle('hidden', !catShown[s.dataset.sectionCat]);
    }}
    visEl.textContent = 'Showing ' + shown + ' / ' + rows.length;
  }}

  pills.forEach(p => p.addEventListener('click', () => {{
    pills.forEach(x => x.classList.remove('active'));
    p.classList.add('active');
    activeStatus = p.dataset.st;
    applyFilter();
  }}));
  qEl.addEventListener('input', applyFilter);
  tierEl.addEventListener('change', applyFilter);
  catEl.addEventListener('change', applyFilter);
}})();
</script>
</body>
</html>
"""


def update_item(
    data: Dict[str, Any],
    item_id: str,
    status: Optional[str] = None,
    v2_runner: Optional[str] = None,
    training_gen: Optional[str] = None,
    tier: Optional[str] = None,
    notes: Optional[str] = None,
) -> bool:
    for cat in data["categories"]:
        for it in cat["items"]:
            if it["id"] == item_id:
                if status is not None:
                    it["status"] = status
                if v2_runner is not None:
                    it["v2_runner"] = v2_runner
                if training_gen is not None:
                    it["training_gen"] = training_gen
                if tier is not None:
                    it["tier"] = tier
                if notes is not None:
                    it["notes"] = notes
                data["updated_at"] = datetime.date.today().isoformat()
                return True
    return False


def main() -> int:
    ap = argparse.ArgumentParser(description="Validate OMR_CONFORMANCE.json and render OMR_CONFORMANCE.html")
    ap.add_argument("--json", default=DEFAULT_JSON, help="Path to OMR_CONFORMANCE.json")
    ap.add_argument("--out", default=DEFAULT_HTML, help="Path to output OMR_CONFORMANCE.html")
    ap.add_argument("--check", action="store_true", help="Validate JSON and verify HTML matches rendered output")
    ap.add_argument("--set", dest="set_id", default=None, help="Update an item by ID (e.g. KEY-002)")
    ap.add_argument("--status", choices=VALID_STATUSES, default=None)
    ap.add_argument("--v2-runner", choices=VALID_SUBSTATUSES, default=None)
    ap.add_argument("--training-gen", choices=VALID_SUBSTATUSES, default=None)
    ap.add_argument("--tier", choices=VALID_TIERS, default=None)
    ap.add_argument("--notes", default=None)
    args = ap.parse_args()

    with open(args.json, "r", encoding="utf-8") as f:
        data = json.load(f)

    if args.set_id:
        ok = update_item(
            data,
            args.set_id,
            status=args.status,
            v2_runner=args.v2_runner,
            training_gen=args.training_gen,
            tier=args.tier,
            notes=args.notes,
        )
        if not ok:
            print(f"ERROR: Item ID {args.set_id!r} not found in {args.json}", file=sys.stderr)
            return 2

    errs = validate_conformance_data(data)
    if errs:
        for e in errs:
            print(f"SCHEMA ERROR: {e}", file=sys.stderr)
        return 1

    if args.set_id:
        with open(args.json, "w", encoding="utf-8") as f:
            json.dump(data, f, indent=2, ensure_ascii=False)
            f.write("\n")

    rendered = render_html(data)
    stats = compute_stats(data)

    if args.check:
        if not os.path.isfile(args.out):
            print(f"CHECK FAILED: {args.out} does not exist. Run render_conformance_html.py first.", file=sys.stderr)
            return 1
        with open(args.out, "r", encoding="utf-8") as f:
            existing = f.read()
        if existing != rendered:
            print(f"CHECK FAILED: {args.out} is out of date with {args.json}. Re-run render_conformance_html.py.", file=sys.stderr)
            return 1
        print(
            f"CONFORMANCE CHECK OK: {stats['total']} items "
            f"({stats['by_status']['implemented']} impl, {stats['by_status']['partial']} partial, {stats['by_status']['gap']} gap, "
            f"{stats['overall_score_pct']:.1f}% weighted)"
        )
        return 0

    with open(args.out, "w", encoding="utf-8") as f:
        f.write(rendered)
    print(
        f"Rendered {args.out}: {stats['total']} items across {len(data['categories'])} categories "
        f"({stats['by_status']['implemented']} impl, {stats['by_status']['partial']} partial, {stats['by_status']['gap']} gap, "
        f"{stats['overall_score_pct']:.1f}% weighted)"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
