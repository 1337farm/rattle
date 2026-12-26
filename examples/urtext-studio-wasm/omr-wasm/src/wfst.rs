//! Deterministic `26,880`-tick `u32` multi-voice WFST Viterbi decoder (`no_std`).
//!
//! Bit-exact mirror of `omr/omr64m_wfst.py` (Wave 2 consensus):
//! - `TICKS_PER_WHOLE = 26_880` (`LCM(256, 3, 5, 7)`), `u64` intermediates.
//! - Constrained stable-sorted Viterbi beam (`beam <= 8`).
//! - Opening `anacrusis_exempt` and full-bar rest (`r:1`) exception in any meter.
//! - Anti-reward-hacking `tau = 2.4 nats` cadenza fallback.
//! - Soft voice-crossing hysteresis penalty across barlines and slurs.
//! - In-measure accidental state with `0xFF` natural sentinel & courtesy flags.

pub const TICKS_PER_WHOLE: u32 = 26_880;
pub const MAX_BEAM: usize = 8;
pub const MAX_SLOTS_PER_MEASURE: usize = 128;

pub const CAND_FLAG_IS_REST: u8 = 1 << 0;
pub const CAND_FLAG_IN_SLUR: u8 = 1 << 1;

pub const RES_FLAG_METER_CLOSED: u32 = 1 << 0;
pub const RES_FLAG_CADENZA_FALLBACK: u32 = 1 << 1;
pub const RES_FLAG_ANACRUSIS_USED: u32 = 1 << 2;

pub const EFF_ACC_NONE: u8 = 0;
pub const EFF_ACC_SHARP: u8 = 1;
pub const EFF_ACC_FLAT: u8 = 2;
pub const EFF_ACC_NATURAL: u8 = 3;
pub const EFF_ACC_DOUBLE_SHARP: u8 = 4;
pub const EFF_ACC_DOUBLE_FLAT: u8 = 5;
pub const EFF_ACC_X: u8 = 6; // canonicalized to EFF_ACC_DOUBLE_SHARP

const ACTIVE_SENTINEL_NATURAL: u8 = 0xFF;

#[repr(u8)]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum BaseDur {
    Breve = 0, // Urtext '0' -> 2/1
    W1 = 1,
    W2 = 2,
    W4 = 3,
    W8 = 4,
    W16 = 5,
    W32 = 6,
    W64 = 7,
    W128 = 8,
}

impl BaseDur {
    #[inline]
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Breve),
            1 => Some(Self::W1),
            2 => Some(Self::W2),
            3 => Some(Self::W4),
            4 => Some(Self::W8),
            5 => Some(Self::W16),
            6 => Some(Self::W32),
            7 => Some(Self::W64),
            8 => Some(Self::W128),
            _ => None,
        }
    }

    #[inline]
    pub const fn ratio(self) -> (u64, u64) {
        match self {
            Self::Breve => (2, 1),
            Self::W1 => (1, 1),
            Self::W2 => (1, 2),
            Self::W4 => (1, 4),
            Self::W8 => (1, 8),
            Self::W16 => (1, 16),
            Self::W32 => (1, 32),
            Self::W64 => (1, 64),
            Self::W128 => (1, 128),
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct WfstConfig {
    pub ticks_per_whole: u32,
    pub beam: u32,
    pub anacrusis_exempt: u8,
    pub _pad: [u8; 3],
    pub zoom_crop_radius: u32,
    pub zoom_inner_core: u32,
    pub tau_nats: f64,
    pub voice_swap_penalty: f64,
    pub meter_mismatch_penalty: f64,
    pub zoom_entropy_threshold: f64,
}

impl WfstConfig {
    #[inline]
    pub const fn default_omr64m() -> Self {
        Self {
            ticks_per_whole: TICKS_PER_WHOLE,
            beam: 8,
            anacrusis_exempt: 1,
            _pad: [0; 3],
            zoom_crop_radius: 16,
            zoom_inner_core: 12,
            tau_nats: 2.4,
            voice_swap_penalty: SWAP_PENALTY_DEFAULT,
            meter_mismatch_penalty: 6.0,
            zoom_entropy_threshold: 1.65,
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct CandidateEvent {
    pub staff_index: u16,
    pub voice_index: u16,
    pub col: u32,
    pub base_dur: u8,
    pub dot_count: u8,
    pub pitch_letter: u8, // 0=C, 1=D, 2=E, 3=F, 4=G, 5=A, 6=B
    pub octave: i8,
    pub accidental: u8, // EFF_ACC_*
    pub notehead: u8,
    pub flags: u8, // CAND_FLAG_*
    pub _pad: u8,
    pub tuplet_num: u16, // 0 => none
    pub tuplet_den: u16, // 0 => none
    pub _pad2: u32,
    pub log_prob: f64,
}

impl CandidateEvent {
    #[inline]
    pub const fn is_rest(&self) -> bool {
        (self.flags & CAND_FLAG_IS_REST) != 0
    }

    #[inline]
    pub const fn in_slur(&self) -> bool {
        (self.flags & CAND_FLAG_IN_SLUR) != 0
    }

    #[inline]
    pub fn integer_ticks(&self, ticks_per_whole: u32) -> Option<u32> {
        let base = BaseDur::from_u8(self.base_dur)?;
        let (bn, bd) = base.ratio();
        let (dot_n, dot_d): (u64, u64) = match self.dot_count {
            0 => (1, 1),
            1 => (3, 2),
            2 => (7, 4),
            3 => (15, 8),
            _ => return None,
        };
        let (tup_n, tup_d): (u64, u64) = if self.tuplet_num == 0 && self.tuplet_den == 0 {
            (1, 1)
        } else if self.tuplet_num == 0 || self.tuplet_den == 0 {
            return None;
        } else {
            (self.tuplet_den as u64, self.tuplet_num as u64)
        };
        let num = bn.checked_mul(ticks_per_whole as u64)?.checked_mul(dot_n)?.checked_mul(tup_n)?;
        let den = bd.checked_mul(dot_d)?.checked_mul(tup_d)?;
        if den == 0 || num % den != 0 {
            return None;
        }
        let q = num / den;
        if q > u32::MAX as u64 {
            None
        } else {
            Some(q as u32)
        }
    }

    #[inline]
    pub fn pitch_midi_approx(&self) -> i16 {
        if self.is_rest() {
            return -1;
        }
        let semitone: i16 = match self.pitch_letter {
            0 => 0,
            1 => 2,
            2 => 4,
            3 => 5,
            4 => 7,
            5 => 9,
            6 => 11,
            _ => 0,
        };
        let acc: i16 = match self.accidental {
            EFF_ACC_SHARP => 1,
            EFF_ACC_FLAT => -1,
            EFF_ACC_DOUBLE_SHARP | EFF_ACC_X => 2,
            EFF_ACC_DOUBLE_FLAT => -2,
            _ => 0,
        };
        (self.octave as i16 + 1) * 12 + semitone + acc
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct DecodeMeasureResult {
    pub staff_index: u32,
    pub measure_index: u32,
    pub voice_index: u32,
    pub total_ticks: u32,
    pub expected_ticks: u32,
    pub event_count: u32,
    pub flags: u32,
    pub _pad: u32,
    pub margin_nats: f64,
}

#[derive(Copy, Clone)]
pub struct BeamState {
    pub ticks: u32,
    pub score_nats: f64,
    pub last_pitch: i16,
    pub last_voice: i32,
    pub len: u16,
    pub cand_indices: [u32; MAX_SLOTS_PER_MEASURE],
}

impl BeamState {
    const EMPTY: Self = Self {
        ticks: 0,
        score_nats: 0.0,
        last_pitch: -1,
        last_voice: -1,
        len: 0,
        cand_indices: [0; MAX_SLOTS_PER_MEASURE],
    };
}

#[inline]
pub fn measure_ticks(meter_num: u32, meter_den: u32, ticks_per_whole: u32) -> Option<u32> {
    if meter_num == 0 || meter_den == 0 {
        return None;
    }
    let num = (meter_num as u64).checked_mul(ticks_per_whole as u64)?;
    let den = meter_den as u64;
    if num % den != 0 {
        return None;
    }
    let q = num / den;
    if q > u32::MAX as u64 {
        None
    } else {
        Some(q as u32)
    }
}

#[inline]
fn is_full_bar_rest(cands: &[CandidateEvent], indices: &[u32]) -> bool {
    if indices.len() != 1 {
        return false;
    }
    let idx = indices[0] as usize;
    if idx >= cands.len() {
        return false;
    }
    let c = &cands[idx];
    c.is_rest() && c.base_dur == BaseDur::W1 as u8 && c.dot_count == 0 && c.tuplet_num == 0 && c.tuplet_den == 0
}

pub const SWAP_PENALTY_DEFAULT: f64 = 1.25;
pub const SWAP_PENALTY_IN_SLUR: f64 = 0.35;
pub const SWAP_PENALTY_BARLINE: f64 = 0.15;
pub const SWAP_PENALTY_LATCH: f64 = 0.10;

/// Soft hysteresis penalty only when voices genuinely cross in pitch (v18 parity).
#[inline]
fn voice_crossing_penalty(prev: &BeamState, cand: &CandidateEvent, cfg: &WfstConfig) -> f64 {
    if prev.last_voice < 0 || cand.is_rest() || prev.last_pitch < 0 {
        return 0.0;
    }
    let cv = cand.voice_index as i32;
    if cv == prev.last_voice {
        return 0.0;
    }
    let cur_pitch = cand.pitch_midi_approx();
    let crossed = (cv < prev.last_voice && cur_pitch < prev.last_pitch)
        || (cv > prev.last_voice && cur_pitch > prev.last_pitch);
    if !crossed {
        return 0.0;
    }
    if cand.in_slur() {
        SWAP_PENALTY_IN_SLUR
    } else if cfg.voice_swap_penalty.is_finite() && cfg.voice_swap_penalty >= 0.0 {
        cfg.voice_swap_penalty
    } else {
        SWAP_PENALTY_DEFAULT
    }
}

/// Resolve in-measure accidentals + courtesy-natural flags (parity with Python).
pub fn resolve_measure_accidentals(
    cands: &[CandidateEvent],
    indices: &[u32],
    key_sig: &[u8; 7],
    out_eff_acc: &mut [u8],
    out_courtesy: &mut [u8],
) {
    // 7 pitch letters x 12 octaves (clamped to 0..=11)
    let mut active = [0u8; 7 * 12];
    let n = indices.len().min(out_eff_acc.len()).min(out_courtesy.len());
    for i in 0..n {
        let cidx = indices[i] as usize;
        if cidx >= cands.len() {
            out_eff_acc[i] = EFF_ACC_NONE;
            out_courtesy[i] = 0;
            continue;
        }
        let c = &cands[cidx];
        if c.is_rest() {
            out_eff_acc[i] = EFF_ACC_NONE;
            out_courtesy[i] = 0;
            continue;
        }
        let letter = (c.pitch_letter as usize).min(6);
        let oct = c.octave.clamp(0, 11) as usize;
        let slot = letter * 12 + oct;
        let prev_eff = match active[slot] {
            0 => key_sig[letter],
            ACTIVE_SENTINEL_NATURAL => EFF_ACC_NONE,
            v => v,
        };
        match c.accidental {
            EFF_ACC_NATURAL => {
                let cancels = matches!(
                    prev_eff,
                    EFF_ACC_SHARP | EFF_ACC_FLAT | EFF_ACC_DOUBLE_SHARP | EFF_ACC_DOUBLE_FLAT
                );
                active[slot] = ACTIVE_SENTINEL_NATURAL;
                out_eff_acc[i] = EFF_ACC_NONE;
                out_courtesy[i] = if cancels { 1 } else { 0 };
            }
            EFF_ACC_SHARP | EFF_ACC_FLAT | EFF_ACC_DOUBLE_SHARP | EFF_ACC_DOUBLE_FLAT => {
                active[slot] = c.accidental;
                out_eff_acc[i] = c.accidental;
                out_courtesy[i] = 0;
            }
            EFF_ACC_X => {
                active[slot] = EFF_ACC_DOUBLE_SHARP;
                out_eff_acc[i] = EFF_ACC_DOUBLE_SHARP;
                out_courtesy[i] = 0;
            }
            _ => {
                out_eff_acc[i] = prev_eff;
                out_courtesy[i] = 0;
            }
        }
    }
}

/// Pure `no_std` decode of one measure into caller-provided buffers.
/// Returns `0` on success, negative error code on invalid input/overflow.
pub fn decode_measure_nostd(
    slot_offsets: &[u32], // length = num_slots + 1
    cands: &[CandidateEvent],
    staff_idx: u32,
    measure_idx: u32,
    voice_idx: u32,
    meter_num: u32,
    meter_den: u32,
    key_sig: &[u8; 7],
    cfg: &WfstConfig,
    out_res: &mut DecodeMeasureResult,
    out_indices: &mut [u32],
    out_eff_acc: &mut [u8],
    out_courtesy: &mut [u8],
) -> i32 {
    if !cfg.tau_nats.is_finite()
        || cfg.tau_nats < 0.0
        || !cfg.voice_swap_penalty.is_finite()
        || cfg.voice_swap_penalty < 0.0
        || !cfg.meter_mismatch_penalty.is_finite()
        || cfg.meter_mismatch_penalty < 0.0
    {
        return -1;
    }
    let exp_ticks = match measure_ticks(meter_num, meter_den, cfg.ticks_per_whole) {
        Some(v) => v,
        None => return -1,
    };
    if slot_offsets.len() < 2 {
        *out_res = DecodeMeasureResult {
            staff_index: staff_idx,
            measure_index: measure_idx,
            voice_index: voice_idx,
            total_ticks: 0,
            expected_ticks: exp_ticks,
            event_count: 0,
            flags: 0,
            _pad: 0,
            margin_nats: 0.0,
        };
        return 0;
    }
    let num_slots = slot_offsets.len() - 1;
    if num_slots > MAX_SLOTS_PER_MEASURE {
        return -2;
    }

    let beam_cap = (cfg.beam as usize).clamp(1, MAX_BEAM);
    let mut beam = [BeamState::EMPTY; MAX_BEAM];
    let mut beam_len: usize = 1;

    // Worst-case expansion buffer: keep top `beam_cap` via insertion sort (stable!).
    let mut next_beam = [BeamState::EMPTY; MAX_BEAM];

    for s in 0..num_slots {
        let lo = slot_offsets[s] as usize;
        let hi = slot_offsets[s + 1] as usize;
        if lo > hi || hi > cands.len() {
            return -1;
        }
        let mut next_len: usize = 0;

        for b in 0..beam_len {
            let st = &beam[b];
            for ci in lo..hi {
                let cand = &cands[ci];
                if !cand.log_prob.is_finite() {
                    return -1;
                }
                let dt = match cand.integer_ticks(cfg.ticks_per_whole) {
                    Some(v) => v,
                    None => return -1,
                };
                let new_ticks = match st.ticks.checked_add(dt) {
                    Some(v) => v,
                    None => return -2,
                };
                let pen = voice_crossing_penalty(st, cand, cfg);
                let new_score = (st.score_nats + cand.log_prob) - pen;
                if !new_score.is_finite() {
                    return -1;
                }
                let new_pitch = if cand.is_rest() {
                    st.last_pitch
                } else {
                    cand.pitch_midi_approx()
                };

                // Stable descending insertion into top-`beam_cap`
                let mut pos = next_len;
                while pos > 0 && new_score > next_beam[pos - 1].score_nats {
                    if pos < beam_cap {
                        next_beam[pos] = next_beam[pos - 1];
                    }
                    pos -= 1;
                }
                if pos < beam_cap {
                    let mut ns = *st;
                    ns.ticks = new_ticks;
                    ns.score_nats = new_score;
                    ns.last_pitch = new_pitch;
                    ns.last_voice = cand.voice_index as i32;
                    ns.cand_indices[ns.len as usize] = ci as u32;
                    ns.len += 1;
                    next_beam[pos] = ns;
                    if next_len < beam_cap {
                        next_len += 1;
                    }
                }
            }
        }
        if next_len == 0 {
            break;
        }
        beam[..next_len].copy_from_slice(&next_beam[..next_len]);
        beam_len = next_len;
    }

    let unconstrained = &beam[0];
    let mut exact_pos: Option<usize> = None;
    for b in 0..beam_len {
        let st = &beam[b];
        if st.ticks == exp_ticks || is_full_bar_rest(cands, &st.cand_indices[..st.len as usize]) {
            exact_pos = Some(b);
            break;
        }
    }

    let mut flags: u32 = 0;
    let mut margin: f64 = 0.0;
    let chosen: &BeamState;

    if is_full_bar_rest(cands, &unconstrained.cand_indices[..unconstrained.len as usize]) {
        chosen = unconstrained;
        flags |= RES_FLAG_METER_CLOSED;
    } else if measure_idx == 0
        && cfg.anacrusis_exempt != 0
        && unconstrained.ticks > 0
        && unconstrained.ticks < exp_ticks
    {
        chosen = unconstrained;
        flags |= RES_FLAG_ANACRUSIS_USED | RES_FLAG_METER_CLOSED;
    } else if let Some(ep) = exact_pos {
        let best_exact = &beam[ep];
        margin = unconstrained.score_nats - best_exact.score_nats;
        if margin <= cfg.tau_nats {
            chosen = best_exact;
            flags |= RES_FLAG_METER_CLOSED;
        } else {
            chosen = unconstrained;
            flags |= RES_FLAG_CADENZA_FALLBACK;
        }
    } else {
        chosen = unconstrained;
        flags |= RES_FLAG_CADENZA_FALLBACK;
    }

    let ev_len = chosen.len as usize;
    if out_indices.len() < ev_len || out_eff_acc.len() < ev_len || out_courtesy.len() < ev_len {
        return -2;
    }
    out_indices[..ev_len].copy_from_slice(&chosen.cand_indices[..ev_len]);
    resolve_measure_accidentals(
        cands,
        &out_indices[..ev_len],
        key_sig,
        &mut out_eff_acc[..ev_len],
        &mut out_courtesy[..ev_len],
    );

    *out_res = DecodeMeasureResult {
        staff_index: staff_idx,
        measure_index: measure_idx,
        voice_index: voice_idx,
        total_ticks: chosen.ticks,
        expected_ticks: exp_ticks,
        event_count: ev_len as u32,
        flags,
        _pad: 0,
        margin_nats: margin,
    };
    0
}

/// Pure `no_std` high-entropy Zoom window finder matching `omr64m_wfst.py`.
pub fn find_zoom_windows(
    entropies: &[f64],
    threshold: f64,
    inner_core: u32,
    out_centers: &mut [u32],
) -> usize {
    if !threshold.is_finite() || out_centers.is_empty() {
        return 0;
    }
    let span = inner_core.saturating_mul(2).max(1) as usize;
    let core = inner_core as usize;
    let mut out_len = 0usize;

    let mut in_run = false;
    let mut cur_start = 0usize;
    let mut cur_end = 0usize;

    for (i, &h) in entropies.iter().enumerate() {
        if h >= threshold {
            if !in_run {
                in_run = true;
                cur_start = i;
                cur_end = i;
            } else {
                cur_end = i;
            }
        } else if in_run {
            let mut c = cur_start + core;
            while c <= cur_end + core {
                if out_len >= out_centers.len() {
                    return out_len;
                }
                out_centers[out_len] = c.min(cur_end) as u32;
                out_len += 1;
                if cur_end - cur_start <= span {
                    out_centers[out_len - 1] = ((cur_start + cur_end) / 2) as u32;
                    break;
                }
                c += span;
            }
            in_run = false;
        }
    }

    if in_run && out_len < out_centers.len() {
        if cur_end - cur_start <= span {
            out_centers[out_len] = ((cur_start + cur_end) / 2) as u32;
            out_len += 1;
        } else {
            let mut pos = cur_start + core;
            while pos < cur_end && out_len < out_centers.len() {
                out_centers[out_len] = pos as u32;
                out_len += 1;
                pos += span;
            }
            if out_len > 0
                && (out_centers[out_len - 1] as usize) + core < cur_end
                && out_len < out_centers.len()
            {
                out_centers[out_len] = cur_end as u32;
                out_len += 1;
            }
        }
    }

    out_len
}

// Compile-time #[repr(C)] ABI layout invariants (cross-checked in OmrMemory.antt)
const _: () = assert!(core::mem::size_of::<WfstConfig>() == 56);
const _: () = assert!(core::mem::align_of::<WfstConfig>() == 8);
const _: () = assert!(core::mem::size_of::<CandidateEvent>() == 32);
const _: () = assert!(core::mem::align_of::<CandidateEvent>() == 8);
const _: () = assert!(core::mem::size_of::<DecodeMeasureResult>() == 40);
const _: () = assert!(core::mem::align_of::<DecodeMeasureResult>() == 8);
