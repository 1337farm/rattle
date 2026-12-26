"""Executable specification, memory verifier, and schema constants for OMR-64M (v14).

This module is the single source of truth bridging ``omr_pipeline.py`` (v13)
and the future pure-Rust ``wasm32-unknown-unknown +simd128`` ``omr-wasm`` crate.
Zero third-party dependencies (stdlib only) so both Python tests and codegen
scripts can import it directly.
"""

from __future__ import annotations

from dataclasses import dataclass
from fractions import Fraction
import math
import re
from typing import Dict, List, Mapping, Sequence, Tuple

# ---------------------------------------------------------------------------
# 1. Hardware, alignment, and hard-cap invariants
# ---------------------------------------------------------------------------

ARTIFACT_NAME = "urtext-omr-64m-int8"
HARD_CAP_BYTES = 64_000_000  # 64.00 MB decimal cap across Shard A + Shard B
SIMD_ALIGNMENT = 16  # i8x16 / 128-bit lane alignment
VALID_HIDDEN_DIMS: Tuple[int, ...] = (96, 144, 192, 384, 512, 1024, 1536, 2048)

ARENA_CONVNEXT_INT8_CAP_BYTES = 16_000_000  # 16 MB decimal target
ZOOM_CROP_RADIUS = 16  # Context half-width: [t - 16 .. t + 16]
ZOOM_INNER_CORE = 12   # Accepted splice half-width: [t - 12 .. t + 12]
MAX_NATIVE_STAVES = 4

# Regex guarding against pixel-coordinate leakage into relational .urtext output
PIXEL_LEAK_RE = re.compile(
    r"\b(?:px|pixel|x_px|y_px|bbox|left_px|top_px|width_px|height_px)\b",
    re.IGNORECASE,
)


def assert_simd128_aligned(shape: Sequence[int], *, dim_index: int = -1) -> None:
    """Verify the target channel/hidden dimension is a multiple of 16 bytes."""
    if not shape:
        raise ValueError("shape must be non-empty")
    d = int(shape[dim_index])
    if d <= 0 or d % SIMD_ALIGNMENT != 0:
        raise ValueError(
            f"dimension {d} in shape {tuple(shape)} is not {SIMD_ALIGNMENT}-byte SIMD128 aligned"
        )


def _assert_no_pixel_value(v: object) -> None:
    """Iteratively verify a value tree carries zero pixel-coordinate keys or strings."""
    worklist: list[object] = [v]
    while worklist:
        cur = worklist.pop()
        if isinstance(cur, str):
            if PIXEL_LEAK_RE.search(cur):
                raise ValueError(f"forbidden pixel-coordinate value in relational event: {cur!r}")
        elif isinstance(cur, Mapping):
            for key, val in cur.items():
                if PIXEL_LEAK_RE.search(str(key)):
                    raise ValueError(f"forbidden pixel-coordinate key in relational event: {key!r}")
                worklist.append(val)
        elif isinstance(cur, (list, tuple)):
            worklist.extend(cur)


def assert_no_pixel_coords(record: Mapping[str, object]) -> None:
    """Ensure a relational .urtext event mapping carries zero pixel coordinates."""
    _assert_no_pixel_value(record)


# ---------------------------------------------------------------------------
# 2. Audited module rollup & arithmetic verifier
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class ModuleSpec:
    name: str
    shard: str  # "A" or "B"
    total_params: int
    int8_weights: int
    fp32_params_and_scales: int
    reported_bytes: int

    @property
    def computed_bytes(self) -> int:
        return self.int8_weights + 4 * self.fp32_params_and_scales


OMR64M_MODULES: Tuple[ModuleSpec, ...] = (
    ModuleSpec(
        name="m1_anisotropic_convnext_trunk",
        shard="A",
        total_params=13_350_112,
        int8_weights=13_308_512,
        fp32_params_and_scales=67_840,
        reported_bytes=13_579_872,
    ),
    ModuleSpec(
        name="m2_axial_window_rope_transformer",
        shard="A",
        total_params=31_523_840,
        int8_weights=31_457_280,
        fp32_params_and_scales=112_640,
        reported_bytes=31_907_840,
    ),
    ModuleSpec(
        name="m3_factorized_4voice_and_text_heads",
        shard="A",
        total_params=8_215_632,
        int8_weights=8_189_952,
        fp32_params_and_scales=39_840,
        reported_bytes=8_349_312,
    ),
    ModuleSpec(
        name="m4_zoom_cross_attention_refiner",
        shard="B",
        total_params=9_757_584,
        int8_weights=9_713_664,
        fp32_params_and_scales=64_800,
        reported_bytes=9_972_864,
    ),
)

# Verified rollup constants matching OMR_64M_SPEC.md Section 2
EXPECTED_TOTAL_PARAMS = 62_847_168
EXPECTED_INT8_WEIGHTS = 62_669_408
EXPECTED_FP32_PARAMS_AND_SCALES = 285_120
EXPECTED_SERIALIZED_BYTES = 63_809_888
EXPECTED_FP32_PARAMS = EXPECTED_TOTAL_PARAMS - EXPECTED_INT8_WEIGHTS  # 177,760
EXPECTED_PER_CHANNEL_SCALES = (
    EXPECTED_FP32_PARAMS_AND_SCALES - EXPECTED_FP32_PARAMS  # 107,360
)


def verify_module_rollup(modules: Sequence[ModuleSpec] = OMR64M_MODULES) -> Dict[str, int]:
    """Verify exact param counts, shard totals, and <64 MB serialized cap."""
    total_params = 0
    int8_weights = 0
    fp32_and_scales = 0
    shard_bytes: Dict[str, int] = {"A": 0, "B": 0}

    for mod in modules:
        if mod.computed_bytes != mod.reported_bytes:
            raise ValueError(
                f"{mod.name}: computed {mod.computed_bytes} B != reported {mod.reported_bytes} B"
            )
        if mod.int8_weights > mod.total_params:
            raise ValueError(f"{mod.name}: int8_weights exceeds total_params")
        total_params += mod.total_params
        int8_weights += mod.int8_weights
        fp32_and_scales += mod.fp32_params_and_scales
        shard_bytes[mod.shard] = shard_bytes.get(mod.shard, 0) + mod.computed_bytes

    total_bytes = int8_weights + 4 * fp32_and_scales
    if total_bytes >= HARD_CAP_BYTES:
        raise ValueError(f"serialized size {total_bytes} B exceeds {HARD_CAP_BYTES} B cap")

    return {
        "total_params": total_params,
        "int8_weights": int8_weights,
        "fp32_params": total_params - int8_weights,
        "per_channel_scales": fp32_and_scales - (total_params - int8_weights),
        "fp32_params_and_scales": fp32_and_scales,
        "shard_a_bytes": shard_bytes["A"],
        "shard_b_bytes": shard_bytes["B"],
        "total_bytes": total_bytes,
        "header_headroom_bytes": HARD_CAP_BYTES - total_bytes,
    }


def estimate_convnext_strip_arena_bytes(
    *,
    num_staves: int,
    strip_cols: int = 128,
    halo_cols: int = 3,
    pw1_dtype_bytes: int = 1,
) -> Dict[str, int]:
    """Compute Stage 1-3 tiled ConvNeXt ping-pong + pw1 scratch bytes.

    Because spatial height H halves whenever channel count C doubles across
    Stages 1-3, C * H_s is constant per stage (C=96, H=64*S -> 6144*S per column).
    """
    if num_staves < 1:
        raise ValueError("num_staves must be >= 1")
    if strip_cols < 16 or strip_cols % SIMD_ALIGNMENT != 0:
        raise ValueError("strip_cols must be a positive multiple of 16")
    eff_w = strip_cols + 2 * halo_cols
    c_times_h = 96 * (64 * num_staves)  # Stage 1: C=96, H=128*S/2 = 64*S
    ping_pong_bytes = 2 * c_times_h * eff_w  # INT8 input/output buffers
    pw1_bytes = (4 * c_times_h) * strip_cols * pw1_dtype_bytes
    total = ping_pong_bytes + pw1_bytes
    return {
        "eff_strip_cols": eff_w,
        "ping_pong_bytes": ping_pong_bytes,
        "pw1_bytes": pw1_bytes,
        "total_scratch_bytes": total,
    }


def recommend_strip_cols(num_staves: int) -> int:
    """Return the largest SIMD128-aligned strip width keeping INT8 arena <= 16 MB."""
    for strip_w in (128, 96, 64, 48, 32, 16):
        arena = estimate_convnext_strip_arena_bytes(
            num_staves=num_staves, strip_cols=strip_w, halo_cols=3, pw1_dtype_bytes=1
        )
        if arena["total_scratch_bytes"] <= ARENA_CONVNEXT_INT8_CAP_BYTES:
            return strip_w
    raise ValueError(f"no strip width keeps num_staves={num_staves} within 16 MB arena")


def estimate_system_macs_m1_m3(num_staves: int = 2, width_px: int = 2048) -> Dict[str, int]:
    """Estimate ConvNeXt (3,3,6,2) + 10x Axial-Window Transformer + Head MACs."""
    if num_staves < 1 or width_px % 4 != 0:
        raise ValueError("num_staves >= 1 and width_px divisible by 4 required")
    h = 128 * num_staves
    # Module 1 stages: (blocks, C, H_s, W_s)
    m1_stages = [
        (3, 96, h // 2, width_px // 2),    # (2,2) stem -> 128S x 1024
        (3, 192, h // 4, width_px // 2),   # (2,1) anisotropic -> 64S x 1024
        (6, 384, h // 8, width_px // 4),   # (2,2) -> 32S x 512
        (2, 512, h // 16, width_px // 4),  # (2,1) anisotropic -> 16S x 512
    ]
    m1_macs = 0
    for blocks, c, hs, ws in m1_stages:
        per_block = hs * ws * (49 * c + 8 * c * c)
        m1_macs += blocks * per_block

    # Module 2: 10 layers, d=512, tokens T = (8 * S) * (width_px / 4)
    d = 512
    t_cols = width_px // 4
    rows = 8 * num_staves
    tokens = rows * t_cols
    m2_proj_macs = 10 * tokens * (4 * d * d + 2 * d * (4 * d))
    # Attention: 5 odd [rows*32], 4 even [1*128], 1 global [1*t_cols]
    odd_macs = 5 * (rows * 32) * (t_cols // 32) * (rows * 32) * d * 2
    even_macs = 4 * (rows * (t_cols // 128)) * 128 * 128 * d * 2
    l10_macs = 1 * rows * t_cols * t_cols * d * 2
    m2_attn_macs = odd_macs + even_macs + l10_macs
    m2_macs = m2_proj_macs + m2_attn_macs

    # Module 3 lower bound: linear weights applied per column T
    m3_macs = 8_189_952 * t_cols
    return {
        "m1_macs": m1_macs,
        "m2_proj_macs": m2_proj_macs,
        "m2_attn_macs": m2_attn_macs,
        "m2_macs": m2_macs,
        "m3_macs": m3_macs,
        "total_macs": m1_macs + m2_macs + m3_macs,
    }


def split_orchestral_bands(
    total_staves: int, *, max_band_staves: int = MAX_NATIVE_STAVES, overlap: int = 1
) -> List[Tuple[int, int]]:
    """Split scores with S > 4 into overlapping [start, end) staff bands."""
    if total_staves < 1:
        raise ValueError("total_staves must be >= 1")
    if total_staves <= max_band_staves:
        return [(0, total_staves)]
    if overlap >= max_band_staves:
        raise ValueError("overlap must be < max_band_staves")
    step = max_band_staves - overlap
    bands: List[Tuple[int, int]] = []
    start = 0
    while start < total_staves:
        end = min(total_staves, start + max_band_staves)
        bands.append((start, end))
        if end == total_staves:
            break
        start += step
    return bands


# ---------------------------------------------------------------------------
# 3. 144-dim factorized schema & 03_parser.js compatibility mappings
# ---------------------------------------------------------------------------

SCHEMA_DIM = 144
HEAD_SLICES: Dict[str, Tuple[int, int]] = {
    "pitch": (0, 52),               # 52 dims: pitch slots + rest + blank
    "head_clef_bar": (52, 70),      # 18 dims: noteheads, clefs, barlines
    "dur_beam_dot_tup": (70, 86),   # 16 dims: base dur, dots, beams, tuplet flag
    "acc_stem": (86, 98),           # 12 dims: #, b, n, ##, bb, stem dir, grace
    "chord_art_orn": (98, 126),     # 28 dims: chord intervals + articulations/ornaments
    "span_anchors": (126, 144),     # 18 dims: tie, slur, hairpin, 8va, pedal, volta
}

# Verified exact mapping from notehead classes to 03_parser.js articulation suffixes
NOTEHEAD_TO_URTEXT_SUFFIX: Dict[str, str] = {
    "normal": "",
    "diamond": "!diamond",
    "xhead": "!xhead",
    "slash": "!rslash",
    "tri": "!tri",
    "sq": "!sq",
}

# 12 clefs supported by web/src/js/03_parser.js:286
URTEXT_CLEFS: Tuple[str, ...] = (
    "treble",
    "bass",
    "tenor",
    "alto",
    "soprano",
    "mezzo",
    "baritone",
    "treble8va",
    "treble8vb",
    "bass8vb",
    "perc",
    "perc1",
)

# 31 canonical articulation/ornament tokens in 03_parser.js:437-438
URTEXT_CANONICAL_ARTICULATIONS: Tuple[str, ...] = (
    "stac", "port", "acc", "ten", "marc", "ferm", "arp", "tr", "mord", "turn",
    "trem1", "trem2", "trem3", "harm", "up", "down", "open", "plus", "xhead",
    "brk", "tri", "rslash", "lv", "rtie", "diamond", "sq", "arpUp", "arpDown",
    "snap", "sferm", "lferm",
)[:31]  # Exact tuple preserved from 03_parser.js

# Expanded dynamics accepted by 03_parser.js & OMR-64M score-text CTC ligatures
URTEXT_DYNAMIC_LIGATURES: Tuple[str, ...] = (
    "ppp", "pp", "p", "mp", "mf", "f", "ff", "fff",
    "sf", "sfz", "sfp", "fp", "rf", "rfz", "fz", "sffz",
)

SCORE_TEXT_VOCAB_SIZE = 192


def build_score_text_vocab() -> Tuple[str, ...]:
    """Build deterministic 192-token CTC vocabulary for score-text OCR streams."""
    vocab: List[str] = ["<blank>", "<unk>", " "]
    # ASCII printable letters, digits, common score punctuation
    for code in range(ord("A"), ord("Z") + 1):
        vocab.append(chr(code))
    for code in range(ord("a"), ord("z") + 1):
        vocab.append(chr(code))
    for ch in "0123456789.,:;!?'-()/[]+=#&\"":
        vocab.append(ch)
    # Dynamic & expression ligatures
    for dyn in URTEXT_DYNAMIC_LIGATURES:
        vocab.append(f"<{dyn}>")
    for tok in (
        "<cresc>", "<decresc>", "<dim>", "<rit>", "<accel>", "<a_tempo>",
        "<legato>", "<espr>", "<dolce>", "<cantabile>", "<marcato>",
        "<ped>", "<ped*>", "<uc>", "<tc>", "<sost>", "<8va>", "<8vb>",
        "<15ma>", "<15mb>", "<8end>", "<D.C.>", "<D.S.>", "<Fine>", "<Coda>",
        "<Segno>", "<sim>", "<subito>", "<molto>", "<poco>", "<piu>", "<meno>",
        "<non>", "<troppo>", "<ma>", "<con>", "<moto>", "<brio>", "<fuoco>",
        "<grazia>", "<vivace>", "<allegro>", "<andante>", "<adagio>", "<largo>",
        "<presto>", "<moderato>", "<lento>", "<rubato>", "<tutti>", "<solo>",
        "<divisi>", "<unis>", "<pizz>", "<arco>", "<arco_sim>", "<muta>",
        "<sord>", "<senza>", "<ord>", "<sul>", "<pont>", "<tasto>", "<loco>", "<cut>",
    ):
        if len(vocab) < SCORE_TEXT_VOCAB_SIZE:
            vocab.append(tok)
    while len(vocab) < SCORE_TEXT_VOCAB_SIZE:
        vocab.append(f"<res_{len(vocab)}>")
    return tuple(vocab[:SCORE_TEXT_VOCAB_SIZE])


SCORE_TEXT_VOCAB_192: Tuple[str, ...] = build_score_text_vocab()


# ---------------------------------------------------------------------------
# 4. Exact tick resolution (Agent A fix: 26,880 ticks/whole in u32)
# ---------------------------------------------------------------------------

LEGACY_TICKS_PER_WHOLE = 6_720   # LCM(64, 3, 5, 7) — misses 32.., 64., 64.., 128*
TICKS_PER_WHOLE = 26_880         # LCM(256, 3, 5, 7) — exact through 128th + 32.. + 64..

# Base durations mapped to denominator (0 => breve = 2 wholes)
BASE_DURATION_FRACTIONS: Dict[str, Fraction] = {
    "0": Fraction(2, 1),     # Urtext breve syntax is '0' (NOT 'b')
    "1": Fraction(1, 1),
    "2": Fraction(1, 2),
    "4": Fraction(1, 4),
    "8": Fraction(1, 8),
    "16": Fraction(1, 16),
    "32": Fraction(1, 32),
    "64": Fraction(1, 64),
    "128": Fraction(1, 128),
}


def duration_fraction(
    base_dur: str,
    dot_count: int = 0,
    tuplet_ratio: Tuple[int, int] | None = None,
) -> Fraction:
    """Return exact fraction of a whole note for any duration/dots/tuplet."""
    if base_dur not in BASE_DURATION_FRACTIONS:
        raise ValueError(f"unsupported base duration: {base_dur!r}")
    if dot_count not in (0, 1, 2, 3):
        raise ValueError(f"dot_count must be 0, 1, 2, or 3; got {dot_count}")
    frac = BASE_DURATION_FRACTIONS[base_dur]
    if dot_count == 1:
        frac *= Fraction(3, 2)
    elif dot_count == 2:
        frac *= Fraction(7, 4)
    elif dot_count == 3:
        frac *= Fraction(15, 8)
    if tuplet_ratio is not None:
        num, den = tuplet_ratio
        if num <= 0 or den <= 0:
            raise ValueError(f"invalid tuplet ratio: {tuplet_ratio}")
        frac *= Fraction(den, num)
    return frac


def duration_exact_ticks(
    base_dur: str,
    dot_count: int = 0,
    tuplet_ratio: Tuple[int, int] | None = None,
    *,
    ticks_per_whole: int = TICKS_PER_WHOLE,
) -> int | Fraction:
    """Return exact integer ticks when divisible, else exact Fraction (for 9:8, 11:8, 13:8 tuplets)."""
    ticks = duration_fraction(base_dur, dot_count, tuplet_ratio) * ticks_per_whole
    return int(ticks.numerator) if ticks.denominator == 1 else ticks


def duration_to_ticks(
    base_dur: str,
    dot_count: int = 0,
    tuplet_ratio: Tuple[int, int] | None = None,
    *,
    ticks_per_whole: int = TICKS_PER_WHOLE,
) -> int:
    """Convert duration to exact integer ticks; raises if non-integer."""
    ticks = duration_fraction(base_dur, dot_count, tuplet_ratio) * ticks_per_whole
    if ticks.denominator != 1:
        raise ValueError(
            f"duration ({base_dur}, dots={dot_count}, tuplet={tuplet_ratio}) "
            f"is non-integer ({ticks}) at ticks_per_whole={ticks_per_whole}"
        )
    return int(ticks.numerator)


def measure_ticks(
    numerator: int, denominator: int, *, ticks_per_whole: int = TICKS_PER_WHOLE
) -> int:
    """Return exact integer ticks in one measure of ``numerator / denominator``."""
    if numerator <= 0 or denominator <= 0:
        raise ValueError(f"invalid meter {numerator}/{denominator}")
    ticks = Fraction(numerator, denominator) * ticks_per_whole
    if ticks.denominator != 1:
        raise ValueError(f"meter {numerator}/{denominator} non-integer at {ticks_per_whole}")
    return int(ticks.numerator)


def build_dur_to_ticks_table(
    *, ticks_per_whole: int = TICKS_PER_WHOLE
) -> Dict[str, int]:
    """Build exact integer lookup table mirroring Urtext DUR_MAP keys."""
    table: Dict[str, int] = {}
    for base in BASE_DURATION_FRACTIONS:
        for dots, suffix in ((0, ""), (1, "."), (2, ".."), (3, "...")):
            val = duration_fraction(base, dots) * ticks_per_whole
            if val.denominator == 1:
                table[f"{base}{suffix}"] = int(val.numerator)
        if base in ("1", "2", "4", "8", "16", "32", "64"):
            t_val = duration_fraction(base, 0, (3, 2)) * ticks_per_whole
            if t_val.denominator == 1:
                table[f"{base}t"] = int(t_val.numerator)
    return table


DUR_TO_TICKS: Dict[str, int] = build_dur_to_ticks_table(ticks_per_whole=TICKS_PER_WHOLE)


# ---------------------------------------------------------------------------
# 5. Module 4 Zoom inner-core splice helper ([t-12..t+12] inside [t-16..t+16])
# ---------------------------------------------------------------------------


def splice_zoom_events(
    base_events: Sequence[Mapping[str, object]],
    zoom_events: Sequence[Mapping[str, object]],
    center_col: int,
    *,
    crop_radius: int = ZOOM_CROP_RADIUS,
    inner_core: int = ZOOM_INNER_CORE,
    col_key: str = "col",
) -> List[Dict[str, object]]:
    """Replace base events inside ``[center-inner, center+inner]`` with Zoom events.

    Events produced by Module 4 on the boundary ring ``(inner, crop_radius]`` are
    strictly discarded to prevent double-emitting noteheads straddling crop edges.
    """
    if inner_core > crop_radius or inner_core < 0:
        raise ValueError("require 0 <= inner_core <= crop_radius")
    lo = center_col - inner_core
    hi = center_col + inner_core

    accepted_zoom: List[Dict[str, object]] = []
    for ev in zoom_events:
        col = int(ev[col_key])  # type: ignore[arg-type]
        if lo <= col <= hi:
            accepted_zoom.append(dict(ev))

    kept: List[Dict[str, object]] = []
    for ev in base_events:
        col = int(ev[col_key])  # type: ignore[arg-type]
        if lo <= col <= hi:
            continue
        # v18 parity: +-1 column boundary dedup guard matching omr_solver.mjs
        if abs(col - lo) <= 1 or abs(col - hi) <= 1:
            is_dup = any(
                int(z.get("staff_index", 0)) == int(ev.get("staff_index", 0))  # type: ignore[arg-type]
                and int(z.get("voice_index", 0)) == int(ev.get("voice_index", 0))  # type: ignore[arg-type]
                and z.get("pitch") == ev.get("pitch")
                and ev.get("pitch") is not None
                and abs(int(z[col_key]) - col) <= 1  # type: ignore[arg-type]
                for z in accepted_zoom
            )
            if is_dup:
                continue
        kept.append(dict(ev))

    merged = kept + accepted_zoom
    merged.sort(
        key=lambda e: (
            int(e.get("staff_index", 0)),  # type: ignore[arg-type]
            int(e.get("measure_index", 0)),  # type: ignore[arg-type]
            int(e[col_key]),  # type: ignore[arg-type]
            int(e.get("voice_index", 0)),  # type: ignore[arg-type]
            str(e.get("pitch", "")),
        )
    )
    return merged


# ---------------------------------------------------------------------------
# 6. CLI self-audit
# ---------------------------------------------------------------------------

if __name__ == "__main__":
    rollup = verify_module_rollup()
    macs_s2 = estimate_system_macs_m1_m3(num_staves=2, width_px=2048)
    macs_s4 = estimate_system_macs_m1_m3(num_staves=4, width_px=2048)
    print(f"{ARTIFACT_NAME} verified:")
    print(f"  Params:   {rollup['total_params']:,} ({rollup['int8_weights']:,} INT8 + {rollup['fp32_params_and_scales']:,} FP32+scales)")
    print(f"  Bytes:    {rollup['total_bytes']:,} B (Shard A={rollup['shard_a_bytes']:,}, Shard B={rollup['shard_b_bytes']:,}, headroom={rollup['header_headroom_bytes']:,} B)")
    print(f"  S=2 strip={recommend_strip_cols(2)} cols | S=2 M1-M3 MACs={macs_s2['total_macs']/1e9:.2f} GMACs")
    print(f"  S=4 strip={recommend_strip_cols(4)} cols | S=4 M1-M3 MACs={macs_s4['total_macs']/1e9:.2f} GMACs")
    print(f"  Ticks/whole: {TICKS_PER_WHOLE} ({len(DUR_TO_TICKS)} exact keys) | Vocab: {len(SCORE_TEXT_VOCAB_192)}")
    assert math.isfinite(macs_s2["total_macs"])
