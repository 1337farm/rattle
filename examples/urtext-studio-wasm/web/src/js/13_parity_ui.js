  // === PARITY MATRIX VIEWER (Live JSON + Embedded Offline Fallback) ===
  const PARITY_MATRIX_FALLBACK = {"_attribution": {"author": "Daniel White", "handle": "1337farm", "repository": "https://github.com/1337farm/rattle", "branch": "feat/wasm-target", "license": "LicenseRef-DanielWhite-Mandatory-Attribution-1.0", "scope": "Layered work only; does not apply to preexisting base Rattle code (Apache-2.0).", "notice": "Mandatory attribution to Daniel White (1337farm) is required for any human, AI, machine, or automated reading, processing, transformation, rolling, laundering, or research consumption of this code, tooling, data, files, text, or bytes. See LICENSE-ATTRIBUTION.md."}, "targets": ["Elaine Gould, Behind Bars (core common-practice + extended chapters)", "LilyPond v2.26 Input Regression Test Suite (collated-files.html)"], "automated_cdp_status": {"scores": 202, "presets": 6, "lab_scenarios": 196, "widths": [390, 768, 1024], "transpositions": [-5, 0, 5], "total_matrix_runs": 1818, "dom_assertions": 66, "internal_logic_tests": 44, "anti_cheat_verifier": "check_anti_cheat.mjs (static + 150 fuzz across 16 families w/ getBBox overflow check + 24 metamorphic + deterministic idempotency)", "master_runner": "run_all_done.mjs (14-layer certification gate emitting parity_report.json)", "visual_quality_gate": "check_visual_quality.mjs (35 live headless Chrome SVG getBBox scenarios)"}, "categories": [{"domain": "Clefs & mid-bar changes", "lp_ref": "clef-*.ly", "gould": "p.16", "status": "covered", "tests": ["gould_midbar_clef_change", "lp_clef_triple_switch", "lp_cue_clef_switch", "ext_rest_clef_key_change"]}, {"domain": "Beams & steep leaps", "lp_ref": "beam-*.ly", "gould": "p.22-29", "status": "covered", "tests": ["lp_beam_steep_leaps", "lp_beam_rest_breaks", "rapid_16th_slur_artic"]}, {"domain": "Dotted rhythms & chords", "lp_ref": "dot-column-*.ly", "gould": "p.49", "status": "covered", "tests": ["gould_dotted_chord_stack", "lp_multivoice_dotted_collision"]}, {"domain": "Ties (single, chord, cross-bar)", "lp_ref": "tie-*.ly", "gould": "p.65", "status": "covered", "tests": ["gould_ties_chords_barline", "gould_cross_bar_slur_ties", "lp_tie_chord_dense"]}, {"domain": "Accidentals (courtesy, double, cautionary, microtonal)", "lp_ref": "accidental-*.ly", "gould": "p.80-88", "status": "covered", "tests": ["gould_courtesy_barline_acc", "gould_double_accidentals", "gould_cautionary_parens", "lp_accidental_octave_cancellation", "lp_accidental_teaching", "ext_microtonal_quartertones"]}, {"domain": "Key signatures & cancellations", "lp_ref": "key-signature-*.ly", "gould": "p.89-91", "status": "covered", "tests": ["extreme_keysig_7flats", "gould_midscore_keychange", "lp_key_change_cancellation", "lp_all_keys_enharmonic_stress"]}, {"domain": "Dynamics, hairpins & expressive spanners", "lp_ref": "dynamic-*.ly", "gould": "p.102-108", "status": "covered", "tests": ["grand_hairpin_corridor", "lp_dynamics_hairpin_stack", "lp_dynamic_spanner_mix"]}, {"domain": "Slurs & phrasing", "lp_ref": "slur-*.ly", "gould": "p.111", "status": "covered", "tests": ["slur_vs_tempo", "long_cross_system_slur", "lp_slur_broken_long"]}, {"domain": "Articulations & ornaments", "lp_ref": "script-*.ly, ornament-*.ly", "gould": "p.115-150", "status": "covered", "tests": ["lp_articulation_stacking", "gould_ornaments_trill_mord", "lp_ornament_chain"]}, {"domain": "Arpeggios & glissandi", "lp_ref": "arpeggio-*.ly, glissando-*.ly", "gould": "p.131, 203", "status": "covered", "tests": ["gould_arpeggio_acc_collision", "lp_arpeggio_extreme_chord", "gould_glissando_lines"]}, {"domain": "Rests, MMR & polyphonic dodge", "lp_ref": "rest-*.ly, multi-measure-rest-*.ly", "gould": "p.161-167", "status": "covered", "tests": ["rest_midpoint_44", "gould_poly_rest_dodge", "gould_mmr_fermata_rest", "lp_rest_collision_poly"]}, {"domain": "Barlines, repeats & voltas", "lp_ref": "bar-line-*.ly, repeat-volta.ly", "gould": "p.172, 232", "status": "covered", "tests": ["gould_volta_repeats", "lp_repeat_volta_open_end", "gould_dashed_barlines", "lp_fermata_bar_repeat"]}, {"domain": "Time signatures (simple, compound, common/cut, odd)", "lp_ref": "time-signature-*.ly", "gould": "p.178-179", "status": "covered", "tests": ["gould_midbar_timesig", "lp_time_sig_common_cut"]}, {"domain": "Breath, caesura, grace notes, tuplets, tremolos", "lp_ref": "breathing-sign.ly, grace-*.ly, tuplet-*.ly, tremolo-*.ly", "gould": "p.190-226", "status": "covered", "tests": ["gould_breath_caesura", "lp_breath_caesura_grand", "gould_grace_notes_slur", "lp_extreme_tuplet_grace_mix", "lp_tuplet_bracket_mixed", "gould_tremolo_slashes", "lp_tremolo_chord_variety"]}, {"domain": "Navigation, rehearsal, ottava & pedal", "lp_ref": "ottava-*.ly, piano-pedal.ly", "gould": "p.236, 319, 344", "status": "covered", "tests": ["gould_segno_coda_nav", "gould_rehearsal_marks", "gould_ottava_8va_8vb", "lp_poly_pedal_ottava_wrap", "gould_pedal_markings"]}, {"domain": "Guitar TAB & barre brackets", "lp_ref": "tablature-*.ly, barre-bracket.ly", "gould": "p.376-377", "status": "covered", "tests": ["guitar_tab_hairpin", "lp_guitar_tab_capo_extreme", "beyond_guitar_barre"]}, {"domain": "Figured bass (Baroque)", "lp_ref": "figured-bass-*.ly", "gould": "p.390-392", "status": "covered", "tests": ["ext_figured_bass_baroque", "lp_figured_bass_alt"]}, {"domain": "Strings, bowings, lyrics, chords, cues, X-heads", "lp_ref": "script-bowing.ly, lyric-*.ly, chord-names*.ly, cue-*.ly, note-head-cross.ly", "gould": "p.405-573", "status": "covered", "tests": ["beyond_bowing_strings", "gould_lyrics_vocal", "ext_chord_symbols_leadsheet", "ext_leadsheet_transpose_check", "lp_chord_name_slash_flats", "ext_orchestral_cue_notes", "lp_cue_clef_switch", "beyond_cross_noteheads"]}, {"domain": "Spanners (pedal bracket, trill spanner, cresc/dim line, non-rolled chord bracket)", "lp_ref": "piano-pedal-bracket.ly, trill-spanner.ly, dynamic-text-spanner.ly, arpeggio-bracket.ly", "gould": "p.104, 131, 136, 319", "status": "covered", "tests": ["w12_pedal_line_bracket", "w12_trill_spanner", "w12_cresc_dim_spanner", "w12_nonrolled_bracket", "w12_combined_spanners", "w12_96score_milestone"]}, {"domain": "Cross-staff beaming, feathered beams & pedal change notches", "lp_ref": "beam-cross-staff.ly, beam-feather.ly, piano-pedal-bracket.ly", "gould": "p.22, 309-312, 319", "status": "covered", "tests": ["w13_cross_staff_beam", "w13_feathered_beams", "w13_pedal_change_notch", "w13_100score_milestone"]}, {"domain": "Wave 14 LP/Gould edge-case stress suite (cross-staff up, concave beams, 16th stubs, dense 2nds, melisma, grace-barline, ottava wrap, tuplet streaks, poly unisons, tremolos, microtonal stack)", "lp_ref": "beam-cross-staff.ly, beam-concave.ly, beam-subdivide.ly, accidental-placement.ly, lyric-melisma.ly, grace-bar-line.ly, ottava-broken.ly, tuplet-number-omit.ly, collision-merge-differently-headed.ly, tremolo-single-stem.ly, accidental-microtonal.ly", "gould": "p.24, 28, 47, 81, 96, 190, 198, 225, 344, 434", "status": "covered", "tests": ["w14_lp_beam_cross_staff_up", "w14_lp_beam_concave_flat", "w14_lp_beam_16th_isolated_stub", "w14_lp_accidental_chord_2nd", "w14_lp_lyric_melisma_tie", "w14_lp_grace_before_barline", "w14_lp_ottava_cross_bar", "w14_lp_tuplet_streak_courtesy", "w14_lp_poly_unison_seconds", "w14_lp_stem_tremolo_beams", "w14_lp_microtonal_acc_stack", "w14_lp_grand_stress_112"]}, {"domain": "Wave 15 complete in-scope parity sweep (irregular/compound meters, TAB+barre, cues, 16-bar multipage wrap, MMR chains, full D.S./Coda roadmap, chord ties+slurs, glissandi, harmonics/bowing, chromatic figured bass, jazz lead sheet, hairpins+spanners, ornaments, dashed bars & 128-score capstone)", "lp_ref": "time-signature-odd.ly, beam-compound.ly, tablature-capo-barre.ly, cue-transpose.ly, page-breaking-systems.ly, multi-measure-rest-length.ly, repeat-segno-coda.ly, slur-tie-chord.ly, glissando-clef.ly, string-harmonics-bowing.ly, figured-bass-alterations.ly, chord-names-jazz.ly, dynamic-hairpin-textspan.ly, ornament-trill-mordent-turn.ly, bar-line-dashed-fermata.ly", "gould": "p.104, 111, 136, 154, 167, 172, 178, 203, 232-239, 376, 391, 405, 483, 571, 623", "status": "covered", "tests": ["w15_lp_meter_irregular_54_78", "w15_lp_meter_compound_68_98", "w15_lp_guitar_tab_capo_barre", "w15_lp_cue_note_transpose", "w15_lp_multipage_wrap_stress", "w15_lp_mmr_multi_bar_rests", "w15_lp_repeat_volta_ds_coda", "w15_lp_slur_nested_ties_chords", "w15_lp_glissando_chords_clef", "w15_lp_harmonics_bowing_strings", "w15_lp_figured_bass_chromatics", "w15_lp_leadsheet_slash_minor", "w15_lp_dynamics_hairpin_textspan", "w15_lp_ornaments_trill_chain", "w15_lp_barlines_dashed_fermata", "w15_lp_128score_grand_parity"]}, {"domain": "Wave 16 deep metric beaming engine & cross-staff 16th secondary beams", "lp_ref": "beam-compound.ly, beam-subdivide.ly, beam-cross-staff.ly", "gould": "p.153-179, 311", "status": "covered", "tests": ["w16_lp_compound_vs_simple_beams", "w16_lp_xstaff_16th_arpeggio"]}, {"domain": "Wave 17: Alto C-clef, 32nd/64th beams & flags, double dots, breves, arbitrary bracketed tuplets", "lp_ref": "clef-alto.ly, beam-subdivide.ly, dot-double.ly, breve.ly, tuplet-bracket.ly", "gould": "p.8, 25, 28, 93, 152, 156, 199", "status": "covered", "tests": ["w17_alto_clef_viola", "w17_clef_treble_alto_tenor_bass", "w17_32nd_beamed_subdiv", "w17_64th_flagged_beamed", "w17_double_dotted_rhythm", "w17_breve_alla_breve", "w17_quintuplet_bracket", "w17_septuplet_cadenza", "w17_nested_tuplet_32nd", "w17_alto_double_dot_32nd"]}, {"domain": "Wave 18: Percussion (5-line & 1-line, triangle/slash heads, sticking), multi-pass voltas, laissez vibrer", "lp_ref": "drum-staff.ly, rhythmic-staff.ly, laissez-vibrer-tie.ly, repeat-volta-multi.ly", "gould": "p.150, 234, 280, 284, 629", "status": "covered", "tests": ["w18_perc_5line_kit", "w18_perc_1line_snare", "w18_rhythm_slashes_comp", "w18_laissez_vibrer_harp", "w18_multipass_volta", "w18_perc_tuplet_rolls", "w18_triangle_cymbal_lv", "w18_slash_volta_leadsheet"]}, {"domain": "Wave 19: Guitar fretboard chord grids, Salzedo harp pedal diagrams, piano una corda / tre corde / sostenuto", "lp_ref": "fret-diagrams.ly, harp-pedal.ly, piano-pedal-una-corda.ly", "gould": "p.331, 351, 376", "status": "covered", "tests": ["w19_guitar_chord_grids", "w19_harp_pedal_diagrams", "w19_piano_uc_tc_sost", "w19_guitar_grid_tab_barre", "w19_harp_enharmonic_bisbigl", "w19_piano_sost_xstaff", "w19_guitar_grid_rslash", "w19_piano_ped_all_three", "w19_viola_harp_duo_clef", "w19_158score_capstone"]}, {"domain": "Wave 20: Multi-staff orchestral scores (3-staff & 4-staff brackets, per-staff clefs/key-sigs, part labels, SATB)", "lp_ref": "system-start-bracket.ly, choir-staff.ly, staff-group.ly, instrument-name.ly", "gould": "p.423, 517", "status": "covered", "tests": ["w20_string_quartet_haydn", "w20_satb_choral_open", "w20_piano_trio_3staff", "w20_woodwind_quartet_4staff", "w20_brass_quartet_fanfare", "w20_orch_perc_trio", "w20_quartet_repeats_volta", "w20_166score_orch_capstone", "violin_bassoon_duo"]}, {"domain": "Wave 21: Adapted internal-logic, parser, transposition algebra, geometry/skyline, Rattle WASM/MIDI & SVG-backend suite", "lp_ref": "midi/*.ly, abc2ly/*.abc, other/*.ly, parser/scheme invariants", "gould": "Engine & playback invariants", "status": "covered", "tests": ["run_internal_tests.mjs (44/44 tests across parser, pitch, geometry, midi_wasm, svg_backend, architecture)"]}, {"domain": "Core repertoire, Gould baseline regressions & extended-scope presets", "lp_ref": "bach/mozart/beethoven/tarrega, accidentals, ledger-line, polyphony, harmonics", "gould": "p.3-120, 299-360", "status": "covered", "tests": ["bach_prelude", "beethoven_moonlight", "beyond_contemporary_etude", "beyond_full_80_milestone", "chord_cluster_accidentals", "dense_accidentals", "ext_extended_scope_showcase", "extreme_ledger_leaps", "extreme_poly_corridor_squeeze", "gould_fingering_digits", "gould_flags_artic_slur", "gould_full_parity_etude", "gould_grand_master_parity", "gould_harmonics_diamond", "gould_ledger_accidental", "gould_ultimate_regression", "mozart_k545", "multi_system_meas_num", "petzold_minuet_g", "poly_ledger_artic", "slanted_triplet_slur", "tarrega_lagrima"]}, {"domain": "Wave 23: Sub-brackets, inner braces, V2b 4-voice polyphony, treble8va/bass8vb/soprano clefs, 15ma/15mb, @wgliss, @mrep", "lp_ref": "system-start-bracket.ly, ottava.ly, glissando-zigzag.ly, percent-repeat.ly, clef-soprano.ly", "gould": "p.7, 30, 319, 323, 517", "status": "covered", "tests": ["w23_176score_master_capstone", "w23_bach_4voice_fugue_v2b", "w23_contrabass_8vb", "w23_ottava_15ma_15mb", "w23_percent_measure_repeat", "w23_piano_trio_groups", "w23_piccolo_treble8va", "w23_quartet_subbracket", "w23_soprano_c_clef", "w23_wavy_glissando"]}, {"domain": "Wave 25: Mezzo-soprano & baritone C-clefs, @mrep2 double-bar repeat, diamond/square noteheads, sostenuto/una corda", "lp_ref": "clef-mezzo.ly, clef-baritone.ly, percent-repeat-double.ly, note-head-style.ly", "gould": "p.7, 232, 323, 351", "status": "covered", "tests": ["w25_184_master_capstone", "w25_baritone_clef", "w25_diamond_harmonics", "w25_full_c_clef_family", "w25_mezzo_c_clef", "w25_sostenuto_una_corda", "w25_square_noteheads", "w25_two_bar_mrep2"]}, {"domain": "Wave 27: Sparse-feature coverage reinforcement (treble8va, bass8vb, baritone, 15mb, V2b, @mrep, @mrep2, diamond/square heads)", "lp_ref": "clef-treble-8.ly, clef-bass-8.ly, clef-baritone.ly, ottava-15mb.ly, percent-repeat.ly, note-head-style.ly", "gould": "p.7, 30, 232, 323, 517", "status": "covered", "tests": ["w27_piccolo_15mb_duo", "w27_baritone_4voice_fugue", "w27_treble8va_mrep_etude", "w27_bass8vb_mrep2_study", "w27_v2b_15mb_keyboard", "w27_190_master_capstone"]}, {"domain": "Wave 28: Gould Ch.16 percussion mallets & changeover boxes, Ch.17 3-verse stacked lyrics & vocal elisions, Ch.20 aleatoric frame boxes", "lp_ref": "percussion-mallets.ly, lyrics-multi-stanza.ly, lyrics-elision.ly, aleatoric-box.ly", "gould": "p.289, 291, 446, Ch.20", "status": "covered", "tests": ["w28_perc_mallet_pictograms", "w28_perc_changeover_box", "w28_vocal_3verse_hymn", "w28_vocal_elision_italian", "w28_aleatoric_frame_box", "w28_196_master_capstone"]}, {"domain": "Wave 29: Gould 100% — Ch.10 nested tuplets, Ch.14 harp enharmonics, Ch.19 divisi/unis & transposing parts, Ch.20 time brackets & V.S. turn cues", "lp_ref": "tuplet-nest.ly, harp-pedal.ly, divisi.ly, transposition.ly, time-bracket.ly", "gould": "p.206, 351, 488, 512, 521, 643", "status": "covered", "tests": ["w29_ch10_nested_tuplets", "w29_ch14_harp_reflow_enh", "w29_ch19_divisi_transpose", "w29_ch20_time_bracket_vs"]}, {"domain": "Wave 30: LilyPond v2.26 articulations (rtie, arpUp/arpDown, snap, sferm, lferm) & full 69-bar Moonlight Mvt I", "lp_ref": "repeat-tie.ly, arpeggio-arrow-*.ly, articulation-*.ly, fermata-*.ly", "gould": "p.114, p.128, p.131, p.190", "status": "covered", "tests": ["w30_lp226_articulations", "beethoven_moonlight"]}, {"domain": "Explicitly out-of-scope LilyPond-only historical & Guile/Scheme internals", "lp_ref": "gregorian, mensural, kievan, guile-scheme-macros", "gould": "N/A", "status": "out_of_scope", "notes": "Pre-1600 Gregorian/mensural/Kievan neume notation and LilyPond Guile-Scheme interpreter macros are outside modern common-practice Urtext engraving scope."}]};
  let parityMatrixData = PARITY_MATRIX_FALLBACK;
  let parityMatrixFilter = 'all';
  let parityMatrixQuery = '';

  let _matrixTargetMap = null;
  function getMatrixTargetMap() {
    if (_matrixTargetMap) return _matrixTargetMap;
    const map = new Map();
    if (typeof PRESET_SCORES !== 'undefined' && PRESET_SCORES) {
      for (const [k, v] of Object.entries(PRESET_SCORES)) {
        map.set(k, { kind: 'preset', item: v });
      }
    }
    if (typeof ENGRAVER_LAB_SCENARIOS !== 'undefined' && Array.isArray(ENGRAVER_LAB_SCENARIOS)) {
      for (const sc of ENGRAVER_LAB_SCENARIOS) {
        if (sc && sc.id && !map.has(sc.id)) {
          map.set(sc.id, { kind: 'lab', item: sc });
        }
      }
    }
    _matrixTargetMap = map;
    return map;
  }

  function findMatrixTarget(testId) {
    return getMatrixTargetMap().get(testId) || null;
  }

  function renderParityMatrix() {
    const list = $('mx-list');
    if (!list || !parityMatrixData) return;
    const cats = parityMatrixData.categories || [];
    const st = parityMatrixData.automated_cdp_status || {};
    const coveredCount = cats.filter(c => c.status === 'covered').length;
    const inScopeCount = cats.filter(c => c.status !== 'out_of_scope').length;
    if ($('mx-kpi-cats')) $('mx-kpi-cats').textContent = `${coveredCount}/${inScopeCount}`;
    if ($('mx-kpi-scores')) $('mx-kpi-scores').textContent = String(st.scores || '—');
    if ($('mx-kpi-runs')) $('mx-kpi-runs').textContent = st.total_matrix_runs ? st.total_matrix_runs.toLocaleString() : '—';

    const q = parityMatrixQuery.trim().toLowerCase();
    const filtered = cats.filter(c => {
      if (parityMatrixFilter !== 'all' && c.status !== parityMatrixFilter) return false;
      if (!q) return true;
      const hay = `${c.domain} ${c.lp_ref || ''} ${c.gould || ''} ${(c.tests || []).join(' ')}`.toLowerCase();
      return hay.includes(q);
    });

    if ($('mx-count-line')) {
      const totalTests = filtered.reduce((acc, c) => acc + (c.tests ? c.tests.length : 0), 0);
      $('mx-count-line').textContent = `Showing ${filtered.length} of ${cats.length} categories · ${totalTests} linked test refs · ${st.internal_logic_tests || 44} internal tests`;
    }

    const frag = document.createDocumentFragment();
    for (const c of filtered) {
      const card = document.createElement('div');
      card.className = 'mx-card';
      const status = c.status || 'covered';
      const head = document.createElement('div');
      head.className = 'mx-head';
      const title = document.createElement('div');
      title.className = 'mx-title';
      title.textContent = c.domain;
      const badge = document.createElement('span');
      badge.className = `mx-badge ${status}`;
      badge.textContent = status.replace(/_/g, ' ');
      head.appendChild(title);
      head.appendChild(badge);
      card.appendChild(head);

      const refs = document.createElement('div');
      refs.className = 'mx-refs';
      const parts = [];
      if (c.lp_ref) parts.push(`LP: ${c.lp_ref}`);
      if (c.gould) parts.push(`Gould: ${c.gould}`);
      refs.textContent = parts.join(' · ') || '—';
      card.appendChild(refs);

      if (Array.isArray(c.tests) && c.tests.length > 0) {
        const testsWrap = document.createElement('div');
        testsWrap.className = 'mx-tests';
        for (const tid of c.tests) {
          const target = findMatrixTarget(tid);
          const chip = document.createElement('button');
          chip.className = target ? 'mx-chip' : 'mx-chip missing';
          chip.textContent = tid;
          if (target) {
            chip.title = `Load ${target.kind}: ${tid}`;
            chip.addEventListener('click', () => {
              const _mxT0 = performance.now();
              state.activePart = 'all';
              state.selectedNote = null;
              if (window.UrtextSynth && typeof window.UrtextSynth.clearPartOverrides === 'function') {
                window.UrtextSynth.clearPartOverrides();
              }
              state.fullDsl = target.item.dsl;
              syncPartDropdown(target.item.dsl);
              if (target.kind === 'preset' && typeof loadPreset === 'function' && PRESET_SCORES[tid]) {
                if ($('score-select')) $('score-select').value = tid;
                loadPreset(tid);
              } else {
                state.presetId = target.item.id;
                state.dsl = target.item.dsl;
                state.transpose = 0;
                state.currentPage = 0;
                if ($('tr-val')) $('tr-val').textContent = '0';
                if ($('dsl-editor')) $('dsl-editor').value = target.item.dsl;
                reEngrave();
              }
              showToast(`Loaded ${tid} (${(performance.now() - _mxT0).toFixed(1)} ms)`);
            });
          }
          testsWrap.appendChild(chip);
        }
        card.appendChild(testsWrap);
      }
      frag.appendChild(card);
    }
    list.replaceChildren(frag);
  }

  async function loadParityMatrixLive() {
    const pill = $('mx-source-pill');
    if (location.protocol === 'http:' || location.protocol === 'https:') {
      try {
        const res = await fetch('./parity_matrix.json', { cache: 'no-store' });
        if (res.ok) {
          const data = await res.json();
          if (data && Array.isArray(data.categories)) {
            parityMatrixData = data;
            if (pill) {
              pill.textContent = 'Live JSON';
              pill.className = 'wasm-pill';
            }
            renderParityMatrix();
            return;
          }
        }
      } catch (_) {}
    }
    parityMatrixData = PARITY_MATRIX_FALLBACK;
    if (pill) {
      pill.textContent = 'Embedded';
      pill.className = 'wasm-pill';
    }
    renderParityMatrix();
  }

  if ($('mx-search')) {
    $('mx-search').addEventListener('input', (e) => {
      parityMatrixQuery = e.target.value || '';
      renderParityMatrix();
    });
  }
  if ($('mx-filters')) {
    $('mx-filters').addEventListener('click', (e) => {
      const btn = e.target && typeof e.target.closest === 'function' ? e.target.closest('button[data-mx-status]') : null;
      if (!btn) return;
      parityMatrixFilter = btn.dataset.mxStatus;
      $('mx-filters').querySelectorAll('button[data-mx-status]').forEach(b => b.classList.remove('active'));
      btn.classList.add('active');
      renderParityMatrix();
    });
  }
  if ($('btn-mx-refresh')) {
    $('btn-mx-refresh').addEventListener('click', () => loadParityMatrixLive());
  }
  renderParityMatrix();
  loadParityMatrixLive();

  window.__urtextLoadDsl = (nextDsl, toastMsg) => {
    state.activePart = 'all';
    state.fullDsl = nextDsl;
    state.selectedNote = null;
    applyDslWithUndo(nextDsl, toastMsg);
    if (typeof syncPartDropdown === 'function') syncPartDropdown(nextDsl);
  };

})();

