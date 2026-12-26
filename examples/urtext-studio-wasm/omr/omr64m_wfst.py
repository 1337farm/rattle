"""Reference deterministic multi-voice WFST decoder for Urtext Studio OMR-64M.

Pure Python stdlib (zero PyTorch/OpenCV/SciPy dependencies) structured for
direct 1:1 porting to Rust ``wasm32-unknown-unknown +simd128`` (``omr-wasm``).

Wave 2 consensus fixes applied:
- Canonicalizes ``"x"`` -> ``"##"`` inside both ``resolve_measure_accidentals``
  and ``CandidateEvent.dsl_token`` (prevents silent double-sharp drop).
- Preserves courtesy naturals (``En4`` / ``Fn4``) when ``written_accidental == "n"``
  actively cancels a key-signature or prior in-measure alteration (parity with
  ``omr_pipeline.py`` v16 ``resolve_measure_accidentals``).
- Implements the full-bar rest ``r:1`` exception in any meter (e.g., ``r:1`` in
  ``3/4`` closes cleanly without triggering ``@cadenza``).
- Supports opening ``anacrusis_exempt`` plus ``check_closing_partial_complement``.
- Recomputes contiguous ``note_index_in_measure`` inside ``apply_zoom_refinement``
  after splicing & re-sorting.
"""

from __future__ import annotations

from dataclasses import dataclass, field
from fractions import Fraction
import math
from typing import Dict, List, Mapping, Optional, Sequence, Tuple

from omr64m_spec import (
    NOTEHEAD_TO_URTEXT_SUFFIX,
    TICKS_PER_WHOLE,
    ZOOM_CROP_RADIUS,
    ZOOM_INNER_CORE,
    assert_no_pixel_coords,
    duration_fraction,
    measure_ticks,
    splice_zoom_events,
)


@dataclass(frozen=True)
class WfstConfig:
    ticks_per_whole: int = TICKS_PER_WHOLE
    beam: int = 8
    tau_nats: float = 2.4
    anacrusis_exempt: bool = True
    voice_swap_penalty: float = 1.25
    meter_mismatch_penalty: float = 6.0
    zoom_entropy_threshold: float = 1.65
    zoom_crop_radius: int = ZOOM_CROP_RADIUS
    zoom_inner_core: int = ZOOM_INNER_CORE


@dataclass(frozen=True)
class CandidateEvent:
    """One duration/pitch hypothesis at a single column slot."""

    staff_index: int
    voice_index: int
    col: int
    base_dur: str
    dot_count: int = 0
    tuplet_ratio: Optional[Tuple[int, int]] = None
    pitch_letter: str = "C"
    octave: int = 4
    accidental: str = ""  # "", "#", "b", "n", "##", "x", "bb"
    notehead: str = "normal"
    is_rest: bool = False
    in_slur: bool = False
    log_prob: float = 0.0

    def exact_ticks(self, ticks_per_whole: int = TICKS_PER_WHOLE) -> Fraction:
        return duration_fraction(self.base_dur, self.dot_count, self.tuplet_ratio) * ticks_per_whole

    def integer_ticks(self, ticks_per_whole: int = TICKS_PER_WHOLE) -> int:
        val = self.exact_ticks(ticks_per_whole)
        if val.denominator != 1:
            raise ValueError(
                f"Candidate ({self.base_dur}, dots={self.dot_count}, tup={self.tuplet_ratio}) "
                f"not integer at {ticks_per_whole}: {val}"
            )
        return int(val.numerator)

    def pitch_midi_approx(self) -> int:
        """Approximate diatonic-to-MIDI pitch for voice-crossing checks."""
        if self.is_rest:
            return -1
        base = {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}.get(
            self.pitch_letter.upper(), 0
        )
        acc = {"": 0, "n": 0, "#": 1, "b": -1, "##": 2, "x": 2, "bb": -2}.get(
            self.accidental, 0
        )
        return (self.octave + 1) * 12 + base + acc

    def dsl_token(
        self,
        effective_acc: Optional[str] = None,
        *,
        emit_courtesy_natural: bool = False,
    ) -> str:
        """Format candidate as an ``03_parser.js``-compatible note/rest token."""
        dots = "." * self.dot_count
        dur_str = f"{self.base_dur}{dots}"
        if self.is_rest:
            return f"r:{dur_str}"
        raw_acc = self.accidental if effective_acc is None else effective_acc
        canon_acc = "##" if raw_acc == "x" else raw_acc
        if canon_acc == "n" and emit_courtesy_natural:
            acc_dsl = "n"
        elif canon_acc in ("#", "b", "##", "bb"):
            acc_dsl = canon_acc
        else:
            acc_dsl = ""
        suffix = NOTEHEAD_TO_URTEXT_SUFFIX.get(self.notehead, "")
        return f"{self.pitch_letter.upper()}{acc_dsl}{self.octave}:{dur_str}{suffix}"


@dataclass(frozen=True)
class MeasureColumn:
    """One vertical slot inside a measure holding alternative candidate hypotheses."""

    col: int
    candidates: Tuple[CandidateEvent, ...]


@dataclass
class BeamState:
    ticks: int | Fraction
    score_nats: float
    events: Tuple[CandidateEvent, ...] = ()
    last_pitch: Optional[int] = None
    last_voice: Optional[int] = None


@dataclass
class DecodeMeasureResult:
    staff_index: int
    measure_index: int
    voice_index: int
    events: List[Dict[str, object]]
    total_ticks: int
    expected_ticks: int
    meter_closed: bool
    cadenza_fallback: bool
    anacrusis_used: bool
    margin_nats: float
    effective_accidentals: List[str] = field(default_factory=list)
    courtesy_naturals: List[bool] = field(default_factory=list)


SWAP_PENALTY_DEFAULT = 1.25
SWAP_PENALTY_IN_SLUR = 0.35
SWAP_PENALTY_BARLINE = 0.15
SWAP_PENALTY_LATCH = 0.10


def _apply_voice_crossing_penalty(
    prev_state: BeamState,
    cand: CandidateEvent,
    cfg: WfstConfig,
    *,
    across_barline: bool = False,
    hold_count: int = 0,
) -> float:
    """Apply soft hysteresis penalty only when voices genuinely cross in pitch (matches omr_solver.mjs)."""
    if prev_state.last_voice is None or cand.is_rest or prev_state.last_pitch is None:
        return 0.0
    cur_pitch = cand.pitch_midi_approx()
    if cur_pitch is None or cand.voice_index == prev_state.last_voice:
        return 0.0
    # Canonical ordering: lower voice_index sits at >= pitch than higher voice_index
    crossed = (
        (cand.voice_index < prev_state.last_voice and cur_pitch < prev_state.last_pitch)
        or (cand.voice_index > prev_state.last_voice and cur_pitch > prev_state.last_pitch)
    )
    if not crossed:
        return 0.0
    if cand.in_slur and hold_count >= 2:
        return SWAP_PENALTY_LATCH
    if across_barline:
        return SWAP_PENALTY_BARLINE
    if cand.in_slur:
        return SWAP_PENALTY_IN_SLUR
    return float(cfg.voice_swap_penalty) if cfg.voice_swap_penalty >= 0.0 else SWAP_PENALTY_DEFAULT


def _decode_beam_slots(
    slots: Sequence[MeasureColumn],
    cfg: WfstConfig,
) -> List[BeamState]:
    """Run constrained beam=cfg.beam Viterbi across one measure's slots."""
    beam: List[BeamState] = [BeamState(ticks=0, score_nats=0.0)]
    for slot in slots:
        nxt: List[BeamState] = []
        for st in beam:
            for cand in slot.candidates:
                ex = cand.exact_ticks(cfg.ticks_per_whole)
                dt = int(ex.numerator) if ex.denominator == 1 else ex
                pen = _apply_voice_crossing_penalty(st, cand, cfg)
                pitch = cand.pitch_midi_approx() if not cand.is_rest else st.last_pitch
                nxt.append(
                    BeamState(
                        ticks=st.ticks + dt,
                        score_nats=st.score_nats + cand.log_prob - pen,
                        events=st.events + (cand,),
                        last_pitch=pitch,
                        last_voice=cand.voice_index,
                    )
                )
        if not nxt:
            break
        nxt.sort(key=lambda s: s.score_nats, reverse=True)
        beam = nxt[: cfg.beam]
    return beam


def resolve_measure_accidentals_with_flags(
    events: Sequence[CandidateEvent],
    key_sig_accidentals: Optional[Mapping[str, str]] = None,
) -> Tuple[List[str], List[bool]]:
    """Track in-measure accidental state + courtesy-natural cancel flags."""
    key_map = dict(key_sig_accidentals or {})
    active: Dict[Tuple[str, int], str] = {}
    resolved: List[str] = []
    courtesy_flags: List[bool] = []
    for ev in events:
        if ev.is_rest:
            resolved.append("")
            courtesy_flags.append(False)
            continue
        letter = ev.pitch_letter.upper()
        key = (letter, ev.octave)
        prev_eff = active.get(key, key_map.get(letter, ""))
        if ev.accidental == "n":
            cancels = prev_eff in ("#", "b", "##", "bb")
            active[key] = ""
            resolved.append("")
            courtesy_flags.append(cancels)
        elif ev.accidental in ("#", "b", "##", "bb", "x"):
            canon = "##" if ev.accidental == "x" else ev.accidental
            active[key] = canon
            resolved.append(canon)
            courtesy_flags.append(False)
        elif key in active:
            resolved.append(active[key])
            courtesy_flags.append(False)
        else:
            resolved.append(key_map.get(letter, ""))
            courtesy_flags.append(False)
    return resolved, courtesy_flags


def resolve_measure_accidentals(
    events: Sequence[CandidateEvent],
    key_sig_accidentals: Optional[Mapping[str, str]] = None,
) -> List[str]:
    """Track in-measure accidental state per ``(letter, octave)``, resetting at barline."""
    resolved, _ = resolve_measure_accidentals_with_flags(events, key_sig_accidentals)
    return resolved


def _is_full_bar_rest(events: Sequence[CandidateEvent]) -> bool:
    """Return True when a measure contains a sole whole rest (``r:1``)."""
    return (
        len(events) == 1
        and events[0].is_rest
        and events[0].base_dur == "1"
        and events[0].dot_count == 0
        and events[0].tuplet_ratio is None
    )


def check_closing_partial_complement(
    pickup_ticks: int, closing_ticks: int, expected_ticks: int
) -> bool:
    """True when an opening pickup and closing partial measure sum to one full bar."""
    return (
        0 < pickup_ticks < expected_ticks
        and 0 < closing_ticks < expected_ticks
        and (pickup_ticks + closing_ticks == expected_ticks)
    )


def decode_measure(
    slots: Sequence[MeasureColumn],
    *,
    staff_index: int = 0,
    measure_index: int = 0,
    voice_index: int = 0,
    meter: Tuple[int, int] = (4, 4),
    key_sig_accidentals: Optional[Mapping[str, str]] = None,
    config: Optional[WfstConfig] = None,
) -> DecodeMeasureResult:
    """Decode one measure with meter closure, r:1 exception, anacrusis, and tau guard."""
    cfg = config or WfstConfig()
    exp_ticks = measure_ticks(meter[0], meter[1], ticks_per_whole=cfg.ticks_per_whole)

    if not slots:
        return DecodeMeasureResult(
            staff_index=staff_index,
            measure_index=measure_index,
            voice_index=voice_index,
            events=[],
            total_ticks=0,
            expected_ticks=exp_ticks,
            meter_closed=False,
            cadenza_fallback=False,
            anacrusis_used=False,
            margin_nats=0.0,
        )

    beam = _decode_beam_slots(slots, cfg)
    unconstrained = beam[0]
    exact = [st for st in beam if st.ticks == exp_ticks or _is_full_bar_rest(st.events)]

    anacrusis_used = False
    cadenza_fallback = False
    meter_closed = False
    margin = 0.0

    is_full_bar_rest = _is_full_bar_rest(unconstrained.events)
    if is_full_bar_rest:
        chosen = unconstrained
        meter_closed = True
    elif measure_index == 0 and cfg.anacrusis_exempt and 0 < unconstrained.ticks < exp_ticks:
        chosen = unconstrained
        anacrusis_used = True
        meter_closed = True
    elif exact:
        best_exact = exact[0]
        margin = unconstrained.score_nats - best_exact.score_nats
        if margin <= cfg.tau_nats:
            chosen = best_exact
            meter_closed = True
        else:
            # Anti-reward-hacking: refuse to force a bad meter snap beyond tau nats
            chosen = unconstrained
            cadenza_fallback = True
            meter_closed = False
    else:
        chosen = unconstrained
        cadenza_fallback = True
        meter_closed = False

    eff_acc, courtesy = resolve_measure_accidentals_with_flags(
        chosen.events, key_sig_accidentals
    )
    rel_events: List[Dict[str, object]] = []
    for note_idx, (ev, acc, is_courtesy) in enumerate(zip(chosen.events, eff_acc, courtesy)):
        dsl_acc = "n" if is_courtesy else (acc if ev.accidental == "" else ev.accidental)
        rec: Dict[str, object] = {
            "staff_index": staff_index,
            "measure_index": measure_index,
            "voice_index": voice_index,
            "note_index_in_measure": note_idx,
            "base_dur": ev.base_dur,
            "dot_count": ev.dot_count,
            "tuplet_ratio": list(ev.tuplet_ratio) if ev.tuplet_ratio else None,
            "ticks": (int(_ex.numerator) if (_ex := ev.exact_ticks(cfg.ticks_per_whole)).denominator == 1 else str(_ex)),
            "is_rest": ev.is_rest,
            "pitch_letter": None if ev.is_rest else ev.pitch_letter.upper(),
            "octave": None if ev.is_rest else ev.octave,
            "written_accidental": ev.accidental,
            "effective_accidental": acc,
            "courtesy_natural": is_courtesy,
            "notehead": ev.notehead,
            "dsl_token": ev.dsl_token(
                effective_acc=dsl_acc,
                emit_courtesy_natural=is_courtesy,
            ),
        }
        assert_no_pixel_coords(rec)
        rel_events.append(rec)

    return DecodeMeasureResult(
        staff_index=staff_index,
        measure_index=measure_index,
        voice_index=voice_index,
        events=rel_events,
        total_ticks=int(chosen.ticks.numerator) if isinstance(chosen.ticks, Fraction) and chosen.ticks.denominator == 1 else chosen.ticks,
        expected_ticks=exp_ticks,
        meter_closed=meter_closed,
        cadenza_fallback=cadenza_fallback,
        anacrusis_used=anacrusis_used,
        margin_nats=margin,
        effective_accidentals=eff_acc,
        courtesy_naturals=courtesy,
    )


def shannon_entropy_nats(probs: Sequence[float]) -> float:
    """Compute Shannon entropy in nats over a discrete probability distribution."""
    total = sum(p for p in probs if p > 0.0)
    if total <= 0.0:
        return 0.0
    ent = 0.0
    for p in probs:
        if p > 0.0:
            q = p / total
            ent -= q * math.log(q)
    return ent


def find_zoom_windows(
    column_entropies: Sequence[float],
    *,
    threshold: float = 1.65,
    inner_core: int = ZOOM_INNER_CORE,
) -> List[int]:
    """Return center columns for Zoom Refiner patches covering high-entropy runs."""
    flagged = [i for i, h in enumerate(column_entropies) if h >= threshold]
    if not flagged:
        return []
    centers: List[int] = []
    span = max(1, 2 * inner_core)
    cur_start = flagged[0]
    cur_end = flagged[0]
    for col in flagged[1:]:
        if col <= cur_end + 1:
            cur_end = col
        else:
            if cur_end - cur_start <= span:
                centers.append((cur_start + cur_end) // 2)
            else:
                for c in range(cur_start + inner_core, cur_end + inner_core + 1, span):
                    centers.append(min(c, cur_end))
            cur_start = col
            cur_end = col
    if cur_end - cur_start <= span:
        centers.append((cur_start + cur_end) // 2)
    else:
        pos = cur_start + inner_core
        while pos < cur_end:
            centers.append(pos)
            pos += span
        if centers[-1] + inner_core < cur_end:
            centers.append(cur_end)
    return centers


def apply_zoom_refinement(
    base_events: Sequence[Mapping[str, object]],
    zoom_patches: Sequence[Tuple[int, Sequence[Mapping[str, object]]]],
    *,
    config: Optional[WfstConfig] = None,
) -> List[Dict[str, object]]:
    """Sequentially splice Module 4 Zoom patches and re-index ``note_index_in_measure``."""
    cfg = config or WfstConfig()
    merged = [dict(ev) for ev in base_events]
    for center, patch_events in zoom_patches:
        merged = splice_zoom_events(
            merged,
            patch_events,
            center,
            crop_radius=cfg.zoom_crop_radius,
            inner_core=cfg.zoom_inner_core,
        )
    # Recompute contiguous rest-safe note_index_in_measure per (staff_index, measure_index)
    counters: Dict[Tuple[int, int], int] = {}
    for ev in merged:
        if "note_index_in_measure" in ev or ("staff_index" in ev and "measure_index" in ev):
            key = (int(ev.get("staff_index", 0)), int(ev.get("measure_index", 0)))  # type: ignore[arg-type]
            idx = counters.get(key, 0)
            ev["note_index_in_measure"] = idx
            counters[key] = idx + 1
    return merged


def decode_system_to_dsl_measure(res: DecodeMeasureResult) -> str:
    """Emit one decoded measure's note tokens as an Urtext DSL snippet."""
    tokens = [str(ev["dsl_token"]) for ev in res.events]
    prefix = "@cadenza " if res.cadenza_fallback else ""
    return prefix + " ".join(tokens)
