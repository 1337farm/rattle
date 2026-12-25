"""Bridge between ``omr_pipeline.py`` (v16), ``omr64m_wfst.py``, and golden fixtures.

Design (Wave 2 consensus):
- Wraps ``omr_pipeline.py`` v16 note/rest records into ``CandidateEvent`` /
  ``MeasureColumn`` lattices decoded by ``omr64m_wfst.py`` (does NOT duplicate
  ``omr_solver.mjs``'s post-decode repair engine).
- Accepts all 16 ``URTEXT_DYNAMIC_LIGATURES`` (expanding past v16's 8-item
  ``_VALID_DYNAMICS``).
- Emits deterministic ``omr/fixtures/omr64m_wfst_golden.json`` consumed by both
  Python (``test_omr64m.py``) and Rust (``omr-wasm``) for bit-exact parity.
"""

from __future__ import annotations

import json
import os
import re
from typing import Dict, List, Mapping, Optional, Sequence, Tuple

from omr64m_spec import (
    TICKS_PER_WHOLE,
    URTEXT_DYNAMIC_LIGATURES,
    assert_no_pixel_coords,
    duration_to_ticks,
)
from omr64m_wfst import (
    CandidateEvent,
    DecodeMeasureResult,
    MeasureColumn,
    WfstConfig,
    apply_zoom_refinement,
    decode_measure,
    decode_system_to_dsl_measure,
)

_PITCH_RE = re.compile(r"^([A-Ga-g])(##|bb|#|b|n|x)?(-?\d+)$")
_DYNAMIC_SET = frozenset(URTEXT_DYNAMIC_LIGATURES)


def filter_supported_dynamics(marks: Sequence[str]) -> List[str]:
    """Normalize and keep all 16 Urtext dynamic ligatures (incl. sf/sfz/fp/rfz)."""
    out: List[str] = []
    for raw in marks:
        norm = str(raw).strip().lower().lstrip("@")
        if norm in _DYNAMIC_SET:
            out.append(norm)
    return out


def parse_pitch_parts(pitch: str) -> Tuple[str, str, int]:
    """Split ``'Fx4'``, ``'En4'``, ``'Bb3'``, or ``'C#5'`` into ``(letter, acc, oct)``."""
    m = _PITCH_RE.match(pitch.strip())
    if not m:
        raise ValueError(f"invalid pitch token: {pitch!r}")
    letter = m.group(1).upper()
    acc = m.group(2) or ""
    if acc == "x":
        acc = "##"
    octave = int(m.group(3))
    return letter, acc, octave


def v16_event_to_candidate(
    ev: Mapping[str, object],
    *,
    col: int,
    staff_index: int = 0,
    voice_index: int = 0,
    log_prob: float = -0.1,
) -> CandidateEvent:
    """Convert one ``omr_pipeline.py`` v16 note/rest dict into a ``CandidateEvent``."""
    is_rest = bool(ev.get("is_rest", False)) or str(ev.get("pitch", "")).lower() == "r"
    dur_raw = str(ev.get("duration", ev.get("base_dur", "4")))
    dot_count = int(ev.get("dot_count", 0))  # type: ignore[arg-type]
    while dur_raw.endswith("."):
        dur_raw = dur_raw[:-1]
        dot_count += 1
    dot_count = min(dot_count, 2)

    tup_raw = ev.get("tuplet_ratio")
    tuplet_ratio: Optional[Tuple[int, int]] = None
    if isinstance(tup_raw, (list, tuple)) and len(tup_raw) == 2:
        tuplet_ratio = (int(tup_raw[0]), int(tup_raw[1]))

    if is_rest:
        return CandidateEvent(
            staff_index=staff_index,
            voice_index=voice_index,
            col=col,
            base_dur=dur_raw,
            dot_count=dot_count,
            tuplet_ratio=tuplet_ratio,
            is_rest=True,
            log_prob=log_prob,
        )

    letter, acc, octave = parse_pitch_parts(str(ev["pitch"]))
    written = str(ev.get("accidental", acc))
    if written == "x":
        written = "##"
    return CandidateEvent(
        staff_index=staff_index,
        voice_index=voice_index,
        col=col,
        base_dur=dur_raw,
        dot_count=dot_count,
        tuplet_ratio=tuplet_ratio,
        pitch_letter=letter,
        octave=octave,
        accidental=written,
        notehead=str(ev.get("notehead", "normal")),
        is_rest=False,
        in_slur=bool(ev.get("in_slur", False)),
        log_prob=log_prob,
    )


def decode_v16_measure(
    v16_events: Sequence[Mapping[str, object]],
    *,
    staff_index: int = 0,
    measure_index: int = 0,
    voice_index: int = 0,
    meter: Tuple[int, int] = (4, 4),
    key_sig_accidentals: Optional[Mapping[str, str]] = None,
    config: Optional[WfstConfig] = None,
) -> DecodeMeasureResult:
    """Wrap v16 events (sorted in relational order) into WFST decoding."""
    slots: List[MeasureColumn] = []
    for i, ev in enumerate(v16_events):
        cand = v16_event_to_candidate(
            ev,
            col=i * 10,
            staff_index=staff_index,
            voice_index=voice_index,
        )
        slots.append(MeasureColumn(col=i * 10, candidates=(cand,)))
    res = decode_measure(
        slots,
        staff_index=staff_index,
        measure_index=measure_index,
        voice_index=voice_index,
        meter=meter,
        key_sig_accidentals=key_sig_accidentals,
        config=config,
    )
    for rec in res.events:
        assert_no_pixel_coords(rec)
    return res


def _cand_to_dict(c: CandidateEvent) -> Dict[str, object]:
    return {
        "staff_index": c.staff_index,
        "voice_index": c.voice_index,
        "col": c.col,
        "base_dur": c.base_dur,
        "dot_count": c.dot_count,
        "tuplet_ratio": list(c.tuplet_ratio) if c.tuplet_ratio else None,
        "pitch_letter": c.pitch_letter,
        "octave": c.octave,
        "accidental": c.accidental,
        "notehead": c.notehead,
        "is_rest": c.is_rest,
        "in_slur": c.in_slur,
        "log_prob": c.log_prob,
    }


def _build_measure_case(
    case_id: str,
    slots: Sequence[MeasureColumn],
    *,
    staff_index: int = 0,
    measure_index: int = 1,
    voice_index: int = 0,
    meter: Tuple[int, int] = (4, 4),
    key_sig: Optional[Mapping[str, str]] = None,
) -> Dict[str, object]:
    cfg = WfstConfig()
    res = decode_measure(
        slots,
        staff_index=staff_index,
        measure_index=measure_index,
        voice_index=voice_index,
        meter=meter,
        key_sig_accidentals=key_sig,
        config=cfg,
    )
    return {
        "id": case_id,
        "input": {
            "staff_index": staff_index,
            "measure_index": measure_index,
            "voice_index": voice_index,
            "meter": [meter[0], meter[1]],
            "key_sig_accidentals": dict(key_sig or {}),
            "slots": [
                {"col": sl.col, "candidates": [_cand_to_dict(c) for c in sl.candidates]}
                for sl in slots
            ],
        },
        "expected": {
            "total_ticks": res.total_ticks,
            "expected_ticks": res.expected_ticks,
            "meter_closed": res.meter_closed,
            "cadenza_fallback": res.cadenza_fallback,
            "anacrusis_used": res.anacrusis_used,
            "margin_nats": round(res.margin_nats, 12),
            "margin_nats_tol": 1e-9,
            "effective_accidentals": res.effective_accidentals,
            "courtesy_naturals": res.courtesy_naturals,
            "dsl_measure": decode_system_to_dsl_measure(res),
            "events": res.events,
        },
    }


def build_golden_fixture() -> Dict[str, object]:
    """Generate the canonical golden fixture payload for Python & Rust parity."""
    dur_cases = [
        {"id": "breve", "base_dur": "0", "dot_count": 0, "tuplet_ratio": None, "expected_ticks": duration_to_ticks("0", 0)},
        {"id": "32_dd", "base_dur": "32", "dot_count": 2, "tuplet_ratio": None, "expected_ticks": duration_to_ticks("32", 2)},
        {"id": "64_d", "base_dur": "64", "dot_count": 1, "tuplet_ratio": None, "expected_ticks": duration_to_ticks("64", 1)},
        {"id": "64_dd", "base_dur": "64", "dot_count": 2, "tuplet_ratio": None, "expected_ticks": duration_to_ticks("64", 2)},
        {"id": "128", "base_dur": "128", "dot_count": 0, "tuplet_ratio": None, "expected_ticks": duration_to_ticks("128", 0)},
        {"id": "tup_3_2_4", "base_dur": "4", "dot_count": 0, "tuplet_ratio": [3, 2], "expected_ticks": duration_to_ticks("4", 0, (3, 2))},
        {"id": "tup_5_4_4", "base_dur": "4", "dot_count": 0, "tuplet_ratio": [5, 4], "expected_ticks": duration_to_ticks("4", 0, (5, 4))},
        {"id": "tup_7_4_4", "base_dur": "4", "dot_count": 0, "tuplet_ratio": [7, 4], "expected_ticks": duration_to_ticks("4", 0, (7, 4))},
    ]

    measure_cases = [
        _build_measure_case(
            "meter_closure_4_4",
            [
                MeasureColumn(0, (CandidateEvent(0, 0, 0, "4", pitch_letter="C", octave=4, log_prob=-0.1),)),
                MeasureColumn(10, (CandidateEvent(0, 0, 10, "4", pitch_letter="D", octave=4, notehead="diamond", log_prob=-0.1),)),
                MeasureColumn(20, (CandidateEvent(0, 0, 20, "4", pitch_letter="E", octave=4, notehead="slash", log_prob=-0.1),)),
                MeasureColumn(30, (CandidateEvent(0, 0, 30, "4", is_rest=True, log_prob=-0.1),)),
            ],
            measure_index=1,
            meter=(4, 4),
        ),
        _build_measure_case(
            "anacrusis_m0",
            [
                MeasureColumn(0, (CandidateEvent(0, 0, 0, "4", pitch_letter="G", octave=4, log_prob=-0.05),)),
            ],
            measure_index=0,
            meter=(4, 4),
        ),
        _build_measure_case(
            "tau_2_4_cadenza",
            [
                MeasureColumn(0, (
                    CandidateEvent(0, 0, 0, "8", pitch_letter="C", octave=4, log_prob=-0.1),
                    CandidateEvent(0, 0, 0, "4", pitch_letter="C", octave=4, log_prob=-3.4),
                )),
                MeasureColumn(10, (CandidateEvent(0, 0, 10, "4", pitch_letter="D", octave=4, log_prob=-0.05),)),
                MeasureColumn(20, (CandidateEvent(0, 0, 20, "4", pitch_letter="E", octave=4, log_prob=-0.05),)),
            ],
            measure_index=1,
            meter=(3, 4),
        ),
        _build_measure_case(
            "tau_within_2_4_snaps",
            [
                MeasureColumn(0, (
                    CandidateEvent(0, 0, 0, "8", pitch_letter="C", octave=4, log_prob=-0.1),
                    CandidateEvent(0, 0, 0, "4", pitch_letter="C", octave=4, log_prob=-2.0),
                )),
                MeasureColumn(10, (CandidateEvent(0, 0, 10, "4", pitch_letter="D", octave=4, log_prob=-0.05),)),
                MeasureColumn(20, (CandidateEvent(0, 0, 20, "4", pitch_letter="E", octave=4, log_prob=-0.05),)),
            ],
            measure_index=1,
            meter=(3, 4),
        ),
        _build_measure_case(
            "tup_3_2_in_3_4",
            [
                MeasureColumn(i * 4, (CandidateEvent(0, 0, i * 4, "8", tuplet_ratio=(3, 2), pitch_letter="C", octave=5, log_prob=-0.05),))
                for i in range(3)
            ] + [
                MeasureColumn(20, (CandidateEvent(0, 0, 20, "2", pitch_letter="B", octave=4, log_prob=-0.05),)),
            ],
            measure_index=1,
            meter=(3, 4),
        ),
        _build_measure_case(
            "full_bar_rest_3_4",
            [
                MeasureColumn(0, (CandidateEvent(0, 0, 0, "1", is_rest=True, log_prob=-0.02),)),
            ],
            measure_index=1,
            meter=(3, 4),
        ),
        _build_measure_case(
            "courtesy_natural_en4",
            [
                MeasureColumn(0, (CandidateEvent(0, 0, 0, "4", pitch_letter="E", octave=4, accidental="", log_prob=-0.05),)),
                MeasureColumn(10, (CandidateEvent(0, 0, 10, "4", pitch_letter="E", octave=4, accidental="#", log_prob=-0.05),)),
                MeasureColumn(20, (CandidateEvent(0, 0, 20, "4", pitch_letter="E", octave=4, accidental="n", log_prob=-0.05),)),
                MeasureColumn(30, (CandidateEvent(0, 0, 30, "4", pitch_letter="E", octave=4, accidental="", log_prob=-0.05),)),
            ],
            measure_index=1,
            meter=(4, 4),
        ),
        _build_measure_case(
            "double_sharp_x_to_hh",
            [
                MeasureColumn(0, (CandidateEvent(0, 0, 0, "4", pitch_letter="F", octave=4, accidental="x", log_prob=-0.05),)),
                MeasureColumn(10, (CandidateEvent(0, 0, 10, "4", pitch_letter="F", octave=4, accidental="", log_prob=-0.05),)),
                MeasureColumn(20, (CandidateEvent(0, 0, 20, "2", pitch_letter="G", octave=4, accidental="", log_prob=-0.05),)),
            ],
            measure_index=1,
            meter=(4, 4),
        ),
    ]

    zoom_base = [
        {"col": 10, "staff_index": 0, "measure_index": 1, "voice_index": 0, "tag": "keep_left"},
        {"col": 45, "staff_index": 0, "measure_index": 1, "voice_index": 0, "tag": "replace_me"},
        {"col": 63, "staff_index": 0, "measure_index": 1, "voice_index": 0, "tag": "keep_right"},
    ]
    zoom_patch = [
        {"col": 37, "staff_index": 0, "measure_index": 1, "voice_index": 0, "tag": "drop_left_halo"},
        {"col": 38, "staff_index": 0, "measure_index": 1, "voice_index": 0, "tag": "accept_lo_edge"},
        {"col": 52, "staff_index": 0, "measure_index": 1, "voice_index": 0, "tag": "accept_inner"},
        {"col": 62, "staff_index": 0, "measure_index": 1, "voice_index": 0, "tag": "accept_hi_edge"},
        {"col": 63, "staff_index": 0, "measure_index": 1, "voice_index": 0, "tag": "drop_right_halo"},
    ]
    zoom_merged = apply_zoom_refinement(zoom_base, [(50, zoom_patch)])

    return {
        "schema_version": "omr64m_wfst_golden_v1",
        "ticks_per_whole": TICKS_PER_WHOLE,
        "config": {
            "ticks_per_whole": TICKS_PER_WHOLE,
            "beam": 8,
            "tau_nats": 2.4,
            "anacrusis_exempt": True,
            "voice_swap_penalty": 0.65,
            "meter_mismatch_penalty": 6.0,
            "zoom_crop_radius": 16,
            "zoom_inner_core": 12,
        },
        "duration_tick_cases": dur_cases,
        "measure_cases": measure_cases,
        "zoom_splice_cases": [
            {
                "id": "inner_core_t_pm_12_exact_boundaries",
                "center_col": 50,
                "crop_radius": 16,
                "inner_core": 12,
                "base_events": zoom_base,
                "zoom_events": zoom_patch,
                "expected_tags": [str(ev["tag"]) for ev in zoom_merged],
                "expected_note_indices": [int(ev["note_index_in_measure"]) for ev in zoom_merged],  # type: ignore[arg-type]
            }
        ],
    }


def write_golden_fixture(path: Optional[str] = None) -> str:
    if path is None:
        here = os.path.dirname(os.path.abspath(__file__))
        path = os.path.join(here, "fixtures", "omr64m_wfst_golden.json")
    os.makedirs(os.path.dirname(path), exist_ok=True)
    payload = build_golden_fixture()
    with open(path, "w", encoding="utf-8") as f:
        json.dump(payload, f, indent=2)
        f.write("\n")
    return path


if __name__ == "__main__":
    out = write_golden_fixture()
    print(f"Wrote golden fixture: {out}")
