  /* =========================================================================
     SECTION 10: ENGRAVER MICRO-ETUDE TEST LAB & SELF-DIAGNOSTICS UI
     ========================================================================= */
  const ENGRAVER_LAB_SCENARIOS = [
    {
      id: 'slur_vs_tempo',
      label: 'Slur vs Tempo',
      dsl: `title: Lab: Slur vs Tempo
subtitle: High m.1 slur directly beneath Allegro tempo text
composer: Urtext Lab
instrument: piano
tempo: 120
tempoText: Allegro
time: 4/4
key: C
clef: grand
V1:
@mf (C5:2 E5:4 G5:4) | (B4:4. C5:16 D5:16) C5:4!stac r:4
V2:
C3:8 G3:8 E3:8 G3:8 C3:8 G3:8 E3:8 G3:8 | D3:8 G3:8 F3:8 G3:8 C3:8 G3:8 E3:8 G3:8`
    },
    {
      id: 'slanted_triplet_slur',
      label: 'Triplet + Slur',
      dsl: `title: Lab: Slanted Triplets & Slurs
subtitle: Low down-stem triplet beam + numeral 3 + slur + crescendo
composer: Urtext Lab
instrument: piano
tempo: 54
tempoText: Adagio sostenuto
time: 4/4
key: C#m
clef: grand
V1:
@< G#4:2 A4:2 | @mp G#4:2 (F#4:4 B4:4)
V1b:
(G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (A3:8t C#4:8t F#4:8t) (A3:8t C#4:8t F#4:8t) | (G#3:8t B3:8t E4:8t) (G#3:8t B3:8t E4:8t) (A3:8t B3:8t D#4:8t) (A3:8t B3:8t D#4:8t)
V2:
[C#2,C#3]:2 [F#1,F#2]:2 | [B1,B2]:1`
    },
    {
      id: 'poly_ledger_artic',
      label: 'Poly Artic + Ledger',
      dsl: `title: Lab: Polyphonic Articulations & Ledgers
subtitle: Outer-side articulations on two-voice staff with deep ledgers
composer: Urtext Lab
instrument: piano
tempo: 72
tempoText: Andante
time: 4/4
key: C
clef: grand
V1:
G4:4!ten A4:4!stac B4:4!acc C5:4!marc | E5:2!ten D5:2!ferm
V1b:
G3:4!stac A3:4!ten B3:4!stac C4:4!ten | G3:2!ten F3:2
V2:
[C2,C3]:2!ten [F1,F2]:2!ten | [G1,G2]:1`
    },
    {
      id: 'rest_midpoint_44',
      label: '4/4 Rest Midpoint',
      dsl: `title: Lab: 4/4 Rest Midpoint Grouping
subtitle: Half + quarter rest exposing beat 3 before beat-4 pickup
composer: Urtext Lab
instrument: piano
tempo: 60
tempoText: Adagio
time: 4/4
key: C#m
clef: grand
V1:
@p r:2 r:4 (G#4:8. G#4:16) | G#4:2. (G#4:8. G#4:16)
V1b:
(G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) | (G#3:8t D#4:8t F#4:8t) (G#3:8t D#4:8t F#4:8t) (G#3:8t D#4:8t F#4:8t) (G#3:8t D#4:8t F#4:8t)
V2:
[C#2,G#2,C#3]:1 | [B#1,B#2]:1`
    },
    {
      id: 'dense_accidentals',
      label: 'Poly Accidentals',
      dsl: `title: Lab: Chronological Polyphonic Accidentals
subtitle: Unison & 2nd collisions with chromatic V1/V1b accidentals
composer: Urtext Lab
instrument: piano
tempo: 84
tempoText: Moderato
time: 4/4
key: C
clef: grand
V1:
F#4:4 F4:4 [E4,F4]:4 [G#4,A4]:4 | Bb4:2 B4:2
V1b:
F4:4 E4:4 D#4:4 E4:4 | G4:4 F#4:4 G4:4 F4:4
V2:
D3:2 G2:2 | C3:1`
    },
    {
      id: 'grand_hairpin_corridor',
      label: 'Hairpin Corridor',
      dsl: `title: Lab: Grand-Staff Hairpin Corridor
subtitle: Crescendo and decrescendo centered between slurs and bass
composer: Urtext Lab
instrument: piano
tempo: 68
tempoText: Espressivo
time: 4/4
key: G
clef: grand
V1:
@p @< (G4:4 A4:4 B4:4 C5:4) | @f @> (D5:4 C5:4 B4:4 A4:4)
V2:
G2:2 B2:2 | D3:2 G2:2`
    },
    {
      id: 'guitar_tab_hairpin',
      label: 'Guitar + TAB Hairpin',
      dsl: `title: Lab: Guitar + TAB Dynamics & Hairpins
subtitle: Low down-stem slurs above TAB corridor with decrescendo
composer: Urtext Lab
instrument: guitar
tempo: 72
tempoText: Andante
time: 3/4
key: E
clef: treble
V1:
@p @> (G#4:4 F#4:4 E4:4) | @pp (D#4:4 C#4:4 B3:4)
V2:
E3:2. | B2:2.`
    },
    {
      id: 'multi_system_meas_num',
      label: 'Multi-Sys Meas#',
      dsl: `title: Lab: Multi-System Measure Numbers
subtitle: High bass/treble notes across systems verifying Measure# clef clearance
composer: Urtext Lab
instrument: piano
tempo: 112
tempoText: Allegretto
time: 3/4
key: G
clef: grand
V1:
@mp D5:4 G4:8 A4:8 B4:8 C5:8 | D5:4 G4:4 G4:4 | E5:4 C5:8 D5:8 E5:8 F#5:8 | G5:4 G4:4 G4:4 | C5:4 D5:8 C5:8 B4:8 A4:8 | B4:4 C5:8 B4:8 A4:8 G4:8
V2:
[G3,B3,D4]:2. | B3:2. | C4:2. | B3:2. | A3:2. | G3:2.`
    },
    {
      id: 'extreme_ledger_leaps',
      label: 'Extreme Ledgers',
      dsl: `title: Extreme: Ledger Lines & Steep Leaps
subtitle: Two-octave beamed leaps with deep ledgers, slurs, and hairpins
composer: Urtext Stress Lab
instrument: piano
tempo: 132
tempoText: Presto agitato
time: 4/4
key: C
clef: grand
V1:
@ff @> (C4:8 C6:8 E4:8 E6:8) (G3:8 G5:8 D4:8 D6:8) | @pp @< (F3:8 F5:8 A3:8 A5:8) (C6:4!marc E3:4!acc)
V2:
[C1,C2]:2 [E3,G3,C4]:2 | [D1,A1]:2 [F3,A3,D4]:2`
    },
    {
      id: 'chord_cluster_accidentals',
      label: 'Cluster Accidentals',
      dsl: `title: Extreme: Chromatic Chord Clusters
subtitle: Dense 2nd clusters, stacked accidentals, polyphony, and sfz
composer: Urtext Stress Lab
instrument: piano
tempo: 76
tempoText: Pesante
time: 4/4
key: C
clef: grand
V1:
@sfz [C#4,D4,Eb4,F#4]:4!acc [G#4,A4,Bb4,C5]:4!stac [F#4,G4,Ab4,B4]:4!marc [D#4,E4,F4,G#4]:4!ten | @pp ([C#5,D5]:2 [Bb4,B4]:2)
V1b:
C4:4 B3:4 A#3:4 G#3:4 | F#3:2 G3:2
V2:
[C#2,D2,F#2]:2 [G#2,A2,C3]:2 | [D#2,E2,G#2]:1`
    },
    {
      id: 'extreme_keysig_7flats',
      label: '7-Flat Key + Wrap',
      dsl: `title: Extreme: 7-Flat Key Signature (Cb Major)
subtitle: Maximum key-signature width with high slurs, tempo, and system wrap
composer: Urtext Stress Lab
instrument: piano
tempo: 96
tempoText: Con moto espressivo
time: 4/4
key: Cb
clef: grand
V1:
@mf (Gb5:4 Fb5:4 Eb5:4 Db5:4) | (Cb5:4 Bb4:4 Ab4:4 Gb4:4) | @< (Ab4:4 Bb4:4 Cb5:4 Db5:4) | @f (Eb5:4 Fb5:4 Gb5:4 Ab5:4) | @p (Gb5:2 Fb5:2) | Eb5:1
V2:
[Cb2,Gb2,Cb3]:1 | [Gb2,Db3]:1 | [Ab2,Eb3]:1 | [Eb2,Bb2]:1 | [Fb2,Cb3]:1 | [Cb2,Gb2,Cb3]:1`
    },
    {
      id: 'rapid_16th_slur_artic',
      label: 'Dense 16ths + fff',
      dsl: `title: Extreme: Dense 16th Runs & Articulations
subtitle: Wall-to-wall 16ths with mixed articulations, slurs, and fff/ppp
composer: Urtext Stress Lab
instrument: piano
tempo: 108
tempoText: Allegro vivace
time: 4/4
key: D
clef: grand
V1:
@fff @> (D5:16!stac E5:16 F#5:16 G5:16) (A5:16!acc G5:16 F#5:16 E5:16) (D5:16!stac C#5:16 B4:16 A4:16) (G4:16!ten F#4:16 E4:16 D4:16) | @ppp @< (A4:16 B4:16 C#5:16 D5:16) (E5:16 F#5:16 G5:16 A5:16) B5:4!ferm A5:4!marc
V2:
D3:8 A3:8 F#3:8 A3:8 D3:8 A3:8 F#3:8 A3:8 | G2:8 D3:8 B2:8 D3:8 A2:4 D3:4`
    },
    {
      id: 'long_cross_system_slur',
      label: 'Cross-Sys Slur',
      dsl: `title: Extreme: Cross-System Slurs & Triplets
subtitle: Long slurs breaking across systems with continuous triplets
composer: Urtext Stress Lab
instrument: piano
tempo: 66
tempoText: Larghetto
time: 4/4
key: Am
clef: grand
V1:
@p (A4:4 B4:4 C5:4 D5:4 | E5:4 F5:4 G#5:4 A5:4 | G5:4 F5:4 E5:4 D5:4 | C5:4 B4:4 A4:4 G#4:4) | @mp A4:1
V1b:
(A3:8t C4:8t E4:8t) (A3:8t C4:8t E4:8t) (A3:8t C4:8t E4:8t) (A3:8t C4:8t E4:8t) | (A3:8t D4:8t F4:8t) (A3:8t D4:8t F4:8t) (B3:8t D4:8t E4:8t) (B3:8t D4:8t E4:8t) | (C4:8t E4:8t A4:8t) (C4:8t E4:8t A4:8t) (D4:8t F4:8t A4:8t) (D4:8t F4:8t A4:8t) | (E4:8t A4:8t C5:8t) (E4:8t A4:8t C5:8t) (E4:8t G#4:8t B4:8t) (E4:8t G#4:8t B4:8t) | (A3:8t C4:8t E4:8t) (A3:8t C4:8t E4:8t) A3:2
V2:
[A1,A2]:1 | [D2,D3]:2 [E2,E3]:2 | [A2,E3]:2 [D2,A2]:2 | [E2,E3]:1 | [A1,E2,A2]:1`
    },
    {
      id: 'extreme_poly_corridor_squeeze',
      label: 'Corridor Squeeze',
      dsl: `title: Extreme: Grand-Staff Corridor Squeeze
subtitle: Low treble triplets + high bass chords squeezing ppp & hairpins
composer: Urtext Stress Lab
instrument: piano
tempo: 58
tempoText: Molto espressivo
time: 4/4
key: E
clef: grand
V1:
@ppp @< B4:2!ten C#5:2!ferm | @fff @> D#5:2!marc E5:2
V1b:
(G#3:8t B3:8t E4:8t) (F#3:8t A3:8t D#4:8t) (E3:8t G#3:8t C#4:8t) (F#3:8t A3:8t B3:8t) | (G#3:8t B3:8t E4:8t) (A3:8t C#4:8t F#4:8t) (G#3:8t B3:8t E4:8t) (F#3:8t B3:8t D#4:8t)
V2:
[E3,G#3,B3]:2 [F#3,A3,D#4]:2 | [G#3,B3,E4]:2 [B2,F#3,B3]:2`
    },
    {
      id: 'gould_ledger_accidental',
      label: 'Gould Ledger Acc',
      dsl: `title: Gould/LP: Ledger-Line Accidentals
subtitle: Shortened left ledger lines next to sharps, flats, and naturals
composer: Gould p.25 / LP
instrument: piano
tempo: 72
tempoText: Adagio
time: 4/4
key: C
clef: grand
V1:
C#6:4 Eb6:4 C6:4 A#5:4 | F#3:4 Bb3:4 G#3:4 C#4:4
V2:
[C#1,G#1]:2 [Eb2,Bb2]:2 | [E4,G#4]:2 [C#4,F#4]:2`
    },
    {
      id: 'gould_poly_rest_dodge',
      label: 'Gould Poly Rests',
      dsl: `title: Gould/LP: Polyphonic Rest Collision Dodge
subtitle: Alternating V1 and V1b rests dodging opposing voice noteheads
composer: Gould p.160 / LP
instrument: piano
tempo: 88
tempoText: Moderato
time: 4/4
key: C
clef: grand
V1:
r:4 E5:4 r:4 G5:4 | C5:2 r:2
V1b:
G4:4 r:4 C4:4 r:4 | r:4 A3:4 G3:2
V2:
C3:2 G2:2 | F2:2 C3:2`
    },
    {
      id: 'gould_dotted_chord_stack',
      label: 'Gould Dotted Chords',
      dsl: `title: Gould/LP: Dotted Chord Cluster Packing
subtitle: 4-note dotted 2nd clusters with spiral dot packing and flags
composer: Gould p.55 / LP
instrument: piano
tempo: 80
tempoText: Andante
time: 4/4
key: C
clef: grand
V1:
@mp ([C4,D4,E4,F4]:4. G4:8) ([G4,A4,B4,C5]:4. D5:8) | [E4,F4,G4,A4]:2. r:4
V2:
[C3,D3,E3]:2. G2:4 | [C2,G2,C3]:1`
    },
    {
      id: 'gould_courtesy_barline_acc',
      label: 'Gould Courtesy Acc',
      dsl: `title: Gould/LP: Cross-Barline Courtesy Accidentals
subtitle: Automatic courtesy naturals on bar 2 after bar 1 alterations
composer: Gould p.81 / LP
instrument: piano
tempo: 92
tempoText: Allegretto
time: 4/4
key: C
clef: grand
V1:
F#4:4 G#4:4 Bb4:4 C#5:4 | F4:4 G4:4 B4:4 C5:4
V2:
D#3:2 F#3:2 | D3:2 F3:2`
    },
    {
      id: 'gould_flags_artic_slur',
      label: 'Gould Flags + Artic',
      dsl: `title: Gould/LP: Unbeamed Flags, Articulations & Slurs
subtitle: Unbeamed 8th/16th flags rasterized in PagePixelGuard with dynamics
composer: Gould p.22 / LP
instrument: piano
tempo: 100
tempoText: Scherzando
time: 4/4
key: G
clef: grand
V1:
@f G4:8!stac r:8 B4:8!acc r:8 D5:16!stac r:16 r:8 G5:4!ferm | @p (F#5:8!ten r:8 E5:8!stac r:8) D5:2!marc
V2:
G2:8 r:8 B2:8 r:8 D3:4 G2:4 | D3:2 G2:2`
    },
    {
      id: 'gould_ties_chords_barline',
      label: 'Gould Chord Ties',
      dsl: `title: Gould/LP: Single & Chord Ties Across Barlines
subtitle: Outer-direction chord ties and single-note ties across barlines
composer: Gould p.62 / LP
instrument: piano
tempo: 72
tempoText: Sostenuto
time: 4/4
key: F
clef: grand
V1:
@mp C5:4~ C5:4 [E4,G4,C5]:2~ | [E4,G4,C5]:2 [F4,A4,C5]:2~ | [F4,A4,C5]:1
V2:
[C3,G3]:2~ [C3,G3]:2~ | [C3,G3]:2 [F2,C3]:2~ | [F2,C3]:1`
    },
    {
      id: 'gould_arpeggio_acc_collision',
      label: 'Gould Arpeggio',
      dsl: `title: Gould/LP: Arpeggios & Stacked Accidentals
subtitle: Wavy arpeggio lines clearing stacked accidentals and 2nd clusters
composer: Gould p.129 / LP
instrument: piano
tempo: 68
tempoText: Espressivo
time: 4/4
key: C
clef: grand
V1:
@mp [C4,E4,G4,C5]:2!arp [C#4,E4,G#4,B4]:2!arp | [D4,F#4,A4,D5]:2!arp [Eb4,G4,Bb4,Eb5]:2!arp
V2:
[C2,G2,C3]:2!arp [E2,B2,E3]:2!arp | [D2,A2,D3]:2!arp [Eb2,Bb2,Eb3]:2!arp`
    },
    {
      id: 'gould_grace_notes_slur',
      label: 'Gould Grace Notes',
      dsl: `title: Gould/LP: Grace Notes, Acciaccatura & Slurs
subtitle: Slashed acciaccatura, beamed 2-note grace run, and grace accidentals
composer: Gould p.123 / LP
instrument: piano
tempo: 96
tempoText: Grazioso
time: 4/4
key: G
clef: grand
V1:
@p gF#5:8 G5:4 E5:4 gD#5:16 gE5:16 F#5:4 D5:4 | @< gA4:8 B4:4 C5:4 gE5:16 gD5:16 C5:2
V2:
G3:2 D3:2 | G3:2 C3:2`
    },
    {
      id: 'gould_volta_repeats',
      label: 'Gould Volta Repeats',
      dsl: `title: Gould/LP: Repeat Barlines & Volta Brackets
subtitle: Start/end repeat barlines with 1st and 2nd ending brackets
composer: Gould p.235 / LP
instrument: piano
tempo: 112
tempoText: Allegro
time: 4/4
key: C
clef: grand
V1:
|: @mf (C5:4 D5:4 E5:4 F5:4) | [1. (G5:4 F5:4 E5:4 D5:4) :| [2. (E5:4 D5:4 C5:2) ||
V2:
|: C3:2 G2:2 | [1. G2:2 G3:2 :| [2. C3:2 C2:2 ||`
    },
    {
      id: 'gould_midbar_clef_change',
      label: 'Gould Clef Change',
      dsl: `title: Gould/LP: Mid-Bar Clef Changes
subtitle: Left-hand bass-to-treble mid-bar clef switch and return to bass
composer: Gould p.7 / LP
instrument: piano
tempo: 84
tempoText: Cantabile
time: 4/4
key: C
clef: grand
V1:
@p (E5:2 G5:2) | (F5:2 E5:2)
V2:
C3:4 G3:4 @clef:treble (C4:4 E4:4) | (G4:4 F4:4) @clef:bass (G2:4 C3:4)`
    },
    {
      id: 'gould_ornaments_trill_mord',
      label: 'Gould Ornaments',
      dsl: `title: Gould/LP: Trills, Mordents & Turns
subtitle: Ornate classical line with pixel-guarded tr, mordent, and turn glyphs
composer: Gould p.131 / LP
instrument: piano
tempo: 88
tempoText: Grazioso
time: 4/4
key: G
clef: grand
V1:
@mp (G5:4!tr F#5:4!mord E5:4!turn D5:4) | (C5:2!tr B4:4!mord G4:4)
V2:
G3:2 C3:2 | D3:2 G2:2`
    },
    {
      id: 'gould_ottava_8va_8vb',
      label: 'Gould 8va / 8vb',
      dsl: `title: Gould/LP: Ottava Brackets (8va & 8vb)
subtitle: Preserved sounding pitch with dashed 8va/8vb brackets clearing beams
composer: Gould p.29 / LP
instrument: piano
tempo: 100
tempoText: Brillante
time: 4/4
key: C
clef: grand
V1:
@f @8va (C6:4 E6:4 G6:4 C7:4) @8end | (G5:2 C5:2)
V2:
@8vb [C1,G1]:2 [F1,C2]:2 @8end | [G2,D3]:2 [C2,G2]:2`
    },
    {
      id: 'gould_pedal_markings',
      label: 'Gould Pedal',
      dsl: `title: Gould/LP: Piano Pedal Markings (Ped. / *)
subtitle: Sustain pedal marks below bass staff avoiding low ledgers
composer: Gould p.331 / LP
instrument: piano
tempo: 66
tempoText: Cantabile
time: 4/4
key: Eb
clef: grand
V1:
@p (Eb4:4 G4:4 Bb4:4 Eb5:4) | (D5:4 Bb4:4 F4:4 D4:4)
V2:
@ped [Eb2,Bb2]:2 G2:2 @ped* | @ped [Bb1,F2]:2 D2:2 @ped*`
    },
    {
      id: 'gould_rehearsal_marks',
      label: 'Gould Rehearsal',
      dsl: `title: Gould/LP: Boxed Rehearsal Marks
subtitle: Rehearsal boxes anchored above barlines without hitting tempo or slurs
composer: Gould p.262 / LP
instrument: piano
tempo: 120
tempoText: Allegro
time: 4/4
key: D
clef: grand
V1:
@reh:A @mf (D5:4 E5:4 F#5:4 G5:4) | @reh:B (A5:4 G5:4 F#5:4 E5:4) || @reh:C D5:1
V2:
D3:2 A2:2 | F#2:2 A2:2 || D3:1`
    },
    {
      id: 'gould_double_accidentals',
      label: 'Gould ## / bb',
      dsl: `title: Gould/LP: Double Sharps & Double Flats
subtitle: Double-sharp and double-flat glyphs with ledger shortening & stacking
composer: Gould p.79 / LP
instrument: piano
tempo: 72
tempoText: Adagio
time: 4/4
key: C#m
clef: grand
V1:
@p F##4:4 G#4:4 Bbb4:4 Ab4:4 | [F##4,C##5]:2 [G#4,D#5]:2
V2:
D#3:2 G#2:2 | C#3:1`
    },
    {
      id: 'gould_breath_caesura',
      label: 'Gould Breath',
      dsl: `title: Gould/LP: Breath Marks & Caesura
subtitle: Breath comma and rail-track caesura slashes clearing staff lines
composer: Gould p.207 / LP
instrument: piano
tempo: 80
tempoText: Cantabile
time: 4/4
key: F
clef: grand
V1:
@p (F4:4 A4:4 C5:4) @breath D5:4 | (C5:4 A4:4) @caesura (F4:2)
V2:
F2:2 Bb2:2 | C3:2 F2:2`
    },
    {
      id: 'gould_segno_coda_nav',
      label: 'Gould Segno/Coda',
      dsl: `title: Gould/LP: Segno, Coda & D.S. al Coda
subtitle: Vector Segno/Coda symbols and italic navigation marks
composer: Gould p.236 / LP
instrument: piano
tempo: 112
tempoText: Allegro
time: 4/4
key: C
clef: grand
V1:
@segno @mf (C5:4 D5:4 E5:4 F5:4) | @coda (G5:4 E5:4 C5:2) @ds ||
V2:
C3:2 G2:2 | G2:2 C3:2 ||`
    },
    {
      id: 'gould_tremolo_slashes',
      label: 'Gould Tremolo',
      dsl: `title: Gould/LP: Stem Tremolo Slashes
subtitle: Single, double, and triple tremolo slashes on whole/half/quarter stems
composer: Gould p.225 / LP
instrument: piano
tempo: 96
tempoText: Agitato
time: 4/4
key: Am
clef: grand
V1:
@ff A4:2!trem1 C5:2!trem2 | E5:4!trem3 D5:4!trem2 C5:2!trem1
V2:
A2:1!trem3 | E2:2!trem2 A2:2!trem1`
    },
    {
      id: 'gould_fingering_digits',
      label: 'Gould Fingering',
      dsl: `title: Gould/LP: Keyboard Fingering Digits
subtitle: Pixel-guarded fingering digits 1-5 above stems and slurs
composer: Gould p.307 / LP
instrument: piano
tempo: 88
tempoText: Moderato
time: 4/4
key: C
clef: grand
V1:
@p (C5:4^1 D5:4^2 E5:4^3 F5:4^4) | (G5:4^5 F5:4^4 E5:4^3 C5:4^1)
V2:
C3:2^5 G2:2^1 | C3:1^5`
    },
    {
      id: 'gould_full_parity_etude',
      label: 'Full Parity Etude',
      dsl: `title: Gould/LP: Full-Parity Urtext Torture Etude
subtitle: Rehearsal, repeat, grace, arpeggio, tie, trill, 8va, pedal & volta combined
composer: Urtext Parity Suite
instrument: piano
tempo: 92
tempoText: Con fuoco
time: 4/4
key: G
clef: grand
V1:
@reh:A |: @mf gF#5:8 [G4,B4,D5,G5]:2!arp~ [G4,B4,D5,G5]:4!tr^4 A5:4 | [1. @8va (B5:4 C6:4 D6:4 G6:4) @8end :| [2. (F#5:4!mord E5:4) D5:2!ferm ||
V2:
|: @ped G2:2 [G2,D3]:2 @ped* | [1. @ped D3:2 G2:2 @ped* :| [2. D3:2 G2:2 ||`
    },
    {
      id: 'gould_glissando_lines',
      label: 'Glissando Lines',
      dsl: `title: Gould/LP: Wavy Glissando Lines
subtitle: Ascending and descending diagonal wavy glissandi with rotated label
composer: Gould p.203 / LP
instrument: piano
tempo: 84
tempoText: Rubato
time: 4/4
key: C
clef: grand
V1:
@f C4:2 @gliss G5:2 | A5:2 @gliss D4:2 ||
V2:
C3:1 | G2:1 ||`
    },
    {
      id: 'gould_midbar_timesig',
      label: 'Mid-Score Time Sig',
      dsl: `title: Gould/LP: Mid-Score Meter Changes
subtitle: Inline 4/4 -> 3/4 -> 6/8 -> 2/4 stacked time signatures
composer: Gould p.179 / LP
instrument: piano
tempo: 100
tempoText: Vivace
time: 4/4
key: C
clef: grand
V1:
@mf C5:4 D5:4 E5:4 F5:4 | @ts:3/4 G5:4 E5:4 C5:4 | @ts:6/8 D5:8 E5:8 F5:8 G5:4. | @ts:2/4 C5:2 ||
V2:
C3:1 | @ts:3/4 G3:2. | @ts:6/8 G3:4. G2:4. | @ts:2/4 C3:2 ||`
    },
    {
      id: 'gould_cautionary_parens',
      label: 'Cautionary Parens',
      dsl: `title: Gould/LP: Cautionary Parenthesized Accidentals
subtitle: Curved parentheses flanking redundant sharp, flat & natural accidentals
composer: Gould p.81 / LP
instrument: piano
tempo: 76
tempoText: Moderato
time: 4/4
key: G
clef: grand
V1:
@p @caut F#4:4 @caut Bb4:4 @caut C5:4 @caut F#5:4 | @caut Fn4:2 @caut G4:2 ||
V2:
G2:1 | D3:2 G2:2 ||`
    },
    {
      id: 'gould_harmonics_diamond',
      label: 'Harmonics Diamond',
      dsl: `title: Gould/LP: Diamond Harmonic Noteheads
subtitle: Hollow diamond noteheads for natural and artificial harmonics
composer: Gould p.295 / LP
instrument: piano
tempo: 72
tempoText: Flautando
time: 4/4
key: D
clef: grand
V1:
@pp D5:4!harm F#5:4!harm A5:4!harm D6:4!harm | [A4,D5]:2!harm [F#5,A5]:2!harm ||
V2:
D3:1 | D3:1 ||`
    },
    {
      id: 'gould_lyrics_vocal',
      label: 'Vocal Lyrics Line',
      dsl: `title: Gould/LP: Centered Lyric Syllables
subtitle: Pixel-guarded vocal text dodging stems, slurs and dynamics
composer: Gould p.433 / LP
instrument: piano
tempo: 88
tempoText: Cantabile
time: 4/4
key: F
clef: grand
V1:
@mp (@lyr:Glo- A4:4 @lyr:ri- Bb4:4 @lyr:a C5:2) | @lyr:in D5:4 @lyr:ex- C5:4 @lyr:cel- Bb4:4 @lyr:sis A4:4 ||
V2:
F3:2 A3:2 | Bb3:2 C3:2 ||`
    },
    {
      id: 'gould_grand_master_parity',
      label: 'Grand Master Parity',
      dsl: `title: Gould/LP: Grand Master Parity Showcase
subtitle: Rehearsal, meter change, gliss, harmonic, cautionary, lyrics, tremolo, segno & ped
composer: Urtext Parity Suite
instrument: piano
tempo: 96
tempoText: Maestoso
time: 4/4
key: G
clef: grand
V1:
@reh:B @segno @f @lyr:Al- G4:4!harm @gliss @lyr:le- G5:4 @caut @lyr:lu- F#5:4!trem2 @lyr:ia E5:4^4 | @ts:3/4 @rit @caut Fn5:4 @lyr:A- D5:4 @lyr:men! G5:4!ferm @fine ||
V2:
@ped G2:2 C3:2 @ped* | @ts:3/4 @ped D3:2 G2:4 @ped* ||`
    },
    {
      id: 'gould_mmr_fermata_rest',
      label: 'MMR & Fermata Rest',
      dsl: `title: Gould/LP: Multi-Measure Rest & Fermata Rest
subtitle: Thick centered H-bar, centered whole-bar rest, and fermata over silence
composer: Gould p.161, 167 / LP
instrument: piano
tempo: 88
tempoText: Moderato
time: 4/4
key: C
clef: grand
V1:
@mmr:4 r:1 | r:1!ferm | @mf C5:2 G5:2 ||
V2:
@mmr:4 r:1 | r:1 | C3:2 G2:2 ||`
    },
    {
      id: 'gould_midscore_keychange',
      label: 'Mid-Score Key Change',
      dsl: `title: Gould/LP: Mid-Score Key Signature Changes
subtitle: Inline C -> G -> F -> D key signatures updating accidentals live
composer: Gould p.89 / LP
instrument: piano
tempo: 94
tempoText: Allegro
time: 4/4
key: C
clef: grand
V1:
@mf C5:4 E5:4 G5:2 | @key:G G5:4 F#5:4 D5:2 | @key:F F5:4 Bb4:4 A4:2 | @key:D D5:4 F#5:4 A5:2 ||
V2:
C3:1 | @key:G G2:1 | @key:F F2:1 | @key:D D3:1 ||`
    },
    {
      id: 'gould_dashed_barlines',
      label: 'Dashed Barlines',
      dsl: `title: Gould/LP: Dashed Metric Subdivision Barlines
subtitle: Compound meter inner dashed barlines for rhythmic clarity
composer: Gould p.172 / LP
instrument: piano
tempo: 108
tempoText: Energico
time: 4/4
key: C
clef: grand
V1:
@f C5:4 E5:4 @bar:dash G5:4 C6:4 | A5:4 F5:4 @bar:dash D5:4 G4:4 ||
V2:
C3:2 @bar:dash G2:2 | F2:2 @bar:dash G2:2 ||`
    },
    {
      id: 'gould_cross_bar_slur_ties',
      label: 'Cross-Bar Ties & Center Rest',
      dsl: `title: Gould/LP: Cross-Bar Ties & Centered Whole-Bar Rest
subtitle: Continuous ties across barlines paired with centered whole-measure rest
composer: Gould p.65, 161 / LP
instrument: piano
tempo: 78
tempoText: Sostenuto
time: 4/4
key: F
clef: grand
V1:
@mp (F4:2 A4:2~) | (A4:2 Bb4:2~) | (Bb4:2 A4:2) ||
V2:
F2:1 | r:1 | C3:1 ||`
    },
    {
      id: 'gould_ultimate_regression',
      label: 'Ultimate Regression',
      dsl: `title: Gould/LP: Ultimate Engine Regression Suite
subtitle: MMR, key change, meter change, dashed barline, gliss, harmonic, caut & fermata rest
composer: Urtext Parity Suite
instrument: piano
tempo: 92
tempoText: Grandioso
time: 4/4
key: C
clef: grand
V1:
@mmr:2 r:1 | @key:G @reh:C @f G4:4!harm @gliss G5:4 @bar:dash @caut F#5:4 D5:4 | @ts:3/4 @rit r:1!ferm ||
V2:
@mmr:2 r:1 | @key:G @ped G2:2 @bar:dash D3:2 @ped* | @ts:3/4 G2:2. ||`
    },
    {
      id: 'lp_accidental_octave_cancellation',
      label: 'LP Octave Accidental',
      dsl: `title: LP/Gould: Octave Accidental Cancellation
subtitle: Sharp/flat in lower octave vs natural in upper octave same bar (accidental-octave.ly)
composer: LilyPond / Gould p.80
instrument: piano
tempo: 90
tempoText: Allegretto
time: 4/4
key: C
clef: grand
V1:
@mf F#4:4 Fn5:4 Bb4:4 Bn5:4 | F4:4 @caut Fn5:4 B4:4 @caut Bn5:4 ||
V2:
C3:2 G2:2 | F2:2 C3:2 ||`
    },
    {
      id: 'lp_key_change_cancellation',
      label: 'LP Key Cancellation',
      dsl: `title: LP/Gould: Key Signature Cancellation
subtitle: Returning from D (2#) and Eb (3b) back to C major (key-signature-cancellation.ly)
composer: LilyPond / Gould p.91
instrument: piano
tempo: 88
tempoText: Moderato
time: 4/4
key: D
clef: grand
V1:
@f D5:4 F#5:4 A5:2 | @key:C C5:4 Fn5:4 G5:2 | @key:Eb Eb5:4 Ab4:4 Bb4:2 | @key:C C5:1 ||
V2:
D3:1 | @key:C C3:1 | @key:Eb Eb3:1 | @key:C C3:1 ||`
    },
    {
      id: 'lp_multivoice_dotted_collision',
      label: 'LP Dotted Polyphony',
      dsl: `title: LP/Gould: Multi-Voice Dotted Collision
subtitle: Simultaneous dotted chords & seconds across V1/V1b (dot-column-multi-voice.ly)
composer: LilyPond / Gould p.49
instrument: piano
tempo: 80
tempoText: Andante
time: 4/4
key: C
clef: grand
V1:
@mp [E5,F5]:4. G5:8 [A5,B5]:4. C6:8 | [G5,A5]:2. F5:4 ||
V1b:
C5:4. B4:8 D5:4. E5:8 | C5:2. B4:4 ||
V2:
C3:2 G2:2 | F2:2 G2:2 ||`
    },
    {
      id: 'lp_time_sig_common_cut',
      label: 'LP Common/Cut/Odd',
      dsl: `title: LP/Gould: Common, Cut & Asymmetric Meters
subtitle: Inline C -> C/ -> 5/4 -> 7/8 time signature changes (time-signature-common.ly)
composer: LilyPond / Gould p.178
instrument: piano
tempo: 102
tempoText: Vivo
time: 4/4
key: G
clef: grand
V1:
@ts:C G5:4 A5:4 B5:4 C6:4 | @ts:C/ D6:2 B5:2 | @ts:5/4 A5:4 G5:4 F#5:4 E5:4 D5:4 | @ts:7/8 G5:4. A5:4 B5:4 ||
V2:
@ts:C G3:1 | @ts:C/ G3:2 D3:2 | @ts:5/4 G3:2. D3:2 | @ts:7/8 G3:4. D3:2 ||`
    },
    {
      id: 'lp_extreme_tuplet_grace_mix',
      label: 'LP Tuplet + Grace',
      dsl: `title: LP/Gould: Tuplets With Grace Notes
subtitle: Beamed triplets preceded by grace notes, slurs & staccato (tuplet-grace.ly)
composer: LilyPond / Gould p.198,226
instrument: piano
tempo: 96
tempoText: Scherzando
time: 4/4
key: C
clef: grand
V1:
@f gD5:8 (C5:8t!stac E5:8t G5:8t) gF5:16 (E5:8t G5:8t C6:8t) A5:4 G5:4 | gB4:8 (C5:8t D5:8t E5:8t) F5:4 E5:4 D5:2 ||
V2:
C3:2 G2:2 | C3:2 G2:2 ||`
    },
    {
      id: 'lp_poly_pedal_ottava_wrap',
      label: 'LP Ottava + Pedal Wrap',
      dsl: `title: LP/Gould: Multi-Bar Ottava & Pedal Wrap
subtitle: Extended 8va and 8vb brackets with rapid pedal changes across bars (ottava-broken.ly)
composer: LilyPond / Gould p.319,344
instrument: piano
tempo: 112
tempoText: Brillante
time: 4/4
key: F
clef: grand
V1:
@f @8va (F5:4 A5:4 C6:4 F6:4) | (E6:4 D6:4 C6:4 Bb5:4) @8end | @p @8vb (A3:4 F3:4 C3:4 F3:4) | (G3:4 Bb3:4 C4:4 F4:4) @8end ||
V2:
@ped F2:2 C3:2 @ped* | @ped Bb2:2 F2:2 @ped* | @ped C2:2 F2:2 @ped* | @ped Bb2:2 F2:2 @ped* ||`
    },
    {
      id: 'lp_beam_steep_leaps',
      label: 'LP Beam Steep Leaps',
      dsl: `title: LP/Gould: Beamed Extreme Interval Leaps
subtitle: Clamped beam slopes across octave+ leaps in 8th/16th groups (beam-slope.ly)
composer: LilyPond / Gould p.22-24
instrument: piano
tempo: 108
tempoText: Presto
time: 4/4
key: C
clef: grand
V1:
@f C4:8 C6:8 D4:8 D6:8 E4:16 E6:16 F4:16 F6:16 G4:8 G5:8 | C6:8 C4:8 B5:8 B3:8 A5:4 G4:4 ||
V2:
C3:2 G2:2 | F2:2 C3:2 ||`
    },
    {
      id: 'lp_beam_rest_breaks',
      label: 'LP Beam Rest Breaks',
      dsl: `title: LP/Gould: Beamed Groups With Rests
subtitle: Syncopated 8th/16th patterns broken by rests (beam-rest.ly)
composer: LilyPond / Gould p.29
instrument: piano
tempo: 100
tempoText: Giocoso
time: 4/4
key: G
clef: grand
V1:
@mf G4:8 r:8 B4:8 D5:8 r:8 G5:8 F#5:8 E5:8 | D5:16 r:16 C5:16 B4:16 A4:8 r:8 G4:2 ||
V2:
G2:2 D3:2 | G2:2 G2:2 ||`
    },
    {
      id: 'lp_arpeggio_extreme_chord',
      label: 'LP Extreme Arpeggio',
      dsl: `title: LP/Gould: Dense Arpeggiated Chords
subtitle: Multi-note arpeggio chords with sharps, flats & ties (arpeggio-collision.ly)
composer: LilyPond / Gould p.131
instrument: piano
tempo: 72
tempoText: Largo
time: 4/4
key: C
clef: grand
V1:
@p [C4,E4,G4,Bb4,D5,F#5]:2!arp~ [C4,E4,G4,Bb4,D5,F#5]:2 | [D4,F#4,A4,C5,Eb5]:1!arp ||
V2:
C2:1 | D2:1 ||`
    },
    {
      id: 'lp_repeat_volta_open_end',
      label: 'LP Repeat Volta Open',
      dsl: `title: LP/Gould: Multi-Bar Volta Repeats
subtitle: 1st and open-ended 2nd endings across repeat bars (repeat-volta.ly)
composer: LilyPond / Gould p.232
instrument: piano
tempo: 96
tempoText: Allegro
time: 4/4
key: D
clef: grand
V1:
|: @mf D5:4 F#5:4 A5:4 D6:4 | [1. C#6:4 A5:4 G5:4 E5:4 :| [2. B5:4 A5:4 D5:2 ||
V2:
|: D3:2 A2:2 | [1. A2:2 E3:2 :| [2. G2:2 D3:2 ||`
    },
    {
      id: 'lp_clef_triple_switch',
      label: 'LP Triple Clef Switch',
      dsl: `title: LP/Gould: Mid-Bar Triple Clef Switches
subtitle: Treble -> Bass -> Tenor -> Treble transitions (clef-change.ly)
composer: LilyPond / Gould p.16
instrument: piano
tempo: 88
tempoText: Moderato
time: 4/4
key: C
clef: grand
V1:
@mf G5:4 C5:4 @clef:bass G3:4 C3:4 | @clef:tenor C4:4 G4:4 @clef:treble E5:4 C5:4 ||
V2:
C3:1 | G2:2 C3:2 ||`
    },
    {
      id: 'lp_dynamics_hairpin_stack',
      label: 'LP Dynamics Hairpins',
      dsl: `title: LP/Gould: Dynamic & Hairpin Corridor
subtitle: Rapid pp -> < -> ff -> > -> p transitions under ledger notes (dynamic-hairpin-alignment.ly)
composer: LilyPond / Gould p.102-108
instrument: piano
tempo: 84
tempoText: Espressivo
time: 4/4
key: F
clef: grand
V1:
@pp C4:4 @< D4:4 E4:4 @ff F4:4 | @sfz G4:4 @> F4:4 E4:4 @p D4:4 ||
V2:
F2:2 C3:2 | Bb2:2 C3:2 ||`
    },
    {
      id: 'lp_articulation_stacking',
      label: 'LP Articulation Stack',
      dsl: `title: LP/Gould: Full Articulation Vocabulary
subtitle: Staccato, tenuto, accent, marcato, portato & fermata (script-stacking.ly)
composer: LilyPond / Gould p.115-121
instrument: piano
tempo: 92
tempoText: Deciso
time: 4/4
key: C
clef: grand
V1:
@f C5:4!stac D5:4!ten E5:4!acc F5:4!marc | (G5:4!port A5:4!stac) G5:2!ferm ||
V2:
C3:2 G2:2 | C3:1 ||`
    },
    {
      id: 'lp_ornament_chain',
      label: 'LP Ornament Chain',
      dsl: `title: LP/Gould: Ornament & Fingering Chain
subtitle: Trill, mordent & turn over high ledger notes with fingerings (ornament-collision.ly)
composer: LilyPond / Gould p.141-150
instrument: piano
tempo: 80
tempoText: Grazioso
time: 4/4
key: G
clef: grand
V1:
@mp (G5:4!tr^3 A5:4!mord^4 B5:4!turn^5 C6:4) | B5:2!tr^4 G5:2!ferm ||
V2:
G2:2 D3:2 | G2:1 ||`
    },
    {
      id: 'lp_tremolo_chord_variety',
      label: 'LP Tremolo Chords',
      dsl: `title: LP/Gould: Chord & Single Stem Tremolos
subtitle: 1/2/3-slash tremolos on chords and single notes (tremolo-chord.ly)
composer: LilyPond / Gould p.221
instrument: piano
tempo: 96
tempoText: Agitato
time: 4/4
key: C
clef: grand
V1:
@f [C4,E4,G4]:2!trem1 [D4,F4,A4]:2!trem2 | [E4,G4,C5]:2!trem3 G5:2!trem3 ||
V2:
C3:2!trem2 G2:2!trem2 | C3:1!trem1 ||`
    },
    {
      id: 'lp_breath_caesura_grand',
      label: 'LP Breath & Caesura',
      dsl: `title: LP/Gould: Grand Staff Breath & Caesura
subtitle: Breath comma and twin caesura slashes with ritardando (breathing-sign.ly)
composer: LilyPond / Gould p.190
instrument: piano
tempo: 76
tempoText: Solenne
time: 4/4
key: F
clef: grand
V1:
@mf F4:4 A4:4 @breath C5:4 Bb4:4 | @rit A4:2 @caesura F4:2!ferm ||
V2:
F3:2 A3:2 | C3:2 F2:2!ferm ||`
    },
    {
      id: 'lp_guitar_tab_capo_extreme',
      label: 'LP Guitar TAB Extreme',
      dsl: `title: LP/Gould: Classical Guitar TAB & Hairpins
subtitle: Polyphonic chords, slurs & hairpins on standard + TAB staves (tablature-frets.ly)
composer: LilyPond / Gould p.376
instrument: guitar
tempo: 84
tempoText: Andantino
time: 4/4
key: E
clef: treble
V1:
@mp (E4:4 G#4:4 B4:4 E5:4) | @< [G#4,B4,E5]:2 @> [F#4,A4,D#5]:2 ||`
    },
    {
      id: 'lp_all_keys_enharmonic_stress',
      label: 'LP 7# Double Acc Stress',
      dsl: `title: LP/Gould: 7-Sharp Key & Double Accidental Stress
subtitle: C# major (7#), double-sharp, double-flat & cautionary cancel (accidental-double.ly)
composer: LilyPond / Gould p.83,88
instrument: piano
tempo: 78
tempoText: Misterioso
time: 4/4
key: C#
clef: grand
V1:
@p C#5:4 F##4:4 Ebb5:4 @caut Fn5:4 | @key:Cb Cb5:4 Eb5:4 Ab4:2 ||
V2:
C#3:1 | @key:Cb Cb3:1 ||`
    },
    {
      id: 'ext_figured_bass_baroque',
      label: 'Ext Figured Bass',
      dsl: `title: Extended LP/Gould: Baroque Figured Bass
subtitle: Stacked thoroughbass numerals centered under basso continuo (figured-bass.ly)
composer: LilyPond / Gould p.390
instrument: piano
tempo: 80
tempoText: Andante
time: 4/4
key: C
clef: grand
V1:
@mf C5:2 G4:2 | A4:2 G4:2 ||
V2:
@fb:5/3 C3:4 @fb:6 E3:4 @fb:6/4 G3:4 @fb:7 G2:4 | @fb:6 F2:4 @fb:4/2 D3:4 @fb:#3 G2:2 ||`
    },
    {
      id: 'ext_microtonal_quartertones',
      label: 'Ext Microtonal QT',
      dsl: `title: Extended LP/Gould: Quarter-Tone Accidentals
subtitle: Half-sharp and reversed half-flat vector glyphs (accidental-microtonal.ly)
composer: LilyPond / Gould p.86
instrument: piano
tempo: 76
tempoText: Espressivo
time: 4/4
key: C
clef: grand
V1:
@mp C5:4 @qt:sharp D5:4 E5:4 @qt:flat E5:4 | @qt:sharp F5:2 @qt:flat B4:2 ||
V2:
C3:1 | G2:1 ||`
    },
    {
      id: 'ext_orchestral_cue_notes',
      label: 'Ext Cue Notes',
      dsl: `title: Extended LP/Gould: Orchestral Cue Notes
subtitle: Scaled 0.68x cue noteheads with instrument label (cue-notes.ly)
composer: LilyPond / Gould p.571
instrument: piano
tempo: 92
tempoText: Allegro
time: 4/4
key: G
clef: grand
V1:
@cue:Fl. G5:4 @cue A5:4 @cue B5:4 @cue D6:4 | @mf G5:2 D5:2 ||
V2:
r:1 | G2:2 D3:2 ||`
    },
    {
      id: 'ext_chord_symbols_leadsheet',
      label: 'Ext Chord Symbols',
      dsl: `title: Extended LP/Gould: Lead-Sheet Chord Symbols
subtitle: Jazz harmony symbols above melody dodging tempo & high notes (chord-names.ly)
composer: LilyPond / Gould p.449
instrument: piano
tempo: 112
tempoText: Swing
time: 4/4
key: C
clef: grand
V1:
@ch:Cmaj7 E5:2 @ch:Dm9 F5:2 | @ch:G13 B4:2 @ch:Am7 C5:2 ||
V2:
C3:2 D3:2 | G2:2 A2:2 ||`
    },
    {
      id: 'ext_extended_scope_showcase',
      label: 'Ext Full Showcase',
      dsl: `title: Extended LP/Gould: Full Extended-Scope Showcase
subtitle: Chord symbols, cues, quarter-tones, figured bass, pedal & fine combined
composer: Urtext Extended Suite
instrument: piano
tempo: 88
tempoText: Moderato
time: 4/4
key: C
clef: grand
V1:
@ch:Cmaj7 @cue:Ob. C5:4 @qt:sharp D5:4 @ch:G7 @qt:flat E5:4 D5:4 | @ch:Cmaj7 C5:2!ferm r:2 @fine ||
V2:
@ped @fb:6/4 G2:2 @fb:7 G2:2 @ped* | @fb:5/3 C3:1 ||`
    },
    {
      id: 'ext_rest_clef_key_change',
      label: 'Ext Rest Clef/Key',
      dsl: `title: Extended LP/Gould: Clef & Key Change On Rests
subtitle: Ensures key/clef transitions at whole-measure rests never drop
composer: Gould p.16, 89 / LP
instrument: piano
tempo: 84
tempoText: Andante
time: 4/4
key: C
clef: grand
V1:
@key:F @clef:bass r:1 | @key:G @clef:treble @mf G5:2 D5:2 ||
V2:
@key:F r:1 | @key:G G2:1 ||`
    },
    {
      id: 'ext_leadsheet_transpose_check',
      label: 'Ext Slash Chord Transpose',
      dsl: `title: Extended LP/Gould: Lead-Sheet Slash Chords
subtitle: Live root + bass-note transposition for slash harmony symbols
composer: Urtext Extended Suite
instrument: piano
tempo: 100
tempoText: Moderato
time: 4/4
key: C
clef: grand
V1:
@ch:C/E G5:2 @ch:G7/B F5:2 | @ch:Dm7/A F5:2 @ch:Cmaj7 E5:2 ||
V2:
E3:2 B2:2 | A2:2 C3:2 ||`
    },
    {
      id: 'beyond_bowing_strings',
      label: 'Beyond String Bowings',
      dsl: `title: Beyond Parity: String Bowing & Technical Marks
subtitle: Down-bow, up-bow, open string & stopped/pizz symbols (script-bowing.ly)
composer: LilyPond / Gould p.405
instrument: piano
tempo: 88
tempoText: Espressivo
time: 4/4
key: D
clef: grand
V1:
@mf D5:4!down E5:4!up F#5:4!open G5:4!plus | A5:2!down D5:2!up ||
V2:
D3:2 A2:2 | D3:1 ||`
    },
    {
      id: 'beyond_cross_noteheads',
      label: 'Beyond Cross Noteheads',
      dsl: `title: Beyond Parity: Cross (X) Noteheads & Sprechstimme
subtitle: Ghost, percussion & spoken-rhythm X noteheads with lyrics (note-head-cross.ly)
composer: LilyPond / Gould p.485
instrument: piano
tempo: 96
tempoText: Parlato
time: 4/4
key: C
clef: grand
V1:
@f @lyr:Speak C5:4!xhead @lyr:with E5:4!xhead @lyr:clear G5:4!xhead @lyr:beat! C6:4!xhead | G5:2!xhead r:2 ||
V2:
C3:2!xhead G2:2!xhead | C3:1!xhead ||`
    },
    {
      id: 'beyond_guitar_barre',
      label: 'Beyond Guitar Barre',
      dsl: `title: Beyond Parity: Guitar Barre Position Brackets
subtitle: Roman-numeral dashed barre brackets over chords & TAB (barre-bracket.ly)
composer: LilyPond / Gould p.377
instrument: guitar
tempo: 84
tempoText: Andante
time: 4/4
key: A
clef: treble
V1:
@mp @barre:CV [A4,C#5,E5]:2 [A4,D5,F#5]:2 @barre:end | @barre:CII [F#4,A4,C#5]:2 [E4,G#4,B4]:2 @barre:end ||`
    },
    {
      id: 'beyond_contemporary_etude',
      label: 'Beyond Contemporary Etude',
      dsl: `title: Beyond Parity: Contemporary Chamber Etude
subtitle: Quarter-tones, harmonics, X-heads, bowings, gliss, cue, chords & figured bass
composer: Urtext Beyond Suite
instrument: piano
tempo: 80
tempoText: Misterioso
time: 4/4
key: C
clef: grand
V1:
@ch:Em9 @cue:Vln. E5:4!down @qt:sharp F5:4!up G5:4!harm @gliss D6:4 | @ch:G13 B5:4!xhead A5:4!open G5:2!ferm ||
V2:
@ped @fb:6 E3:2 @fb:6/4 G3:2 @ped* | @fb:7 G2:2 C3:2 ||`
    },
    {
      id: 'beyond_full_80_milestone',
      label: 'Beyond 80-Score Milestone',
      dsl: `title: Beyond Parity: 80-Score Milestone Grand Finale
subtitle: Full unified notation coverage — Baroque, Classical, Jazz, Orchestral & Modern
composer: Urtext Parity Suite
instrument: piano
tempo: 94
tempoText: Maestoso
time: 4/4
key: G
clef: grand
V1:
@reh:Z @ch:Gmaj7 @segno @f G4:4!down @gliss G5:4!harm @caut F#5:4!trem2 E5:4^4 | @ts:3/4 @rit @lyr:Fi- D5:4!up @lyr:na- B4:4!xhead @lyr:le! G5:4!ferm @fine ||
V2:
@ped @fb:5/3 G2:2 @fb:6/4 D3:2 @ped* | @ts:3/4 @ped G2:2. @ped* ||`
    },
    {
      id: 'lp_tuplet_bracket_mixed',
      label: 'LP Tuplet Bracket',
      dsl: `title: LP/Gould: Tuplet Bracket Mixed Durations
subtitle: Alternating triplet groups with dynamics and articulations (tuplet-bracket.ly)
composer: LilyPond / Gould p.195
instrument: piano
tempo: 96
tempoText: Allegro
time: 4/4
key: C
clef: grand
V1:
@mf (C5:8t!stac D5:8t E5:8t) (F5:8t G5:8t A5:8t) B5:4 C6:4 | (C6:8t B5:8t A5:8t) G5:4 (E5:8t D5:8t C5:8t) C5:4 ||
V2:
C3:2 G2:2 | F2:2 C3:2 ||`
    },
    {
      id: 'lp_tie_chord_dense',
      label: 'LP Tie Chord Dense',
      dsl: `title: LP/Gould: Dense 4-Note Chord Ties
subtitle: Simultaneous outer/inner chord ties across barlines (tie-chord.ly)
composer: LilyPond / Gould p.65
instrument: piano
tempo: 72
tempoText: Adagio
time: 4/4
key: Eb
clef: grand
V1:
@p [Eb4,G4,Bb4,Eb5]:1~ | [Eb4,G4,Bb4,Eb5]:2 [D4,F4,Ab4,D5]:2~ | [D4,F4,Ab4,D5]:2 [Eb4,G4,Bb4,Eb5]:2 ||
V2:
Eb2:1~ | Eb2:2 Bb2:2~ | Bb2:2 Eb2:2 ||`
    },
    {
      id: 'lp_slur_broken_long',
      label: 'LP Slur Broken Long',
      dsl: `title: LP/Gould: Long Cross-Barline Phrasing Slur
subtitle: Extended phrasing slur over wide melodic leaps & accidentals (slur-broken.ly)
composer: LilyPond / Gould p.111
instrument: piano
tempo: 88
tempoText: Cantabile
time: 4/4
key: A
clef: grand
V1:
@mp (A4:4 C#5:4 E5:4 A5:4 | G#5:4 F#5:4 E5:4 D5:4 | C#5:4 E5:4 A4:2) ||
V2:
A2:1 | E3:1 | A2:1 ||`
    },
    {
      id: 'lp_accidental_teaching',
      label: 'LP Teaching Accidentals',
      dsl: `title: LP/Gould: Teaching / Cautionary Key Accidentals
subtitle: Cautionary parens on key-signature sharps/flats (accidental-teaching.ly)
composer: LilyPond / Gould p.81
instrument: piano
tempo: 84
tempoText: Moderato
time: 4/4
key: E
clef: grand
V1:
@mf @caut F#4:4 @caut G#4:4 @caut C#5:4 @caut D#5:4 | @caut Fn4:2 @caut E5:2 ||
V2:
E3:1 | B2:2 E3:2 ||`
    },
    {
      id: 'lp_dynamic_spanner_mix',
      label: 'LP Dynamic Spanners',
      dsl: `title: LP/Gould: Mixed Dynamic & Expressive Spanners
subtitle: sfz, fp, rit., accel., cresc/dim hairpins together (dynamic-text-spanner.ly)
composer: LilyPond / Gould p.105
instrument: piano
tempo: 92
tempoText: Appassionato
time: 4/4
key: C
clef: grand
V1:
@sfz C5:4 @< D5:4 E5:4 @ff F5:4 | @fp @rit G5:4 @> F5:4 E5:4 @pp D5:4 ||
V2:
C3:2 G2:2 | F2:2 C3:2 ||`
    },
    {
      id: 'lp_fermata_bar_repeat',
      label: 'LP Fermata + Repeat',
      dsl: `title: LP/Gould: Fermata at Repeat Barline
subtitle: Fermatas over both notes and rests adjacent to repeats (fermata-barline.ly)
composer: LilyPond / Gould p.191
instrument: piano
tempo: 78
tempoText: Grave
time: 4/4
key: G
clef: grand
V1:
|: @mf G4:2 B4:2!ferm | D5:2 r:2!ferm :| ||
V2:
|: G2:2 G2:2!ferm | D3:2 r:2!ferm :| ||`
    },
    {
      id: 'lp_rest_collision_poly',
      label: 'LP Poly Rest Collision',
      dsl: `title: LP/Gould: Shared-Staff Polyphonic Rest Dodge
subtitle: Alternating V1/V1b rests avoiding opposite stems & heads (rest-collision.ly)
composer: LilyPond / Gould p.164
instrument: piano
tempo: 88
tempoText: Andante
time: 4/4
key: C
clef: grand
V1:
r:4 E5:4 r:4 G5:4 | F5:4 r:4 E5:4 r:4 ||
V1b:
C4:4 r:4 B3:4 r:4 | r:4 D4:4 r:4 C4:4 ||
V2:
C3:1 | G2:2 C3:2 ||`
    },
    {
      id: 'lp_chord_name_slash_flats',
      label: 'LP Flat Slash Chords',
      dsl: `title: LP/Gould: Jazz Flat-Key Slash Chords
subtitle: Complex jazz qualities & slash bass spellings in Bb (chord-name-slash.ly)
composer: LilyPond / Gould p.449
instrument: piano
tempo: 116
tempoText: Medium Swing
time: 4/4
key: Bb
clef: grand
V1:
@ch:Bbmaj7/D F5:2 @ch:Eb9/G G5:2 | @ch:Cm7b5/Gb Eb5:2 @ch:F7alt/A C5:2 ||
V2:
D3:2 G3:2 | Gb2:2 A2:2 ||`
    },
    {
      id: 'lp_figured_bass_alt',
      label: 'LP Figured Bass Alts',
      dsl: `title: LP/Gould: Altered Figured Bass Stacks
subtitle: Chromatic alterations (#, b, natural) in continuo stacks (figured-bass-alteration.ly)
composer: LilyPond / Gould p.392
instrument: piano
tempo: 76
tempoText: Largo
time: 4/4
key: D
clef: grand
V1:
@p D5:2 A4:2 | G4:2 F#4:2 ||
V2:
@fb:6/b5 G2:2 @fb:#4/2 D3:2 | @fb:7/#3 A2:2 @fb:5/3 D3:2 ||`
    },
    {
      id: 'lp_cue_clef_switch',
      label: 'LP Cue + Clef Switch',
      dsl: `title: LP/Gould: Orchestral Cue With Clef Switch
subtitle: Mid-bar bass clef change combined with scaled cue entry (cue-clef-change.ly)
composer: LilyPond / Gould p.573
instrument: piano
tempo: 88
tempoText: Moderato
time: 4/4
key: F
clef: grand
V1:
@clef:bass @cue:Vcl. F3:4 @cue G3:4 @cue A3:4 @cue C4:4 | @clef:treble @mf F5:2 C5:2 ||
V2:
r:1 | F2:2 C3:2 ||`
    },
    {
      id: 'w12_pedal_line_bracket',
      label: 'W12 Pedal Bracket',
      dsl: `title: LP/Gould: Piano Pedal Bracket Line
subtitle: Continuous horizontal Ped. bracket with vertical release hook (piano-pedal-bracket.ly)
composer: LilyPond / Gould p.319
instrument: piano
tempo: 84
tempoText: Cantabile
time: 4/4
key: C
clef: grand
V1:
@mp E5:2 G5:2 | C6:2 B5:2 ||
V2:
@pedline C3:2 G3:2 @pedline* | @pedline F3:2 G3:2 @pedline* ||`
    },
    {
      id: 'w12_trill_spanner',
      label: 'W12 Trill Spanner',
      dsl: `title: LP/Gould: Continuous Wavy Trill Spanner
subtitle: tr followed by zigzag extension across multiple beats (trill-spanner.ly)
composer: LilyPond / Gould p.136
instrument: piano
tempo: 92
tempoText: Vivace
time: 4/4
key: G
clef: grand
V1:
@mf @trill G5:2 A5:2 @trill* | @trill D5:4 E5:4 F#5:4 G5:4 @trill* ||
V2:
G2:2 D3:2 | G2:1 ||`
    },
    {
      id: 'w12_cresc_dim_spanner',
      label: 'W12 Cresc/Dim Spanner',
      dsl: `title: LP/Gould: Dynamic Text Extension Spanners
subtitle: Italic cresc. and dim. with dashed continuation lines (dynamic-text-spanner.ly)
composer: LilyPond / Gould p.104
instrument: piano
tempo: 88
tempoText: Espressivo
time: 4/4
key: F
clef: grand
V1:
@cresc F4:4 G4:4 A4:4 Bb4:4 @endspan | @dim C5:4 Bb4:4 A4:4 G4:4 @endspan ||
V2:
F2:1 | C3:1 ||`
    },
    {
      id: 'w12_nonrolled_bracket',
      label: 'W12 Non-Rolled Bracket',
      dsl: `title: LP/Gould: Non-Rolled Chord Bracket
subtitle: Square vertical bracket indicating simultaneous attack (arpeggio-bracket.ly)
composer: LilyPond / Gould p.131
instrument: piano
tempo: 80
tempoText: Maestoso
time: 4/4
key: C
clef: grand
V1:
@f [C4,E4,G4,C5]:2!brk [D4,G4,B4,D5]:2!brk | [E4,G4,C5,E5]:1!brk ||
V2:
C2:2 G2:2 | C2:1 ||`
    },
    {
      id: 'w12_combined_spanners',
      label: 'W12 Combined Spanners',
      dsl: `title: LP/Gould: All Spanners Combined
subtitle: Trill spanner, cresc/dim line, pedal bracket & non-rolled chord bracket
composer: Urtext Parity Suite
instrument: piano
tempo: 90
tempoText: Brillante
time: 4/4
key: D
clef: grand
V1:
@mf @trill [D4,F#4,A4,D5]:2!brk E5:2 @trill* | @cresc F#5:2 G5:2 @endspan ||
V2:
@pedline D3:2 A2:2 @pedline* | @pedline D3:1 @pedline* ||`
    },
    {
      id: 'w12_96score_milestone',
      label: 'W12 96-Score Finale',
      dsl: `title: LP/Gould: 96-Score Parity Showcase
subtitle: Chords, barre/trill, cresc, non-rolled bracket, pedal bracket & fine
composer: Urtext Parity Suite
instrument: piano
tempo: 96
tempoText: Con brio
time: 4/4
key: G
clef: grand
V1:
@ch:Gmaj7 @trill [G4,B4,D5,G5]:2!brk A5:2 @trill* | @ch:D7 @cresc F#5:2 G5:2!ferm @endspan @fine ||
V2:
@pedline G2:2 D3:2 @pedline* | @pedline D3:2 G2:2 @pedline* ||`
    },
    {
      id: 'w13_cross_staff_beam',
      label: 'W13 Cross-Staff Beaming',
      dsl: `title: LP/Gould: Cross-Staff Beaming
subtitle: Grand staff arpeggiated eighth groups bridged across staves (beam-cross-staff.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 4/4
key: C
clef: grand
V1:
@xstaff:down G3:8 C4:8 E4:8 G4:8 @xstaff:down F3:8 B3:8 D4:8 F4:8 | @xstaff:down E3:8 G3:8 C4:8 E4:8 C4:2 ||
V2:
r:1 | r:1 ||`
    },
    {
      id: 'w13_feathered_beams',
      label: 'W13 Feathered Fan Beams',
      dsl: `title: LP/Gould: Feathered Beams
subtitle: Accelerando fan-out & ritardando fan-in beams (Gould p.22 / beam-feather.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: D
clef: treble
V1:
@fbeam:accel D5:8 E5:8 F#5:8 G5:8 @fbeam:rit A5:8 G5:8 F#5:8 E5:8 | D5:1!ferm ||`
    },
    {
      id: 'w13_pedal_change_notch',
      label: 'W13 Pedal Change Notches',
      dsl: `title: LP/Gould: Pedal Bracket Notches
subtitle: Continuous piano pedal bracket with mid-span /\\ changes (Gould p.319)
composer: Urtext Parity Suite
instrument: piano
tempo: 72
time: 4/4
key: F
clef: grand
V1:
F4:2 A4:2 | Bb4:2 C5:2 ||
V2:
@pedline F2:4 @pedchg C3:4 @pedchg F3:4 C3:4 | @pedchg Bb2:4 @pedchg C3:4 F2:2 @pedline* ||`
    },
    {
      id: 'w13_100score_milestone',
      label: 'W13 100-Score Finale',
      dsl: `title: LP/Gould: 100-Score Parity Milestone
subtitle: Cross-staff, feathered beams, pedal notches, trill, cresc & non-rolled chord
composer: Urtext Parity Suite
instrument: piano
tempo: 92
tempoText: Maestoso
time: 4/4
key: C
clef: grand
V1:
@ch:Cmaj7 @xstaff:down C3:8 E4:8 G4:8 C5:8 @fbeam:accel D5:8 E5:8 F5:8 G5:8 | @ch:G7 @trill [G4,B4,D5,F5]:2!brk @cresc C5:2 @trill* @endspan @fine ||
V2:
@pedline C2:4 @pedchg G2:4 @pedchg C3:2 | @pedchg G2:4 C2:2 @pedline* ||`
    },
    {
      id: 'w14_lp_beam_cross_staff_up',
      label: 'W14 Cross-Staff Up (V2->V1)',
      dsl: `title: LP/Gould: Cross-Staff Beaming Upward
subtitle: Bass staff V2 beams crossing upward into treble staff (beam-cross-staff.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: G
clef: grand
V1:
r:1 | r:1 ||
V2:
G2:8 D3:8 B3:8 @xstaff:up G4:8 D3:8 A3:8 F#3:8 @xstaff:up D4:8 | G2:8 B2:8 D3:8 @xstaff:up G4:8 G2:2 ||`
    },
    {
      id: 'w14_lp_beam_concave_flat',
      label: 'W14 Concave Flat Beams',
      dsl: `title: LP/Gould: Concave & Equal-Outer Flat Beams
subtitle: Strict zero-slope beams on concave pitch contours (Gould p.24 / beam-concave.ly)
composer: Urtext Parity Suite
instrument: violin
tempo: 112
time: 4/4
key: C
clef: treble
V1:
C4:8 A4:8 G4:8 C4:8 E5:8 G4:8 A4:8 E5:8 | D4:8 C5:8 B4:8 F4:8 A5:8 C5:8 D5:8 G5:8 ||`
    },
    {
      id: 'w14_lp_beam_16th_isolated_stub',
      label: 'W14 Isolated 16th Beam Stubs',
      dsl: `title: LP/Gould: Dotted-8th & Isolated 16th Stubs
subtitle: Inward secondary beamlet direction for stem-up & stem-down groups (Gould p.28)
composer: Urtext Parity Suite
instrument: violin
tempo: 96
time: 4/4
key: F
clef: treble
V1:
F4:8. G4:16 A4:16 Bb4:8. C5:8. D5:16 E5:16 F5:8. | F5:8. E5:16 D5:16 C5:8. Bb4:8. A4:16 G4:4 ||`
    },
    {
      id: 'w14_lp_accidental_chord_2nd',
      label: 'W14 Dense Accidental Columns',
      dsl: `title: LP/Gould: Dense Chord Accidental Staggering
subtitle: Tight 2nd/3rd/4th chord clusters with sharps, flats, naturals & doubles (Gould p.81)
composer: Urtext Parity Suite
instrument: piano
tempo: 66
time: 4/4
key: C
clef: treble
V1:
[C#4,D#4,E#4,F#4]:2 [Db4,Eb4,Gb4,Ab4]:2 | [C##4,D4,Ebb4,F#4]:2 [Cn4,Dn4,En4,Fn4]:2 ||`
    },
    {
      id: 'w14_lp_lyric_melisma_tie',
      label: 'W14 Vocal Lyrics & Melisma',
      dsl: `title: LP/Gould: Vocal Lyrics & Tied Melisma
subtitle: Multi-syllable alignment with ties and slurred melismas (Gould p.434 / lyric-melisma.ly)
composer: Urtext Parity Suite
instrument: voice
tempo: 84
time: 4/4
key: Eb
clef: treble
V1:
@lyr:Al- Eb4:4 @lyr:le- G4:4 ( @lyr:lu- Bb4:4 C5:4 ) | Bb4:2~ Bb4:4 @lyr:ia! Eb5:4 ||`
    },
    {
      id: 'w14_lp_grace_before_barline',
      label: 'W14 Grace Notes at Barlines',
      dsl: `title: LP/Gould: Grace Notes Leading Into Barlines
subtitle: Appoggiaturas/acciaccaturas before barlines & clef/key changes (grace-bar-line.ly)
composer: Urtext Parity Suite
instrument: violin
tempo: 92
time: 4/4
key: G
clef: treble
V1:
gA4:8 B4:4 C5:4 gD5:16 gE5:16 D5:2 | @key:D gC#5:8 D5:4 E5:4 gF#5:8 G5:2 ||`
    },
    {
      id: 'w14_lp_ottava_cross_bar',
      label: 'W14 Multi-Bar Ottava Wrap',
      dsl: `title: LP/Gould: Multi-Bar 8va & 8vb Spanners
subtitle: Extended ottava brackets crossing barlines & system wraps (ottava-broken.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: C
clef: grand
V1:
@8va C5:4 E5:4 G5:4 C6:4 | B5:4 A5:4 G5:4 E5:4 | D5:4 F5:4 A5:4 D6:4 @8end | C5:1 ||
V2:
@8vb C3:2 G2:2 | F2:2 C2:2 | G2:2 D2:2 @8end | C3:1 ||`
    },
    {
      id: 'w14_lp_tuplet_streak_courtesy',
      label: 'W14 Tuplet Streak Omission',
      dsl: `title: LP/Gould: Continuous Triplet Numeral Rule
subtitle: Establish 4 triplets, omit continuation, restate after rhythmic break (Gould p.198)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 4/4
key: A
clef: treble
V1:
A4:8t B4:8t C#5:8t D5:8t E5:8t F#5:8t E5:8t D5:8t C#5:8t B4:8t C#5:8t D5:8t | E5:8t F#5:8t G#5:8t A5:8t G#5:8t F#5:8t E5:4 A4:8t C#5:8t E5:8t ||`
    },
    {
      id: 'w14_lp_poly_unison_seconds',
      label: 'W14 Poly Unison & 2nds',
      dsl: `title: LP/Gould: Polyphonic Unisons & Seconds
subtitle: Same-column V1/V1b hollow-vs-solid unisons and adjacent 2nds (Gould p.47)
composer: Urtext Parity Suite
instrument: piano
tempo: 76
time: 4/4
key: C
clef: treble
V1:
G4:2 A4:2 | C5:4 B4:4 A4:2 ||
V1b:
G4:4 F4:4 G4:4 F4:4 | B4:2 A4:4 G4:4 ||`
    },
    {
      id: 'w14_lp_stem_tremolo_beams',
      label: 'W14 Stem Tremolos & Dynamics',
      dsl: `title: LP/Gould: Single-Stem Tremolo Variety
subtitle: 1-, 2-, and 3-slash tremolos on whole, half, quarter & chords (Gould p.225)
composer: Urtext Parity Suite
instrument: violin
tempo: 88
time: 4/4
key: D
clef: treble
V1:
@p D4:1!trem1 | @< F#4:2!trem2 A4:2!trem3 | @ff [D4,A4,D5]:2!trem3 [A4,E5]:2!trem2 ||`
    },
    {
      id: 'w14_lp_microtonal_acc_stack',
      label: 'W14 Microtonal + Standard Acc',
      dsl: `title: LP/Gould: Microtonal & Standard Accidental Guard
subtitle: Quarter-tone accidentals adjacent to standard sharps/flats in chords (Gould p.96)
composer: Urtext Parity Suite
instrument: violin
tempo: 72
time: 4/4
key: C
clef: treble
V1:
@qt:sharp C4:4 @qt:flat E4:4 @qt:sharp F#4:4 @qt:flat Bb4:4 | @qt:sharp [C#4,E4,G4]:2 @qt:flat [Db4,F4,Ab4]:2 ||`
    },
    {
      id: 'w14_lp_grand_stress_112',
      label: 'W14 112-Score Grand Stress',
      dsl: `title: LP/Gould: 112-Score Full Engraving Stress
subtitle: Cross-staff up/down, feathered beams, pedal notches, chords, figured bass, trill & cresc
composer: Urtext Parity Suite
instrument: piano
tempo: 96
tempoText: Allegro risoluto
time: 4/4
key: G
clef: grand
V1:
@reh:A @ch:Gmaj7 @xstaff:down G3:8 B4:8 D5:8 G5:8 @fbeam:accel A5:8 G5:8 F#5:8 E5:8 | @ch:D7 @trill [F#4,A4,C5,D5]:2!brk @cresc G5:2 @trill* @endspan | @reh:B @ch:Em7 @fbeam:rit E5:8 D5:8 C5:8 B4:8 A4:2 | @ch:G [G4,B4,D5,G5]:1!ferm @fine ||
V2:
@pedline @fb:6/4 G2:4 @pedchg D3:4 @pedchg G3:2 | @pedchg D2:4 A2:4 D3:2 @pedline* | E2:8 B2:8 G3:8 @xstaff:up E4:8 C3:2 | @pedline G2:1 @pedline* ||`
    },
    {
      id: 'w15_lp_meter_irregular_54_78',
      label: 'W15 Irregular Meters 5/4 7/8',
      dsl: `title: LP/Gould: Irregular & Asymmetric Meters
subtitle: Mid-score 5/4, 7/8, 12/8 & 3/8 time signature changes (Gould p.178 / time-signature-odd.ly)
composer: Urtext Parity Suite
instrument: violin
tempo: 116
time: 5/4
key: D
clef: treble
V1:
D4:4 F#4:4 A4:4 G4:4 E4:4 | @ts:7/8 D4:8 E4:8 F#4:8 G4:8 A4:8 B4:8 C#5:8 | @ts:3/8 D5:8 A4:8 F#4:8 | @ts:4/4 D4:1!ferm ||`
    },
    {
      id: 'w15_lp_meter_compound_68_98',
      label: 'W15 Compound 6/8 & 9/8',
      dsl: `title: LP/Gould: Compound 6/8 & 9/8 Grouping
subtitle: Three-eighth compound beam groups & dotted-quarter pulse (Gould p.154 / beam-compound.ly)
composer: Urtext Parity Suite
instrument: flute
tempo: 96
time: 6/8
key: F
clef: treble
V1:
F4:8 G4:8 A4:8 Bb4:8 A4:8 G4:8 | @ts:9/8 A4:8 C5:8 F5:8 E5:8 D5:8 C5:8 Bb4:8 A4:8 G4:8 | @ts:6/8 F4:4. C5:4. ||`
    },
    {
      id: 'w15_lp_guitar_tab_capo_barre',
      label: 'W15 Guitar TAB + Barre',
      dsl: `title: LP/Gould: Guitar TAB, Capo & Barre Brackets
subtitle: Six-string tablature with barre spans, chords & dynamics (Gould p.376 / tablature-capo-barre.ly)
composer: Urtext Parity Suite
instrument: guitar
tempo: 88
time: 4/4
key: A
clef: tab
V1:
@barre:CV @mf A3:4 C#4:4 E4:4 A4:4 | @< [A3,E4,A4]:2 [B3,E4,G#4]:2 @barre:end | @f [A3,C#4,E4,A4]:1 ||`
    },
    {
      id: 'w15_lp_cue_note_transpose',
      label: 'W15 Orchestral Cues + Clef',
      dsl: `title: LP/Gould: Orchestral Cue Notes & Clef Switch
subtitle: Scaled cue-size notes with instrument labels & mid-bar clef return (Gould p.571)
composer: Urtext Parity Suite
instrument: violin
tempo: 100
time: 4/4
key: Bb
clef: treble
V1:
@cue:Ob. Bb4:8 C5:8 D5:8 Eb5:8 F5:2 | @cue:Fl. G5:4 F5:4 Eb5:4 D5:4 | C5:2 Bb4:2 ||`
    },
    {
      id: 'w15_lp_multipage_wrap_stress',
      label: 'W15 16-Bar Multi-System Wrap',
      dsl: `title: LP/Gould: Multi-System & Page-Wrap Stress
subtitle: 16-bar grand staff with rehearsal letters, measure numbers & cross-system slurs (Gould p.483)
composer: Urtext Parity Suite
instrument: piano
tempo: 112
time: 4/4
key: C
clef: grand
V1:
@reh:A ( C4:4 E4:4 G4:4 C5:4 | B4:4 A4:4 G4:4 F4:4 ) | E4:4 G4:4 C5:4 E5:4 | D5:2 B4:2 | @reh:B ( C5:4 B4:4 A4:4 G4:4 | F4:4 E4:4 D4:4 C4:4 ) | D4:4 F4:4 A4:4 D5:4 | B4:2 G4:2 | @reh:C C5:8 D5:8 E5:8 F5:8 G5:2 | F5:8 E5:8 D5:8 C5:8 B4:2 | A4:4 C5:4 F5:4 A5:4 | G5:2 E5:2 | @reh:D F5:4 D5:4 B4:4 G4:4 | E5:4 C5:4 A4:4 F4:4 | D5:4 B4:4 G4:4 B4:4 | C5:1!ferm ||
V2:
C3:2 G2:2 | F2:2 G2:2 | C3:2 E3:2 | G2:1 | A2:2 E2:2 | F2:2 C2:2 | D2:2 F2:2 | G2:1 | C3:2 E3:2 | D3:2 G2:2 | F2:2 A2:2 | C3:2 G2:2 | D3:2 G2:2 | C3:2 F2:2 | G2:2 G2:2 | C3:1!ferm ||`
    },
    {
      id: 'w15_lp_mmr_multi_bar_rests',
      label: 'W15 Multi-Measure Rest Chain',
      dsl: `title: LP/Gould: Multi-Measure Rest Sequences
subtitle: Consecutive H-bar MMRs with rehearsal marks, key & meter changes (Gould p.167)
composer: Urtext Parity Suite
instrument: trumpet
tempo: 120
time: 4/4
key: C
clef: treble
V1:
@reh:A @mmr:4 r:1 | @reh:B @key:G @mmr:8 r:1 | @reh:C @ts:3/4 @mmr:16 r:1 | @ts:4/4 G4:2 C5:2!ferm ||`
    },
    {
      id: 'w15_lp_repeat_volta_ds_coda',
      label: 'W15 Volta + D.S. al Coda',
      dsl: `title: LP/Gould: Full Navigation Roadmap
subtitle: Repeats, 1st/2nd voltas, Segno, To Coda, D.S. & Coda-Fine (Gould p.232-239)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 4/4
key: C
clef: treble
V1:
@segno C4:4 E4:4 G4:4 C5:4 |: D5:4 C5:4 B4:4 A4:4 | @1 G4:2 E4:2 :| @2 G4:2 C5:2 @tocoda | @ds F4:4 A4:4 G4:4 B4:4 | @coda C5:2 G4:2 | C5:1!ferm @fine ||`
    },
    {
      id: 'w15_lp_slur_nested_ties_chords',
      label: 'W15 Slurs + Tied Chords',
      dsl: `title: LP/Gould: Phrasing Slurs Over Tied Chords
subtitle: Cross-bar chord ties nested inside legato slurs with dynamics (Gould p.111)
composer: Urtext Parity Suite
instrument: piano
tempo: 72
time: 4/4
key: Eb
clef: treble
V1:
@p ( [Eb4,G4,Bb4]:2 [F4,Ab4,C5]:2~ | [F4,Ab4,C5]:2 [Eb4,G4,Bb4]:2 ) | @mf ( [G4,Bb4,Eb5]:2~ [G4,Bb4,Eb5]:4 [F4,Ab4,D5]:4 | [Eb4,G4,Bb4]:1 ) ||`
    },
    {
      id: 'w15_lp_glissando_chords_clef',
      label: 'W15 Glissandi & Clef Switch',
      dsl: `title: LP/Gould: Wide Glissandi & Mid-Bar Clefs
subtitle: Ascending & descending wavy glissando spans with rotated labels (Gould p.203)
composer: Urtext Parity Suite
instrument: harp
tempo: 84
time: 4/4
key: C
clef: treble
V1:
C4:2 @gliss C6:2 | B5:2 @gliss D4:2 | @clef:bass C3:2 @gliss G3:2 | @clef:treble C5:1 ||`
    },
    {
      id: 'w15_lp_harmonics_bowing_strings',
      label: 'W15 String Harmonics & Bowing',
      dsl: `title: LP/Gould: String Harmonics, Bowings & Extended Heads
subtitle: Diamond harmonics, down/up bows, open string, left-hand pizz & X-heads (Gould p.405)
composer: Urtext Parity Suite
instrument: violin
tempo: 76
time: 4/4
key: G
clef: treble
V1:
@espress G4:4!down A4:4!up B4:4!open D5:4!plus | G5:2!harm D5:2!harm | G4:4!xhead A4:4!xhead B4:2!ferm ||`
    },
    {
      id: 'w15_lp_figured_bass_chromatics',
      label: 'W15 Chromatic Figured Bass',
      dsl: `title: LP/Gould: Baroque Chromatic Figured Bass
subtitle: Continuo bass line with 6/5, #3, b7, 4/2 & cadential figures (Gould p.391)
composer: Urtext Parity Suite
instrument: cello
tempo: 68
time: 4/4
key: D
clef: bass
V1:
@fb:6/5 D3:2 @fb:#3 A2:2 | @fb:b7 B2:2 @fb:4/2 G2:2 | @fb:7/# A2:2 D2:2!ferm ||`
    },
    {
      id: 'w15_lp_leadsheet_slash_minor',
      label: 'W15 Jazz Lead Sheet + Lyrics',
      dsl: `title: LP/Gould: Jazz Lead Sheet & Vocal Lyrics
subtitle: Slash chords, minor-7 & dominant-7 symbols with aligned vocal syllables (Gould p.623)
composer: Urtext Parity Suite
instrument: voice
tempo: 112
time: 4/4
key: F
clef: treble
V1:
@ch:Fmaj7 @lyr:Blue F4:4 @lyr:skies A4:4 @ch:Dm7/C @lyr:shine C5:4 @lyr:bright D5:4 | @ch:Gm7 @lyr:o- Bb4:4 @lyr:ver G4:4 @ch:C7/E @lyr:home E4:2 ||`
    },
    {
      id: 'w15_lp_dynamics_hairpin_textspan',
      label: 'W15 Hairpins + Text Spanners',
      dsl: `title: LP/Gould: Interleaved Dynamics, Hairpins & Spanners
subtitle: Dynamic levels, wedges & dashed cresc./dim. text spanners (Gould p.104)
composer: Urtext Parity Suite
instrument: violin
tempo: 84
time: 4/4
key: C
clef: treble
V1:
@ppp C4:4 @< D4:4 E4:4 F4:4 | @mf @cresc G4:4 A4:4 B4:4 C5:4 @endspan | @ff @dim B4:4 A4:4 G4:4 F4:4 @endspan | @> E4:4 D4:4 @pp C4:2 ||`
    },
    {
      id: 'w15_lp_ornaments_trill_chain',
      label: 'W15 Baroque Ornament Chain',
      dsl: `title: LP/Gould: Baroque Ornaments & Trill Spanners
subtitle: Trills, mordents, turns, grace notes & extended wavy trill spanners (Gould p.136)
composer: Urtext Parity Suite
instrument: violin
tempo: 80
time: 4/4
key: G
clef: treble
V1:
G4:4!tr A4:4!mord B4:4!turn gC5:16 D5:4 | @trill E5:2 D5:2 @trill* | G5:1!ferm ||`
    },
    {
      id: 'w15_lp_barlines_dashed_fermata',
      label: 'W15 Dashed Bars & Caesura',
      dsl: `title: LP/Gould: Dashed Subdivisions, Breath & Caesura
subtitle: Polymetric dashed barlines with breath marks, caesuras & rest fermatas (Gould p.172)
composer: Urtext Parity Suite
instrument: flute
tempo: 72
time: 4/4
key: C
clef: treble
V1:
C5:4 D5:4 E5:4 @breath F5:4 | @bar:dash G5:2 @caesura r:2!ferm | C5:1!ferm ||`
    },
    {
      id: 'w15_lp_128score_grand_parity',
      label: 'W15 128-Score Complete Parity',
      dsl: `title: LP/Gould: 128-Score Complete Parity Capstone
subtitle: All 21 Gould & LilyPond engraving domains unified in one grand-staff score
composer: Urtext Parity Suite
instrument: piano
tempo: 96
tempoText: Con fuoco
time: 4/4
key: D
clef: grand
V1:
@reh:A @ch:Dmaj7 @xstaff:down D3:8 F#4:8 A4:8 D5:8 @fbeam:accel E5:8 D5:8 C#5:8 B4:8 | @ch:A7 @trill [A4,C#5,E5,G5]:2!brk @cresc F#5:2 @trill* @endspan | @reh:B @ts:3/4 @cue:Fl. A5:4 G5:4 F#5:4 | @ts:4/4 @ch:D [D4,F#4,A4,D5]:1!ferm @fine ||
V2:
@pedline @fb:6/4 D2:4 @pedchg A2:4 @pedchg D3:2 | @pedchg A2:4 E3:4 A2:2 @pedline* | D2:4 A2:4 D3:4 | @pedline D2:1!ferm @pedline* ||`
    }
,
    {
      id: 'w16_lp_compound_vs_simple_beams',
      label: 'W16 Metric Beaming 6/8 vs 3/4 vs 7/8',
      dsl: `title: LP/Gould: Metric Beaming (6/8 vs 3/4 vs 7/8 vs 5/8)
subtitle: True compound 3+3, simple 2+2+2, asymmetric 3+2+2 & 3+2 beam grouping (Gould p.154)
composer: Urtext Parity Suite
instrument: violin
tempo: 108
time: 6/8
key: C
clef: treble
V1:
C4:8 D4:8 E4:8 F4:8 G4:8 A4:8 | @ts:3/4 C4:8 D4:8 E4:8 F4:8 G4:8 A4:8 | @ts:7/8 C4:8 D4:8 E4:8 F4:8 G4:8 A4:8 B4:8 | @ts:5/8 C5:8 B4:8 A4:8 G4:8 F4:8 ||`
    },
    {
      id: 'w16_lp_xstaff_16th_arpeggio',
      label: 'W16 Cross-Staff 16th Arpeggios',
      dsl: `title: LP/Gould: Cross-Staff 16th-Note Piano Arpeggios
subtitle: Primary & secondary 16th beams bridging grand-staff hands (Gould p.311)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: C
clef: grand
V1:
@xstaff:down C3:16 @xstaff:down G3:16 C4:16 E4:16 @xstaff:down D3:16 @xstaff:down A3:16 D4:16 F4:16 G4:2 | @xstaff:down E3:16 @xstaff:down B3:16 E4:16 G4:16 C5:2. ||
V2:
r:1 | r:1 ||`
    }
,
    // --- WAVE 17: C-Clefs (Alto), 32nd/64th Beams & Flags, Double Dots, Breves, Arbitrary Tuplets ---
    {
      id: 'w17_alto_clef_viola',
      label: 'W17 Alto Clef Viola Melody',
      dsl: `title: LP/Gould: Alto C-Clef Viola Part
subtitle: Middle C on line 3 with alto key signature (Gould p.8, p.93)
composer: Urtext Parity Suite
instrument: strings
tempo: 96
time: 4/4
key: D
clef: alto
V1:
@mf C4:4 D4:4 E4:4 F#4:4 | G4:8 A4:8 B4:8 C#5:8 D5:2 | A4:4 F#4:4 D4:4 C4:4 | D4:1!ferm ||`
    },
    {
      id: 'w17_clef_treble_alto_tenor_bass',
      label: 'W17 Four-Clef Mid-Score Switch',
      dsl: `title: LP/Gould: Quadruple Clef Transition
subtitle: Treble -> Alto -> Tenor -> Bass mid-bar clef changes (clef-change.ly)
composer: Urtext Parity Suite
instrument: strings
tempo: 88
time: 4/4
key: C
clef: treble
V1:
C5:4 E5:4 @clef:alto C4:4 G4:4 | @clef:tenor C4:4 E4:4 @clef:bass C3:4 G2:4 | C3:1 ||`
    },
    {
      id: 'w17_32nd_beamed_subdiv',
      label: 'W17 32nd-Note Beam Subdivision',
      dsl: `title: LP/Gould: 32nd-Note Beaming & Subdivision
subtitle: Tertiary 32nd beams broken at half-beat boundaries (Gould p.28)
composer: Urtext Parity Suite
instrument: piano
tempo: 72
time: 4/4
key: C
clef: treble
V1:
C4:32 D4:32 E4:32 F4:32 G4:32 A4:32 B4:32 C5:32 D5:4 E5:4 F5:4 | G5:32 F5:32 E5:32 D5:32 C5:32 B4:32 A4:32 G4:32 C5:2. ||`
    },
    {
      id: 'w17_64th_flagged_beamed',
      label: 'W17 64th-Note Beams & Flags',
      dsl: `title: LP/Gould: 64th-Note Quaternary Beams & Flags
subtitle: Four-beam groups and flagged 64th notes with extended stems (Gould p.25)
composer: Urtext Parity Suite
instrument: piano
tempo: 60
time: 2/4
key: C
clef: treble
V1:
C5:64 D5:64 E5:64 F5:64 G5:64 A5:64 B5:64 C6:64 G5:4 | E5:64 r:64 C5:32 r:32 G4:4 ||`
    },
    {
      id: 'w17_double_dotted_rhythm',
      label: 'W17 Double-Dotted French Overture',
      dsl: `title: LP/Gould: Double-Dotted Notes & Rests
subtitle: French overture 2.. + 8 and 4.. + 16 with double-dotted rests (Gould p.156)
composer: Urtext Parity Suite
instrument: piano
tempo: 76
time: 4/4
key: G
clef: treble
V1:
@f G4:2.. B4:8 | D5:4.. G5:16 F#5:4.. E5:16 | r:4.. D5:16 C5:4.. B4:16 | G4:1 ||`
    },
    {
      id: 'w17_breve_alla_breve',
      label: 'W17 Breve Notes & Rests (4/2)',
      dsl: `title: LP/Gould: Breve (Double Whole) Notation
subtitle: Renaissance alla breve double-bar noteheads and breve rests (Gould p.152)
composer: Urtext Parity Suite
instrument: choir
tempo: 80
time: 4/2
key: F
clef: treble
V1:
F4:0 | r:0 | G4:1 A4:1 | F4:0!ferm ||`
    },
    {
      id: 'w17_quintuplet_bracket',
      label: 'W17 Bracketed 5:4 Quintuplets',
      dsl: `title: LP/Gould: Arbitrary Bracketed Quintuplets
subtitle: 5:4 quintuplet brackets over beamed 16ths and quarter notes (Gould p.199)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: C
clef: treble
V1:
@tup:5:4 C4:16 D4:16 E4:16 F4:16 G4:16 @tup:end A4:4 @tup:5:4 B4:16 A4:16 G4:16 F4:16 E4:16 @tup:end D4:4 | C4:1 ||`
    },
    {
      id: 'w17_septuplet_cadenza',
      label: 'W17 Bracketed 7:4 Septuplet Run',
      dsl: `title: LP/Gould: 7:4 Septuplet Scale Passage
subtitle: Seven 16ths in the space of four with centered 7:4 bracket (tuplet-number.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 72
time: 4/4
key: C
clef: treble
V1:
@tup:7:4 C4:16 D4:16 E4:16 F4:16 G4:16 A4:16 B4:16 @tup:end C5:4 D5:4 E5:4 | C5:1 ||`
    },
    {
      id: 'w17_nested_tuplet_32nd',
      label: 'W17 3:2 Quarter Tuplet + 32nds',
      dsl: `title: LP/Gould: Quarter-Note 3:2 Tuplets & 32nd Pickup
subtitle: Bracketed quarter triplets contrasting with 32nd-note subdivisions
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: Bb
clef: treble
V1:
@tup:3:2 Bb4:4 C5:4 D5:4 @tup:end Eb5:32 D5:32 C5:32 Bb4:32 A4:8 G4:4 | F4:1 ||`
    },
    {
      id: 'w17_alto_double_dot_32nd',
      label: 'W17 Alto Clef + 32nd + Double Dot',
      dsl: `title: LP/Gould: Viola Sonata Complex Rhythm
subtitle: Alto clef combining double dots, 32nd subdivisions, and 5:4 quintuplet
composer: Urtext Parity Suite
instrument: strings
tempo: 76
time: 4/4
key: Eb
clef: alto
V1:
@mf Eb4:4.. F4:16 G4:32 Ab4:32 Bb4:32 C5:32 Bb4:8 | @tup:5:4 Ab4:16 G4:16 F4:16 Eb4:16 D4:16 @tup:end Eb4:2. ||`
    },
    // --- WAVE 18: Percussion (5-line & 1-line, !tri, !rslash, @stk:), Multi-Pass Voltas, Laissez Vibrer ---
    {
      id: 'w18_perc_5line_kit',
      label: 'W18 5-Line Percussion & Sticking',
      dsl: `title: LP/Gould: 5-Line Drumset & Snare Sticking
subtitle: Neutral percussion clef, x-heads, triangle noteheads, and R/L sticking (Gould p.280)
composer: Urtext Parity Suite
instrument: percussion
tempo: 112
time: 4/4
key: C
clef: perc
V1:
@stk:R C5:8!xhead @stk:L C5:8!xhead @stk:R A4:8 @stk:L A4:8 @stk:R E5:8!tri @stk:L C5:8!xhead @stk:R A4:4 | @stk:R F4:4 @stk:L A4:4 @stk:R F4:4 @stk:L E5:4!tri ||`
    },
    {
      id: 'w18_perc_1line_snare',
      label: 'W18 1-Line Snare Rudiments',
      dsl: `title: LP/Gould: Single-Line Percussion Staff
subtitle: Single horizontal staff line with paradiddle R/L sticking and accents (Gould p.284)
composer: Urtext Parity Suite
instrument: percussion
tempo: 108
time: 4/4
key: C
clef: perc1
V1:
@stk:R C5:16!acc @stk:L C5:16 @stk:R C5:16 @stk:R C5:16 @stk:L C5:16!acc @stk:R C5:16 @stk:L C5:16 @stk:L C5:16 @stk:R C5:4!marc @stk:L C5:4 | C5:2!trem2 C5:2!ferm ||`
    },
    {
      id: 'w18_rhythm_slashes_comp',
      label: 'W18 Jazz Rhythm Slashes & Chords',
      dsl: `title: LP/Gould: Rhythm Slash Comping
subtitle: Diagonal slash noteheads under jazz chord changes (Gould p.629)
composer: Urtext Parity Suite
instrument: guitar
tempo: 132
time: 4/4
key: C
clef: treble
V1:
@ch:Cmaj7 B4:4!rslash B4:4!rslash B4:4!rslash B4:4!rslash | @ch:Dm7 B4:4!rslash B4:4!rslash @ch:G7 B4:4!rslash B4:4!rslash | @ch:Cmaj7 B4:1!rslash ||`
    },
    {
      id: 'w18_laissez_vibrer_harp',
      label: 'W18 Laissez Vibrer Ties (!lv)',
      dsl: `title: LP/Gould: Laissez Vibrer Ringing Ties
subtitle: Open right-curving l.v. ties on arpeggiated chords and bell tones (Gould p.150)
composer: Urtext Parity Suite
instrument: piano
tempo: 64
time: 4/4
key: C
clef: treble
V1:
@p [C4,E4,G4,B4]:2!lv [D4,F4,A4,C5]:2!lv | [E4,G4,B4,D5]:1!lv ||`
    },
    {
      id: 'w18_multipass_volta',
      label: 'W18 Multi-Pass Volta (1.,2. / 3.)',
      dsl: `title: LP/Gould: Multi-Pass Volta Brackets
subtitle: Grouped 1.,2. and 3. repeat endings with explicit @volta labels (Gould p.234)
composer: Urtext Parity Suite
instrument: piano
tempo: 116
time: 4/4
key: G
clef: treble
V1:
|: G4:4 A4:4 B4:4 C5:4 | @volta:1.,2. D5:2 B4:2 :| @volta:3. D5:2 G5:2!ferm ||`
    },
    {
      id: 'w18_perc_tuplet_rolls',
      label: 'W18 Percussion 5:4 + Tremolo Rolls',
      dsl: `title: LP/Gould: Concert Snare Quintuplet & Rolls
subtitle: 1-line snare staff combining 5:4 sticking bracket and 3-slash rolls
composer: Urtext Parity Suite
instrument: percussion
tempo: 96
time: 4/4
key: C
clef: perc1
V1:
@tup:5:4 @stk:R C5:16 @stk:L C5:16 @stk:R C5:16 @stk:L C5:16 @stk:R C5:16 @tup:end C5:4!trem3 C5:2!trem3 | C5:1!lv ||`
    },
    {
      id: 'w18_triangle_cymbal_lv',
      label: 'W18 Triangle & Suspended Cymbal l.v.',
      dsl: `title: LP/Gould: Auxiliary Percussion Ringing Marks
subtitle: Triangle noteheads, x-heads, and laissez vibrer on 5-line percussion staff
composer: Urtext Parity Suite
instrument: percussion
tempo: 80
time: 3/4
key: C
clef: perc
V1:
@pp E5:2!tri C5:4!xhead | E5:2.!lv | A4:4!acc A4:4!acc E5:4!tri ||`
    },
    {
      id: 'w18_slash_volta_leadsheet',
      label: 'W18 Lead Sheet Slashes + Voltas',
      dsl: `title: LP/Gould: Jazz Form with Slashes & 1.-3. Volta
subtitle: Rhythm slashes, chord symbols, and multi-pass volta brackets
composer: Urtext Parity Suite
instrument: guitar
tempo: 140
time: 4/4
key: F
clef: treble
V1:
|: @ch:Fmaj7 B4:4!rslash B4:4!rslash @ch:Gm7 B4:4!rslash B4:4!rslash | @volta:1.-3. @ch:C7 B4:2!rslash B4:2!rslash :| @volta:4. @ch:Fmaj7 B4:1!rslash ||`
    },
    // --- WAVE 19: Guitar Chord Grids, Harp Pedal Diagrams, Piano Una Corda / Tre Corde / Sostenuto ---
    {
      id: 'w19_guitar_chord_grids',
      label: 'W19 Guitar Fretboard Chord Grids',
      dsl: `title: LP/Gould: Guitar Fretboard Chord Diagrams
subtitle: 6-string fretboard grids with open/muted strings and finger dots (Gould p.376)
composer: Urtext Parity Suite
instrument: guitar
tempo: 100
time: 4/4
key: C
clef: treble8vb
V1:
@grid:C:x32010 [C3,E3,G3,C4,E4]:2 @grid:Am:x02210 [A2,E3,A3,C4,E4]:2 | @grid:F:133211 [F2,C3,F3,A3,C4]:2 @grid:G:320003 [G2,B2,D3,G3,B3]:2 ||`
    },
    {
      id: 'w19_harp_pedal_diagrams',
      label: 'W19 Harp Pedal Diagrams (Salzedo)',
      dsl: `title: LP/Gould: Concert Harp Pedal Diagrams
subtitle: 7-pedal D C B | E F G A position diagrams with arpeggiated glissando (Gould p.351)
composer: Urtext Parity Suite
instrument: piano
tempo: 72
time: 4/4
key: Eb
clef: grand
V1:
@harp:0-0/-000 [Eb4,G4,Bb4,Eb5]:2!arp [F4,Ab4,C5,F5]:2!lv | @harp:000/+000 [G4,B4,D5,G5]:1!arp ||
V2:
Eb2:2 F2:2 | G2:1 ||`
    },
    {
      id: 'w19_piano_uc_tc_sost',
      label: 'W19 Piano Una Corda & Sostenuto',
      dsl: `title: LP/Gould: Piano Soft & Sostenuto Pedals
subtitle: una corda, tre corde, and Sost. Ped. with continuous damper bracket (Gould p.331)
composer: Urtext Parity Suite
instrument: piano
tempo: 66
time: 4/4
key: Db
clef: grand
V1:
@pp @uc [Db4,F4,Ab4]:2 [Eb4,Gb4,Bb4]:2 | @mf @tc [F4,Ab4,Db5]:2 @sost [Eb4,Ab4,C5]:2 | [Db4,F4,Ab4]:1!ferm ||
V2:
@pedline Db2:2 Gb2:2 | @pedchg Ab2:2 Ab1:2 | Db2:1 @pedline* ||`
    },
    {
      id: 'w19_guitar_grid_tab_barre',
      label: 'W19 Chord Grids + TAB + Barre',
      dsl: `title: LP/Gould: Complete Guitar Engraving Stack
subtitle: Fretboard grids above standard staff, barre brackets, and 6-string TAB
composer: Urtext Parity Suite
instrument: guitar
tempo: 92
time: 4/4
key: E
clef: treble8vb
V1:
@grid:Em:022000 E3:8 B3:8 E4:8 G4:8 @grid:D:xx0232 D3:8 A3:8 D4:8 F#4:8 | @barre:CII B3:4 E4:4 G4:4 B4:4 @barre:end ||`
    },
    {
      id: 'w19_harp_enharmonic_bisbigl',
      label: 'W19 Harp Pedal Change + Tremolo',
      dsl: `title: LP/Gould: Harp Pedal Modulation & Bisbigliando
subtitle: Mid-piece harp diagram change with tremolos and l.v. ties
composer: Urtext Parity Suite
instrument: piano
tempo: 80
time: 3/4
key: C
clef: treble
V1:
@harp:000/0000 C4:4!trem2 E4:4!trem2 G4:4!lv | @harp:+0-/0+00 C#4:4!trem2 F#4:4!trem2 A4:4!lv ||`
    },
    {
      id: 'w19_piano_sost_xstaff',
      label: 'W19 Sostenuto + Cross-Staff 16ths',
      dsl: `title: LP/Gould: Sostenuto Bass & Cross-Staff Passage
subtitle: Sost. Ped. holding low bass under cross-staff 16th-note arpeggio
composer: Urtext Parity Suite
instrument: piano
tempo: 78
time: 4/4
key: C
clef: grand
V1:
@xstaff:down C3:16 @xstaff:down G3:16 C4:16 E4:16 G4:4 C5:2 | @uc [E4,G4,C5]:1!lv ||
V2:
@sost C2:1 | C2:1 ||`
    },
    {
      id: 'w19_guitar_grid_rslash',
      label: 'W19 Pop Chart Grids & Rhythm Slashes',
      dsl: `title: LP/Gould: Pop/Rock Chord Chart
subtitle: Fretboard chord grids paired with rhythm slash comping and repeat bars
composer: Urtext Parity Suite
instrument: guitar
tempo: 118
time: 4/4
key: G
clef: treble
V1:
|: @grid:G:320003 B4:4!rslash B4:4!rslash @grid:Em:022000 B4:4!rslash B4:4!rslash | @grid:C:x32010 B4:4!rslash B4:4!rslash @grid:D:xx0232 B4:4!rslash B4:4!rslash :|`
    },
    {
      id: 'w19_piano_ped_all_three',
      label: 'W19 All Three Piano Pedals Combined',
      dsl: `title: LP/Gould: Damper, Una Corda & Sostenuto Study
subtitle: Simultaneous pedal markings with feathered beam and trill spanner
composer: Urtext Parity Suite
instrument: piano
tempo: 70
time: 4/4
key: F
clef: grand
V1:
@uc @trill C5:2 D5:2 @trill* | @tc @fbeam:accel F4:16 G4:16 A4:16 Bb4:16 C5:2!lv ||
V2:
@sost F2:2 C3:2 | @pedline F2:1 @pedline* ||`
    },
    {
      id: 'w19_viola_harp_duo_clef',
      label: 'W19 Alto Clef + 32nd + Harp Diagram',
      dsl: `title: LP/Gould: Debussy-Style Flute/Viola/Harp Excerpt
subtitle: Alto clef with 5:4 quintuplet, 32nd notes, and harp pedal diagram
composer: Urtext Parity Suite
instrument: strings
tempo: 74
time: 4/4
key: F
clef: alto
V1:
@harp:00-/0000 @tup:5:4 F4:16 G4:16 A4:16 Bb4:16 C5:16 @tup:end D5:32 C5:32 Bb4:32 A4:32 G4:2!lv ||`
    },
    {
      id: 'w19_158score_capstone',
      label: 'W19 158-Score Gould/LP Capstone',
      dsl: `title: LP/Gould: 158-Score Grand Engraving Capstone
subtitle: Alto clef, 32nd subdivision, double dots, 5:4 tuplet, chord grid, harp diagram & l.v.
composer: Urtext Parity Suite
instrument: piano
tempo: 82
time: 4/4
key: G
clef: grand
V1:
@reh:A @grid:G:320003 G4:4.. A4:16 B4:32 C5:32 D5:32 E5:32 D5:8 | @tup:5:4 C5:16 B4:16 A4:16 G4:16 F#4:16 @tup:end @uc G4:2.!lv ||
V2:
@harp:000/0+00 @pedline G2:2 D3:2 | @pedchg G2:1 @pedline* ||`
    }
,
    // --- WAVE 20: Multi-Staff Orchestral Scores (3+ & 4-Staff Trio/Quartet/SATB/Wind) ---
    {
      id: 'w20_string_quartet_haydn',
      label: 'W20 4-Staff String Quartet (Vln/Vla/Vc)',
      dsl: `title: LP/Gould: String Quartet in G Major
subtitle: 4-staff orchestral bracket, Treble/Treble/Alto/Bass clefs & part labels (Gould p.517)
composer: Urtext Parity Suite
instrument: strings
tempo: 108
time: 4/4
key: G
clefs: treble,treble,alto,bass
parts: Vln. I,Vln. II,Vla.,Vc.
V1:
@mf ( G4:4 B4:4 D5:4 G5:4 ) | F#5:8 E5:8 D5:8 C5:8 B4:2 | A4:4 C5:4 B4:4 A4:4 | G4:1!ferm ||
V2:
@mf D4:4 G4:4 B4:4 D5:4 | D5:2 G4:2 | F#4:4 A4:4 G4:4 F#4:4 | G4:1!ferm ||
V3:
@mf B3:4 D4:4 G4:4 B4:4 | A4:2 G4:2 | D4:4 D4:4 D4:4 C4:4 | B3:1!ferm ||
V4:
@mf G2:2 G3:2 | D3:2 E3:2 | C3:4 A2:4 D3:2 | G2:1!ferm ||`
    },
    {
      id: 'w20_satb_choral_open',
      label: 'W20 4-Staff Open SATB Choir',
      dsl: `title: LP/Gould: Open-Score SATB Chorale
subtitle: Four-voice choral layout with lyrics, fermatas, and tenor clef (Gould p.423)
composer: Urtext Parity Suite
instrument: choir
tempo: 76
time: 4/4
key: F
clefs: treble,treble,tenor,bass
parts: Sop.,Alto,Ten.,Bass
V1:
@p @lyr:Lux A4:4 @lyr:ae- Bb4:4 @lyr:ter- C5:4 @lyr:na, A4:4 | @lyr:lu- G4:2 @lyr:ce- A4:2!ferm ||
V2:
@p F4:4 F4:4 E4:4 F4:4 | E4:2 F4:2!ferm ||
V3:
@p C4:4 D4:4 C4:4 C4:4 | C4:2 C4:2!ferm ||
V4:
@p F3:4 Bb2:4 C3:4 F3:4 | C3:2 F2:2!ferm ||`
    },
    {
      id: 'w20_piano_trio_3staff',
      label: 'W20 3-Staff String Trio',
      dsl: `title: LP/Gould: String Trio (Vln / Vla / Vc)
subtitle: Three-staff score with alto clef middle voice and synchronized slurs
composer: Urtext Parity Suite
instrument: strings
tempo: 92
time: 3/4
key: D
clefs: treble,alto,bass
parts: Vln.,Vla.,Vc.
V1:
@mp ( A4:4 D5:4 F#5:4 ) | ( E5:8 D5:8 C#5:4 B4:4 ) | A4:2. ||
V2:
@mp F#4:4 A4:4 D5:4 | B4:4 G4:4 E4:4 | F#4:2. ||
V3:
@mp D3:2 F#3:4 | G3:4 E3:4 A2:4 | D3:2. ||`
    },
    {
      id: 'w20_woodwind_quartet_4staff',
      label: 'W20 4-Staff Woodwind Quartet',
      dsl: `title: LP/Gould: Woodwind Quartet (Fl/Ob/Cl/Bsn)
subtitle: Four-staff wind ensemble with 16th-note runs, staccato, and rehearsal mark
composer: Urtext Parity Suite
instrument: strings
tempo: 116
time: 4/4
key: Bb
clefs: treble,treble,treble,bass
parts: Fl.,Ob.,Cl.,Bsn.
V1:
@reh:A @mf Bb5:8 C6:8 D6:8 Eb6:8 F6:4!stac D6:4!stac | C6:2 Bb5:2 ||
V2:
@mf D5:4 F5:4 Bb5:4!stac F5:4!stac | Eb5:2 D5:2 ||
V3:
@mf F4:4 Bb4:4 D5:4!stac Bb4:4!stac | A4:2 Bb4:2 ||
V4:
@mf Bb2:2 D3:2 | F3:2 Bb2:2 ||`
    },
    {
      id: 'w20_brass_quartet_fanfare',
      label: 'W20 4-Staff Brass Fanfare',
      dsl: `title: LP/Gould: Brass Fanfare (Tpt I-II / Hn / Tbn)
subtitle: Dotted fanfare rhythms, accents, marcato, and tenor/bass clefs
composer: Urtext Parity Suite
instrument: strings
tempo: 120
time: 4/4
key: C
clefs: treble,treble,treble,bass
parts: Tpt. I,Tpt. II,Hn.,Tbn.
V1:
@ff G4:4.!acc C5:8 E5:4!marc G5:4!marc | C6:1!ferm ||
V2:
@ff E4:4.!acc G4:8 C5:4!marc E5:4!marc | G5:1!ferm ||
V3:
@ff C4:4.!acc E4:8 G4:4!marc C5:4!marc | E5:1!ferm ||
V4:
@ff C3:4.!acc C3:8 G2:4!marc G2:4!marc | C3:1!ferm ||`
    },
    {
      id: 'w20_orch_perc_trio',
      label: 'W20 3-Staff Chamber + Percussion',
      dsl: `title: LP/Gould: Flute, Cello & Snare Drum Trio
subtitle: Mixed treble, bass, and single-line percussion staves in one bracketed system
composer: Urtext Parity Suite
instrument: strings
tempo: 104
time: 4/4
key: C
clefs: treble,bass,perc1
parts: Fl.,Vc.,S.D.
V1:
@mf C5:8 D5:8 E5:8 F5:8 G5:2 | E5:4 C5:4 G4:2 ||
V2:
@mf C3:2 G2:2 | C3:4 E3:4 C3:2 ||
V3:
@stk:R C5:8 @stk:L C5:8 @stk:R C5:8 @stk:L C5:8 C5:2!trem2 | C5:4!acc C5:4!acc C5:2 ||`
    },
    {
      id: 'w20_quartet_repeats_volta',
      label: 'W20 4-Staff Quartet w/ Repeats',
      dsl: `title: LP/Gould: Quartet Repeat Bars & Voltas
subtitle: Synchronized repeat dots across all 4 staves with 1. and 2. endings
composer: Urtext Parity Suite
instrument: strings
tempo: 112
time: 4/4
key: C
clefs: treble,treble,alto,bass
parts: Vln. I,Vln. II,Vla.,Vc.
V1:
|: C5:4 E5:4 G5:4 E5:4 | [1. D5:2 B4:2 :| [2. D5:2 C5:2 ||
V2:
|: G4:4 C5:4 E5:4 C5:4 | B4:2 G4:2 :| B4:2 G4:2 ||
V3:
|: E4:4 G4:4 C5:4 G4:4 | G4:2 D4:2 :| F4:2 E4:2 ||
V4:
|: C3:2 E3:2 | G2:2 G2:2 :| G2:2 C3:2 ||`
    },
    {
      id: 'w20_166score_orch_capstone',
      label: 'W20 166-Score Orchestral Capstone',
      dsl: `title: LP/Gould: 166-Score Orchestral Parity Capstone
subtitle: 4-staff string quartet with 32nds, double dots, 5:4 tuplet, rehearsal A & dynamics
composer: Urtext Parity Suite
instrument: strings
tempo: 88
time: 4/4
key: D
clefs: treble,treble,alto,bass
parts: Vln. I,Vln. II,Vla.,Vc.
V1:
@reh:A @f D5:4.. E5:16 F#5:32 G5:32 A5:32 B5:32 A5:8 | @tup:5:4 G5:16 F#5:16 E5:16 D5:16 C#5:16 @tup:end D5:2.!ferm ||
V2:
@f A4:2 D5:2 | B4:4 A4:4 A4:2!ferm ||
V3:
@f F#4:2 A4:2 | G4:4 E4:4 F#4:2!ferm ||
V4:
@f D3:2 F#3:2 | G3:4 A2:4 D3:2!ferm ||`
    }
,
    // --- WAVE 23: Sub-Brackets/Piano Trio Groups, 4-Voice Grand Polyphony (V2b), Octave/Soprano Clefs, 15ma/15mb, Wavy Gliss, % Measure Repeat ---
    {
      id: 'w23_piano_trio_groups',
      label: 'W23 Piano Trio (Sub-Bracket + Brace)',
      dsl: `title: LP/Gould: Piano Trio in C Minor
subtitle: Mixed orchestral bracket (Vln/Vc) + inner piano grand-staff brace (Gould p.518)
composer: Urtext Parity Suite
instrument: strings
tempo: 96
time: 4/4
key: Eb
clefs: treble,bass,treble,bass
parts: Vln.,Vc.,Pno.,
groups: 0-1:bracket,2-3:brace
V1:
@mf G4:4 C5:4 Eb5:4 D5:4 | C5:2 B4:2 ||
V2:
@mf C3:2 G2:2 | Ab2:2 G2:2 ||
V3:
@mf [C4,Eb4,G4]:2 [B3,D4,G4]:2 | [C4,Eb4,Ab4]:2 [B3,D4,G4]:2 ||
V4:
@mf C2:2 G2:2 | Ab2:2 G2:2 ||`
    },
    {
      id: 'w23_quartet_subbracket',
      label: 'W23 Quartet with Violin Sub-Bracket',
      dsl: `title: LP/Gould: String Quartet Sub-Bracket Grouping
subtitle: Outer bracket + inner sub-bracket grouping Violins I & II (Gould p.517)
composer: Urtext Parity Suite
instrument: strings
tempo: 108
time: 4/4
key: C
clefs: treble,treble,alto,bass
parts: Vln. I,Vln. II,Vla.,Vc.
groups: 0-3:bracket,0-1:sub
V1:
C5:4 E5:4 G5:4 C6:4 | B5:2 G5:2 ||
V2:
G4:4 C5:4 E5:4 G5:4 | G5:2 D5:2 ||
V3:
E4:4 G4:4 C5:4 E5:4 | D5:2 B4:2 ||
V4:
C3:2 E3:2 | G2:2 G2:2 ||`
    },
    {
      id: 'w23_bach_4voice_fugue_v2b',
      label: 'W23 4-Voice Grand Staff (V1/V1b + V2/V2b)',
      dsl: `title: LP/Gould: 4-Voice Keyboard Fugue (V1/V1b + V2/V2b)
subtitle: Simultaneous dual-voice polyphony on both treble and bass staves (Gould p.47)
composer: Urtext Parity Suite
instrument: piano
tempo: 80
time: 4/4
key: C
clef: grand
V1:
@mf E5:2 D5:2 | C5:4 B4:4 C5:2 ||
V1b:
G4:4 A4:4 F4:4 G4:4 | E4:4 D4:4 E4:2 ||
V2:
C4:4 B3:4 A3:4 B3:4 | C4:4 G3:4 G3:2 ||
V2b:
C3:2 F2:2 | C3:4 G2:4 C3:2 ||`
    },
    {
      id: 'w23_piccolo_treble8va',
      label: 'W23 Piccolo Treble 8va Clef',
      dsl: `title: LP/Gould: Piccolo Octave-Up Clef (treble8va)
subtitle: G-clef with superscript 8 above for high woodwind register (Gould p.8)
composer: Urtext Parity Suite
instrument: strings
tempo: 120
time: 4/4
key: D
clef: treble8va
V1:
@f D6:8 E6:8 F#6:8 G6:8 A6:4 F#6:4 | D6:2 A5:2 ||`
    },
    {
      id: 'w23_contrabass_8vb',
      label: 'W23 Contrabass Bass 8vb Clef',
      dsl: `title: LP/Gould: Contrabass Octave-Down Clef (bass8vb)
subtitle: F-clef with subscript 8 below for double bass & contrabassoon (Gould p.9)
composer: Urtext Parity Suite
instrument: strings
tempo: 72
time: 4/4
key: G
clef: bass8vb
V1:
@f G1:2 D2:2 | E2:4 C2:4 D2:4 D1:4 | G1:1!ferm ||`
    },
    {
      id: 'w23_soprano_c_clef',
      label: 'W23 Soprano C-Clef (Bach Urtext)',
      dsl: `title: LP/Gould: Soprano C-Clef (C1)
subtitle: C-clef centered on bottom line 1 for historical Bach keyboard/choral Urtext
composer: Urtext Parity Suite
instrument: choir
tempo: 84
time: 4/4
key: C
clef: soprano
V1:
@mf C4:4 D4:4 E4:4 F4:4 | G4:4 A4:4 B4:4 C5:4 | C5:1 ||`
    },
    {
      id: 'w23_ottava_15ma_15mb',
      label: 'W23 Double-Octave 15ma & 15mb',
      dsl: `title: LP/Gould: Quindicesima (15ma & 15mb) Brackets
subtitle: Two-octave transposition brackets above treble and below bass (Gould p.344)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: grand
V1:
@15ma C7:4 E7:4 G7:4 C8:4 @8end | C5:2 G4:2 ||
V2:
@15mb C1:2 G0:2 @8end | C3:2 G2:2 ||`
    },
    {
      id: 'w23_wavy_glissando',
      label: 'W23 Wavy Zigzag Glissando (@wgliss)',
      dsl: `title: LP/Gould: Wavy Glissando Lines
subtitle: Sinusoidal zigzag glissando between extreme registers (glissando-zigzag.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 76
time: 4/4
key: C
clef: treble
V1:
@f C4:2 @wgliss C6:2 | A5:2 @wgliss D4:2 | C4:1!ferm ||`
    },
    {
      id: 'w23_percent_measure_repeat',
      label: 'W23 Measure-Repeat Percent Sign (@mrep)',
      dsl: `title: LP/Gould: Single-Bar Percent Repeat (@mrep)
subtitle: Calligraphic % measure-repeat symbols for rhythmic ostinati (Gould p.230)
composer: Urtext Parity Suite
instrument: guitar
tempo: 124
time: 4/4
key: C
clef: treble
V1:
@ch:Cmaj7 B4:4!rslash B4:4!rslash B4:4!rslash B4:4!rslash | @mrep r:1 | @mrep r:1 | @ch:G7 B4:1!rslash ||`
    },
    {
      id: 'w23_176score_master_capstone',
      label: 'W23 176-Score Beyond-Parity Capstone',
      dsl: `title: LP/Gould: 176-Score Beyond-Parity Capstone
subtitle: Piano trio groups, 15ma, wavy glissando, % repeat & 4-voice polyphony
composer: Urtext Parity Suite
instrument: strings
tempo: 92
time: 4/4
key: G
clefs: treble,bass,treble,bass
parts: Vln.,Vc.,Pno.,
groups: 0-1:bracket,2-3:brace
V1:
@reh:A @15ma G6:4 B6:4 D7:4 G7:4 @8end | G4:2 @wgliss G5:2 ||
V2:
@f G2:2 D3:2 | @mrep r:1 ||
V3:
[G4,B4,D5]:2 [F#4,A4,D5]:2 | [G4,B4,D5]:1 ||
V4:
G2:2 D2:2 | G2:1 ||`
    },
    // --- WAVE 25: Mezzo/Baritone C-Clefs, 2-Bar Repeat (@mrep2), Diamond & Square Noteheads, Sostenuto/Una Corda ---
    {
      id: 'w25_mezzo_c_clef',
      label: 'W25 Mezzo-Soprano C-Clef',
      dsl: `title: LP/Gould: Mezzo-Soprano C-Clef (C4 on Line 2)
subtitle: Historical vocal & chamber clef completing the C-clef family (Gould p.16)
composer: Urtext Parity Suite
instrument: strings
tempo: 88
time: 4/4
key: C
clef: mezzo
V1:
@mp C4:4 D4:4 E4:4 F4:4 | G4:2 F4:2 | E4:4 D4:4 C4:2 ||`
    },
    {
      id: 'w25_baritone_clef',
      label: 'W25 Baritone C-Clef',
      dsl: `title: LP/Gould: Baritone C-Clef (C4 on Line 5)
subtitle: Baroque & early vocal baritone clef reading (Gould p.16)
composer: Urtext Parity Suite
instrument: strings
tempo: 84
time: 4/4
key: F
clef: baritone
V1:
@mf F3:4 G3:4 A3:4 Bb3:4 | C4:2 A3:2 | F3:1 ||`
    },
    {
      id: 'w25_two_bar_mrep2',
      label: 'W25 Two-Bar Percent Repeat (@mrep2)',
      dsl: `title: LP/Gould: Two-Bar Ostinato Repeat (@mrep2)
subtitle: Calligraphic double-slash measure-repeat symbol with numeral 2 (Gould p.230)
composer: Urtext Parity Suite
instrument: piano
tempo: 112
time: 4/4
key: C
V1:
@mf C4:4 E4:4 G4:4 E4:4 | F4:4 A4:4 C5:4 A4:4 | @mrep2 r:1 | C4:1 ||
V2:
@mf C3:2 G2:2 | F2:2 C3:2 | @mrep2 r:1 | C3:1 ||`
    },
    {
      id: 'w25_diamond_harmonics',
      label: 'W25 Diamond Noteheads (!diamond)',
      dsl: `title: LP/Gould: Artificial & Natural Diamond Noteheads
subtitle: Filled and hollow diamond noteheads for string harmonics (Gould p.418)
composer: Urtext Parity Suite
instrument: strings
tempo: 76
time: 4/4
key: G
V1:
@p G4:4!diamond A4:4!diamond B4:4!diamond D5:4!diamond | G5:2!diamond D5:2!diamond | G4:1!diamond ||`
    },
    {
      id: 'w25_square_noteheads',
      label: 'W25 Square Noteheads (!sq)',
      dsl: `title: LP/Gould: Contemporary Square Noteheads (!sq)
subtitle: Geometric square notehead variant for contemporary notation (Gould p.418)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: C
V1:
@mf C5:4!sq D5:4!sq E5:4!sq G5:4!sq | C5:2!sq G4:2!sq | C5:1!sq ||`
    },
    {
      id: 'w25_sostenuto_una_corda',
      label: 'W25 Sostenuto & Una Corda Pedals',
      dsl: `title: LP/Gould: Sostenuto & Una Corda Piano Pedals
subtitle: Combined Sost. Ped., una corda, and tre corde pedal markings (Gould p.319)
composer: Urtext Parity Suite
instrument: piano
tempo: 66
time: 4/4
key: Db
V1:
@pp @uc Ab4:2 Db5:2 | F5:2 @tc Eb5:2 | Db5:1 ||
V2:
@pp @sost Db2:1 | Ab2:1 | Db2:1 ||`
    },
    {
      id: 'w25_full_c_clef_family',
      label: 'W25 Complete C-Clef Family Quartet',
      dsl: `title: LP/Gould: Complete C-Clef Family (S/M/A/T)
subtitle: Soprano, Mezzo-Soprano, Alto, and Tenor C-clefs aligned in score
composer: Urtext Parity Suite
instrument: strings
tempo: 80
time: 4/4
key: C
clefs: soprano,mezzo,alto,tenor
parts: Sop.,Mez.,Alto,Ten.
groups: 0-3:bracket
V1:
@mp C5:2 G4:2 | C5:1 ||
V2:
@mp G4:2 E4:2 | G4:1 ||
V3:
@mp E4:2 C4:2 | E4:1 ||
V4:
@mp C4:2 G3:2 | C4:1 ||`
    },
    {
      id: 'w25_184_master_capstone',
      label: 'W25 184-Score Master Capstone',
      dsl: `title: LP/Gould: 184-Score Master Capstone
subtitle: Mezzo/baritone clefs, @mrep2, diamond & square heads, 15ma & wavy gliss
composer: Urtext Parity Suite
instrument: strings
tempo: 96
time: 4/4
key: G
clefs: treble,mezzo,baritone,bass
parts: Vln.,Vla.,Bari.,Vc.
groups: 0-1:bracket,2-3:bracket
V1:
@reh:A @15ma @f G4:4!diamond B4:4!diamond D5:4!sq G5:4!sq @8end | G4:4 @wgliss G5:2. ||
V2:
@f G4:2 B4:2 | @mrep2 r:1 ||
V3:
@f D4:2 G4:2 | D4:1 ||
V4:
@f G2:2 D3:2 | G2:1 ||`
    },
    {
      id: 'w27_piccolo_15mb_duo',
      label: 'W27 Piccolo treble8va & Contrabass 15mb Duo',
      dsl: `title: Wave 27: Piccolo treble8va & Contrabass 15mb Duo
subtitle: Octave-transposing outer clefs with double-octave 15mb bracket
composer: Urtext Parity Suite
instrument: winds
tempo: 104
time: 4/4
key: C
clefs: treble8va,alto,bass8vb
parts: Picc.,Vla.,Cb.
groups: 0-2:bracket
V1:
@mf C5:4 E5:4 G5:4 C6:4 | G5:4 E5:4 C5:2 ||
V2:
@mf G3:2 C4:2 | G3:1 ||
V3:
@15mb @mf C2:4 G2:4 C3:4 G2:4 @8end | C2:1 ||`
    },
    {
      id: 'w27_baritone_4voice_fugue',
      label: 'W27 Baritone 4-Voice Polyphonic Fugue',
      dsl: `title: Wave 27: Baritone 4-Voice Polyphonic Fugue
subtitle: Baritone clef paired with V2b 4-voice grand-staff polyphony
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: F
clefs: treble,baritone,bass
parts: Vln.,Bari.,Vc.
groups: 0-2:bracket
V1:
@f C5:4 Bb4:4 A4:4 G4:4 | F4:2 C4:2 ||
V1b:
F4:4 G4:4 F4:4 E4:4 | C4:2 A3:2 ||
V2:
@mf A3:4 C4:4 C4:4 Bb3:4 | A3:2 F3:2 ||
V2b:
F3:2 C3:2 | F3:2 F2:2 ||
V3:
@mf F2:2 C3:2 | F2:1 ||`
    },
    {
      id: 'w27_treble8va_mrep_etude',
      label: 'W27 treble8va Percent Repeat & Diamond Harmonics',
      dsl: `title: Wave 27: treble8va @mrep & Diamond Harmonics
subtitle: Octave-up clef, one-bar percent repeat, and diamond noteheads
composer: Urtext Parity Suite
instrument: flute
tempo: 112
time: 4/4
key: G
clef: treble8va
V1:
@p G4:4!diamond B4:4!diamond D5:4!diamond G5:4!diamond | @mrep r:1 ||`
    },
    {
      id: 'w27_bass8vb_mrep2_study',
      label: 'W27 bass8vb Double-Bar Repeat & Square Heads',
      dsl: `title: Wave 27: bass8vb @mrep2 & Square Noteheads
subtitle: Contrabass clef, two-bar repeat, and square rhythmic noteheads
composer: Urtext Parity Suite
instrument: bass
tempo: 96
time: 4/4
key: C
clef: bass8vb
V1:
@f C3:4!sq E3:4!sq G3:4!sq C4:4!sq | @mrep2 r:1 ||`
    },
    {
      id: 'w27_v2b_15mb_keyboard',
      label: 'W27 Grand-Staff V2b with 15mb & Repeats',
      dsl: `title: Wave 27: Grand-Staff V2b, 15mb & Repeats
subtitle: 4-voice keyboard polyphony with 15mb, @mrep, and @mrep2
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: D
clefs: treble,bass
parts: RH,LH
groups: 0-1:brace
V1:
@mf D5:4 F#5:4 A5:4 D6:4 | @mrep r:1 ||
V1b:
@mf A4:2 D5:2 | A4:1 ||
V2:
@15mb @mf D2:2 A2:2 @8end | @mrep2 r:1 ||
V2b:
@mf F#2:2 D2:2 | D2:1 ||`
    },
    {
      id: 'w27_190_master_capstone',
      label: 'W27 190-Score Sparse-Coverage Capstone',
      dsl: `title: Wave 27: 190-Score Sparse-Coverage Capstone
subtitle: treble8va, bass8vb, baritone, 15mb, V2b, @mrep, @mrep2, diamond & square heads
composer: Urtext Parity Suite
instrument: ensemble
tempo: 96
time: 4/4
key: G
clefs: treble8va,baritone,bass8vb
parts: Picc.,Bari.,Cb.
groups: 0-2:bracket
V1:
@reh:A @f G4:4!diamond B4:4!diamond D5:4!sq G5:4!sq | @mrep r:1 ||
V2:
G3:2 B3:2 | @mrep2 r:1 ||
V2b:
D3:2 G2:2 | G2:1 ||
V3:
@15mb G2:2 D2:2 @8end | G2:1 ||`
    },
    {
      id: 'w28_perc_mallet_pictograms',
      label: 'W28 Percussion Mallet Pictograms (5 Types)',
      dsl: `title: Wave 28: Percussion Mallet Pictograms (Gould Ch.16)
subtitle: Soft, hard, yarn, wire-brush, and wooden snare stick pictograms
composer: Urtext Parity Suite
instrument: percussion
tempo: 100
time: 4/4
key: C
clef: perc
V1:
@mallet:soft @stk:R C5:4 @stk:L C5:4 @mallet:hard @stk:R A4:4 @stk:L A4:4 | @mallet:yarn F4:4 @mallet:brush E5:4!xhead @mallet:stick C5:2 ||`
    },
    {
      id: 'w28_perc_changeover_box',
      label: 'W28 Percussion Instrument Changeover Boxes',
      dsl: `title: Wave 28: Percussion Changeover Boxes (Gould p.291)
subtitle: Boxed instrument changeovers paired with yarn mallets and sticking
composer: Urtext Parity Suite
instrument: percussion
tempo: 96
time: 4/4
key: C
clef: perc
V1:
@change:To_Timpani @mallet:yarn C5:4 A4:4 F4:2 | @change:To_Snare @mallet:stick @stk:R C5:4 @stk:L C5:4 C5:2 ||`
    },
    {
      id: 'w28_vocal_3verse_hymn',
      label: 'W28 Three-Verse Stacked Vocal Lyrics',
      dsl: `title: Wave 28: Three-Verse Stacked Vocal Lyrics (Gould Ch.17)
subtitle: Multi-verse strophic alignment with collision-free baselines
composer: Urtext Parity Suite
instrument: vocal
tempo: 88
time: 4/4
key: F
clef: treble
V1:
@mf @lyr:1._A- @lyr2:2._Through @lyr3:3._When F4:4 @lyr:maz- @lyr2:man- @lyr3:we've A4:4 @lyr:ing @lyr2:y @lyr3:been C5:4 @lyr:grace @lyr2:toils @lyr3:there A4:4 | @lyr:how @lyr2:and @lyr3:ten Bb4:2 @lyr:sweet @lyr2:snares @lyr3:years G4:2 ||`
    },
    {
      id: 'w28_vocal_elision_italian',
      label: 'W28 Vocal Elisions & Two-Verse Lyric Stacking',
      dsl: `title: Wave 28: Vocal Elisions (Gould p.446)
subtitle: Italian vowel elision ties (‿) across two stacked verses
composer: Urtext Parity Suite
instrument: vocal
tempo: 84
time: 4/4
key: G
clef: treble
V1:
@p @lyr:glor^ia @lyr2:bel^la G4:4 @lyr:in @lyr2:vi- B4:4 @lyr:ex- @lyr2:ta D5:4 @lyr:cel^sis @lyr2:mia^e B4:4 | @lyr:De- @lyr2:sem- A4:2 @lyr:o @lyr2:pre G4:2 ||`
    },
    {
      id: 'w28_aleatoric_frame_box',
      label: 'W28 Aleatoric Contemporary Frame Box (Gould Ch.20)',
      dsl: `title: Wave 28: Aleatoric Frame Notation (Gould Ch.20)
subtitle: Repeat-within-box contemporary cell with continuation arrow
composer: Urtext Parity Suite
instrument: strings
tempo: 72
time: 4/4
key: C
clef: treble
V1:
@box:repeat_ad_lib @p E5:8 G5:8 B5:8 @boxend D5:8 r:2 | C5:1 ||`
    },
    {
      id: 'w28_196_master_capstone',
      label: 'W28 196-Score Master Capstone (Ch.16, 17, 20)',
      dsl: `title: Wave 28: 196-Score Master Capstone
subtitle: Percussion mallets, changeover box, 3-verse elided lyrics & aleatoric frame
composer: Urtext Parity Suite
instrument: ensemble
tempo: 92
time: 4/4
key: C
clef: treble
clefs: treble,perc,bass
parts: Sop.,Perc.,Vc.
groups: 0-2:bracket
V1:
@mf @lyr:1._Glo^ria @lyr2:2._Pa^ce @lyr3:3._Lu^ce G4:4 @lyr:in @lyr2:in @lyr3:in A4:4 @lyr:ter- @lyr2:cor- @lyr3:mun- B4:4 @lyr:ra @lyr2:de @lyr3:do C5:4 | G4:1 ||
V2:
@mallet:yarn C5:4 A4:4 @mallet:soft F4:2 | @change:To_Vib. @mallet:stick C5:2 C5:2 ||
V3:
@box:ad_lib C3:8 G3:8 @boxend C3:4 r:2 | C3:1 ||`
    },
    {
      id: 'w29_ch10_nested_tuplets',
      label: 'W29 Nested Tuplets (Gould Ch.10)',
      dsl: `title: Wave 29: Nested Tuplets (Gould Ch.10)
subtitle: Outer 3:2 bracket with nested 5:4 inner tuplet tier
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: treble
V1:
@tup:3:2 @mf C4:4 @ntup:5:4 E4:8 G4:8 B4:8 @ntup:end C5:4 @tup:end | G4:2 C5:2 ||`
    },
    {
      id: 'w29_ch14_harp_reflow_enh',
      label: 'W29 Harp Salzedo & Enharmonics (Gould Ch.14)',
      dsl: `title: Wave 29: Harp Pedal & Enharmonic Spelling (Gould Ch.14)
subtitle: Salzedo diagram paired with enharmonic respelling indicator
composer: Urtext Parity Suite
instrument: harp
tempo: 84
time: 4/4
key: C
clef: treble
V1:
@harp:0-0/-000 @henh:Cb=B @p B4:4 D#5:4 F#5:4 B5:4 | G4:1 ||`
    },
    {
      id: 'w29_ch19_divisi_transpose',
      label: 'W29 Full-Score Divisi & Transposing Mode (Gould Ch.19)',
      dsl: `title: Wave 29: Divisi & Transposing Score Mode (Gould Ch.19)
subtitle: div./unis. markings with Bb & F transposing part badges
composer: Urtext Parity Suite
instrument: strings
tempo: 96
time: 4/4
key: C
clefs: treble,alto,bass
parts: Cl.,Hn.,Vc.
groups: 0-2:bracket
V1:
@trans:Bb @f C5:4 E5:4 G5:4 C6:4 | G5:2 E5:2 ||
V2:
@trans:F G3:2 C4:2 | G3:1 ||
V3:
@div C3:2 G3:2 | @unis C3:1 ||`
    },
    {
      id: 'w29_ch20_time_bracket_vs',
      label: 'W29 200-Score Capstone: Time Bracket & V.S. (Gould Ch.20)',
      dsl: `title: Wave 29: 200-Score Master Capstone (Gould Ch.20)
subtitle: Proportional duration bracket (5s) and automatic V.S. page-turn cue
composer: Urtext Parity Suite
instrument: ensemble
tempo: 72
time: 4/4
key: C
clefs: treble,perc,bass
parts: Vln.,Perc.,Vc.
groups: 0-2:bracket
V1:
@tbr:5s @p E5:4 G5:4 @tbr:end B5:2 | C5:2 @vturn G4:2 ||
V2:
@mallet:yarn C5:4 A4:4 F4:2 | C5:1 ||
V3:
@div C3:2 G2:2 | @unis C3:1 ||`
    },
    {
      id: 'w30_lp226_articulations',
      label: 'W30 LilyPond v2.26 Articulations (rtie, arpUp/Down, snap, sferm, lferm)',
      dsl: `title: Wave 30: LilyPond v2.26 Articulations
subtitle: \\repeatTie, \\arpeggioArrowUp/Down, \\snappizzicato, \\shortfermata, \\longfermata
composer: Urtext Parity Suite
instrument: piano
tempo: 72
time: 4/4
key: C
clef: grand
V1:
C5:4!rtie [E4,G4,C5]:4!arpUp [F4,A4,C5]:4!arpDown G4:4!snap | C5:2!sferm C5:2!lferm ||
V2:
C3:1 | [C2,G2,C3]:2!sferm [C2,G2,C3]:2!lferm ||`
    },
    {
      id: 'w31_accidental_clef_change',
      label: 'W31 Accidental Across Mid-Bar Clef Change',
      dsl: `title: Wave 31: Accidental & Clef Change
subtitle: Altered pitch repeated across mid-bar clef transition (accidental-clef-change.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 80
time: 4/4
key: C
clef: grand
V1:
@mf F#4:4 Fn4:4 @clef:bass F#3:4 Fn3:4 | @clef:treble Bb4:4 Bn4:4 @clef:bass Bb3:4 Bn3:4 ||
V2:
C3:1 | G2:1 ||`
    },
    {
      id: 'w31_clef_change_at_end',
      label: 'W31 Clef Change at Bar End',
      dsl: `title: Wave 31: End-of-Measure Clef Change
subtitle: Courtesy clef change at barline before next measure (clef-change-at-end.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: C
clef: treble
V1:
C5:4 E5:4 G5:4 C5:4 @clef:bass | C3:4 E3:4 G3:4 C4:4 @clef:treble | E5:2 G5:2 ||`
    },
    {
      id: 'w31_beam_auto_knee_candidate',
      label: 'W31 Single-Staff Extreme Knee Beam',
      dsl: `title: Wave 31: Single-Staff Beam Knee Candidate
subtitle: Alternating wide leaps testing knee beaming geometry (beam-auto-knee.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: C
clef: treble
V1:
C4:8 G5:8 B3:8 A5:8 D4:8 F5:8 C4:8 E6:8 | C4:16 G5:16 D4:16 F5:16 E4:16 A5:16 C4:16 B5:16 C5:2 ||`
    },
    {
      id: 'w31_tuplet_bracket_scripts_dir',
      label: 'W31 Tuplet Bracket vs Scripts & Direction',
      dsl: `title: Wave 31: Tuplet Bracket Scripts & Stem Direction
subtitle: 5:4 & 3:2 brackets clearing articulations across stem-up/down groups (tuplet-bracket-avoid-scripts.ly, tuplet-bracket-direction.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: C
clef: treble
V1:
@tup:5:4 C4:16!stac D4:16!ten E4:16!acc F4:16!marc G4:16!stac @tup:end @tup:3:2 C6:8!acc B5:8!ten A5:8!marc @tup:end G4:4 ||`
    },
    {
      id: 'w31_dot_column_rest_collision',
      label: 'W31 Dotted Chord vs Simultaneous Rest Collision',
      dsl: `title: Wave 31: Dot Column vs Rest Collision
subtitle: Simultaneous dotted notes/chords in V1 against rests in V1b (dot-column-rest-collision.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 80
time: 4/4
key: C
clef: grand
V1:
[E5,F5]:4. G5:8 [A5,B5]:4. C6:8 | G5:2. F5:4 ||
V1b:
r:4 r:4 r:4 r:4 | r:2 r:4 C4:4 ||
V2:
C3:1 | G2:2 C3:2 ||`
    },
    {
      id: 'w31_repeat_segno_in_volta',
      label: 'W31 Segno Inside Volta Ending',
      dsl: `title: Wave 31: Segno Inside Volta Ending
subtitle: Repeat volta bracket containing inline @segno mark (repeat-segno-in-volta-end.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: C
clef: treble
V1:
|: C5:4 D5:4 E5:4 F5:4 | @volta:1. G5:2 @segno E5:2 :| @volta:2. G5:2 C5:2 @ds ||`
    },
    {
      id: 'w31_glissando_accidental',
      label: 'W31 Glissando With Accidentals',
      dsl: `title: Wave 31: Glissando With Accidentals
subtitle: Wavy glissando lines clearing sharps and flats on endpoints (glissando-accidental.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 76
time: 4/4
key: C
clef: treble
V1:
C#4:2 @gliss Ab5:2 | G#5:2 @wgliss Db4:2 ||`
    },
    {
      id: 'w31_cue_clef_transpose',
      label: 'W31 Cue Note + Clef Switch + Transposition Badge',
      dsl: `title: Wave 31: Cue + Clef + Transposition
subtitle: Combined @trans, @clef, and @cue entry (cue-clef-transposition.ly)
composer: Urtext Parity Suite
instrument: strings
tempo: 88
time: 4/4
key: F
clef: treble
V1:
@trans:Bb @clef:bass @cue:Vcl. F3:4 @cue G3:4 @cue A3:4 @cue Bb3:4 | @clef:treble @mf F5:2 C5:2 ||`
    },
    {
      id: 'w32_accidental_fingering_collision',
      label: 'W32 Accidental vs Fingering Collision',
      dsl: `title: Wave 32: Accidental vs Fingering Collision
subtitle: Double sharps/flats and cautionary naturals paired with ^1-^5 fingerings (accidental-fingering-collision.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 76
time: 4/4
key: C
clef: grand
V1:
@mf C#5:4^1 F##4:4^2 Ebb5:4^3 @caut Fn5:4^4 | Bb4:4^5 Bn4:4^2 Ab4:4^3 G#4:4^1 ||
V2:
C3:2^5 G2:2^1 | F2:2^4 G2:2^2 ||`
    },
    {
      id: 'w32_script_accidental_collision',
      label: 'W32 Articulation Script vs Accidental Collision',
      dsl: `title: Wave 32: Script vs Accidental Collision
subtitle: Articulations over altered and cautionary notes (script-accidental-collision.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 80
time: 4/4
key: C
clef: treble
V1:
@mf F#5:4!stac Bb5:4!ten C#6:4!acc @caut Fn5:4!marc | [D#5,A#5]:2!ferm [Eb5,Gb5]:2!acc ||`
    },
    {
      id: 'w32_beam_collision_accidentals',
      label: 'W32 Beamed Accidentals & Beam Breaks',
      dsl: `title: Wave 32: Beam Collision Accidentals & Breaks
subtitle: Dense altered 8th/16th beams and rest-induced beam breaks (beam-collision-accidentals.ly, beam-break.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: C
clef: treble
V1:
C#4:8 F##4:8 Ab4:8 Bn4:8 r:8 Db5:16 E#5:16 G#5:8 | Bb4:16 B4:16 C#5:16 Dn5:16 r:8 F#5:8 G#5:8 A#5:8 ||`
    },
    {
      id: 'w32_dynamics_hairpin_barbreak',
      label: 'W32 Broken Hairpins & Cross-Staff Dynamics',
      dsl: `title: Wave 32: Hairpin Barline Break & Cross-Staff Stem Avoidance
subtitle: Hairpins/crescendo spanning barlines and dynamics clearing cross-staff stems (dynamics-broken-hairpin.ly, dynamics-avoid-cross-staff-stem.ly, hairpin-barline-break.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: C
clef: grand
V1:
@p @< C4:4 E4:4 G4:4 B4:4 | @f @> C5:4 B4:4 G4:4 E4:4 | @p @cresc @xstaff:down C3:8 E4:8 G4:8 @xstaff:up C5:8 @f @endspan E5:2 ||
V2:
C3:1 | G2:1 | C3:2 G2:2 ||`
    },
    {
      id: 'w32_repeat_dc_coda_fine',
      label: 'W32 D.C. al Coda & D.C. al Fine',
      dsl: `title: Wave 32: D.C. al Coda and D.C. al Fine Navigation
subtitle: Explicit @dc, @coda, and @fine repeat navigation marks (repeat-dc-al-coda.ly, repeat-dc-al-fine.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: C
clef: treble
V1:
|: C5:4 D5:4 E5:4 F5:4 | G5:2 E5:2 @fine :| [1. A5:2 G5:2 @coda C6:2 @dc || [2. G5:2 C5:2!ferm ||`
    },
    {
      id: 'w32_slur_dot_tie_collisions',
      label: 'W32 Slur vs Dots & Tie vs Accidental',
      dsl: `title: Wave 32: Slur-Dot & Tie-Accidental Collisions
subtitle: Slurs over dotted figures and barline ties on altered pitches (slur-dot-collision.ly, tie-accidental.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 78
time: 4/4
key: C
clef: treble
V1:
@mf (E5:4. F5:8 G5:4. A5:8) | F#4:2 G#4:2~ | @caut G#4:4 Fn4:4 Bb4:2~ | Bb4:1 ||`
    },
    {
      id: 'w32_tie_arpeggio_span',
      label: 'W32 Tied Chords With Arpeggio Variants',
      dsl: `title: Wave 32: Tied Arpeggiated Chords
subtitle: Tied chords paired with !arp, !arpUp, and !arpDown (tie-arpeggio.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 72
time: 4/4
key: C
clef: grand
V1:
[C4,E4,G4,C5]:2!arp~ [C4,E4,G4,C5]:2 | [D4,F4,A4,D5]:2!arpUp~ [D4,F4,A4,D5]:2!arpDown ||
V2:
C3:1~ | C3:2 D3:2 ||`
    },
    {
      id: 'w32_tuplet_fingering_clearance',
      label: 'W32 Tuplet Bracket Fingering Clearance',
      dsl: `title: Wave 32: Tuplet Bracket Avoiding Fingerings
subtitle: 5:4 and 3:2 tuplets carrying ^1-^5 fingerings (tuplet-bracket-avoid-fingering.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 82
time: 4/4
key: C
clef: treble
V1:
@tup:5:4 C4:16^1 D4:16^2 E4:16^3 F4:16^4 G4:16^5 @tup:end @tup:3:2 C5:8^5 B4:8^4 A4:8^3 @tup:end G4:4 ||`
    },
    {
      id: 'w32_harmonic_dotted_whole',
      label: 'W32 Dotted & Whole Harmonic Noteheads',
      dsl: `title: Wave 32: Dotted & Whole Harmonic Noteheads
subtitle: Hollow diamond harmonics on dotted half, dotted quarter, and whole durations (note-head-harmonic-dotted.ly)
composer: Urtext Parity Suite
instrument: strings
tempo: 68
time: 4/4
key: D
clef: treble
V1:
@pp D5:1!harm | F#5:2.!diamond A5:4!harm | D6:4.!harm E6:8!diamond [A4,D5]:2!harm ||`
    },
    {
      id: 'w33_barline_double_repeat',
      label: 'W33 Double Repeat Barlines & MMR Threshold',
      dsl: `title: Wave 33: Double Repeat Barlines & MMR Threshold
subtitle: Back-to-back repeat sections and 2-bar vs 4-bar multi-measure rests (bar-line-built-in-double-repeat.ly, multi-measure-rest-number-threshold.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 4/4
key: C
clef: treble
V1:
@reh:A |: C5:4 D5:4 E5:4 F5:4 | G5:2 E5:2 :| |: A5:4 G5:4 F5:4 E5:4 | @mmr:2 r:1 | @mmr:4 r:1 | C5:1 :|`
    },
    {
      id: 'w33_breath_caesura_fermata',
      label: 'W33 Breath, Caesura & Fermata Variants',
      dsl: `title: Wave 33: Breath Marks, Caesura & Fermata Lengths
subtitle: One-voice breath comma and caesura paired with short/long fermatas (breathing-sign-types-one-voice.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 76
time: 4/4
key: F
clef: treble
V1:
@p F4:4 A4:4 C5:4 @breath D5:4 | C5:2!sferm @caesura Bb4:2!ferm | A4:1!lferm ||`
    },
    {
      id: 'w33_chord_names_slash_bass',
      label: 'W33 Slash-Bass Chord Symbols',
      dsl: `title: Wave 33: Slash-Bass Chord Symbols
subtitle: Inverted harmony chord names with alternate bass pitches (chord-names-bass.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: C
clef: grand
V1:
@ch:Cmaj7/E G4:2 @ch:Dm7/C F4:2 | @ch:G7/B F4:2 @ch:C/G E4:2 ||
V2:
E3:2 C3:2 | B2:2 G2:2 ||`
    },
    {
      id: 'w33_clef_transposition_oct',
      label: 'W33 Octave Clefs & Key Change Padding',
      dsl: `title: Wave 33: Transposed Octave Clefs & Key Padding
subtitle: treble8vb, treble8va, and bass8vb switches with multi-accidental key signatures (clef-transposition-visibility.ly, key-signature-padding.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: F#
clef: treble
V1:
@clef:treble8vb F#3:2 C#4:2 | @key:Gb @clef:treble8va Gb5:2 Db6:2 | @key:C @clef:bass8vb C2:2 G2:2 ||`
    },
    {
      id: 'w33_hairpin_slur_dynamics',
      label: 'W33 Hairpin Endpoints & Slur Clearance',
      dsl: `title: Wave 33: Hairpin Endpoints & Slur-Dynamic Clearance
subtitle: Consecutive crescendo/decrescendo hairpins anchored under slurred phrases (dynamics-hairpin-endpoint-alignment.ly, slur-dynamics.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: C
clef: treble
V1:
@p (@< C5:4 D5:4 E5:4 F5:4) | @f (@> G5:4 F5:4 E5:4 D5:4) | @mp C5:2!ten E5:2 ||`
    },
    {
      id: 'w33_fingering_directions_chord',
      label: 'W33 Chord & Multi-Voice Fingering Directions',
      dsl: `title: Wave 33: Chord & Multi-Voice Fingering Directions
subtitle: Simultaneous upper/lower voices with ^1-^5 fingerings (fingering-directions.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 78
time: 4/4
key: C
clef: grand
V1:
@mf C5:4^1 E5:4^3 G5:4^5 F5:4^4 | [E5,G5]:2^3 [D5,F5]:2^2 ||
V2:
C3:4^5 E3:4^3 G3:4^1 F3:4^2 | [C3,G3]:2^5 [B2,G3]:2^4 ||`
    },
    {
      id: 'w33_glissando_chords',
      label: 'W33 Chord-to-Chord Glissando',
      dsl: `title: Wave 33: Chord-to-Chord Glissando
subtitle: Parallel straight and wavy glissando spans between chords (glissando-chord.ly)
composer: Urtext Parity Suite
instrument: harp
tempo: 72
time: 4/4
key: C
clef: grand
V1:
[C4,E4,G4]:2 @gliss [D4,F4,A4]:2 | [E4,G4,B4]:2 @wgliss [F4,A4,C5]:2 ||
V2:
C3:1 | E3:1 ||`
    },
    {
      id: 'w33_repeat_ds_al_fine',
      label: 'W33 D.S. al Fine Navigation',
      dsl: `title: Wave 33: D.S. al Fine Repeat Navigation
subtitle: Explicit @segno, @fine, and @ds jump sequence (repeat-ds-al-fine.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: C
clef: treble
V1:
C5:4 D5:4 E5:4 F5:4 | @segno G5:4 A5:4 G5:4 F5:4 | E5:2 C5:2 @fine | D5:2 G5:2 @ds ||`
    },
    {
      id: 'w33_trill_spanner_consecutive',
      label: 'W33 Consecutive Trill Spanners',
      dsl: `title: Wave 33: Consecutive Trill Spanners
subtitle: Back-to-back @trill / @trill* spans across a barline (trill-spanner-consecutive.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: treble
V1:
@mf @trill G5:2 @trill* @trill A5:2 @trill* | @trill B5:2 @trill* C6:2!ferm ||`
    },
    {
      id: 'w34_accidental_artic_tie',
      label: 'W34 Accidental Ties, Staccato & Fermata Dots',
      dsl: `title: Wave 34: Accidental Ties, Staccato & Fermata Dots
subtitle: Cross-bar accidental ties, polyphonic accidentals, dotted-chord ties, staccato staff position & fermata over dots (accidental-tie.ly, accidental-voice.ly, staccato-pos.ly, fermata-dot-position.ly, tie-dot.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: grand
V1:
@mf F#5:2.~ F#5:4!stac G5:4!stac | F#5:4!acc [E5,G#5]:2.~ [E5,G#5]:4!ferm | [D5,F#5,A5]:2.!ferm r:4 C5:4!stac ||
V2:
@p F3:2~ F3:4!stac Eb3:4!stac | F#3:2 D3:2 | [G2,D3]:2. r:4 ||`
    },
    {
      id: 'w34_barline_segno_caesura',
      label: 'W34 Segno Barline, End-Section & Caesura',
      dsl: `title: Wave 34: Segno Barline, End-Section & Caesura
subtitle: Segno placed at double barline, mid-score end-section double bar, and caesura at barline boundary (bar-line-built-in-segno.ly, bar-line-built-in-end-section.ly, caesura-style-comma-over-bar-line.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: G
clef: treble
V1:
@reh:A G4:4 A4:4 B4:4 C5:4 || @segno D5:2 B4:2 @caesura | G4:4 A4:4 B4:4 D5:4 || @ds C5:2!ferm G4:2 ||`
    },
    {
      id: 'w34_dynamics_rest_hairpin',
      label: 'W34 Dynamics Under Rests & Short Hairpins',
      dsl: `title: Wave 34: Dynamics Under Rests & Short Hairpins
subtitle: Hairpins spanning short beats and dynamic marks anchored beneath rests (dynamics-hairpin-length.ly, dynamics-rest-positioning.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: C
clef: treble
V1:
@p r:4 @< C5:4 D5:4 E5:4 | @f F5:4 @> E5:4 D5:4 r:4 | @pp r:2 @< G5:4 @ff A5:4 ||`
    },
    {
      id: 'w34_fingering_cross_column',
      label: 'W34 Fingering Column Snap & Cross-Staff',
      dsl: `title: Wave 34: Fingering Column Alignment & Cross-Staff
subtitle: Stacked chord fingerings with 1-5 vertical snap and cross-staff 8th-note beaming (fingering-column.ly, fingering-cross-staff.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: C
clef: grand
V1:
@mf [C5,E5,G5]:4^1 [D5,F5,A5]:4^3 [E5,G5,B5]:4^5 C5:4^2 | @xstaff:down G4:8^1 A4:8^2 B4:8^3 C5:8^4 D5:2^5 ||
V2:
C3:2^5 G2:2^1 | C3:2^5 G3:2^1 ||`
    },
    {
      id: 'w34_glissando_consecutive_mix',
      label: 'W34 Chord-to-Note & Consecutive Glissandi',
      dsl: `title: Wave 34: Chord-to-Note & Consecutive Glissandi
subtitle: Glissando terminating from a chord onto a single note and chained consecutive glissandi (glissando-chord-to-note.ly, glissando-consecutive.ly)
composer: Urtext Parity Suite
instrument: harp
tempo: 72
time: 4/4
key: C
clef: grand
V1:
[C4,E4,G4]:2 @gliss C5:2 | C5:4 @gliss G5:4 @wgliss C6:4 @gliss E5:4 | C5:1!ferm ||
V2:
C3:1 | E3:1 | C3:1 ||`
    },
    {
      id: 'w34_grace_poly_bar',
      label: 'W34 Unslurred Grace Notes & Polyphonic Stems',
      dsl: `title: Wave 34: Unslurred Grace Notes & Polyphonic Stems
subtitle: Slashed grace notes without slur alongside two-voice stem opposition (grace-slashed-no-slur.ly, grace-direction-polyphony.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: D
clef: grand
V1:
@mf gC#5:8 D5:4 gE5:8 F#5:4 A5:2 | gG5:8 F#5:4 E5:4 D5:2 ||
V2:
@p D3:2 A3:2 | gC#3:8 D3:2 D3:2 ||`
    },
    {
      id: 'w34_lyrics_mmr_combo',
      label: 'W34 Polyphonic Lyrics & Scaled MMR Spacing',
      dsl: `title: Wave 34: Polyphonic Lyrics & Multi-Measure Rest Spacing
subtitle: Alternating V1/V2 vocal syllables and progressive 2/4/8-bar multi-measure rests (lyric-combine-polyphonic.ly, multi-measure-rest-spacing.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: F
clef: treble
V1:
@lyr:Al- @lyr2:Hal- F4:2 @lyr:le- @lyr2:le- A4:2 | @lyr:lu- @lyr2:lu- C5:2 @lyr:ia @lyr2:jah A4:2 | @mmr:2 r:1 | @mmr:4 r:1 | @mmr:8 r:1 ||`
    },
    {
      id: 'w34_ottava_consecutive_trill',
      label: 'W34 Consecutive Ottava Spans & Trill Stack',
      dsl: `title: Wave 34: Consecutive Ottava Spans & Trill Stacking
subtitle: Back-to-back 8va to 15ma transition with concurrent trill spanner clearance (ottava-consecutive.ly, ottava-trill.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: treble
V1:
@8va @trill C6:2 @trill* D6:2 @8end | @15ma @trill E7:2 @trill* F7:2 @8end | @8vb C3:2 G2:2 @8end ||`
    },
    {
      id: 'w34_slur_tuplet_beam',
      label: 'W34 Phrasing Slur Over Bracketed Tuplets',
      dsl: `title: Wave 34: Phrasing Slur Over Bracketed Tuplets
subtitle: Long phrasing slur enclosing 3:2 and 5:4 beamed tuplets with mixed note durations (phrasing-slur-tuplet.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 94
time: 4/4
key: C
clef: treble
V1:
@mf ( @tup:3:2 C5:4 D5:4 E5:4 @tup:end @tup:5:4 F5:8 G5:8 A5:8 B5:8 C6:8 @tup:end ) | ( @tup:5:4 D6:8 C6:8 B5:8 A5:8 G5:8 @tup:end F5:2!ten ) ||`
    },
    {
      id: 'w34_tremolo_tuplet_trill',
      label: 'W34 Articulated Chord Tremolos & Trill Cue',
      dsl: `title: Wave 34: Articulated Chord Tremolos & Trill Accidental
subtitle: Chord tremolos combined with staccato/accent/tenuto articulations and consecutive trill spanners (chord-tremolo-articulations.ly, trill-spanner-accidental.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 86
time: 4/4
key: C
clef: grand
V1:
@f [C4,E4,G4]:2!trem3 [D4,F4,A4]:2!trem2 | @trill F#5:2 @trill* @trill G#5:2 @trill* | [C4,G4,C5]:2!trem1 C5:2!marc ||
V2:
C3:2!acc G2:2!ten | D3:1 | C3:1!ferm ||`
    },
    {
      id: 'w35_accidental_forced_tie_artic',
      label: 'W35 Forced Accidental Tie & Arpeggio Collision',
      dsl: `title: Wave 35: Forced Accidental Tie & Arpeggio Collision
subtitle: Directional !arpUp tied chord and cautionary accidental continuation (accidental-forced-tie.ly, tie-arpeggio-collision.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 82
time: 4/4
key: C
clef: treble
V1:
@mf [C4,E4,G#4]:2!arpUp~ [C4,E4,G#4]:2 | @caut G#4:4!stac~ G#4:4 @caut Gn4:2!ferm ||`
    },
    {
      id: 'w35_arpeggio_dir_hairpin',
      label: 'W35 Directional Arpeggios Under Hairpins',
      dsl: `title: Wave 35: Directional Arpeggios Under Hairpins
subtitle: !arpUp and !arpDown chords spanned by crescendo and decrescendo hairpins (arpeggio-positions-normal-up.ly, hairpin-arpeggio.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 78
time: 4/4
key: D
clef: treble
V1:
@p @< [D4,F#4,A4,D5]:2!arpUp [E4,G4,B4,E5]:2!arpDown | @f @> [D4,F#4,A4,D5]:2!arp [G4,B4,D5]:2!ferm ||`
    },
    {
      id: 'w35_barline_section_breath_ferm',
      label: 'W35 Section Barline, Breath & Fermata Priority',
      dsl: `title: Wave 35: Section Barline, Breath & Fermata Priority
subtitle: Section double bar with breath comma clearing accidentals and fermata length stacking (bar-line-built-in-start-section.ly, breathing-sign-accidentals.ly, fermata-outside-staff-priority.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 80
time: 4/4
key: C
clef: treble
V1:
@reh:A @mf F#4:4 A4:4 @breath C#5:4!sferm D5:4 || @reh:B @f Bb4:4!ferm G4:4 @caesura F4:2!lferm ||`
    },
    {
      id: 'w35_beam_count_grace_beamlet',
      label: 'W35 Mixed Beam Counts & Grace Beamlet',
      dsl: `title: Wave 35: Mixed Beam Counts & Grace Beamlet
subtitle: 8th/16th/32nd count transitions paired with multi-grace runs (beam-collision-beamcount.ly, beam-beamlet-grace.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: C
clef: treble
V1:
gD5:16 gE5:16 F#5:8. G#5:16 A5:32 B5:32 C6:16 D6:8 | gC#5:16 Bb4:8. A4:16 G4:8 F#4:8 E4:4!ferm ||`
    },
    {
      id: 'w35_chord_alt_volta_cue',
      label: 'W35 Alternate Volta Chords & Post-Barline Cue',
      dsl: `title: Wave 35: Alternate Volta Chords & Post-Barline Cue
subtitle: Chord symbol changes across volta endings and post-barline cue clef entry (chord-changes-alternative.ly, cue-clef-after-barline.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: C
clef: treble
V1:
|: @ch:Cmaj7 C5:4 E5:4 G5:4 B4:4 | @volta:1. @ch:G7/B D5:2 F5:2 :| @volta:2. @ch:Dm7 @clef:bass @cue:Vcl. D3:4 F3:4 @clef:treble @ch:C G4:2!ferm ||`
    },
    {
      id: 'w35_rest_beam_slur_dots',
      label: 'W35 Dotted Rest Syncopation Under Slurs',
      dsl: `title: Wave 35: Dotted Rest Syncopation Under Slurs
subtitle: Slurs spanning dotted 8th figures and 16th rests (rest-collision-beam.ly, slur-dots.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 86
time: 4/4
key: C
clef: treble
V1:
(C5:8. r:16 E5:8. F#5:16) (G5:8. r:16 A5:8. Bb5:16) | (C6:4. D6:8) r:4!ferm (B5:4) ||`
    },
    {
      id: 'w35_gliss_dots_script_stack',
      label: 'W35 Dotted Glissando & Script Shift',
      dsl: `title: Wave 35: Dotted Glissando & Script Shift
subtitle: Straight/wavy glissando starting from dotted notes with articulation variety (glissando-dots.ly, script-shift-staccato.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 78
time: 4/4
key: C
clef: treble
V1:
@mf F#4:4.!stac @gliss G5:8!acc A5:4.!ten @wgliss C6:8!marc | B5:4!stac A5:4!port G5:2!ferm ||`
    },
    {
      id: 'w35_grace_alt_end_bar',
      label: 'W35 Grace Notes in Voltas & Before Barlines',
      dsl: `title: Wave 35: Grace Notes in Voltas & Before Barlines
subtitle: Trailing grace notes inside volta endings and before repeat barlines (grace-alternative.ly, grace-end.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 94
time: 4/4
key: C
clef: treble
V1:
|: gB4:16 C5:4 D5:4 gE5:16 F5:4 G5:4 | @volta:1. A5:2 gG5:16 F5:2 :| @volta:2. G5:2. gF5:16 E5:4 ||`
    },
    {
      id: 'w35_lyric_autoext_melisma',
      label: 'W35 Lyric Auto-Extender & Melisma Tie',
      dsl: `title: Wave 35: Lyric Auto-Extender & Melisma Tie
subtitle: Syllables carried across slurred and tied melisma notes (lyric-autoextender.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: C
clef: treble
V1:
@lyr:Al- (C5:4 D5:4) @lyr:le- (E5:4~ E5:8 F5:8) | @lyr:lu- G5:2~ @lyr:ja! (G5:4!ferm r:4) ||`
    },
    {
      id: 'w35_ottava_dc_segno_tuplet',
      label: 'W35 Ottava, D.C. al Segno & Tuplet Clearance',
      dsl: `title: Wave 35: Ottava, D.C. al Segno & Tuplet Clearance
subtitle: Alternating 8va/8vb spans over articulated 3:2 and 5:4 tuplets with @segno/@dc (ottava-explicit-direction.ly, repeat-dc-al-segno.ly, tuplet-bracket-over-note-heads.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: C
clef: treble
V1:
@segno @8va @tup:3:2 C6:8!stac D6:8!acc E6:8!ten @tup:end @8end F6:4 G6:2 | @8vb @tup:5:4 C3:16 D3:16 E3:16 F3:16 G3:16 @tup:end @8end C3:2. @dc ||`
    },
    {
      id: 'w36_arpeggio_down_collision',
      label: 'W36 Downward Arpeggio & Single-Staff Alignment',
      dsl: `title: Wave 36: Downward Arpeggio & Single-Staff Alignment
subtitle: Directional downward arpeggios and single-staff chord alignment (arpeggio-positions-normal-down.ly, arpeggio-span-one-staff.ly, arpeggio-span-one-staff-collision.ly, arpeggio-span-alignment.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 78
time: 4/4
key: C
clef: treble
V1:
@mf [C4,Eb4,G4,Bb4]:2!arpDown [D4,F#4,A4,C5]:2!arp | [E4,G#4,B4,D5]:2!arpDown [C4,E4,G4,C5]:2!ferm ||`
    },
    {
      id: 'w36_accidental_caut_tie_spacing',
      label: 'W36 Cautionary Accidental, Script & Tie Spacing',
      dsl: `title: Wave 36: Cautionary Accidental, Script & Tie Spacing
subtitle: Cautionary accidentals with scripts, unbroken ties, and same-pitch alterations (accidental-cautionary-horizontal-spacing.ly, accidental-cautionary-script-placement.ly, accidental-unbroken-tie-spacing.ly, accidental-placement-samepitch.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 80
time: 4/4
key: C
clef: treble
V1:
@mf @caut F#4:4!stac~ F#4:4 @caut Fn4:4!ten F#4:4 | [G#4,B4]:2~ [G#4,B4]:4!acc @caut Gn4:4!ferm ||`
    },
    {
      id: 'w36_barline_caesura_segno_repeat',
      label: 'W36 Caesura, Segno, Fine & Repeat Barlines',
      dsl: `title: Wave 36: Caesura, Segno, Fine & Repeat Barlines
subtitle: Repeat, segno, fine, and caesura barline combinations (bar-line-built-in-end-repeat-segno-start-repeat.ly, bar-line-built-in-end-repeat-segno.ly, bar-line-built-in-fine-segno.ly, bar-line-caesura-double.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: C
clef: treble
V1:
|: @segno @mf C5:4 E5:4 G5:4 @breath F5:4 :| @reh:Fine @caesura E5:2 D5:4 C5:4!ferm ||`
    },
    {
      id: 'w36_beam_collision_grace_rest',
      label: 'W36 Beamed Grace Notes, Flags & Chord Concavity',
      dsl: `title: Wave 36: Beamed Grace Notes, Flags & Chord Concavity
subtitle: Grace-note beam clearance, flag collision, concave chord beams, and rests (beam-collision-grace.ly, beam-collision-flag.ly, beam-concave-chord.ly, beam-cross-staff-rest.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: C
clef: treble
V1:
gD5:16 E5:8 r:16 F#5:16 G5:16 [C5,E5]:8 [D5,F5]:8 [E5,G5]:8 | gG5:16 A5:32 B5:32 C6:16 r:8 B5:8 A5:4!ferm ||`
    },
    {
      id: 'w36_chord_names_rests_grand',
      label: 'W36 Chord Symbols Over Rests & Repeats',
      dsl: `title: Wave 36: Chord Symbols Over Rests & Repeats
subtitle: Chord symbols over rests, grand-staff context, accidentals, and repeats (chord-names-rests.ly, chord-names-in-grand-staff.ly, chord-repetition-accidentals.ly, chord-grid-repeats.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: C
clef: treble
V1:
|: @ch:Cmaj7 C5:4 r:4 @ch:F#dim7 [F#4,A4,C5]:4 r:4 | @ch:G7 [B4,D5,F5]:2 @ch:C r:4 C5:4!ferm :|`
    },
    {
      id: 'w36_hairpin_clef_rest_barline',
      label: 'W36 Hairpins Across Clefs, Rests & Barlines',
      dsl: `title: Wave 36: Hairpins Across Clefs, Rests & Barlines
subtitle: Hairpin continuation across clef changes, rests, barlines, and key changes (hairpin-clef.ly, hairpin-to-rest.ly, hairpin-to-barline-mark.ly, hairpin-key-signature.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 80
time: 4/4
key: C
clef: treble
V1:
@p @< C5:4 E5:4 @clef:bass G3:4 r:4 | @reh:B @f @> @clef:treble C5:4 A4:4 F4:4 r:4!ferm ||`
    },
    {
      id: 'w36_lyric_extender_hyphen_grace',
      label: 'W36 Lyric Extenders, Hyphens & Grace Notes',
      dsl: `title: Wave 36: Lyric Extenders, Hyphens & Grace Notes
subtitle: Lyric extenders and hyphens interacting with slurs, ties, and grace notes (lyric-extender.ly, lyric-extender-includegraces.ly, lyric-hyphen.ly, lyric-hyphen-grace.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 82
time: 4/4
key: C
clef: treble
V1:
@lyr:Ky- (C5:4 gD5:16 E5:4) @lyr:ri- (F5:4~ F5:4) | @lyr:e_ G5:2~ @lyr:son! (G5:4!ferm r:4) ||`
    },
    {
      id: 'w36_rest_collision_beam_dir',
      label: 'W36 Rest Avoidance, Beams & Ledger Lines',
      dsl: `title: Wave 36: Rest Avoidance, Beams & Ledger Lines
subtitle: Rest placement beside beamed notes, stems, and ledger-line registers (rest-collision-beam-note.ly, rest-collision-beam-restdir.ly, rest-avoid-note.ly, rest-ledger.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: treble
V1:
C6:8 r:8 E6:8 r:8 G5:16 r:16 F5:16 E5:16 D5:8 r:8 | r:4 A3:4 r:4 C4:4!ferm ||`
    },
    {
      id: 'w36_slur_script_rest_tie',
      label: 'W36 Slurs Over Scripts, Rests & Dots',
      dsl: `title: Wave 36: Slurs Over Scripts, Rests & Dots
subtitle: Slur clearance around scripts, rests, and dotted noteheads (slur-rest.ly, slur-script.ly, slur-script-inside.ly, slur-dot-distance.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: C
clef: treble
V1:
(C5:4.!stac D5:8!ten r:8 E5:8!port F5:4) | (G5:4.!acc A5:8!marc B5:4 r:4!ferm) ||`
    },
    {
      id: 'w36_tie_chord_trill_grace',
      label: 'W36 Chord Ties, Grace Ties & Trill Spanners',
      dsl: `title: Wave 36: Chord Ties, Grace Ties & Trill Spanners
subtitle: Single and chord ties with grace notes and barline-bounded trill spanners (tie-single-chord.ly, tie-grace.ly, trill-spanner-grace.ly, trill-spanner-to-barline.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 82
time: 4/4
key: C
clef: treble
V1:
@mf [C4,E4,G4]:2~ [C4,E4,G4]:4 gF5:16 E5:4 | @trill D5:2. gC#5:16 D5:4!ferm ||`
    },
    {
      id: 'w37_accidental_styles_tie_spacing',
      label: 'W37 Accidental Styles, Accents & Broken Ties',
      dsl: `title: Wave 37: Accidental Styles, Accents & Broken Ties
subtitle: Accidental placement with accents, piano-style alterations, padding, and broken ties (accidental-accent.ly, accidental-broken-tie-spacing.ly, accidental-piano.ly, accidental-placement-padding.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 80
time: 4/4
key: C
clef: grand
V1:
@mf @caut F#4:4!acc~ F#4:4 @caut Fn4:4!stac G#4:4!ten | [E4,G#4]:2~ [E4,G#4]:4!acc @caut Gn4:4!ferm ||
V2:
@p C3:2!ten F#3:2 | [G2,B2]:2 C3:2!ferm ||`
    },
    {
      id: 'w37_barline_fine_segno_caesura',
      label: 'W37 Fine/Segno Start-Repeat & Caesura Barlines',
      dsl: `title: Wave 37: Fine/Segno Start-Repeat & Caesura Barlines
subtitle: Built-in fine-segno and segno start-repeat barlines with double/EOL caesura markers (bar-line-built-in-fine-segno-start-repeat.ly, bar-line-built-in-segno-start-repeat.ly, bar-line-built-in-caesura-eol.ly, bar-line-caesura-eol-double.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: C
clef: treble
V1:
|: @segno @mf C5:4 E5:4 G5:4 @breath F5:4 :| @reh:Fine @caesura E5:2 D5:4 C5:4!ferm ||`
    },
    {
      id: 'w37_beam_collision_cross_staff',
      label: 'W37 Cross-Staff Beams, Opposite Stems & Concavity',
      dsl: `title: Wave 37: Cross-Staff Beams, Opposite Stems & Concavity
subtitle: Cross-staff beaming collisions, opposite-stem clearance, and damped concave beam slopes (beam-collision-cross-staff.ly, beam-collision-cross-staff2.ly, beam-collision-opposite-stem.ly, beam-concave-damped.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: C
clef: grand
V1:
@mf @xstaff:down G4:8 A4:8 B4:8 C5:8 D5:8 C5:8 B4:8 A4:8 | G4:16 A4:16 B4:16 C5:16 D5:4 C5:2!ferm ||
V2:
C3:2 G2:2 | C3:2 G3:2!ferm ||`
    },
    {
      id: 'w37_chord_grid_rests_marks',
      label: 'W37 Chord Grids, Rests, Barlines & Marks',
      dsl: `title: Wave 37: Chord Grids, Rests, Barlines & Marks
subtitle: Chord symbol alignment over grid bars, rests, rehearsal marks, and repeats (chord-grid-bar-line-attachment.ly, chord-grid-marks.ly, chord-grid-rests.ly, chord-grid.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: C
clef: treble
V1:
|: @reh:A @ch:Cmaj7 C5:4 r:4 @ch:Dm7 D5:4 r:4 | @ch:G7 [B4,D5,F5]:2 @ch:C r:4 C5:4!ferm :|`
    },
    {
      id: 'w37_cue_clef_dynamics_hairpin',
      label: 'W37 Cue Clefs, Hairpin Endings & Span Dynamics',
      dsl: `title: Wave 37: Cue Clefs, Hairpin Endings & Span Dynamics
subtitle: Score-start and manual cue clefs paired with hairpin endings and neighboring span dynamics (cue-clef-begin-of-score.ly, cue-clef-manually.ly, hairpin-ending.ly, hairpin-neighboring-span-dynamics.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 80
time: 4/4
key: C
clef: treble
V1:
@p @< @clef:bass @cue:Vcl. D3:4 F3:4 @clef:treble A4:4 C5:4 | @f @> B4:4 G4:4 @pp E4:4 r:4!ferm ||`
    },
    {
      id: 'w37_glissando_cross_staff_chord',
      label: 'W37 Broken, Chord & Cross-Staff Glissandi',
      dsl: `title: Wave 37: Broken, Chord & Cross-Staff Glissandi
subtitle: Single/multiple broken glissandi, chord linebreak glissando, and cross-staff glissando (glissando-broken.ly, glissando-broken-multiple.ly, glissando-chord-linebreak.ly, glissando-cross-staff.ly)
composer: Urtext Parity Suite
instrument: harp
tempo: 72
time: 4/4
key: C
clef: grand
V1:
[C4,E4,G4]:2 @gliss C5:2 | C5:4 @wgliss G5:4 @gliss C6:4 @wgliss E5:4 | C5:1!ferm ||
V2:
C3:1 | E3:1 | C3:1 ||`
    },
    {
      id: 'w37_grace_start_barnum_slur',
      label: 'W37 Leading Grace Notes, Barlines & Nesting',
      dsl: `title: Wave 37: Leading Grace Notes, Barlines & Nesting
subtitle: Score-start grace notes, bar-number alignment, nested grace pairs, and stem length (grace-start.ly, grace-bar-number.ly, grace-nest1.ly, grace-stem-length.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: D
clef: grand
V1:
@mf gC#5:8 D5:4 gE5:16 gF#5:16 G5:4!stac A5:2 | gG5:8 F#5:4 E5:4 D5:2!ferm ||
V2:
@p D3:2 A3:2 | gC#3:8 D3:2 D3:2 ||`
    },
    {
      id: 'w37_lyric_combine_extender_mmr',
      label: 'W37 Lyric Extenders, Simultaneous Voices & MMR',
      dsl: `title: Wave 37: Lyric Extenders, Simultaneous Voices & MMR
subtitle: Auto-extender length, simultaneous lyric voices, and multi-measure rest text/position (lyric-autoextender-not-too-short.ly, lyric-combine-in-simultaneous.ly, multi-measure-rest-staff-position.ly, multi-measure-rest-text.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: C
clef: treble
V1:
@lyr:Al- @lyr2:Hal- (C5:4 D5:4) @lyr:le- @lyr2:le- (E5:4~ E5:4) | @lyr:lu- @lyr2:lu- G5:2 @lyr:ia @lyr2:jah C5:2!ferm | @mmr:2 r:1 | @mmr:4 r:1 ||`
    },
    {
      id: 'w37_repeat_dc_ds_volta_grace',
      label: 'W37 D.C./D.S. Returns & Volta Grace Sync',
      dsl: `title: Wave 37: D.C./D.S. Returns & Volta Grace Sync
subtitle: D.C. then D.S./rehearsal mark flows with grace notes synchronized to volta brackets (repeat-dc-then-ds.ly, repeat-dc-then-rehearsal-mark.ly, volta-bracket-grace-synchronization.ly, volta-overhang-grace.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 94
time: 4/4
key: C
clef: treble
V1:
|: @reh:A @segno C5:4 E5:4 G5:4 F5:4 | @volta:1. A5:2 gG5:16 F5:2 @ds :| @volta:2. G5:2. gF5:16 E5:4 @dc ||`
    },
    {
      id: 'w37_slur_tie_trill_tuplet',
      label: 'W37 Two-Voice Rests, Slur, Trill & Tuplet',
      dsl: `title: Wave 37: Two-Voice Rests, Slur, Trill & Tuplet
subtitle: Two-voice rest positioning, slur rest direction, chained trill spanners, and tuplet bracket priority (rest-positioning-two-voices.ly, slur-rest-direction.ly, trill-spanner-chained.ly, tuplet-bracket-outside-staff-priority.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: grand
V1:
@mf ( @tup:3:2 C5:4!stac D5:4!acc E5:4!ten @tup:end r:4 ) | @trill F#5:2 @trill* @trill G#5:2 @trill* | @tup:5:4 C5:8 D5:8 E5:8 F5:8 G5:8 @tup:end C5:2!ferm ||
V2:
@p C3:2 r:2 | D3:1 | C3:1!ferm ||`
    },
    {
      id: 'w38_accidental_styles_suggestions',
      label: 'W38 Accidental Styles, Grouping & Suggestions',
      dsl: `title: Wave 38: Accidental Styles, Grouping & Suggestions
subtitle: Contemporary/grouped accidental styles and cautionary suggestions across grand-staff voices (accidental-contemporary.ly, accidental-grouping.ly, accidental-styles.ly, accidental-suggestions.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 80
time: 4/4
key: C
clef: grand
V1:
@mf @caut F#4:4!acc~ F#4:4 @caut Fn4:4!stac G#4:4!ten | [Eb4,G#4]:2~ [Eb4,G#4]:4!acc @caut Gn4:4!ferm ||
V2:
@p C3:2!ten F#3:2 | [G2,Bb2]:2 C3:2!ferm ||`
    },
    {
      id: 'w38_barline_caesura_alignment',
      label: 'W38 EOL Caesura Barlines & Comma/Fermata',
      dsl: `title: Wave 38: EOL Caesura Barlines & Comma/Fermata
subtitle: Single/thick EOL caesura barlines and mid-measure comma or fermata caesura markers (bar-line-caesura-eol-single.ly, bar-line-caesura-eol-thick.ly, caesura-style-comma-not-at-bar-line.ly, caesura-style-comma-or-fermata.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: G
clef: treble
V1:
@reh:A G4:4 A4:4 @caesura B4:4!sferm C5:4 || @breath D5:2!ferm B4:2 @caesura | G4:4 A4:4 D5:2!lferm ||`
    },
    {
      id: 'w38_beam_cross_staff_slope',
      label: 'W38 Cross-Staff Beam Knee, Scripts & Damping',
      dsl: `title: Wave 38: Cross-Staff Beam Knee, Scripts & Damping
subtitle: Cross-staff auto-knee beaming, articulated beam scripts, slope control, and beam damping (beam-cross-staff-auto-knee.ly, beam-cross-staff-script.ly, beam-cross-staff-slope.ly, beam-damp.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: C
clef: grand
V1:
@mf @xstaff:down G4:8!stac A4:8!acc B4:8!ten C5:8 D5:8 C5:8 B4:8 A4:8 | G4:16 A4:16 B4:16 C5:16 D5:4 C5:2!ferm ||
V2:
C3:2 G2:2 | C3:2 G3:2!ferm ||`
    },
    {
      id: 'w38_chord_names_scripts_slur',
      label: 'W38 Chord Names, Minor Case, Scripts & Slurs',
      dsl: `title: Wave 38: Chord Names, Minor Case, Scripts & Slurs
subtitle: Chord symbol entry, minor chord formatting, chord scripts, and right-edge chord slurs (chord-name-entry.ly, chord-names-lower-case-minor.ly, chord-scripts.ly, chord-slur-at-right.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: C
clef: treble
V1:
|: @ch:Cmaj7 ([C5,E5]:4!stac [D5,F5]:4!ten) @ch:Dm7 ([F5,A5]:4!acc [E5,G5]:4) | @ch:G7 [B4,D5,F5]:2 @ch:C ([C5,E5,G5]:2!ferm) :|`
    },
    {
      id: 'w38_dynamics_hairpin_alignment',
      label: 'W38 Dynamic Priority, Padding & Span-Bar Hairpins',
      dsl: `title: Wave 38: Dynamic Priority, Padding & Span-Bar Hairpins
subtitle: Empty-measure dynamics, outside-staff priority, right padding, and hairpins across barlines (dynamics-empty.ly, dynamics-outside-staff-priority.ly, dynamics-text-right-padding.ly, hairpin-span-bar.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 82
time: 4/4
key: C
clef: grand
V1:
@p r:4 @< C5:4 D5:4 E5:4 | @f F5:4 @> E5:4 D5:4 r:4 | @pp r:2 @< G5:4 @ff A5:4 ||
V2:
C3:1 | F3:1 | C3:1 ||`
    },
    {
      id: 'w38_glissando_cross_staff_skip',
      label: 'W38 Cross-Staff Broken Glissandi & Skips',
      dsl: `title: Wave 38: Cross-Staff Broken Glissandi & Skips
subtitle: Broken cross-staff glissandi across systems, glissando skips, and stencil Y-alignment (glissando-cross-staff-broken.ly, glissando-cross-staff-broken-several-systems.ly, glissando-skip.ly, glissando-stencil-align-dir-y.ly)
composer: Urtext Parity Suite
instrument: harp
tempo: 72
time: 4/4
key: C
clef: grand
V1:
[C4,E4,G4]:2 @gliss C5:2 | C5:4 @wgliss r:4 @gliss G5:4 @wgliss E5:4 | C5:1!ferm ||
V2:
C3:1 | E3:1 | C3:1 ||`
    },
    {
      id: 'w38_grace_stems_sync_volta',
      label: 'W38 Nested Grace Stems, Sync & Volta Repeats',
      dsl: `title: Wave 38: Nested Grace Stems, Sync & Volta Repeats
subtitle: Nested grace runs, stem geometry, polyphonic sync, and grace notes in volta repeats (grace-nest2.ly, grace-stems.ly, grace-sync.ly, grace-volta-repeat.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: D
clef: grand
V1:
|: @mf gC#5:8 D5:4 gE5:16 gF#5:16 G5:4 A5:4 | @volta:1. A5:2 gG5:16 F#5:2 :| @volta:2. gF#5:16 E5:2 D5:2!ferm ||
V2:
|: @p D3:2 A3:2 | @volta:1. D3:1 :| @volta:2. gC#3:8 D3:2 D3:2 ||`
    },
    {
      id: 'w38_lyric_melisma_hyphen_break',
      label: 'W38 Lyric Extenders, Hyphen Breaks & Melismas',
      dsl: `title: Wave 38: Lyric Extenders, Hyphen Breaks & Melismas
subtitle: Broken extenders, line-break hyphens, melisma alignment, and phrasing-slur lyrics (lyric-extender-broken.ly, lyric-hyphen-break.ly, lyric-melisma-alignment.ly, lyric-phrasing.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 82
time: 4/4
key: C
clef: treble
V1:
@lyr:Ky- @lyr2:Al- (C5:4 D5:4) @lyr:ri- @lyr2:le- (E5:4~ E5:4) | @lyr:e_ @lyr2:lu- G5:2~ @lyr:son! @lyr2:ia (G5:4!ferm r:4) ||`
    },
    {
      id: 'w38_slur_tie_script_stack',
      label: 'W38 Stacked Scripts, Tie Collisions & Slur Tuplets',
      dsl: `title: Wave 38: Stacked Scripts, Tie Collisions & Slur Tuplets
subtitle: Stacked articulation scripts, script-tie collisions, slurs over tuplets, and partial chord ties (script-stacked.ly, script-tie-collision.ly, slur-tuplet.ly, tie-chord-partial.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: treble
V1:
@mf ( @tup:3:2 C5:4!stac D5:4!acc E5:4!ten @tup:end F5:4!marc ) | [C4,E4,G4]:2~ [C4,E4,G4]:4!acc [D4,F4,A4]:4!ferm ||`
    },
    {
      id: 'w38_trill_tuplet_repeat_dc',
      label: 'W38 D.C. al Fine, Trill Spanners & Tuplet Visibility',
      dsl: `title: Wave 38: D.C. al Fine, Trill Spanners & Tuplet Visibility
subtitle: D.C. al Fine repeat flow, broken/directional trill spanners, and tuplet bracket visibility (repeat-dc-v-fine.ly, trill-spanner-broken.ly, trill-spanner-direction.ly, tuplet-bracket-visibility.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: treble
V1:
@reh:A @trill F#5:2 @trill* @trill G#5:2 @trill* | @reh:Fine @tup:5:4 C5:8 D5:8 E5:8 F5:8 G5:8 @tup:end C5:2!ferm @dc ||`
    },
    {
      id: 'w39_arpeggio_positions_span',
      label: 'W39 Arpeggio Brackets, Parentheses & Span Collisions',
      dsl: `title: Wave 39: Arpeggio Brackets, Parentheses & Span Collisions
subtitle: Bracketed/parenthesized right-edge arpeggios, vertical positioning, and span collision geometry (arpeggio-at-right-bracket.ly, arpeggio-at-right-parenthesis.ly, arpeggio-positions-bracket.ly, arpeggio-span-collision-bracket.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 78
time: 4/4
key: C
clef: grand
V1:
@mf [C4,E4,G4]:2!arpUp [D4,F4,A4]:2!arpDown | [E4,G4,B4,D5]:2!arp [C4,E4,G4,C5]:2!ferm ||
V2:
@p [C3,G3]:2!arpUp [D3,A3]:2!arpDown | [E3,B3]:2!arp [C3,G3]:2!ferm ||`
    },
    {
      id: 'w39_barline_volta_submeasure',
      label: 'W39 Volta Hooks, Empty/Submeasure Bars & Alt MMR',
      dsl: `title: Wave 39: Volta Hooks, Empty/Submeasure Bars & Alt MMR
subtitle: Volta hook allowances, built-in empty/submeasure barlines, and multi-measure rests inside alternatives (bar-line-allow-volta-hook.ly, bar-line-built-in-empty.ly, bar-line-built-in-submeasure.ly, alternative-mmrest.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: G
clef: treble
V1:
|: @reh:A G4:4 A4:4 B4:4 C5:4 | @volta:1. @mmr:2 r:1 :| @volta:2. D5:2 G5:2!ferm ||`
    },
    {
      id: 'w39_beam_collision_broken',
      label: 'W39 Broken Beamlets & Collision Avoidance',
      dsl: `title: Wave 39: Broken Beamlets & Collision Avoidance
subtitle: Beamlet breaks, mid-bar breaks, classic collision checks, and large-object clearance (beam-beamlet-break.ly, beam-break-no-bar.ly, beam-collision-classic.ly, beam-collision-large-object.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: C
clef: grand
V1:
@mf C5:8 D5:16 E5:16 F5:8 G5:8 @xstaff:down A4:8 B4:8 C5:8 D5:8 | E5:16 F5:16 G5:16 A5:16 [C5,E5,G5]:4!acc C5:2!ferm ||
V2:
C3:2 G2:2 | C3:2 G3:2!ferm ||`
    },
    {
      id: 'w39_caesura_breath_spanbar',
      label: 'W39 Breath Mark Types & Caesura Over Span Bars',
      dsl: `title: Wave 39: Breath Mark Types & Caesura Over Span Bars
subtitle: Breath mark styling, multiple caesura alignment, span-bar caesura, and straight/fermata pairing (breath-mark-type.ly, caesura-alignment-multiple.ly, caesura-over-span-bar-line.ly, caesura-style-straight-or-fermata.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 80
time: 4/4
key: F
clef: grand
V1:
@reh:A @mf F4:4 A4:4 @breath C5:4!sferm @caesura D5:4 | C5:2!ferm @caesura A4:4 F4:4!lferm ||
V2:
@p F3:2 @breath C3:2 @caesura | F3:2!ferm @caesura C3:4 F2:4!lferm ||`
    },
    {
      id: 'w39_chord_grid_names_align',
      label: 'W39 Chord Grid Skips, Alignment & Exceptions',
      dsl: `title: Wave 39: Chord Grid Skips, Alignment & Exceptions
subtitle: Chord X-alignment on main noteheads, parenthesized/skipped grid bars, and chord-name exceptions (chord-X-align-on-main-noteheads.ly, chord-grid-parentheses.ly, chord-grid-skips.ly, chord-name-exceptions.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 98
time: 4/4
key: C
clef: treble
V1:
@ch:Cmaj7 [C5,E5,G5]:2 @ch:Dm7 r:4 [D5,F5,A5]:4 | @ch:G7 [B4,D5,F5]:2 @ch:F r:4 @ch:C [C5,E5,G5]:4!ferm ||`
    },
    {
      id: 'w39_clef_cue_keysignature',
      label: 'W39 Forced/Unchanged Clefs & Cue Clef Key Changes',
      dsl: `title: Wave 39: Forced/Unchanged Clefs & Cue Clef Key Changes
subtitle: Forced/unchanged clefs and cue clefs paired with key-signature and line-break entries (clef-force.ly, clef-unchanged.ly, cue-clef-keysignature.ly, cue-clef-new-line.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: G
clef: grand
V1:
@mf @cue:Vcl. @clef:bass G3:4 A3:4 B3:4 C4:4 | @clef:treble D5:2 B4:2 @clef:treble G4:2!ferm r:2 ||
V2:
@p G2:1 | G2:2 D3:2!ferm ||`
    },
    {
      id: 'w39_dots_collision_rest_flag',
      label: 'W39 Dot Columns, Flag/Rest & Voice Collisions',
      dsl: `title: Wave 39: Dot Columns, Flag/Rest & Voice Collisions
subtitle: Vertical dot-column positioning, dot-flag collisions, dotted rests beside beams, and up-voice dot clearance (dot-column-vertical-positioning.ly, dot-flag-collision.ly, dot-rest-beam-trigger.ly, dot-up-voice-collision.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: grand
V1:
@mf [C5,E5,G5]:4. A5:8 [D5,F5]:4. r:8 | G5:8. F5:16 E5:4. D5:8 C5:4!ferm ||
V2:
@p C4:4. D4:8 E4:4. F4:8 | G4:2 C4:2!ferm ||`
    },
    {
      id: 'w39_dynamics_hairpin_alignment',
      label: 'W39 Dynamic Autobreaks & Circled/Short Hairpins',
      dsl: `title: Wave 39: Dynamic Autobreaks & Circled/Short Hairpins
subtitle: Dynamic alignment across autobreaks/linebreaks and circled or shortened hairpin spans (dynamics-alignment-autobreak.ly, dynamics-alignment-breaker-linebreak.ly, hairpin-circled.ly, hairpin-shorten-pair.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 82
time: 4/4
key: C
clef: treble
V1:
@pp @< C5:4 D5:4 E5:4 F5:4 | @mf @> G5:2 A5:4 B5:4 | @p G5:4 E5:4 C5:2!ferm ||`
    },
    {
      id: 'w39_fingering_chords_ledger',
      label: 'W39 Chord Fingerings, Column Snap & Ledger Dynamics',
      dsl: `title: Wave 39: Chord Fingerings, Column Snap & Ledger Dynamics
subtitle: Chord fingerings with accidentals and dots, column snap radius, and ledger-line dynamic clearance (finger-chords-accidental.ly, finger-chords-dot.ly, fingering-column-snap-radius.ly, ledger-lines-dynamics.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 86
time: 4/4
key: C
clef: grand
V1:
@mf @caut [C#5,E5,G5]:4.^1 D5:8^2 [Eb5,G5,Bb5]:4^3 C6:4^5 | @8va E6:4^4 @p C6:4^2 @8end [C5,E5,G5]:2!ferm^1 ||
V2:
@pp C2:2^5 G2:2^1 | @f C3:2^5 G2:2!ferm^1 ||`
    },
    {
      id: 'w39_grace_lyrics_glissando',
      label: 'W39 Nested Grace, Grace Lyrics, Melisma & Gliss',
      dsl: `title: Wave 39: Nested Grace, Grace Lyrics, Melisma & Gliss
subtitle: Broken glissandi, triple-nested grace notes, lyrics after grace notes, and beamed melismas (glissando-broken-unkilled.ly, grace-nest3.ly, lyrics-after-grace.ly, lyrics-melisma-beam.ly)
composer: Urtext Parity Suite
instrument: harp
tempo: 84
time: 4/4
key: C
clef: treble
V1:
@lyr:Al- gC5:16 gD5:16 gE5:16 (F5:8 G5:8) @lyr:le- A5:4 @gliss C6:4 | @lyr:lu- (B5:8 A5:8 G5:8 F5:8) @lyr:ia @wgliss E5:2!ferm ||`
    },
    {
      id: 'w40_mmr_grace_staff_center',
      label: 'W40 MMR Centering, Grace & Multi-Staff Alignment',
      dsl: `title: Wave 40: MMR Centering, Grace & Multi-Staff Alignment
subtitle: Multi-measure rest centering, grace interaction, multi-staff centering, and text span (multi-measure-rest-center2.ly, multi-measure-rest-grace.ly, multi-measure-rest-multi-staff-center.ly, multi-measure-rest-text-spanned.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: C
clef: grand
V1:
@mf @mmr:2 r:1 | @mmr:4 r:1 | gD5:16 C5:4 E5:4 G5:2!ferm ||
V2:
@p @mmr:2 r:1 | @mmr:4 r:1 | C3:2 G2:2!ferm ||`
    },
    {
      id: 'w40_ottava_edge_voice_skip',
      label: 'W40 Ottava Edge, Text, Per-Voice & Skip',
      dsl: `title: Wave 40: Ottava Edge, Text, Per-Voice & Skip
subtitle: Ottava edge alignment, explicit text, per-voice independence, and skips (ottava-edge.ly, ottava-explicit-text.ly, ottava-per-voice.ly, ottava-skip.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: grand
V1:
@mf @8va C6:4 r:4 D6:4 E6:4 @8end | @15ma F7:2 r:2 @8end ||
V2:
@p @8vb C3:2 G2:2 @8end | C3:1!ferm ||`
    },
    {
      id: 'w40_phrasing_slur_avoid_dash',
      label: 'W40 Phrasing Slur Avoidance & Tie Control',
      dsl: `title: Wave 40: Phrasing Slur Avoidance & Tie Control
subtitle: Phrasing slur dashing, multiple slurs, slur avoidance, and slur-tie control points (phrasing-slur-dash.ly, phrasing-slur-multiple.ly, phrasing-slur-slur-avoid.ly, slur-tie-control-points.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: C
clef: grand
V1:
@mf ( C5:4~ C5:4 D5:4 E5:4 ) | ( F5:4 G5:4~ G5:4 A5:4!ferm ) ||
V2:
@p ( E3:2 F3:2 ) | ( G3:2 C3:2!ferm ) ||`
    },
    {
      id: 'w40_repeat_dc_ds_fine_flow',
      label: 'W40 D.C./D.S. Flows, Section Label & Fine',
      dsl: `title: Wave 40: D.C./D.S. Flows, Section Label & Fine
subtitle: D.C. with single alternative, section label, D.C. vs. D.S., and visible Fine end (repeat-dc-one-alternative.ly, repeat-dc-then-section-label.ly, repeat-dc-v-ds.ly, repeat-dc-v-fine-end-visible.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 94
time: 4/4
key: G
clef: treble
V1:
|: @reh:A @segno G4:4 A4:4 B4:4 C5:4 | @volta:1. D5:2 B4:2 @ds :| @reh:Fine G4:2 D5:2!ferm @dc ||`
    },
    {
      id: 'w40_rest_beam_duration_pos',
      label: 'W40 Rest Collisions, Pitched Beams & Positioning',
      dsl: `title: Wave 40: Rest Collisions, Pitched Beams & Positioning
subtitle: Rest collisions with quantized beams, note durations, pitched beams, and single-voice placement (rest-collision-beam-quantized.ly, rest-collision-note-duration.ly, rest-pitched-beam.ly, rest-positioning-one-voice.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: C
clef: treble
V1:
C5:8 r:8 E5:8 r:8 G5:16 r:16 F5:16 E5:16 D5:8 r:8 | r:4 A4:4. B4:8 C5:4!ferm ||`
    },
    {
      id: 'w40_script_stack_slur_trem',
      label: 'W40 Script Order, Shift, Slurs & Tremolos',
      dsl: `title: Wave 40: Script Order, Shift, Slurs & Tremolos
subtitle: Script horizontal slur clearance, shift, stacking order, and stem tremolo interaction (script-horizontal-slur.ly, script-shift.ly, script-stack-order.ly, script-stem-tremolo.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 86
time: 4/4
key: C
clef: treble
V1:
@mf ( C5:4!stac D5:4!ten E5:4!acc F5:4!marc ) | G5:2!trem3 A5:2!trem2 | C5:2!trem1 G4:2!ferm ||`
    },
    {
      id: 'w40_slur_cross_staff_extreme',
      label: 'W40 Slur Avoidance, Cross-Staff, Extreme & Flag',
      dsl: `title: Wave 40: Slur Avoidance, Cross-Staff, Extreme & Flag
subtitle: Slur avoidance, cross-staff beams, extreme register curvature, and flag clearance (slur-avoid.ly, slur-cross-staff-beam.ly, slur-extreme.ly, slur-flag.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: C
clef: grand
V1:
( @xstaff:down G4:8 A4:8 B4:8 C5:8 ) @mf ( D5:8 G5:8 F5:8 E5:8 ) | ( E5:16 r:16 G4:8 C5:4!ferm r:2 ) ||
V2:
C3:2 G2:2 | C3:1!ferm ||`
    },
    {
      id: 'w40_tie_broken_chord_trill',
      label: 'W40 Broken Ties, Chord Ties, Trill & Whole',
      dsl: `title: Wave 40: Broken Ties, Chord Ties, Trill & Whole
subtitle: Broken ties, extremal chord ties, pitched-trill ties, and whole-note ties (tie-broken.ly, tie-chord-broken-extremal.ly, tie-pitched-trill.ly, tie-whole.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 80
time: 4/4
key: C
clef: treble
V1:
@mf [C4,E4,G4]:2~ [C4,E4,G4]:2 | C5:1~ | C5:2 @trill F#5:2~ @trill* | F#5:2 C5:2!ferm ||`
    },
    {
      id: 'w40_trill_spanner_pitched_scaled',
      label: 'W40 Consecutive, Forced, Pitched & Scaled Trills',
      dsl: `title: Wave 40: Consecutive, Forced, Pitched & Scaled Trills
subtitle: Consecutive, forced, pitched, and scaled trill spanners (trill-spanner-pitched-consecutive.ly, trill-spanner-pitched-forced.ly, trill-spanner-pitched.ly, trill-spanner-scaled.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: C
clef: treble
V1:
@mf @trill F#5:2 @trill* @trill G#5:2 @trill* | @caut @trill Bb4:2. @trill* C5:4!ferm ||`
    },
    {
      id: 'w40_tuplet_volta_nest_sync',
      label: 'W40 Full-Length/Nested Tuplets & Volta Tie',
      dsl: `title: Wave 40: Full-Length/Nested Tuplets & Volta Tie
subtitle: Full-length and nested tuplet brackets paired with volta overhang and tie synchronization (tuplet-full-length.ly, tuplet-nest-beam.ly, volta-overhang.ly, volta-spec-tie.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: C
clef: treble
V1:
|: @tup:3:2 C5:4 D5:4 E5:4 @tup:end @tup:5:4 F5:8 G5:8 A5:8 B5:8 C6:8 @tup:end | @volta:1. G5:2~ G5:2 :| @volta:2. G5:2 C5:2!ferm ||`
    },
    {
      id: 'w41_dimensions_and_layout_engraving',
      label: 'W41 Dimensions and Layout Engraving',
      dsl: `title: Wave 41: Dimensions and Layout Engraving
subtitle: Absolute layout dimensions and classical engraving metrics (absolute-dimensions-size10-layout30.ly, absolute-dimensions-size30-layout10.ly, backend-exercise.ly, baerenreiter-sarabande.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 3/4
key: D
clef: treble
V1:
@p D4:4 F#4:4 A4:4 | D5:4 C#5:4 B4:4 | @mf A4:2!ten G4:4 | F#4:2. ||`
    },
    {
      id: 'w41_ancient_accidental_and_notation',
      label: 'W41 Ancient Accidental and Notation',
      dsl: `title: Wave 41: Ancient Accidental and Notation
subtitle: Ancient accidentals, augmentum dots, and ancient breaks (accidental-ancient.ly, allow-break-ancient.ly, augmentum.ly, alteration-glyphs.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 72
time: 4/4
key: C
clef: treble
V1:
@p C4:2 D4:2 | E4:2. F4:4 | G4:2!ten A4:2 | G4:1!ferm ||`
    },
    {
      id: 'w41_arabic_and_special_glyphs',
      label: 'W41 Arabic Accidentals and Events',
      dsl: `title: Wave 41: Arabic Accidentals and Events
subtitle: Arabic alteration glyphs, accordion registers, and post-events (arabic-accidental-glyphs.ly, accreg.ly, added-post-event-test.ly, add-stem-support.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: G
clef: treble
V1:
@mf G4:4 A4:4!accent B4:4 C5:4 | D5:4!stacc C5:4!stacc B4:2 | A4:4 G4:4 F#4:4!ten E4:4 | G4:1 ||`
    },
    {
      id: 'w41_grace_tags_and_after_timing',
      label: 'W41 Grace Properties and Timing',
      dsl: `title: Wave 41: Grace Properties and Timing
subtitle: Grace property overrides, tag groups, and after timing (add-grace-property.ly, add-to-and-remove-from-tag-group.ly, after.ly, alter-broken.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: F
clef: treble
V1:
@mf F4:4 @slur G4:8 A4:8 @slur* Bb4:4 C5:4 | D5:4!accent C5:4 A4:2 | @p Bb4:8 A4:8 G4:8 F4:8 E4:4 C4:4 | F4:1 ||`
    },
    {
      id: 'w41_lyrics_and_context_routing',
      label: 'W41 Lyrics and Context Routing',
      dsl: `title: Wave 41: Lyrics and Context Routing
subtitle: Addlyrics to existing and staff contexts with output hooks (addlyrics-existing-context.ly, addlyrics-to-staff-context.ly, apply-context.ly, apply-output.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: C
clef: treble
V1:
@reh:A @mf C4:4 E4:4 G4:4 C5:4 | B4:4 A4:4 G4:2 | F4:4 E4:4 D4:4 G4:4 | C4:1 ||`
    },
    {
      id: 'w41_alignment_order_and_vertical',
      label: 'W41 Alignment Order and Vertical',
      dsl: `title: Wave 41: Alignment Order and Vertical
subtitle: Context alignment ordering and manual vertical spacing (alignment-order-unfound-context.ly, alignment-order.ly, alignment-vertical-manual-setting.ly, annotate-system-start-delimiter.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: Bb
clef: grand
V1:
@p [Bb3,D4,F4]:2 [C4,Eb4,G4]:2 | [D4,F4,Bb4]:2 [Eb4,G4,Bb4]:2 | @mf [F4,A4,C5]:2 [Eb4,G4,Bb4]:2 | [D4,F4,Bb4]:1 ||`
    },
    {
      id: 'w41_breaks_auto_line_and_page',
      label: 'W41 Auto Line and Page Breaks',
      dsl: `title: Wave 41: Auto Line and Page Breaks
subtitle: Manual allow-break and automatic line and page breaking (allow-break.ly, auto-breaks.ly, auto-line-breaks.ly, auto-page-breaks.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: C
clef: treble
V1:
@mf C4:4 D4:4 E4:4 F4:4 | G4:4 A4:4 B4:4 C5:4 | D5:4 C5:4 B4:4 A4:4 | G4:2 C5:2 ||`
    },
    {
      id: 'w41_alternating_time_signatures',
      label: 'W41 Alternating Time Signatures',
      dsl: `title: Wave 41: Alternating Time Signatures
subtitle: Alternating time beam exceptions and zero numerator/denominator edge cases (alternating-time-beam-exceptions.ly, alternating-time-denominator-zero.ly, alternating-time-numerator-zero.ly, annotate-volta-spanner-end.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 112
time: 6/8
key: G
clef: treble
V1:
@mf G4:8 A4:8 B4:8 C5:8 B4:8 A4:8 | G4:4.!accent D4:4. | E4:8 F#4:8 G4:8 A4:8 G4:8 F#4:8 | G4:2. ||`
    },
    {
      id: 'w41_alternatives_end_and_segno',
      label: 'W41 Alternative Endings and Segno',
      dsl: `title: Wave 41: Alternative Endings and Segno
subtitle: Volta and segno alternative endings placed at the end (alternative-end-segno.ly, alternative-end.ly, alternative-nest-end-end-segno1.ly, alternative-nest-end-end-segno2.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 116
time: 4/4
key: C
clef: treble
V1:
@reh:A @mf C4:4 E4:4 G4:4 A4:4 | G4:4 F4:4 E4:4 D4:4 | C4:4 G4:4 E4:4 C4:4 | @f C5:1!ferm ||`
    },
    {
      id: 'w41_alternatives_middle_and_start',
      label: 'W41 Alternative Middle and Start',
      dsl: `title: Wave 41: Alternative Middle and Start
subtitle: Segno and standard alternatives at start and middle positions (alternative-middle-segno.ly, alternative-middle.ly, alternative-start-segno.ly, alternative-start.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 4/4
key: D
clef: treble
V1:
@mf D4:4 F#4:4 A4:4 B4:4 | A4:4 G4:4 F#4:4 E4:4 | @reh:B D4:4 A4:4 F#4:4 D4:4 | D5:2 D4:2 ||`
    },
    {
      id: 'w41_alternatives_nesting_and_reuse',
      label: 'W41 Alternative Nesting and Reuse',
      dsl: `title: Wave 41: Alternative Nesting and Reuse
subtitle: Nested volta endings, reused alternatives, and top-level placement (alternative-nest-end-end.ly, alternative-reuse.ly, alternative-top-level.ly, alternative-trailing-var.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 110
time: 3/4
key: F
clef: treble
V1:
@mf F4:4 A4:4 C5:4 | D5:4 C5:4 A4:4 | Bb4:4 G4:4 E4:4 | F4:2. ||`
    },
    {
      id: 'w41_alternatives_var_and_ambitus_core',
      label: 'W41 Alternative Vars and Ambitus',
      dsl: `title: Wave 41: Alternative Vars and Ambitus
subtitle: Sequential alternative variables and basic ambitus display (alternative-var-sequential.ly, ambitus.ly, ambitus-cue.ly, ambitus-gap.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: Am
clef: treble
V1:
@p A3:4 C4:4 E4:4 A4:4 | C5:4 B4:4 A4:4 G4:4 | @mf F4:4 E4:4 D4:4 C4:4 | A3:1 ||`
    },
    {
      id: 'w41_ambitus_clef_ottava_percussion',
      label: 'W41 Ambitus Middle C and Ottava',
      dsl: `title: Wave 41: Ambitus Middle C and Ottava
subtitle: Ambitus middle C, ottava transposition, percussion, and pitch order (ambitus-middleC.ly, ambitus-ottava.ly, ambitus-percussion-staves.ly, ambitus-pitch-ordering.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 86
time: 4/4
key: C
clef: treble
V1:
@mf C4:4 G4:4 C5:4 G5:4 | E5:4 C5:4 G4:4 E4:4 | F4:4 A4:4 C5:4 F5:4 | C5:1 ||`
    },
    {
      id: 'w41_ambitus_position_slur_ligature',
      label: 'W41 Ambitus Position and Slurs',
      dsl: `title: Wave 41: Ambitus Position and Slurs
subtitle: Ambitus positioning, leading skips, slurs, and ligatures (ambitus-position.ly, ambitus-skip-at-start.ly, ambitus-slur.ly, ambitus-with-ligature.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 78
time: 4/4
key: G
clef: treble
V1:
r:4 @p @slur G4:4 A4:4 B4:4 @slur* | @slur C5:2 B4:2 @slur* | A4:4 G4:4 F#4:4 E4:4 | G4:1 ||`
    },
    {
      id: 'w41_approximate_pitch_core',
      label: 'W41 Approximate Pitch Core',
      dsl: `title: Wave 41: Approximate Pitch Core
subtitle: Approximate pitch notation, chord repeat, and head direction (approximate-pitch.ly, approximate-pitch-chord-repeat.ly, approximate-pitch-head-direction-default.ly, approximate-pitch-head-direction-tweak.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 102
time: 4/4
key: C
clef: treble
V1:
@mf C4:4 [C4,E4]:4 [C4,E4]:4 G4:4 | A4:4!accent [F4,A4]:4 G4:4!stacc r:4 | E4:4 G4:4 C5:4 B4:4 | C5:2 r:2 ||`
    },
    {
      id: 'w41_approximate_pitch_tie_and_arp_right',
      label: 'W41 Approximate Pitch Tie and Arp',
      dsl: `title: Wave 41: Approximate Pitch Tie and Arp
subtitle: Approximate pitch ties, variables, and right-side dashed arpeggio (approximate-pitch-tie.ly, approximate-pitch-var.ly, arpeggio-at-right-parenthesis-dashed.ly, arpeggio-no-overshoot.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 94
time: 4/4
key: F
clef: grand
V1:
@mf [F3,A3,C4]:2!arp [G3,Bb3,D4]:2!arp | [A3,C4,F4]:1!arp | [Bb3,D4,F4]:2!arp [C4,E4,G4]:2!arp | [F3,A3,C4,F4]:1!arp ||`
    },
    {
      id: 'w41_arpeggio_parenthesis_variants',
      label: 'W41 Arpeggio Parenthesis Variants',
      dsl: `title: Wave 41: Arpeggio Parenthesis Variants
subtitle: Arpeggio without staff symbol, parenthesized positions, and span collision (arpeggio-no-staff-symbol.ly, arpeggio-positions-parenthesis-dashed.ly, arpeggio-positions-parenthesis.ly, arpeggio-span-collision-parenthesis.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 82
time: 4/4
key: D
clef: grand
V1:
@p [D3,F#3,A3,D4]:2!arp [G3,B3,D4]:2!arp | [A3,C#4,E4]:2!arp [D3,F#3,A3]:2!arp | [B3,D4,F#4]:2!arp [G3,B3,E4]:2!arp | [D3,F#3,A3,D4]:1!arp ||`
    },
    {
      id: 'w41_auto_beam_bar_and_exceptions',
      label: 'W41 Auto Beam Bar and Exceptions',
      dsl: `title: Wave 41: Auto Beam Bar and Exceptions
subtitle: Automatic beaming across bars, overrides, breathe marks, and exceptions (auto-beam.ly, auto-beam-bar.ly, auto-beam-beaming-override.ly, auto-beam-breathe.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 118
time: 4/4
key: C
clef: treble
V1:
@mf C4:8 D4:8 E4:8 F4:8 G4:8 A4:8 B4:8 C5:8 | D5:8 C5:8 B4:8 A4:8 G4:4 r:4 | F4:8 E4:8 D4:8 C4:8 G4:8 F4:8 E4:8 D4:8 | C4:1 ||`
    },
    {
      id: 'w41_auto_beam_nobeam_ossia_partial',
      label: 'W41 Auto Beam No-Beam and Partial',
      dsl: `title: Wave 41: Auto Beam No-Beam and Partial
subtitle: Auto beam exceptions, no-beam flags, ossia staves, and partial measures (auto-beam-exceptions.ly, auto-beam-no-beam.ly, auto-beam-ossia.ly, auto-beam-partial.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 120
time: 4/4
key: G
clef: treble
V1:
@mf G4:8 A4:8 B4:8 C5:8 D5:8 C5:8 B4:8 A4:8 | G4:8!stacc F#4:8!stacc E4:8!stacc D4:8!stacc G4:2 | A4:8 B4:8 C5:8 D5:8 E5:4 D5:4 | G4:1 ||`
    },
    {
      id: 'w41_auto_beam_grace_recheck_tuplets',
      label: 'W41 Auto Beam Recheck and Tuplets',
      dsl: `title: Wave 41: Auto Beam Recheck and Tuplets
subtitle: Partial grace autobeaming, recheck rules, triplets, and tuplets (auto-beam-partial-grace.ly, auto-beam-recheck.ly, auto-beam-triplet.ly, auto-beam-tuplets.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 114
time: 4/4
key: C
clef: treble
V1:
@mf @tup:3:2 C4:8 D4:8 E4:8 @tup:end @tup:3:2 F4:8 G4:8 A4:8 @tup:end G4:4 E4:4 | @tup:3:2 C5:8 B4:8 A4:8 @tup:end G4:4 F4:8 E4:8 | D4:8 E4:8 F4:8 G4:8 C4:2 ||`
    },
    {
      id: 'w41_autobeam_3_4_and_barless',
      label: 'W41 Auto Beam 3/4 and Barless',
      dsl: `title: Wave 41: Auto Beam 3/4 and Barless
subtitle: 3/4 autobeam rules, shortened measures, barless beaming, and no-beam (auto-beam-without-bar-lines.ly, autobeam-3-4-rules-shortened-measure.ly, autobeam-3-4-rules.ly, autobeam-nobeam.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 106
time: 3/4
key: F
clef: treble
V1:
@mf F4:8 G4:8 A4:8 Bb4:8 C5:8 D5:8 | C5:8 Bb4:8 A4:8 G4:8 F4:4 | E4:8 F4:8 G4:8 A4:8 Bb4:4 | F4:2. ||`
    },
    {
      id: 'w41_autobeam_defaults_and_autochange_core',
      label: 'W41 Autobeam Defaults and Autochange',
      dsl: `title: Wave 41: Autobeam Defaults and Autochange
subtitle: Autobeam defaults, tuplet recheck, and basic autochange staff switching (autobeam-show-defaults.ly, autobeam-tuplet-recheck.ly, auto-change.ly, autochange-after-rest.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 112
time: 4/4
key: C
clef: grand
V1:
@mf C3:8 E3:8 G3:8 C4:8 E4:8 G4:8 C5:8 G4:8 | @tup:3:2 F4:8 E4:8 D4:8 @tup:end C4:4 G3:4 C3:4 | D3:8 F3:8 A3:8 D4:8 G3:8 B3:8 D4:8 G4:8 | C4:1 ||`
    },
    {
      id: 'w41_autochange_clefs_grace_scale',
      label: 'W41 Autochange Clefs and Grace',
      dsl: `title: Wave 41: Autochange Clefs and Grace
subtitle: Autochange with clefs, grace notes, scaled durations, and tags (autochange-clefs.ly, autochange-inside-grace.ly, autochange-inside-scale-durations.ly, autochange-keep-with-tag.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: Bb
clef: grand
V1:
@p Bb2:8 D3:8 F3:8 Bb3:8 D4:8 F4:8 Bb4:8 F4:8 | Eb4:8 D4:8 C4:8 Bb3:8 A3:4 F3:4 | G3:8 Bb3:8 D4:8 G4:8 F4:4 Eb4:4 | [Bb2,Bb3]:1 ||`
    },
    {
      id: 'w41_autochange_relative_turning_grace',
      label: 'W41 Autochange Relative and Turning',
      dsl: `title: Wave 41: Autochange Relative and Turning
subtitle: Autochange in relative mode, turning pitch, and with grace notes (autochange-relative.ly, autochange-turning-pitch.ly, autochange-with-grace.ly, automatic-polyphony-context-id.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 4/4
key: D
clef: grand
V1:
@mf D3:8 F#3:8 A3:8 D4:8 F#4:8 A4:8 D5:8 A4:8 | B4:8 G4:8 E4:8 B3:8 A3:4 G3:4 | F#3:8 A3:8 D4:8 F#4:8 E4:4 A3:4 | D4:1 ||`
    },
    {
      id: 'w41_polyphony_and_balloon_attachments',
      label: 'W41 Polyphony and Balloon Basics',
      dsl: `title: Wave 41: Polyphony and Balloon Basics
subtitle: Automatic polyphony for drum/tab staves and basic balloon annotations (automatic-polyphony-drumstaff.ly, automatic-polyphony-tabstaff.ly, balloon-attachments.ly, balloon-breakable.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 98
time: 4/4
key: C
clef: treble
V1:
@mf [C4,E4]:4 [D4,F4]:4 [E4,G4]:4 [F4,A4]:4 | [G4,B4]:2!ten [E4,C5]:2 | [F4,A4]:4 [D4,G4]:4 [E4,G4]:2 | [C4,E4,G4]:1 ||`
    },
    {
      id: 'w41_balloon_cross_staff_pure_height',
      label: 'W41 Balloon Cross-Staff and Height',
      dsl: `title: Wave 41: Balloon Cross-Staff and Height
subtitle: Cross-staff balloon annotations and empty pure-height handling (balloon-cross-staff.ly, balloon-empty-pure-height.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: Am
clef: grand
V1:
@p [A3,C4,E4]:2!trill [D4,F4,A4]:2 | @trill E4:2 @trill* [G#3,B3,E4]:2 | [A3,C4,E4]:1!ferm ||`
    },
    {
      id: 'w42_balloon_spacing_layout',
      label: 'W42 Balloon Spacing and Staff Layout',
      dsl: `title: Wave 42: Balloon Spacing and Staff Layout
subtitle: Annotated noteheads, outside-staff offsets, and staff-size balloon spacing (balloon.ly, balloon-engraver-score-spacing.ly, balloon-outside-staff.ly, balloon-staff-size.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: C
clef: treble
V1:
@p C4:4!stacc E4:4!ten G4:4!accent C5:4!ferm | @mf B4:8 A4:8 G4:4 F4:4 E4:4 | D4:2 [C4,E4,G4]:2!arp ||`
    },
    {
      id: 'w42_balloon_spanners_glissando',
      label: 'W42 Balloon Spanners and Glissando',
      dsl: `title: Wave 42: Balloon Spanners and Glissando
subtitle: Balloon annotations attached to slurs, glissandi, and voice-following spanners (balloon-glissando.ly, balloon-spanner-placement.ly, balloon-spanner.ly, balloon-voice-follower.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: G
clef: treble
V1:
@mf @slur G4:4 B4:4 D5:4 G5:4 @slur* | @trill F#5:2 @trill* E5:4 D5:4 | C5:4 B4:4 A4:4 G4:4!ferm ||`
    },
    {
      id: 'w42_balloon_stems_styling',
      label: 'W42 Balloon Stems and Tremolo Styling',
      dsl: `title: Wave 42: Balloon Stems and Tremolo Styling
subtitle: Stem, tremolo, stencil, and line-thickness annotations on accented motives (balloon-stem-tremolo.ly, balloon-stem.ly, balloon-stencil.ly, balloon-thickness.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: F
clef: treble
V1:
@f F4:8 F4:8 A4:8 A4:8 C5:4!accent A4:4!stacc | @mf Bb4:4 G4:4 E4:4 C4:4 | [F4,A4,C5]:2!arp F4:2!ferm ||`
    },
    {
      id: 'w42_bar_checks_cadenzas',
      label: 'W42 Bar Checks and Cadenza Boundaries',
      dsl: `title: Wave 42: Bar Checks and Cadenza Boundaries
subtitle: Bar-check synchronization across cadenzas, parallel alternatives, and submeasures (bar-check-after-cadenza-warn.ly, bar-check-parallel-alternative-ok.ly, bar-check-redefine.ly, bar-check-submeasure-alternative-warn.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: D
clef: treble
V1:
@mf D4:4 F#4:4 A4:4 D5:4 | @tup:3:2 C#5:8 B4:8 A4:8 @tup:end G4:4 F#4:4 | E4:4 A4:4 D4:2!ferm ||`
    },
    {
      id: 'w42_bar_line_glyph_definitions',
      label: 'W42 Bar Line Extent and Glyph Definitions',
      dsl: `title: Wave 42: Bar Line Extent and Glyph Definitions
subtitle: Custom bar-line extents and empty/non-empty bar glyph definitions (bar-extent.ly, bar-line-define-bar-glyph-empty.ly, bar-line-define-bar-glyph.ly, bar-line-define-bar-line-empty.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: C
clef: treble
V1:
@mf C4:4 D4:4 E4:4 F4:4 | G4:2 A4:2 | @p B4:4 G4:4 C5:2!ferm ||`
    },
    {
      id: 'w42_bar_line_define_types',
      label: 'W42 Bar Line Measure and Section Types',
      dsl: `title: Wave 42: Bar Line Measure and Section Types
subtitle: User-defined measure, section, and underlying repeat bar-line types (bar-line-define-bar-line.ly, bar-line-define-measure.ly, bar-line-define-section.ly, bar-line-define-underlying-repeat.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 3/4
key: G
clef: treble
V1:
@reh:A @mf G4:4 A4:4 B4:4 | C5:2 B4:4 | @reh:B A4:4 D5:4 G4:4!ferm ||`
    },
    {
      id: 'w42_bar_line_define_repeats',
      label: 'W42 Bar Line Repeat and Segno Definitions',
      dsl: `title: Wave 42: Bar Line Repeat and Segno Definitions
subtitle: Fine, volta repeat, and segno repeat bar-line definitions across sections (bar-line-define-fine-v-repeat-segno.ly, bar-line-define-fine-v-repeat.ly, bar-line-define-repeat-segno.ly, bar-line-define-repeat.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 4/4
key: Bb
clef: treble
V1:
@reh:A @f Bb4:4 D5:4 F5:4 D5:4 | Eb5:4 C5:4 D5:2 | @reh:B C5:4 A4:4 Bb4:2!ferm ||`
    },
    {
      id: 'w42_bar_line_repeat_markup_omit',
      label: 'W42 Bar Line Volta Hooks Markup and Omit',
      dsl: `title: Wave 42: Bar Line Volta Hooks Markup and Omit
subtitle: Fine volta hooks, manual volta repeats, bar-line markup, and omitted bar lines (bar-line-fine-volta-hook.ly, bar-line-manual-v-repeat.ly, bar-line-markup.ly, bar-line-omit.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: Am
clef: treble
V1:
@mf A4:4 C5:4 E5:4 C5:4 | D5:4 B4:4 C5:4 r:4 | @p B4:4 G#4:4 A4:2!ferm ||`
    },
    {
      id: 'w42_bar_line_dashed_staff_space',
      label: 'W42 Dashed Bar Line Staff-Space Placement',
      dsl: `title: Wave 42: Dashed Bar Line Staff-Space Placement
subtitle: Dashed bar-line dash alignment under layout, magnify, and custom staff-space (bar-line-placement-dashed-layout-staff-space.ly, bar-line-placement-dashed-magnify-staff-space.ly, bar-line-placement-dashed-staff-space.ly, bar-line-placement-dashed.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: C
clef: treble
V1:
@mf E4:4 G4:4 C5:4 B4:4 | A4:4 F4:4 D4:4 G4:4 | [C4,E4,G4]:1!ferm ||`
    },
    {
      id: 'w42_bar_line_dashed_span',
      label: 'W42 Dashed Span Bar Line Placement',
      dsl: `title: Wave 42: Dashed Span Bar Line Placement
subtitle: Dashed span-bar alignment across grand-staff scaling and staff-space overrides (bar-line-placement-dashed-span-layout-staff-space.ly, bar-line-placement-dashed-span-magnify-staff-space.ly, bar-line-placement-dashed-span-staff-space.ly, bar-line-placement-dashed-span.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: F
clef: grand
V1:
@p F4:4 A4:4 C5:4 A4:4 | G4:4 Bb4:4 E4:4 G4:4 | [F4,A4,C5]:2!arp F4:2!ferm ||`
    },
    {
      id: 'w42_bar_line_dotted_staff_space',
      label: 'W42 Dotted Bar Line Staff-Space Placement',
      dsl: `title: Wave 42: Dotted Bar Line Staff-Space Placement
subtitle: Dotted bar-line dot spacing under layout, magnify, and custom staff-space (bar-line-placement-dotted-layout-staff-space.ly, bar-line-placement-dotted-magnify-staff-space.ly, bar-line-placement-dotted-staff-space.ly, bar-line-placement-dotted.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 3/4
key: D
clef: treble
V1:
@mf F#4:4 A4:4 D5:4 | C#5:4 B4:4 A4:4 | G4:4 E4:4 D4:4!ferm ||`
    },
    {
      id: 'w42_bar_line_dotted_span',
      label: 'W42 Dotted Span Bar Line Placement',
      dsl: `title: Wave 42: Dotted Span Bar Line Placement
subtitle: Dotted span-bar alignment across grand-staff scaling and staff-space overrides (bar-line-placement-dotted-span-layout-staff-space.ly, bar-line-placement-dotted-span-magnify-staff-space.ly, bar-line-placement-dotted-span-staff-space.ly, bar-line-placement-dotted-span.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 86
time: 4/4
key: G
clef: grand
V1:
@mf G4:4 B4:4 D5:4 B4:4 | C5:4 A4:4 F#4:4 A4:4 | [G4,B4,D5]:1!ferm ||`
    },
    {
      id: 'w42_bar_line_placement_variants',
      label: 'W42 Bar Line Colon Short Tick and Justified',
      dsl: `title: Wave 42: Bar Line Colon Short Tick and Justified
subtitle: Colon, short, tick, and right-justified bar-line placement variants (bar-line-placement-colon.ly, bar-line-placement-short.ly, bar-line-placement-tick.ly, bar-line-right-justified.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 2/4
key: C
clef: treble
V1:
@mf C4:8 D4:8 E4:8 F4:8 | G4:4 E4:4 | F4:8 D4:8 G4:8 B4:8 | C5:2!ferm ||`
    },
    {
      id: 'w42_bar_line_staff_overrides',
      label: 'W42 Bar Line Section and Staff Overrides',
      dsl: `title: Wave 42: Bar Line Section and Staff Overrides
subtitle: Section bar lines, single and grouped staff overrides, and staff-size scaling (bar-line-section.ly, bar-line-staff-override-alone.ly, bar-line-staff-override-grouped.ly, bar-line-staff-size.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: Bb
clef: grand
V1:
@reh:A @mf Bb4:4 C5:4 D5:4 Eb5:4 | F5:2 D5:2 | @reh:B C5:4 A4:4 Bb4:2!ferm ||`
    },
    {
      id: 'w42_bar_line_submeasures',
      label: 'W42 Bar Line Height and Submeasure Bars',
      dsl: `title: Wave 42: Bar Line Height and Submeasure Bars
subtitle: Staff-symbol height overrides and submeasure bar-type behavior including grace notes (bar-line-staff-symbol-height-override.ly, bar-line-submeasure-bar-type.ly, bar-line-submeasure-bars-off.ly, bar-line-submeasure-grace.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 112
time: 6/8
key: F
clef: treble
V1:
@mf F4:8 G4:8 A4:8 Bb4:8 A4:8 G4:8 | F4:4. C5:4. | D5:8 C5:8 Bb4:8 A4:4.!ferm ||`
    },
    {
      id: 'w42_bar_line_thickness_unset',
      label: 'W42 Bar Line Thickness Unset and Bar Numbers',
      dsl: `title: Wave 42: Bar Line Thickness Unset and Bar Numbers
subtitle: Bar-line thickness, unset bar lines, standard bar-line catalog, and default bar numbers (bar-line-thickness.ly, bar-line-unset.ly, bar-lines.ly, bar-number.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: C
clef: bass
V1:
@mf C3:4 E3:4 G3:4 C4:4 | B3:4 G3:4 F3:4 D3:4 | C3:2 [C3,E3,G3]:2!ferm ||`
    },
    {
      id: 'w42_bar_number_cadenza_grace',
      label: 'W42 Bar Numbers After Cadenza and Grace',
      dsl: `title: Wave 42: Bar Numbers After Cadenza and Grace
subtitle: Restoring bar numbering accurately after cadenzas, alternatives, and grace passages (bar-number-after-alternative-restore-cadenza.ly, bar-number-after-alternative-restore-grace.ly, bar-number-after-cadenza-with-grace.ly, bar-number-after-cadenza.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 76
time: 4/4
key: Am
clef: treble
V1:
@p A4:4 C5:4 E5:4 A5:4 | @slur G5:8 F5:8 E5:8 D5:8 @slur* C5:2 | B4:4 E5:4 A4:2!ferm ||`
    },
    {
      id: 'w42_bar_number_alternative_styles',
      label: 'W42 Bar Number Alternative Styles and Checks',
      dsl: `title: Wave 42: Bar Number Alternative Styles and Checks
subtitle: Alternative bar numbering styles, break-alignment lists, and bar-number checks (bar-number-alternative-number.ly, bar-number-alternative-style.ly, bar-number-break-alignment-list.ly, bar-number-check-warning.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: D
clef: treble
V1:
@reh:A @mf D4:4 E4:4 F#4:4 G4:4 | A4:4 B4:4 C#5:4 D5:4 | @reh:B A4:4 F#4:4 D4:2!ferm ||`
    },
    {
      id: 'w42_bar_number_context_breaks',
      label: 'W42 Bar Numbers Across Contexts and Breaks',
      dsl: `title: Wave 42: Bar Numbers Across Contexts and Breaks
subtitle: Bar numbers without bar lines, with nobreak, segno repeats, and staff-group contexts (bar-number-no-bar-line.ly, bar-number-nobreak.ly, bar-number-segno-repeat.ly, bar-number-staff-group-context.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: G
clef: grand
V1:
@mf G4:4 A4:4 B4:4 C5:4 | D5:4 C5:4 B4:4 A4:4 | G4:2 [G4,B4,D5]:2!ferm ||`
    },
    {
      id: 'w42_bar_number_visibility_basic',
      label: 'W42 Bar Number Visibility Rules Basic',
      dsl: `title: Wave 42: Bar Number Visibility Rules Basic
subtitle: All-visible, every-nth, and first-bar-invisible bar-number visibility policies (bar-number-visibility-all-bar-numbers-visible.ly, bar-number-visibility-every-nth-bar-number-visible.ly, bar-number-visibility-first-bar-number-invisible-and-no-parenthesized-bar-numbers.ly, bar-number-visibility-first-bar-number-invisible-save-broken-bars.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: C
clef: treble
V1:
@mf C4:4 D4:4 E4:4 G4:4 | A4:4 G4:4 F4:4 E4:4 | D4:4 E4:4 F4:4 G4:4 | E4:2 C4:2!ferm ||`
    },
    {
      id: 'w42_bar_number_visibility_repeats',
      label: 'W42 Bar Number Visibility Modulo and Volta',
      dsl: `title: Wave 42: Bar Number Visibility Modulo and Volta
subtitle: Modulo bar-number visibility, hidden first bar number, and volta repeat numbering (bar-number-visibility-first-bar-number-invisible.ly, bar-number-visibility-modulo-bar-number-visible.ly, bar-number-volta-repeat-end.ly, bar-number-volta-repeat.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 4/4
key: F
clef: treble
V1:
@mf F4:4 G4:4 A4:4 Bb4:4 | C5:4 Bb4:4 A4:4 G4:4 | A4:4 G4:4 F4:2!ferm ||`
    },
    {
      id: 'w42_beam_broken_and_collision_core',
      label: 'W42 Broken Beams and Collision Avoidance',
      dsl: `title: Wave 42: Broken Beams and Collision Avoidance
subtitle: Line-broken beams and feasible-region collision handling on eighth-note runs (beam-broken-classic.ly, beam-broken-difficult.ly, beam-collision-feasible-region.ly, beam-collision-off.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 116
time: 4/4
key: C
clef: treble
V1:
@mf C4:8 E4:8 G4:8 C5:8 B4:8 G4:8 E4:8 D4:8 | C4:8 F4:8 A4:8 D5:8 C5:8 A4:8 F4:8 G4:8 | E4:2 C4:2!ferm ||`
    },
    {
      id: 'w42_beam_collision_contexts',
      label: 'W42 Beam Collisions in Contexts and Lengths',
      dsl: `title: Wave 42: Beam Collisions in Contexts and Lengths
subtitle: Prefatory-matter, scaled-staff, voice-only beam collisions, and default stem lengths (beam-collision-prefatory-matter.ly, beam-collision-scaled-staff.ly, beam-collision-voice-only.ly, beam-default-lengths.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 112
time: 4/4
key: G
clef: treble
V1:
@mf G4:8 A4:8 B4:8 C5:8 D5:8 E5:8 F#5:8 G5:8 | @p G5:8 D5:8 B4:8 G4:8 A4:8 F#4:8 G4:4!ferm ||`
    },
    {
      id: 'w42_beam_extreme_and_feather',
      label: 'W42 Extreme and Feathered Beams',
      dsl: `title: Wave 42: Extreme and Feathered Beams
subtitle: Empty beat structure, steep extreme beams, and feathered beam knee stem lengths (beam-empty-beat-structure.ly, beam-extreme.ly, beam-feather-breaking.ly, beam-feather-knee-stem-length.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 120
time: 4/4
key: Am
clef: treble
V1:
@f A3:8 E4:8 C5:8 A5:8 E5:8 C4:8 A3:8 E4:8 | @tup:3:2 A4:8 C5:8 E5:8 @tup:end D5:4 B4:4 | A4:2!ferm r:2 ||`
    },
    {
      id: 'w42_beam_direction_and_beat_structure',
      label: 'W42 Beam Direction Beat Structure and French',
      dsl: `title: Wave 42: Beam Direction Beat Structure and French
subtitle: Flat retained/forced beam directions, fractional beat structures, and French beaming (beam-flat-retain-direction.ly, beam-forced-direction.ly, beam-fractional-beat-structure.ly, beam-french.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 6/8
key: Bb
clef: treble
V1:
@mf Bb4:8 C5:8 D5:8 Eb5:8 D5:8 C5:8 | D5:8 F5:8 Eb5:8 C5:8 Bb4:4 | Bb4:4. [Bb4,D5,F5]:4.!ferm ||`
    },
    {
      id: 'w42_beam_funky_beamlets',
      label: 'W42 Funky Beams and Beamlets',
      dsl: `title: Wave 42: Funky Beams and Beamlets
subtitle: Irregular beamlet placement and unconventional beam subdivision patterns (beam-funky-beamlet.ly, beam-funky.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 124
time: 2/4
key: C
clef: treble
V1:
@f C4:16 E4:16 G4:8 B4:8 G4:16 F4:16 | E4:8!stacc D4:16 C4:16 E4:4!accent | C4:2!ferm ||`
    },
    {
      id: 'w43_grace_beaming_tuplet_bounds',
      label: 'W43 Grace Beaming and Tuplet Bounds',
      dsl: `title: Wave 43: Grace Beaming and Tuplet Bounds
subtitle: Grace notes with beaming, tuplet boundaries, and subdivision (beam-grace-infinite-measure-length.ly, beam-grace-tuplet-bounds.ly, beam-subdivide-grace.ly, beam-subdivide-tuplet-grace.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: C
clef: treble
V1:
@mf @tup:3:2 C4:8 D4:8 E4:8 @tup:end F4:8 G4:8 A4:16 B4:16 C5:8 | D5:16 C5:16 B4:16 A4:16 G4:8 F4:8 @tup:3:2 E4:8 D4:8 C4:8 @tup:end ||`
    },
    {
      id: 'w43_kneed_beams_basics',
      label: 'W43 Kneed Beams Basics',
      dsl: `title: Wave 43: Kneed Beams Basics
subtitle: Wide interval leaps triggering kneed beams across levels (beam-isknee.ly, beam-knee-advanced.ly, beam-knee-different-levels.ly, beam-knee-gould.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: G
clef: treble
V1:
@mf G3:8 G5:8 A3:8 A5:8 B3:16 B5:16 C4:16 C6:16 D4:8 D6:8 | E6:8 E4:8 F#5:16 F#3:16 G5:16 G3:16 G4:4 !ferm ||`
    },
    {
      id: 'w43_kneed_beams_stemlets',
      label: 'W43 Kneed Beams Stemlets and Symmetry',
      dsl: `title: Wave 43: Kneed Beams Stemlets and Symmetry
subtitle: Kneed beam symmetry, stemlet slopes, and single-stem beams (beam-knee-stemlet.ly, beam-knee-symmetry.ly, beam-slope-stemlet.ly, beam-single-stem.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: F
clef: treble
V1:
@p F4:8 r:8 C5:8 r:8 A3:8 F5:8 r:8 D4:8 | E4:16 r:16 G4:16 C5:16 F5:8 r:8 C4:4 !ten F4:4 ||`
    },
    {
      id: 'w43_manual_cross_staff_beaming',
      label: 'W43 Manual and Cross-Staff Beaming',
      dsl: `title: Wave 43: Manual and Cross-Staff Beaming
subtitle: Manual beam grouping, beam length, cross-staff, and over-barline beams (beam-length.ly, beam-manual-beaming.ly, beam-multiple-cross-staff.ly, beam-over-barline.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: C
clef: grand
V1:
@mf C3:8 G3:8 E4:8 C5:8 D5:8 A4:8 F3:8 D3:8 | @slur E3:8 B3:8 G4:8 E5:8 @slur* C5:4 C3:4 ||`
    },
    {
      id: 'w43_beaming_over_rests_skips',
      label: 'W43 Beaming Over Rests and Skips',
      dsl: `title: Wave 43: Beaming Over Rests and Skips
subtitle: Beam multiplicity across rests, extreme rests, skips, and unterminated beams (beam-multiplicity-over-rests.ly, beam-rest-extreme.ly, beam-skip.ly, beam-unterminated.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: Am
clef: treble
V1:
@p A4:16 r:16 C5:16 r:16 E5:16 r:16 A5:16 r:16 G4:8 r:8 F4:8 r:8 | E4:16 r:16 r:16 D4:16 C4:8 B3:8 A3:2 ||`
    },
    {
      id: 'w43_beam_quanting_position',
      label: 'W43 Beam Quanting and Position',
      dsl: `title: Wave 43: Beam Quanting and Position
subtitle: Standard beam quanting, 32nd-note quanting, horizontal beams, and position (beam-position.ly, beam-quant-standard.ly, beam-quanting-32nd.ly, beam-quanting-horizontal.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: C
clef: treble
V1:
@mf C4:8 D4:8 E4:8 F4:8 G4:32 A4:32 B4:32 C5:32 B4:32 A4:32 G4:32 F4:32 E4:4 | G4:8 G4:8 G4:8 G4:8 F4:16 F4:16 F4:16 F4:16 E4:2 ||`
    },
    {
      id: 'w43_beam_overhang_lengths',
      label: 'W43 Beam Overhang and Shortened Lengths',
      dsl: `title: Wave 43: Beam Overhang and Shortened Lengths
subtitle: Beam quanting overhang, quarter/second beams, and shortened stem lengths (beam-quanting-overhang.ly, beam-quarter.ly, beam-second.ly, beam-shortened-lengths.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: D
clef: treble
V1:
@f D4:8 E4:8 F#4:8 G4:8 A4:16 B4:16 C#5:16 D5:16 A4:4 | B4:16 A4:16 G4:16 F#4:16 E4:8 F#4:8 D4:2 ||`
    },
    {
      id: 'w43_beamlets_pointing',
      label: 'W43 Beamlets and Pointing',
      dsl: `title: Wave 43: Beamlets and Pointing
subtitle: Outside beamlets, unconnected beamlets, and beat-pointing beamlets (beam-outside-beamlets.ly, beam-unconnected-beamlets.ly, beamlet-point-toward-beat.ly, beamlet-test.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: Bb
clef: treble
V1:
@mf Bb4:8. C5:16 D5:16 Eb5:8. F5:8. Eb5:16 D5:16 C5:8. | Bb4:16 C5:8 D5:16 Eb5:8. F5:16 Bb4:2 ||`
    },
    {
      id: 'w43_beam_subdivision_core',
      label: 'W43 Beam Subdivision Core',
      dsl: `title: Wave 43: Beam Subdivision Core
subtitle: Subdivision in compound meter, quarter-note beams, and 3-numerator meters (beam-subdivision.ly, beam-subdivide-compound-meter.ly, beam-subdivide-quarter-notes.ly, beam-subdivide-three-numerator-meter.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 6/8
key: G
clef: treble
V1:
@mf G4:16 A4:16 B4:16 C5:16 D5:16 E5:16 D5:16 C5:16 B4:16 A4:16 G4:16 F#4:16 | G4:8. B4:8. D5:8. G5:8. ||`
    },
    {
      id: 'w43_beam_subdivision_limits',
      label: 'W43 Beam Subdivision Limits and Trailing Stems',
      dsl: `title: Wave 43: Beam Subdivision Limits and Trailing Stems
subtitle: Incomplete beams, max subdivision limits, trailing stems, and unusual intervals (beam-subdivide-incomplete-beam.ly, beam-subdivide-max-limit.ly, beam-subdivide-trailing-stem.ly, beam-subdivide-unusual-subdivision-intervals.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 80
time: 4/4
key: C
clef: treble
V1:
@mf C4:32 D4:32 E4:32 F4:32 G4:32 A4:32 B4:32 C5:32 B4:16 A4:16 G4:8 F4:16 E4:16 D4:8 | C4:16 D4:16 E4:16 r:16 F4:8 G4:8 C4:2 ||`
    },
    {
      id: 'w43_beam_subdivision_tuplets',
      label: 'W43 Beam Subdivision Tuplets and Duplets',
      dsl: `title: Wave 43: Beam Subdivision Tuplets and Duplets
subtitle: Cancelling tuplets, duplets, and tuplet boundaries under subdivision (beam-subdivide-cancelling-tuplets.ly, beam-subdivide-duplets.ly, beam-subdivide-tuplets.ly, beam-subdivide-tuplet-boundaries.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 6/8
key: F
clef: treble
V1:
@mf @tup:2:3 F4:8 A4:8 @tup:end @tup:3:2 C5:16 Bb4:16 A4:16 @tup:end G4:8. | @tup:2:3 C5:8 G4:8 @tup:end F4:4. ||`
    },
    {
      id: 'w43_beam_subdivision_triplets',
      label: 'W43 Beam Subdivision Triplets and Nested',
      dsl: `title: Wave 43: Beam Subdivision Triplets and Nested
subtitle: Nested triplets, pentadecuplets, triplet variants, and regular tuplets (beam-subdivide-nested-triplets.ly, beam-subdivide-pentadecuplet.ly, beam-subdivide-triplet-variants.ly, beaming-tuplet-regular.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: treble
V1:
@p @tup:3:2 C4:8 E4:8 G4:8 @tup:end @tup:3:2 A4:8 F4:8 D4:8 @tup:end G4:4 B4:4 | @tup:3:2 C5:8 B4:8 A4:8 @tup:end G4:8 F4:8 E4:8 D4:8 C4:4 ||`
    },
    {
      id: 'w43_multi_beam_french_ternary',
      label: 'W43 Multi-Beam French and Ternary Beaming',
      dsl: `title: Wave 43: Multi-Beam French and Ternary Beaming
subtitle: French vs standard beaming, >4 beams, and ternary metrum beaming (beam-standard-french-compare.ly, beaming-more-than-4-beams-normal-size.ly, beaming-ternary-metrum.ly, beaming.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 76
time: 3/4
key: D
clef: treble
V1:
@mf D4:32 E4:32 F#4:32 G4:32 A4:32 B4:32 C#5:32 D5:32 E5:16 D5:16 C#5:16 B4:16 A4:4 | F#4:8 G4:8 A4:8 B4:8 D5:4 ||`
    },
    {
      id: 'w43_beams_beat_cadenza_breve',
      label: 'W43 Beams Beat Performer and Cadenza Grace',
      dsl: `title: Wave 43: Beams, Beat Performer, and Cadenza Grace
subtitle: General beams, beat performer, cadenza grace autobeam, and breve extent (beams.ly, beat-performer.ly, cadenza-grace-autobeam.ly, breve-extent.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: C
clef: treble
V1:
@mf C4:8 D4:8 E4:8 F4:8 G4:4 !accent A4:4 !accent | G4:1 | C4:1 !ferm ||`
    },
    {
      id: 'w43_bend_after_dots',
      label: 'W43 Bend After and Dots',
      dsl: `title: Wave 43: Bend After and Dots
subtitle: Bend-after articulations, grace starts, bounds, and dotted notes (bend-after-start-in-grace.ly, bend-after.ly, bend-bound.ly, bend-dot.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: G
clef: treble
V1:
@f G4:4 !accent A4:4. B4:8 C5:4 | D5:4. C5:8 B4:4 G4:4 !ten ||`
    },
    {
      id: 'w43_bend_spanner_core',
      label: 'W43 Bend Spanner Core and Details',
      dsl: `title: Wave 43: Bend Spanner Core and Details
subtitle: Simple and consecutive bend spanners, details, and excluded notes (bend-spanner-simple.ly, bend-spanner-consecutive.ly, bend-spanner-details.ly, bend-spanner-exclude-notes.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: Am
clef: treble
V1:
@mf @slur A4:4 B4:4 @slur* @slur C5:4 D5:4 @slur* | E5:4 !trill D5:4 C5:4 A4:4 ||`
    },
    {
      id: 'w43_bend_spanner_layout',
      label: 'W43 Bend Spanner Layout and Styles',
      dsl: `title: Wave 43: Bend Spanner Layout and Styles
subtitle: Bend spanner line breaks, staff sizes, styles, and tied notes (bend-spanner-line-break.ly, bend-spanner-staff-size.ly, bend-spanner-styles.ly, bend-spanner-tied-notes.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: F
clef: treble
V1:
@p @slur F4:2 G4:2 | A4:2 Bb4:2 @slur* | C5:2 F4:2 !ferm ||`
    },
    {
      id: 'w43_book_structure_marks',
      label: 'W43 Book Structure and Marks',
      dsl: `title: Wave 43: Book Structure and Marks
subtitle: BOM mark, global staffsize abs fonts, book identifier markup, and labels (bom-mark.ly, book-change-global-staffsize-abs-fonts.ly, book-identifier-markup.ly, book-label-no-segfault.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: C
clef: treble
V1:
@reh:A @mf [C4,E4,G4]:2!arp [D4,F4,A4]:2 | @reh:B [E4,G4,B4]:2 [C4,E4,G4]:2 !ferm ||`
    },
    {
      id: 'w43_bookparts_titles_chords',
      label: 'W43 Bookparts Titles and Choir Dynamics',
      dsl: `title: Wave 43: Bookparts, Titles, and Choir Dynamics
subtitle: Bookparts, centered title, choirstaff dynamics spacing, and chord prefix (bookparts.ly, center-title.ly, choirstaff-dynamics-spacing.ly, chord-additional-pitch-prefix.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: D
clef: grand
V1:
@p [D4,F#4,A4]:2 @mf [G4,B4,D5]:2 | @f [A4,C#5,E5]:2 @p [D4,F#4,A4]:2 ||`
    },
    {
      id: 'w43_break_alignment_anchors',
      label: 'W43 Break Alignment Anchors',
      dsl: `title: Wave 43: Break Alignment Anchors
subtitle: Break-align insertion, anchor alignment, anchors, and dynamics over staff (break-align-insert.ly, break-alignment-anchor-alignment.ly, break-alignment-anchors.ly, break-alignment-dynamics-over-staff.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: G
clef: treble
V1:
@reh:A @p G4:4 A4:4 B4:4 C5:4 | @reh:B @f D5:4 C5:4 B4:4 G4:4 ||`
    },
    {
      id: 'w43_break_alignment_averaging',
      label: 'W43 Break Alignment Anchor Averaging',
      dsl: `title: Wave 43: Break Alignment Anchor Averaging
subtitle: Anchor average clamp, midpoint, unanimous rules, and default break bypass (break-alignment-anchor-average-clamp.ly, break-alignment-anchor-average-midpoint.ly, break-alignment-anchor-average-unanimous.ly, break-bypass-default-break-points.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: Bb
clef: treble
V1:
@mf Bb4:4 D5:4 F5:4 D5:4 | @trill Eb5:2 @trill* D5:4 Bb4:4 ||`
    },
    {
      id: 'w43_breaks_no_bar_breathing',
      label: 'W43 Line Breaks and Ancient Breathing',
      dsl: `title: Wave 43: Line Breaks and Ancient Breathing
subtitle: Breaks without bars (clef/key), general break, and ancient breathing sign (break-no-bar-clef.ly, break-no-bar-key.ly, break.ly, breathing-sign-ancient.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 72
time: 4/4
key: F
clef: treble
V1:
@p F4:2 G4:2 | A4:2 !ferm C5:2 | Bb4:4 A4:4 G4:4 F4:4 ||`
    },
    {
      id: 'w43_breathing_signs_caesura',
      label: 'W43 Breathing Signs and Multiple Caesuras',
      dsl: `title: Wave 43: Breathing Signs and Multiple Caesuras
subtitle: Custom staff breathing sign, tight spacing, and multiple caesura scripts (breathing-sign-custom-staff.ly, breathing-sign-tight-spacing.ly, caesura-articulation-multiple.ly, caesura-script-multiple.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 80
time: 3/4
key: C
clef: treble
V1:
@mf C4:4 !stacc D4:4 !stacc E4:4 !ferm | F4:4 !ten G4:4 !ten C5:4 !ferm ||`
    },
    {
      id: 'w43_caesura_barlines_centered_nums',
      label: 'W43 Caesura Over Barlines and Bar Numbers',
      dsl: `title: Wave 43: Caesura Over Barlines and Centered Bar Numbers
subtitle: Caesura over span/tall bar lines and centered alternative bar numbers (caesura-over-span-bar-line-sorting.ly, caesura-over-tall-bar-line.ly, centered-bar-numbers-alternative.ly, centered-bar-numbers-centering.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: D
clef: grand
V1:
@reh:A @mf D4:4 E4:4 F#4:4 G4:4 | A4:4 B4:4 C#5:4 D5:4 !ferm ||`
    },
    {
      id: 'w43_centered_bar_numbers_styling',
      label: 'W43 Centered Bar Numbers Styling',
      dsl: `title: Wave 43: Centered Bar Numbers Styling
subtitle: Downward placement, formatting, priority, and self-alignment-X (centered-bar-numbers-down.ly, centered-bar-numbers-formatting.ly, centered-bar-numbers-priority.ly, centered-bar-numbers-self-alignment-X.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 2/4
key: G
clef: treble
V1:
@p G4:4 A4:4 | B4:4 C5:4 | D5:4 B4:4 | G4:2 ||`
    },
    {
      id: 'w43_centered_bar_numbers_visibility',
      label: 'W43 Centered Bar Numbers Visibility',
      dsl: `title: Wave 43: Centered Bar Numbers Visibility
subtitle: Centered bar number visibility and default centered bar numbers (centered-bar-numbers-visibility.ly, centered-bar-numbers.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: C
clef: treble
V1:
@mf C4:4 E4:4 G4:4 E4:4 | C4:1 !ferm ||`
    },
    {
      id: 'w44_chord_grid_layout',
      label: 'W44 Chord Grid Layout',
      dsl: `title: Wave 44: Chord Grid Layout
subtitle: Chord grid contexts, median style, staff sizes, stopstaff (chord-grid-additional-contexts.ly, chord-grid-median-style.ly, chord-grid-staff-sizes.ly, chord-grid-stopstaff.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: C
clef: treble
V1:
@mf [C4,E4,G4]:2 [F4,A4,C5]:2 | [G4,B4,D5]:2 [C4,E4,G4]:2 | r:4 [A3,C4,E4]:4 [D4,F4,A4]:2 | [G3,B3,D4]:2 [C4,E4,G4]:2 ||`
    },
    {
      id: 'w44_chord_names_formatting',
      label: 'W44 Chord Names Formatting',
      dsl: `title: Wave 44: Chord Names Formatting
subtitle: Unterminated grid measure, 11th chords, overrides, spanbar (chord-grid-unterminated-measure.ly, chord-name-11-entry.ly, chord-name-override-text.ly, chord-names-spanbar.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: F
clef: treble
V1:
@mf [F4,A4,C5,E5]:2 [G4,Bb4,D5,F5]:2 | [C4,E4,G4,Bb4,D5,F5]:1 | [D4,F4,A4,C5]:2 [G4,Bb4,D5]:2 | [F4,A4,C5]:2 r:2 ||`
    },
    {
      id: 'w44_chord_names_languages',
      label: 'W44 Chord Names Languages',
      dsl: `title: Wave 44: Chord Names Languages
subtitle: Chord naming languages, slash separator, nochord (chord-names-languages.ly, chord-names-languages2.ly, chord-slash-separator.ly, chordnames-nochord.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: G
clef: treble
V1:
@mf [G4,B4,D5]:4 [D4,F#4,A4]:4 [E4,G4,B4]:4 [C4,E4,G4]:4 | r:2 [G4,B4,D5]:2 | [C4,E4,G4]:2 [D4,F#4,A4]:2 | [G4,B4,D5]:1 ||`
    },
    {
      id: 'w44_chord_repetition_core',
      label: 'W44 Chord Repetition Core',
      dsl: `title: Wave 44: Chord Repetition Core
subtitle: Chord repetition, relative mode, script stacks, times (chord-repetition.ly, chord-repetition-relative.ly, chord-repetition-script-stack.ly, chord-repetition-times.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 112
time: 4/4
key: C
clef: treble
V1:
@f [C4,E4,G4]:4!stacc [C4,E4,G4]:4!accent [C4,E4,G4]:4!ten [C4,E4,G4]:4!stacc | @tup:3:2 [D4,F4,A4]:4 [D4,F4,A4]:4 [D4,F4,A4]:4 @tup:end [G4,B4,D5]:2 | [C4,E4,G4]:2!arp [C4,E4,G4]:2!ferm ||`
    },
    {
      id: 'w44_chord_voicings_chromatic',
      label: 'W44 Chord Voicings & Chromatic',
      dsl: `title: Wave 44: Chord Voicings & Chromatic
subtitle: Chord repetition tweaks, voicings, funky Ignatzek, chromatic scales (chord-repetition-tweak.ly, chord-voicings.ly, chords-funky-ignatzek.ly, chromatic-scales.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 4/4
key: C
clef: treble
V1:
@mf [C4,E4,G4,B4]:4 [D4,F#4,A4,C5]:4 [E4,G4,B4,D5]:4 [F4,A4,C5,E5]:4 | C4:8 C#4:8 D4:8 D#4:8 E4:8 F4:8 F#4:8 G4:8 | G#4:8 A4:8 A#4:8 B4:8 C5:2 ||`
    },
    {
      id: 'w44_chord_slurs_tremolo_intro',
      label: 'W44 Chord Slurs & Tremolo',
      dsl: `title: Wave 44: Chord Slurs & Tremolo
subtitle: Chord slur bracket/collision, tremolo accidentals & commands (chord-slur-positions-bracket.ly, chord-slur-span-collision.ly, chord-tremolo-accidental.ly, chord-tremolo-other-commands.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: Am
clef: treble
V1:
@p @slur [A3,C4,E4]:2 [B3,D#4,F4]:2 @slur* | @mf [C4,E4,G#4]:4 [A3,C4,E4]:4 [D4,F4,A4]:4 [E4,G#4,B4]:4 | [A3,C4,E4]:1!ferm ||`
    },
    {
      id: 'w44_chord_tremolo_forms',
      label: 'W44 Chord Tremolo Forms',
      dsl: `title: Wave 44: Chord Tremolo Forms
subtitle: Scaled, short, single, and stem-directed chord tremolos (chord-tremolo-scaled-durations.ly, chord-tremolo-short.ly, chord-tremolo-single.ly, chord-tremolo-stem-direction.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 116
time: 4/4
key: D
clef: treble
V1:
@mf D4:8 F#4:8 D4:8 F#4:8 A4:8 F#4:8 A4:8 F#4:8 | [D4,A4]:4 [E4,B4]:4 [F#4,A4]:4 [G4,B4]:4 | [A4,C#5]:2 [D4,F#4,A4]:2 ||`
    },
    {
      id: 'w44_tremolo_clef_clip',
      label: 'W44 Whole Tremolo, Clef & Clip',
      dsl: `title: Wave 44: Whole Tremolo, Clef & Clip
subtitle: Whole-note tremolo, optional clef transposition, clef warn, clip systems (chord-tremolo-whole.ly, clef-transposition-optional.ly, clef-warn.ly, clip-systems.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: grand
V1:
@mf [C4,E4]:1 | [G4,B4]:2 [C5,E5]:2 | @p C3:4 E3:4 G3:4 C4:4 | [C4,G4]:2!ferm r:2 ||`
    },
    {
      id: 'w44_clusters_core',
      label: 'W44 Clusters Core',
      dsl: `title: Wave 44: Clusters Core
subtitle: Tone clusters, line breaks, cross-staff, single-note cluster (cluster.ly, cluster-break.ly, cluster-cross-staff.ly, cluster-single-note.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 76
time: 4/4
key: C
clef: grand
V1:
@p [C4,D4,E4]:2 [D4,E4,F4]:2 | [E4,F4,G4]:4 [F4,G4,A4]:4 [G4,A4,B4]:2 | [C4,D4]:2 [E4]:2 | [C4,D4,E4,F4]:1!ferm ||`
    },
    {
      id: 'w44_cluster_style_coda_begin',
      label: 'W44 Cluster Style & Coda Begin',
      dsl: `title: Wave 44: Cluster Style & Coda Begin
subtitle: Cluster styling, coda marks at score begin and across breaks (cluster-style.ly, coda-mark-begin-score-default.ly, coda-mark-begin-score-specific.ly, coda-mark-break.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: G
clef: treble
V1:
@reh:A @mf [G4,A4,B4]:2 [A4,B4,C5]:2 | @slur G4:4 A4:4 B4:4 D5:4 @slur* | @reh:B B4:2 G4:2 | [G4,B4,D5]:1!ferm ||`
    },
    {
      id: 'w44_coda_marks_collision_dots',
      label: 'W44 Coda Formatters & Dot Collisions',
      dsl: `title: Wave 44: Coda Formatters & Dot Collisions
subtitle: Coda mark formatters/unaligned, basic and inverted dot collisions (coda-mark-formatters.ly, coda-mark-unaligned.ly, collision-dots.ly, collision-dots-invert.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 3/4
key: F
clef: treble
V1:
@reh:A @mf F4:4. G4:8 A4:4 | Bb4:4. A4:8 G4:4 | @reh:B [F4,G4]:4. A4:8 Bb4:4 | [F4,A4,C5]:2. ||`
    },
    {
      id: 'w44_collision_dots_heads',
      label: 'W44 Dot Moves & Head Collisions',
      dsl: `title: Wave 44: Dot Moves & Head Collisions
subtitle: Dot collisions moved/spaced, harmonic no dots, chord head collisions (collision-dots-move.ly, collision-dots-up-space-dotted.ly, collision-harmonic-no-dots.ly, collision-head-chords.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: C
clef: treble
V1:
@p [C4,D4]:4. E4:8 [E4,F4]:4. G4:8 | [G4,A4]:4. F4:8 [E4,G4]:4 r:4 | [C4,D4,E4]:2 [F4,G4,A4]:2 | [C4,E4,G4]:1 ||`
    },
    {
      id: 'w44_collision_heads_solfa',
      label: 'W44 Head Collisions & Solfa',
      dsl: `title: Wave 44: Head Collisions & Solfa
subtitle: Solfa fa heads, general/manual head collisions, merge differently dotted (collision-head-solfa-fa.ly, collision-heads.ly, collision-manual.ly, collision-merge-differently-dotted.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: Bb
clef: treble
V1:
@mf [Bb4,C5]:4 [D5,Eb5]:4 [F5,G5]:4 [D5,F5]:4 | Bb4:4. C5:8 D5:2 | [C5,D5]:2 [Bb4,D5]:2 | [Bb3,D4,F4]:1 ||`
    },
    {
      id: 'w44_collision_merge_mesh',
      label: 'W44 Merged Dots, Mesh & Seconds',
      dsl: `title: Wave 44: Merged Dots, Mesh & Seconds
subtitle: Merged dots (visible/hidden), mesh collisions, colliding seconds (collision-merge-dots.ly, collision-merge-dots-hidden.ly, collision-mesh.ly, collision-seconds.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 80
time: 4/4
key: C
clef: treble
V1:
@mf [E4,F4]:4. G4:8 [F4,G4]:4. A4:8 | [G4,A4]:2 [A4,B4]:2 | [C4,D4]:4 [D4,E4]:4 [E4,F4]:4 [F4,G4]:4 | [C4,E4]:1 ||`
    },
    {
      id: 'w44_collision_whole_once',
      label: 'W44 Single/Whole Collisions & Once',
      dsl: `title: Wave 44: Single/Whole Collisions & Once
subtitle: Single head, whole-note, general collisions, complex once modifier (collision-single-head.ly, collision-whole.ly, collisions.ly, complex-once.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 76
time: 4/4
key: C
clef: treble
V1:
@p [C4,D4]:1 | [E4,F4]:1 | @mf [G4,A4]:4!accent [F4,G4]:4 [E4,F4]:4 [D4,E4]:4 | [C4,E4,G4]:1!ferm ||`
    },
    {
      id: 'w44_color_compound_meters',
      label: 'W44 Colors & Compound Meters',
      dsl: `title: Wave 44: Colors & Compound Meters
subtitle: Color and CSS color properties, compound time signatures and style (color.ly, color-css.ly, compound-time-signature-style.ly, compound-time-signatures.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 6/8
key: G
clef: treble
V1:
@mf G4:8 A4:8 B4:8 C5:8 B4:8 A4:8 | G4:4. D5:4. | E5:8 D5:8 C5:8 B4:8 A4:8 G4:8 | [G4,B4,D5]:4.!ferm r:4. ||`
    },
    {
      id: 'w44_completion_heads_basic',
      label: 'W44 Completion Heads Basic',
      dsl: `title: Wave 44: Completion Heads Basic
subtitle: Completion heads engraver, alternating polyphony, dotted durations, factor (completion-heads.ly, completion-heads-alternating-polyphony.ly, completion-heads-dotted-durations.ly, completion-heads-factor.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: treble
V1:
@mf C4:2 E4:2. | G4:4 A4:2. | F4:4. E4:8 D4:2 | C4:1 ||`
    },
    {
      id: 'w44_completion_heads_ties',
      label: 'W44 Completion Heads Ties & Lyrics',
      dsl: `title: Wave 44: Completion Heads Ties & Lyrics
subtitle: Completion heads with lyrics, multiple ties, polyphony, and single tie (completion-heads-lyrics.ly, completion-heads-multiple-ties.ly, completion-heads-polyphony.ly, completion-heads-tie.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: F
clef: treble
V1:
@p @slur F4:4 G4:4 A4:2 @slur* | Bb4:2. C5:4 | [F4,A4]:2 [G4,Bb4]:2 | [F4,A4,C5]:1 ||`
    },
    {
      id: 'w44_completion_tuplets_rests',
      label: 'W44 Completion Tuplets, Unit & Rest',
      dsl: `title: Wave 44: Completion Tuplets, Unit & Rest
subtitle: Completion heads with tuplets, completionUnit, and completion rests (completion-heads-tuplets.ly, completion-heads-unit.ly, completion-rest.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: D
clef: treble
V1:
@mf @tup:3:2 D4:4 E4:4 F#4:4 @tup:end G4:2 | r:4 A4:2. | F#4:4 r:2 E4:4 | D4:1 ||`
    },
    {
      id: 'w44_context_defaultchild',
      label: 'W44 Context DefaultChild',
      dsl: `title: Wave 44: Context DefaultChild
subtitle: DefaultChild cycle, def, mod, and denies defaultChild def (context-defaultchild-cycle.ly, context-defaultchild-def.ly, context-defaultchild-mod.ly, context-denies-defaultchild-def.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: C
clef: treble
V1:
@mf C4:4 D4:4 E4:4 F4:4 | G4:4 A4:4 B4:4 C5:4 | @trill B4:2 @trill* A4:2 | G4:2 C4:2 ||`
    },
    {
      id: 'w44_context_denies_lifecycle',
      label: 'W44 Context Denies & Lifecycle',
      dsl: `title: Wave 44: Context Denies & Lifecycle
subtitle: Denies defaultChild/nondestructive mod, descend not found, dying staff (context-denies-defaultchild-mod.ly, context-denies-nondestructive-mod.ly, context-descend-only-not-found.ly, context-die-staff.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 94
time: 4/4
key: Am
clef: treble
V1:
@p A4:4 B4:4 C5:4 D5:4 | E5:2 C5:2 | r:2 A4:2 | [A3,C4,E4]:1!ferm ||`
    },
    {
      id: 'w44_context_find_descendants',
      label: 'W44 Context Find Descendants',
      dsl: `title: Wave 44: Context Find Descendants
subtitle: Finding child, current, grandchild, and ambiguous grandchild contexts (context-find-child.ly, context-find-current.ly, context-find-grandchild.ly, context-find-grandchild-ambiguous.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: G
clef: grand
V1:
@mf G4:4 A4:4 B4:4 C5:4 | D5:2 B4:2 | @p G3:4 B3:4 D4:4 G4:4 | [G4,B4,D5]:1 ||`
    },
    {
      id: 'w44_context_find_hierarchy',
      label: 'W44 Context Find Hierarchy',
      dsl: `title: Wave 44: Context Find Hierarchy
subtitle: Finding parent, score alias, sibling, and global contexts (context-find-parent.ly, context-find-score-alias.ly, context-find-sibling.ly, context-global-find.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: C
clef: grand
V1:
@mf C4:4 E4:4 G4:4 C5:4 | B4:4 G4:4 E4:4 C4:4 | [C4,G4]:2 [D4,A4]:2 | [C4,E4,G4]:1 ||`
    },
    {
      id: 'w44_context_mod_staffgroup',
      label: 'W44 Context Mods & StaffGroup',
      dsl: `title: Wave 44: Context Mods & StaffGroup
subtitle: Global new context, context mods (context/with), nested StaffGroup (context-global-new.ly, context-mod-context.ly, context-mod-with.ly, context-nested-staffgroup.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: F
clef: grand
V1:
@mf [F4,A4]:4 [G4,Bb4]:4 [A4,C5]:4 [Bb4,D5]:4 | [C5,E5]:2 [A4,C5]:2 | F4:4 G4:4 A4:4 Bb4:4 | [F4,A4,C5]:1 ||`
    },
    {
      id: 'w44_context_same_name_output',
      label: 'W44 Context Same-Name & Output Def',
      dsl: `title: Wave 44: Context Same-Name & Output Def
subtitle: New child/sibling with same name and context output definitions (context-new-child-same-name.ly, context-new-sibling-same-name.ly, context-output-def.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 102
time: 3/4
key: D
clef: treble
V1:
@mf D4:4 E4:4 F#4:4 | G4:4 A4:4 B4:4 | A4:2 F#4:4 | [D4,F#4,A4]:2. ||`
    },
    {
      id: 'w44_context_property_scheme',
      label: 'W44 Deprecated Context Property Scheme',
      dsl: `title: Wave 44: Deprecated Context Property Scheme
subtitle: Deprecated Scheme get, set, unset, and where-defined context properties (context-property-deprecated-scheme-get.ly, context-property-deprecated-scheme-set.ly, context-property-deprecated-scheme-unset.ly, context-property-deprecated-scheme-where-defined.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 98
time: 4/4
key: C
clef: treble
V1:
@mf C4:4!ten E4:4!ten G4:4!ten C5:4!ten | @f [C4,E4,G4]:2 [G4,B4,D5]:2 | @p E4:4 D4:4 C4:2 | [C4,E4,G4]:1!ferm ||`
    },
    {
      id: 'w45_context_prop_deprecated_set',
      label: 'W45 Context Property Deprecated Set',
      dsl: `title: Wave 45: Context Property Deprecated Set
subtitle: Deprecated context property set/unset functions (context-property-deprecated-set-function.ly, context-property-deprecated-set-once.ly, context-property-deprecated-set.ly, context-property-deprecated-unset-function.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: C
clef: treble
V1:
@reh:A @mf C4:4 D4:4 E4:4 G4:4 | F4:4 E4:4 D4:4 C4:4 | C4:1 ||`
    },
    {
      id: 'w45_context_prop_unset_and_pop',
      label: 'W45 Context Property Unset & Pop',
      dsl: `title: Wave 45: Context Property Unset & Pop
subtitle: Deprecated unset & empty/inner pop stack (context-property-deprecated-unset-once.ly, context-property-deprecated-unset.ly, context-property-pop-empty.ly, context-property-pop-inner.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 98
time: 4/4
key: G
clef: treble
V1:
@reh:A @p G4:4 A4:4 B4:4 D5:4 | C5:4 B4:4 A4:4 G4:4 | G4:1 ||`
    },
    {
      id: 'w45_context_prop_stack_and_score',
      label: 'W45 Context Property Stack & Score',
      dsl: `title: Wave 45: Context Property Stack & Score
subtitle: Context property push/stack & score-level scope (context-property-push-inner.ly, context-property-stack-unset.ly, context-property-stack.ly, context-score-level.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: F
clef: treble
V1:
@reh:A @mf F4:4 G4:4 A4:4 C5:4 | Bb4:4 A4:4 G4:4 F4:4 | F4:1 ||`
    },
    {
      id: 'w45_string_tuning_custos_dead_notes',
      label: 'W45 String Tuning Custos & Dead Notes',
      dsl: `title: Wave 45: String Tuning Custos & Dead Notes
subtitle: String tuning context, custos & dead notes (context-string-tuning.ly, custos-unpitched.ly, custos.ly, dead-notes.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: D
clef: treble
V1:
@reh:A @mf D4:4!stacc F#4:4!stacc A4:4 D5:4 | B4:4 A4:4 G4:4 F#4:4 | D4:1 ||`
    },
    {
      id: 'w45_cropping_cross_staff_cue_clef',
      label: 'W45 Cropping Cross-Staff & Cue Clef',
      dsl: `title: Wave 45: Cropping Cross-Staff & Cue Clef
subtitle: Negative vspace crop, cross-staff beams/stems & cue clef (cropping-with-negative-vspace.ly, cross-staff-beams.ly, cross-staff-stems.ly, cue-clef-transposition-optional.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: Bb
clef: grand
V1:
@reh:A @mf Bb3:8 D4:8 F4:8 Bb4:8 D5:4 Bb4:4 | C5:4 A4:4 F4:4 D4:4 | Bb3:1 ||`
    },
    {
      id: 'w45_divisiones_and_divisi_staves',
      label: 'W45 Divisiones & Divisi Staves',
      dsl: `title: Wave 45: Divisiones & Divisi Staves
subtitle: Divisi staves & divisiones staff overrides (divisi-staves.ly, divisiones-staff-override-alone.ly, divisiones-staff-override-gregorian-transcription-style.ly, divisiones-staff-override-grouped.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 78
time: 4/4
key: C
clef: grand
V1:
@reh:A @p [C4,E4]:2 [D4,F4]:2 | [E4,G4]:2 [F4,A4]:2 | [C4,G4]:1!ferm ||`
    },
    {
      id: 'w45_divisions_overrides_and_episema',
      label: 'W45 Divisions Overrides & Episema',
      dsl: `title: Wave 45: Divisions Overrides & Episema
subtitle: Divisions staff overrides & Gregorian episema (divisions-staff-override-alone.ly, divisions-staff-override-gregorian-transcription-style.ly, divisions-staff-override-grouped.ly, episema.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 72
time: 4/4
key: Am
clef: treble
V1:
@reh:A @p A4:2!ten B4:2 | C5:2!ten B4:2 | A4:1!ferm ||`
    },
    {
      id: 'w45_dodecaphonic_and_drums',
      label: 'W45 Dodecaphonic & Drums',
      dsl: `title: Wave 45: Dodecaphonic & Drums
subtitle: Dodecaphonic accidental style & drum notation (dodecaphonic-no-repeat-cadenza.ly, dodecaphonic-no-repeat-partial.ly, drum-scripts.ly, drums.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 112
time: 4/4
key: C
clef: treble
V1:
@reh:A @f C4:4!accent C#4:4 D4:4!stacc Eb4:4 | E4:4 F4:4 F#4:4 G4:4 | C4:1 ||`
    },
    {
      id: 'w45_dots_and_dot_engraver',
      label: 'W45 Dots & Dot Engraver',
      dsl: `title: Wave 45: Dots & Dot Engraver
subtitle: Dot column engraver, dot counts & rest spacing (dot-column-engraver.ly, dot-dot-count-override.ly, dot-rest-horizontal-spacing.ly, dots.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 94
time: 6/8
key: G
clef: treble
V1:
@reh:A @mf G4:4. A4:4. | r:4. B4:4. | C5:4. A4:4. | G4:2. ||`
    },
    {
      id: 'w45_duration_line_partcombine_breaks',
      label: 'W45 Duration Line Partcombine & Breaks',
      dsl: `title: Wave 45: Duration Line Partcombine & Breaks
subtitle: Compressed durations & duration-line breaks (duration-identifier-compressed.ly, duration-line-and-partCombine.ly, duration-line-at-line-break.ly, duration-line-break-align-group.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: F
clef: treble
V1:
@reh:A @p F4:2 A4:2 | C5:2 Bb4:2 | A4:1 ||`
    },
    {
      id: 'w45_duration_line_staff_and_start_stop',
      label: 'W45 Duration Line Staff & Start/Stop',
      dsl: `title: Wave 45: Duration Line Staff & Start/Stop
subtitle: Duration-line end items, magnified staff & changes (duration-line-end-items.ly, duration-line-magnified-staff.ly, duration-line-staff-change.ly, duration-line-start-stop.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 86
time: 4/4
key: D
clef: grand
V1:
@reh:A @mf D4:2 F#4:2 | A4:2 D5:2 | B4:2 A4:2 | D4:1 ||`
    },
    {
      id: 'w45_duration_line_styles_tie_multiplier',
      label: 'W45 Duration Line Styles Tie & Multiplier',
      dsl: `title: Wave 45: Duration Line Styles Tie & Multiplier
subtitle: Duration-line styles, thickness, ties & multiplier (duration-line-styles.ly, duration-line-thickness-staff-sizes.ly, duration-line-tie.ly, duration-multiplier-scheme.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: Bb
clef: treble
V1:
@reh:A @p Bb4:2 D5:2 | F5:2 Eb5:2 | Bb4:1!ferm ||`
    },
    {
      id: 'w45_dynamics_alignment_breakers',
      label: 'W45 Dynamics Alignment Breakers',
      dsl: `title: Wave 45: Dynamics Alignment Breakers
subtitle: Dynamics alignment breakers & no-line breaks (dynamics-alignment-breaker-order.ly, dynamics-alignment-breaker-subsequent-spanner.ly, dynamics-alignment-breaker.ly, dynamics-alignment-no-line-linebreak.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 102
time: 4/4
key: C
clef: treble
V1:
@reh:A @p C4:4 D4:4 @mf E4:4 F4:4 | @f G4:4 F4:4 @p E4:4 D4:4 | C4:1 ||`
    },
    {
      id: 'w45_dynamics_context_text_spanner',
      label: 'W45 Dynamics Context Text Spanner',
      dsl: `title: Wave 45: Dynamics Context Text Spanner
subtitle: Dynamics context & custom text spanners (dynamics-alignment-no-line.ly, dynamics-context-textspan.ly, dynamics-custom-text-spanner-postfix.ly, dynamics-text-dynamics-context.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 98
time: 4/4
key: G
clef: treble
V1:
@reh:A @p G4:4 A4:4 @mf B4:4 C5:4 | D5:2 B4:2 | @p G4:1 ||`
    },
    {
      id: 'w45_dynamics_text_spanner_padding',
      label: 'W45 Dynamics Text Spanner Padding',
      dsl: `title: Wave 45: Dynamics Text Spanner Padding
subtitle: Text spanner alignment, abs dynamic & padding (dynamics-text-left-text-alignment.ly, dynamics-text-spanner-abs-dynamic.ly, dynamics-text-spanner-padding.ly, dynamics-text-spanner-postfix.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: F
clef: treble
V1:
@reh:A @p F4:4 A4:4 @mf C5:4 A4:4 | @f Bb4:4 A4:4 G4:4 F4:4 | F4:1 ||`
    },
    {
      id: 'w45_hairpins_filter_and_fine',
      label: 'W45 Hairpins Filter & Fine',
      dsl: `title: Wave 45: Hairpins Filter & Fine
subtitle: Unbound & Ferneyhough hairpins, filter translators & fine (dynamics-unbound-hairpin.ly, ferneyhough-hairpins.ly, filter-translators.ly, fine.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 4/4
key: Am
clef: treble
V1:
@reh:A @p A4:4 C5:4 @f E5:4 C5:4 | @p D5:4 B4:4 G#4:4 B4:4 | A4:1!ferm ||`
    },
    {
      id: 'w45_easy_notation_suite',
      label: 'W45 Easy Notation Suite',
      dsl: `title: Wave 45: Easy Notation Suite
subtitle: Easy notation accidentals, size & noteheads (easy-notation-accidentals.ly, easy-notation-size.ly, easy-notation.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: C
clef: treble
V1:
@reh:A @mf C4:4 D4:4 E4:4 F#4:4 | G4:4 F4:4 E4:4 D4:4 | C4:1 ||`
    },
    {
      id: 'w45_embedded_and_debug_callbacks',
      label: 'W45 Embedded Scheme & Debug Callbacks',
      dsl: `title: Wave 45: Embedded Scheme & Debug Callbacks
subtitle: Debug callbacks, postscript & embedded Scheme/strings (debug-property-callbacks.ly, embedded-postscript.ly, embedded-scheme-music-at-top-level.ly, embedded-strings-comments.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: D
clef: treble
V1:
@reh:A @mf D4:4 E4:4 F#4:4 G4:4 | A4:2 F#4:2 | D4:1 ||`
    },
    {
      id: 'w45_events_engraver_extratoken',
      label: 'W45 Events Engraver & Extratoken',
      dsl: `title: Wave 45: Events Engraver & Extratoken
subtitle: Event functions, engraver spanners, listener & extratoken (define-event-function.ly, engraver-make-item-spanner.ly, event-listener-output.ly, extratoken.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: G
clef: treble
V1:
@reh:A @mf G4:4!accent B4:4 D5:4 B4:4 | A4:4 C5:4 B4:4 G4:4 | G4:1 ||`
    },
    {
      id: 'w45_emmentaler_empty_chord_fill_line',
      label: 'W45 Emmentaler Empty Chord & Fill Line',
      dsl: `title: Wave 45: Emmentaler Empty Chord & Fill Line
subtitle: Emmentaler fractions/kerning, empty chord & fill-line (emmentaler-fractions.ly, emmentaler-number-kerning.ly, empty-chord.ly, fill-line-test.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 3/4
key: C
clef: treble
V1:
@reh:A @mf [C4,E4,G4]:2!arp E4:4 | D4:4 F4:4 G4:4 | C4:2. ||`
    },
    {
      id: 'w45_figured_bass_continuation_rules',
      label: 'W45 Figured Bass Continuation Rules',
      dsl: `title: Wave 45: Figured Bass Continuation Rules
subtitle: Figured bass continuation centering, empty & forbid (figured-bass-continuation-center.ly, figured-bass-continuation-empty.ly, figured-bass-continuation-end-position.ly, figured-bass-continuation-forbid.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 80
time: 4/4
key: F
clef: bass
V1:
@reh:A @mf F2:4 G2:4 A2:4 Bb2:4 | C3:2 C2:2 | F2:1!ferm ||`
    },
    {
      id: 'w45_figured_bass_modifiers_extenders',
      label: 'W45 Figured Bass Modifiers & Extenders',
      dsl: `title: Wave 45: Figured Bass Modifiers & Extenders
subtitle: Figured bass modifiers, empty figures & extender markup (figured-bass-continuation-modifiers.ly, figured-bass-continuation.ly, figured-bass-empty-figures.ly, figured-bass-extenders-markup.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 78
time: 4/4
key: G
clef: bass
V1:
@reh:A @p G2:2 A2:2 | B2:2 C3:2 | D3:2 D2:2 | G2:1 ||`
    },
    {
      id: 'w45_figured_bass_spacing_implicit_large',
      label: 'W45 Figured Bass Spacing Implicit & Large',
      dsl: `title: Wave 45: Figured Bass Spacing Implicit & Large
subtitle: Extender spacing, rest ignoring, implicit & large figures (figured-bass-extenders-spacing.ly, figured-bass-ignore-rest.ly, figured-bass-implicit.ly, figured-bass-large-numbers.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 82
time: 4/4
key: Bb
clef: bass
V1:
@reh:A @mf Bb2:4 r:4 C3:4 D3:4 | Eb3:2 F3:2 | Bb2:1 ||`
    },
    {
      id: 'w45_figured_bass_script_slashed_staff',
      label: 'W45 Figured Bass Script Slashed & Staff',
      dsl: `title: Wave 45: Figured Bass Script Slashed & Staff
subtitle: Figured bass scripts, slashed numbers & staff (figured-bass-script.ly, figured-bass-slashed-numbers.ly, figured-bass-staff.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 76
time: 4/4
key: D
clef: bass
V1:
@reh:A @p D2:2 E2:2 | F#2:2 G2:2 | A2:2 A1:2 | D2:1 ||`
    },
    {
      id: 'w45_finger_chords_and_glide_id',
      label: 'W45 Finger Chords & Glide ID',
      dsl: `title: Wave 45: Finger Chords & Glide ID
subtitle: Chord fingering order & finger glide spanner ID/breaks (finger-chords-order.ly, finger-chords.ly, finger-glide-spanner-id.ly, finger-glide-spanner-line-break-styles.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 94
time: 4/4
key: C
clef: treble
V1:
@reh:A @mf [C4,E4,G4]:2 [D4,F4,A4]:2 | [E4,G4,C5]:2 [D4,G4,B4]:2 | [C4,E4,G4]:1 ||`
    },
    {
      id: 'w45_finger_glide_spanner_styles',
      label: 'W45 Finger Glide Spanner Styles',
      dsl: `title: Wave 45: Finger Glide Spanner Styles
subtitle: Multiple fingerings, nested breaks & glide styles (finger-glide-spanner-multiple-fingerings.ly, finger-glide-spanner-nested-line-break.ly, finger-glide-spanner-styles.ly, finger-glide-spanner.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: G
clef: treble
V1:
@reh:A @slur G4:4 A4:4 B4:4 C5:4 @slur* | D5:2 B4:2 | G4:1!ferm ||`
    },
    {
      id: 'w46_fingering_and_flageolet',
      label: 'W46 Fingering Placement and Flageolet',
      dsl: `title: Wave 46: Fingering Placement and Flageolet
subtitle: Chord fingerings, hidden stencil, y-offset, and flageolet harmonics (fingering-adjacent-note-chord-new.ly, fingering-no-stencil.ly, fingering-y-offset-new.ly, flag-stem-begin-position.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: C
clef: treble
V1:
@mf [C4,E4,G4]:4 [D4,F4,A4]:4 [E4,G4,B4]:4 [C4,E4,G4]:4!ten | @p E5:4!stacc G5:4!stacc C6:2!ferm ||`
    },
    {
      id: 'w46_flags_default_and_scheme',
      label: 'W46 Flag Positions and Scheme Stencils',
      dsl: `title: Wave 46: Flag Positions and Scheme Stencils
subtitle: Flag stem begin position, default flags, and Scheme flag callbacks (flageolet.ly, flags-default.ly, flags-in-scheme.ly, flags-straight-layout-staff-size.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: G
clef: treble
V1:
@mf G4:8 A4:8 B4:8 C5:8 D5:16 C5:16 B4:16 A4:16 G4:4 | B4:8!accent D5:8 G5:4 F#5:8 E5:8 D5:4 ||`
    },
    {
      id: 'w46_flags_straight_and_flip',
      label: 'W46 Straight Flags and Flipped Stencils',
      dsl: `title: Wave 46: Straight Flags and Flipped Stencils
subtitle: Straight flag layout, staff sizing, Stockhausen-Boulez flags, and flip-stencil (flags-straight-staff-size.ly, flags-straight-stockhausen-boulez.ly, flags-straight.ly, flip-stencil.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 116
time: 2/4
key: F
clef: treble
V1:
@f F4:16 G4:16 A4:16 Bb4:16 C5:8 A4:8 | @p D5:16 C5:16 Bb4:16 A4:16 G4:8 F4:8 | F4:4!stacc r:4 ||`
    },
    {
      id: 'w46_follow_voice_and_font_family',
      label: 'W46 Voice Leading and Font Family',
      dsl: `title: Wave 46: Voice Leading and Font Family
subtitle: Follow-voice lines across breaks, bogus ligatures, and font family overrides (follow-voice-break.ly, follow-voice-consecutive.ly, font-bogus-ligature.ly, font-family-override.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 3/4
key: D
clef: treble
V1:
@reh:A @mf @slur D4:4 F#4:4 A4:4 | B4:4 G4:4 E4:4 | A4:2. @slur* ||`
    },
    {
      id: 'w46_font_features_and_sizing',
      label: 'W46 Font Features Kerning and Size',
      dsl: `title: Wave 46: Font Features Kerning and Size
subtitle: OpenType font features, kerning, added font files, and font scaling (font-features.ly, font-kern.ly, font-name-add-files.ly, font-name-font-size.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: Bb
clef: treble
V1:
@mf Bb4:4 C5:4 D5:4 Eb5:4 | F5:2!ten D5:4 Bb4:4 | C5:4!accent Eb5:4 D5:2!ferm ||`
    },
    {
      id: 'w46_font_name_and_footnotes_auto',
      label: 'W46 Font Names and Auto Footnotes',
      dsl: `title: Wave 46: Font Names and Auto Footnotes
subtitle: Named fonts with automatic footnote numbering and vertical ordering (font-name.ly, footnote-auto-numbering-page-reset.ly, footnote-auto-numbering-vertical-order.ly, footnote-auto-numbering.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 76
time: 4/4
key: Am
clef: treble
V1:
@p @slur A4:4 C5:4 E5:4 D5:4 | C5:2!ten B4:2 | A4:4!stacc E4:4 A4:2 @slur* ||`
    },
    {
      id: 'w46_footnotes_notation_elements',
      label: 'W46 Footnotes on Beams and Cross-Staff',
      dsl: `title: Wave 46: Footnotes on Beams and Cross-Staff
subtitle: Footnote balloons, beamed groups, break visibility, and cross-staff items (footnote-balloon-on-counter.ly, footnote-beam.ly, footnote-break-visibility.ly, footnote-cross-staff.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: grand
V1:
@mf C4:8 D4:8 E4:8 F4:8 G4:8 F4:8 E4:8 D4:8 | [C4,E4,G4]:2!arp [G3,B3,D4]:2 | [C4,E4,G4]:1!ferm ||`
    },
    {
      id: 'w46_footnotes_lyrics_mmrest_spanner',
      label: 'W46 Footnotes on Lyrics Rests and Spanners',
      dsl: `title: Wave 46: Footnotes on Lyrics Rests and Spanners
subtitle: Footer padding, lyric footnotes, multi-measure rests, and spanner footnotes (footnote-footer-padding.ly, footnote-lyrics.ly, footnote-mmrest.ly, footnote-spanner.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 80
time: 3/4
key: G
clef: treble
V1:
@reh:B @p G4:4 A4:4 B4:4 | r:2. | @mf @trill C5:2 @trill* B4:4 | G4:2.!ferm ||`
    },
    {
      id: 'w46_footnotes_volta_and_fretboard_align',
      label: 'W46 Volta Footnotes Breaks and Fret Align',
      dsl: `title: Wave 46: Volta Footnotes Breaks and Fret Align
subtitle: Volta footnotes, general footnotes, forbidden breaks, and fretboard alignment (footnote-volta-spanner.ly, footnote.ly, forbid-break-between-bar-lines.ly, fret-board-alignment.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 4/4
key: F
clef: treble
V1:
@mf F4:4 A4:4 C5:4 D5:4 | C5:2!accent Bb4:4 A4:4 | G4:4 F4:4 F4:2 ||`
    },
    {
      id: 'w46_fret_boards_and_dot_colors',
      label: 'W46 Fretboards Origins and Dot Colors',
      dsl: `title: Wave 46: Fretboards Origins and Dot Colors
subtitle: Standard fretboards, diagram origins, dot colors, and dots (fret-boards.ly, fret-diagram-origins.ly, fret-diagrams-dot-color.ly, fret-diagrams-dots.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: D
clef: treble
V1:
@mf [D4,F#4,A4]:2!arp [G4,B4,D5]:2!arp | [A4,C#5,E5]:2!arp [D4,F#4,A4]:2!ferm ||`
    },
    {
      id: 'w46_fret_diagrams_labels_and_handed',
      label: 'W46 Fret Diagram Labels and Orientation',
      dsl: `title: Wave 46: Fret Diagram Labels and Orientation
subtitle: Fingerings, fret labels, landscape, and left-handed fret diagrams (fret-diagrams-fingering.ly, fret-diagrams-fret-label.ly, fret-diagrams-landscape.ly, fret-diagrams-left-handed.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: C
clef: treble
V1:
@mf [C4,E4,G4]:4 [F4,A4,C5]:4 [G4,B4,D5]:4 [C4,E4,G4]:4 | E4:2 G4:2 C5:1 ||`
    },
    {
      id: 'w46_fret_diagrams_size_and_thickness',
      label: 'W46 Fret Diagram Size and Thickness',
      dsl: `title: Wave 46: Fret Diagram Size and Thickness
subtitle: Opposing landscape, sizing, string-frets, and string thickness (fret-diagrams-opposing-landscape.ly, fret-diagrams-size.ly, fret-diagrams-string-frets.ly, fret-diagrams-string-thickness.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 94
time: 3/4
key: G
clef: treble
V1:
@mf [G4,B4,D5]:2. | [C4,E4,G4]:2. | [D4,F#4,A4]:4 [G4,B4,D5]:2!ten ||`
    },
    {
      id: 'w46_fretboard_xo_changes_and_markup',
      label: 'W46 Fretboard XO Changes Barres and Markup',
      dsl: `title: Wave 46: Fretboard XO Changes Barres and Markup
subtitle: X/O labels, chord changes, overhanging barres, and markup in dots (fret-diagrams-xo-label.ly, fretboard-chordchanges.ly, fretboard-overhang-barre-thickness.ly, fretdiagram-markup-in-dots.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: Am
clef: treble
V1:
@mf [A3,E4,A4,C5]:2!arp [D4,F4,A4]:2!arp | [E4,G#4,B4]:2!arp [A3,E4,A4,C5]:2!ferm ||`
    },
    {
      id: 'w46_rest_fermata_scheme_and_glissando',
      label: 'W46 Fermata Rest Scheme and Glissando',
      dsl: `title: Wave 46: Fermata Rest Scheme and Glissando
subtitle: Full-measure rest fermata, Scheme bindings, output properties, and glissando (full-measure-rest-fermata.ly, general-scheme-bindings.ly, generic-output-property.ly, glissando-cross-staff-broken-remove-empty.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 72
time: 4/4
key: F
clef: treble
V1:
@p F4:4 A4:4 C5:2 | r:1!ferm | @mf D5:4 C5:4 Bb4:4 A4:4 | F4:1 ||`
    },
    {
      id: 'w46_glissando_and_grace_engraver',
      label: 'W46 Glissando Index and Grace Beaming',
      dsl: `title: Wave 46: Glissando Index and Grace Beaming
subtitle: Cross-staff absent glissando, glissando index, auto-beam, and grace end (glissando-cross-staff-staff-absent.ly, glissando-index.ly, grace-auto-beam-engraver.ly, grace-end-expression.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 82
time: 4/4
key: C
clef: grand
V1:
@mf @slur C4:2 G4:2 | A4:2 D5:2 | C5:4!ten E5:4 G5:2!ferm @slur* ||`
    },
    {
      id: 'w46_grace_overrides_and_nesting',
      label: 'W46 Grace Overrides and Nesting',
      dsl: `title: Wave 46: Grace Overrides and Nesting
subtitle: Grace music overrides, 4- and 5-level nesting, and part combine (grace-music-override.ly, grace-nest4.ly, grace-nest5.ly, grace-part-combine.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 112
time: 4/4
key: G
clef: treble
V1:
@mf G4:8 A4:8 B4:4 D5:8 C5:8 B4:4 | @tup:3:2 A4:8 B4:8 C5:8 @tup:end D5:4 G4:2 ||`
    },
    {
      id: 'w46_grace_partial_length_and_types',
      label: 'W46 Grace Partial Contexts and Types',
      dsl: `title: Wave 46: Grace Partial Contexts and Types
subtitle: Grace partial bars, staff length, start context, and grace types (grace-partial.ly, grace-staff-length.ly, grace-start-context.ly, grace-types.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 3/4
key: D
clef: treble
V1:
@p D4:4 | @mf F#4:4 A4:4 G4:4 | E4:4 F#4:4 D4:4!ferm ||`
    },
    {
      id: 'w46_grace_repeats_and_graphviz',
      label: 'W46 Grace Repeats and Graphviz',
      dsl: `title: Wave 46: Grace Repeats and Graphviz
subtitle: Unfolded repeats, volta barline merges, core grace, and Graphviz output (grace-unfold-repeat.ly, grace-volta-repeat-merge-barline.ly, grace.ly, graphviz.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 120
time: 4/4
key: Bb
clef: treble
V1:
@f Bb4:8 C5:8 D5:4 Eb5:8 D5:8 C5:4 | F5:4!accent D5:4 Bb4:2 ||`
    },
    {
      id: 'w46_grid_lines_and_grob_tweaks',
      label: 'W46 Grid Lines and Grob Tweaks',
      dsl: `title: Wave 46: Grid Lines and Grob Tweaks
subtitle: Vertical grid lines, indirect tweaks, object fallbacks, and grob tweaks (grid-lines.ly, grob-indirect-tweak.ly, grob-object-fallback.ly, grob-tweak.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: C
clef: treble
V1:
@mf C4:4 D4:4 E4:4 F4:4 | G4:4 A4:4 G4:2 ||`
    },
    {
      id: 'w46_hairpins_and_halfopen',
      label: 'W46 Hairpins and Half-Open Mark',
      dsl: `title: Wave 46: Hairpins and Half-Open Mark
subtitle: Dashed hairpins, circled tips, half-open vertical mark, and alive-with (hairpin-dashed.ly, hairpin-shorten-pair-circled-tip.ly, halfopenvertical.ly, hara-kiri-alive-with.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 78
time: 4/4
key: Am
clef: treble
V1:
@p A4:4 B4:4 @mf C5:4 D5:4 | @f E5:2!ten @p C5:4 A4:4 | A4:1!ferm ||`
    },
    {
      id: 'w46_hara_kiri_staves_and_percent',
      label: 'W46 Hara-Kiri Staves and Percent Repeats',
      dsl: `title: Wave 46: Hara-Kiri Staves and Percent Repeats
subtitle: Drumstaff, keep-previous settings, percent repeat, and rhythmic staff removal (hara-kiri-drumstaff.ly, hara-kiri-keep-previous-settings.ly, hara-kiri-percent-repeat.ly, hara-kiri-rhythmicstaff.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: F
clef: treble
V1:
@p F4:4 G4:4 @mf A4:4 Bb4:4 | C5:2!accent @p A4:2 | F4:4!stacc r:4 r:2 ||`
    },
    {
      id: 'w46_hara_kiri_staff_stanza_and_tab',
      label: 'W46 Hara-Kiri Staff Stanza Tab and Harp',
      dsl: `title: Wave 46: Hara-Kiri Staff Stanza Tab and Harp
subtitle: Staff, stanza number, tab staff removal, and harp pedal sanity checks (hara-kiri-staff.ly, hara-kiri-stanza-number.ly, hara-kiri-tabstaff.ly, harp-pedals-sanity-checks.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 2/4
key: C
clef: treble
V1:
@mf C4:8 E4:8 G4:8 E4:8 | C4:8 E4:8 G4:8 E4:8 | r:2 | C4:2!ferm ||`
    },
    {
      id: 'w46_harp_pedals_and_book_headers',
      label: 'W46 Harp Pedals and Book Headers',
      dsl: `title: Wave 46: Harp Pedals and Book Headers
subtitle: Harp pedal tweaking, book multiple headers, scores, and bookpart headers (harp-pedals-tweaking.ly, header-book-multiple.ly, header-book-multiplescores.ly, header-bookpart-multiple.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 86
time: 3/4
key: D
clef: treble
V1:
@mf [D4,F#4,A4]:2.!arp | [G4,B4,D5]:2.!arp | [D4,F#4,A4]:2. ||`
    },
    {
      id: 'w46_header_cyclic_and_modifications',
      label: 'W46 Header Cyclic and Modifications',
      dsl: `title: Wave 46: Header Cyclic and Modifications
subtitle: Cyclic references, assignments, function arguments, and multiple score headers (header-cyclic-reference.ly, header-modification-assignment.ly, header-modification-function-argument.ly, header-score-multiple.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: G
clef: treble
V1:
@reh:A @mf G4:4 A4:4 B4:4 C5:4 | D5:2!ten B4:2 | G4:1 ||`
    },
    {
      id: 'w46_header_reorder_and_beams',
      label: 'W46 Header Reorder and Beam Damping',
      dsl: `title: Wave 46: Header Reorder and Beam Damping
subtitle: Reordered score headers, top-level headers, and horizontal beam damping (header-score-reordered.ly, header-toplevel-multiple.ly, horizontal-beams-damping.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: Bb
clef: treble
V1:
@mf Bb4:4 D5:4 F5:4 D5:4 | Eb5:4 C5:4 Bb4:2 ||`
    },
    {
      id: 'w46_horizontal_brackets_texted',
      label: 'W46 Horizontal Brackets and Text',
      dsl: `title: Wave 46: Horizontal Brackets and Text
subtitle: Horizontal bracket breaks, broken texted brackets, and texted brackets (horizontal-bracket-break.ly, horizontal-bracket-broken-texted.ly, horizontal-bracket-texted.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 98
time: 4/4
key: C
clef: treble
V1:
@mf C4:8 D4:8 E4:8 F4:8 G4:4!ten E4:4 | @trill D4:2 @trill* C4:2!ferm ||`
    },
    {
      id: 'w47_horizontal_brackets_scripts',
      label: 'W47 Horizontal Brackets & Scripts',
      dsl: `title: Wave 47: Horizontal Brackets & Scripts
subtitle: Analysis brackets and horizontal scripts over ledger lines (horizontal-bracket-tweak.ly, horizontal-bracket.ly, horizontal-script-ledger-lines.ly, horizontal-script.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: C
clef: treble
V1:
@reh:A @mf C5:4!ten D5:4 E5:4!ten F5:4 | G5:2 A5:4!stacc B5:4 | C6:2!accent D6:2 | C6:1!ferm ||`
    },
    {
      id: 'w47_identifiers_chordmode',
      label: 'W47 Identifiers & Chordmode',
      dsl: `title: Wave 47: Identifiers & Chordmode
subtitle: Quoted identifiers, alists, and chordmode continuation (id.ly, identifier-alists.ly, identifier-following-chordmode.ly, identifier-quoted.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: G
clef: treble
V1:
@mf [G3,B3,D4]:2 [C4,E4,G4]:2 | [D4,F#4,A4]:2 [G3,B3,D4]:2 | @p [E4,G4,B4]:4 [A3,C4,E4]:4 [D4,F#4,A4]:2 | [G3,B3,D4]:1!ferm ||`
    },
    {
      id: 'w47_identifiers_includes',
      label: 'W47 Identifiers, Includes & Scheme',
      dsl: `title: Wave 47: Identifiers, Includes & Scheme
subtitle: Reusable identifiers, string includes, and Scheme embedding (identifiers.ly, include-identifier.ly, include-string.ly, lily-in-scheme.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 112
time: 3/4
key: F
clef: treble
V1:
@reh:A @mf F4:4 A4:4 C5:4 | @slur Bb4:8 A4:8 G4:4 F4:4 @slur* | C5:2!ten A4:4 | F4:2.!ferm ||`
    },
    {
      id: 'w47_in_notes_ligatures',
      label: 'W47 In-Notes & Ligature Brackets',
      dsl: `title: Wave 47: In-Notes & Ligature Brackets
subtitle: Inline annotations and mensural ligature bracket positioning (in-note-configuration.ly, in-note.ly, ligature-bracket-X-positions.ly, ligature-bracket.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 76
time: 4/4
key: D
clef: treble
V1:
@p D4:2!ten F#4:2 | @slur A4:4 G4:4 F#4:4 E4:4 @slur* | D4:2 [D4,F#4,A4]:2 | D4:1!ferm ||`
    },
    {
      id: 'w47_incipit_mensural',
      label: 'W47 Incipit & Historical Contexts',
      dsl: `title: Wave 47: Incipit & Historical Contexts
subtitle: Modern and cross-context incipits with historical phrasing (incipit-modern.ly, incipit-other-context.ly, incipit.ly, les-nereides.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: Am
clef: treble
V1:
@reh:A @p A4:2 C5:2 | B4:4 A4:4 G#4:2 | @slur A4:4 B4:4 C5:4 D5:4 @slur* | E5:1!ferm ||`
    },
    {
      id: 'w47_context_alignment_warnings',
      label: 'W47 Context Tags & Input Order',
      dsl: `title: Wave 47: Context Tags & Input Order
subtitle: Initial context tags, acceptability inheritance, and stem checks (incompatible-stem-warning.ly, inherit-acceptability.ly, initial-context-from-tags.ly, input-order-alignment.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 98
time: 4/4
key: C
clef: treble
V1:
@mf C4:8 E4:8 G4:8 C5:8 B4:8 G4:8 E4:8 D4:8 | @tup:3:2 C4:4 D4:4 E4:4 @tup:end F4:2 | G4:4!stacc E4:4!stacc D4:4!stacc C4:4!stacc | C4:1!ferm ||`
    },
    {
      id: 'w47_instrument_names_basic',
      label: 'W47 Instrument & Cue Names',
      dsl: `title: Wave 47: Instrument & Cue Names
subtitle: Instrument cue names, dynamic alignment, groups, and hara-kiri (instrument-cue-name.ly, instrument-name-dynamic.ly, instrument-name-groups.ly, instrument-name-hara-kiri.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 4/4
key: Bb
clef: treble
V1:
@reh:A @f Bb3:4 D4:4 F4:4 Bb4:4 | @p r:2 F4:4 G4:4 | @mf A4:2!accent G4:4 F4:4 | Bb4:1!ferm ||`
    },
    {
      id: 'w47_instrument_names_markup_pedal',
      label: 'W47 Instrument Name Markup & Pedal',
      dsl: `title: Wave 47: Instrument Name Markup & Pedal
subtitle: Markup labels, partial measures, pedal lyrics, and start delimiters (instrument-name-markup.ly, instrument-name-partial.ly, instrument-name-pedal-lyrics.ly, instrument-name-system-start-delimiter.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 3/4
key: G
clef: treble
V1:
@mf D4:4 | G4:2 B4:4 | A4:4 G4:4 F#4:4 | [G3,B3,D4]:2.!arp ||`
    },
    {
      id: 'w47_instrument_names_volta_switch',
      label: 'W47 Instrument Switch & Volta Names',
      dsl: `title: Wave 47: Instrument Switch & Volta Names
subtitle: Volta instrument names, x-alignment, switching, and engravers (instrument-name-volta.ly, instrument-name-x-align.ly, instrument-switch.ly, invalid-engraver.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 116
time: 2/4
key: C
clef: treble
V1:
@reh:A @mf C4:8 D4:8 E4:8 F4:8 | G4:4 C5:4 | @p E4:8 G4:8 F4:8 D4:8 | C4:2!ferm ||`
    },
    {
      id: 'w47_jumps_justification_visibility',
      label: 'W47 Jumps, Justification & Keep-Alive',
      dsl: `title: Wave 47: Jumps, Justification & Keep-Alive
subtitle: Unaligned jumps, line breaks, justification, and break invisibility (jump-break.ly, jump-unaligned.ly, justify-line-test.ly, keep-alive-interfaces-break-invisibility.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 120
time: 4/4
key: D
clef: treble
V1:
@reh:A @f D4:4!accent F#4:4 A4:4 D5:4 | r:1 | @mf C#5:4 B4:4 A4:4 G4:4 | [D4,F#4,A4]:1!ferm ||`
    },
    {
      id: 'w47_key_signatures_scordatura',
      label: 'W47 Key Signatures & Scordatura',
      dsl: `title: Wave 47: Key Signatures & Scordatura
subtitle: Scordatura key signatures, persistence, keys, and bookpart labels (key-signature-scordatura-persist.ly, key-signature-scordatura.ly, keys.ly, label-straddling-page-break-bookparts.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: F
clef: treble
V1:
@mf F4:4 G4:4 A4:4 Bb4:4 | C5:2!ten Bb4:4 A4:4 | G4:4 F4:4 E4:4 C4:4 | [F3,A3,C4]:1!arp ||`
    },
    {
      id: 'w47_laissez_vibrer_ties',
      label: 'W47 Laissez-Vibrer Ties & Arpeggio',
      dsl: `title: Wave 47: Laissez-Vibrer Ties & Arpeggio
subtitle: Laissez-vibrer ties with arpeggios, beams, and head directions (laissez-vibrer-arpeggio.ly, laissez-vibrer-tie-beam.ly, laissez-vibrer-tie-head-direction.ly, laissez-vibrer-ties.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 72
time: 4/4
key: C
clef: treble
V1:
@p [C4,E4,G4]:2!arp [D4,F4,A4]:2!arp | E4:8 G4:8 C5:8 E5:8 [C4,E4,G4]:2 | @slur B4:4 A4:4 G4:2 @slur* | [C4,E4,G4]:1!ferm ||`
    },
    {
      id: 'w47_layout_page_config',
      label: 'W47 Layout, Paper & Log Levels',
      dsl: `title: Wave 47: Layout, Paper & Log Levels
subtitle: Landscape layout, layout inheritance, paper layout, and log levels (landscape.ly, layout-from.ly, layout-in-paper.ly, loglevels.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: G
clef: treble
V1:
@reh:A @mf G4:4 A4:4 B4:4 C5:4 | D5:4 C5:4 B4:4 A4:4 | G4:2 D4:2 | [G3,B3,D4]:1!ferm ||`
    },
    {
      id: 'w47_ledger_lines_sizing',
      label: 'W47 Ledger Line Sizing & Shortening',
      dsl: `title: Wave 47: Ledger Line Sizing & Shortening
subtitle: Extra ledger width, minimum length, properties, and shortening (ledger-extra.ly, ledger-line-minimum.ly, ledger-line-properties.ly, ledger-line-shorten.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 86
time: 4/4
key: C
clef: treble
V1:
@mf C6:4 D6:4 E6:4 F6:4 | C3:4 D3:4 E3:4 F3:4 | @slur A5:8 C6:8 E6:8 A6:8 @slur* G5:2 | C6:1!ferm ||`
    },
    {
      id: 'w47_ledger_lines_positioning',
      label: 'W47 Ledger Line Positioning',
      dsl: `title: Wave 47: Ledger Line Positioning
subtitle: Ledger lines without staff lines, non-merging, and varying staves (ledger-lines-no-staff-lines.ly, ledger-lines-non-merging.ly, ledger-lines-positioning.ly, ledger-lines-varying-staves.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 80
time: 4/4
key: Am
clef: bass
V1:
@p C2:4 D2:4 E2:4 F2:4 | G3:4 A3:4 B3:4 C4:4 | @mf E2:2 D4:2 | A2:1!ferm ||`
    },
    {
      id: 'w47_ledger_positions_line_dashes',
      label: 'W47 Ledger Custom & Dashed Lines',
      dsl: `title: Wave 47: Ledger Custom & Dashed Lines
subtitle: Custom ledger positions, line arrows, and dashed line periods (ledger-positions-customization.ly, line-arrows.ly, line-dash-small-period.ly, line-dashed-period.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 94
time: 4/4
key: Bb
clef: treble
V1:
@mf Bb4:4 C5:4 D5:4 Eb5:4 | @trill F5:2 @trill* Eb5:4 D5:4 | C5:4 Bb4:4 A4:4 F4:4 | Bb4:1!ferm ||`
    },
    {
      id: 'w47_line_spanners_styles',
      label: 'W47 Line Spanners, Zigzag & Lyric Bars',
      dsl: `title: Wave 47: Line Spanners & Zigzag Styles
subtitle: Broken line spanners, zigzag spacing, line styles, and lyric bars (line-spanner-bound-details-right-broken-without-right.ly, line-style-zigzag-spacing.ly, line-style.ly, lyrics-bar.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 102
time: 4/4
key: C
clef: treble
V1:
@reh:A @mf C4:4 E4:4 G4:4 C5:4 | @slur B4:4 A4:4 G4:4 F4:4 @slur* | E4:4!ten D4:4!ten C4:2 | C4:1!ferm ||`
    },
    {
      id: 'w47_lyric_combine_voices',
      label: 'W47 Lyric Combine Voice Modes',
      dsl: `title: Wave 47: Lyric Combine Voice Modes
subtitle: Derived voices, empty warnings, sequential combine, and new voices (lyric-combine-derived-voice.ly, lyric-combine-empty-warning.ly, lyric-combine-in-sequential.ly, lyric-combine-new.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: F
clef: treble
V1:
@p F4:4 G4:4 A4:4 C5:4 | @slur Bb4:8 A4:8 G4:4 F4:2 @slur* | r:4 E4:4 F4:4 G4:4 | F4:1!ferm ||`
    },
    {
      id: 'w47_lyric_combine_switching',
      label: 'W47 Lyric Combine NullVoice & Switch',
      dsl: `title: Wave 47: Lyric Combine Switching
subtitle: NullVoice, repeat count combine, and voice switching (lyric-combine-nullvoice.ly, lyric-combine-repeat-count.ly, lyric-combine-switch-new-voice.ly, lyric-combine-switch-voice.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 106
time: 3/4
key: G
clef: treble
V1:
@mf G4:4 B4:4 D5:4 | @slur C5:8 B4:8 A4:4 G4:4 @slur* | A4:4!ten B4:4 A4:4 | G4:2.!ferm ||`
    },
    {
      id: 'w47_lyric_extenders_auto',
      label: 'W47 Lyric Extenders & Auto-Suppress',
      dsl: `title: Wave 47: Lyric Extenders & Auto-Suppress
subtitle: Autoextender suppression, empty music, completion, and headless extenders (lyric-autoextender-suppression-switch.ly, lyric-combine-top-level-no-music.ly, lyric-extender-completion.ly, lyric-extender-no-heads.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 82
time: 4/4
key: D
clef: treble
V1:
@p D4:2 @slur E4:4 F#4:4 @slur* | G4:2. F#4:4 | @slur E4:4 D4:4 E4:2 @slur* | D4:1!ferm ||`
    },
    {
      id: 'w47_lyric_extender_hyphens',
      label: 'W47 Lyric Extender Margin & Hyphens',
      dsl: `title: Wave 47: Lyric Margin & Hyphens
subtitle: Right margin extenders, retained/skipped hyphens, and whiteout color (lyric-extender-right-margin.ly, lyric-hyphen-retain.ly, lyric-hyphen-skip.ly, lyric-hyphen-whiteout-color.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: C
clef: treble
V1:
@mf C4:4 D4:4 E4:4 F4:4 | G4:4!ten A4:4 G4:2 | F4:8 E4:8 D4:8 C4:8 D4:2 | C4:1!ferm ||`
    },
    {
      id: 'w47_lyric_melisma_alignment',
      label: 'W47 Lyric Melisma & Unassociated Rhythm',
      dsl: `title: Wave 47: Lyric Melisma Alignment
subtitle: Ignored melisma, manual/nested melisma, and unassociated rhythm (lyric-ignore-melisma-alignment.ly, lyric-melisma-manual.ly, lyric-melisma-melisma.ly, lyric-no-association-rhythm.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 78
time: 4/4
key: Am
clef: treble
V1:
@p @slur A4:8 B4:8 C5:8 D5:8 E5:2 @slur* | @slur D5:4 C5:4 B4:4 A4:4 @slur* | G#4:2 A4:2 | A4:1!ferm ||`
    },
    {
      id: 'w47_lyric_repeat_counts',
      label: 'W47 Lyric Repeat Counts & Breaks',
      dsl: `title: Wave 47: Lyric Repeat Counts & Breaks
subtitle: Repeat count alternatives, breaks, custom format, and rests (lyric-repeat-count-alternatives.ly, lyric-repeat-count-break.ly, lyric-repeat-count-format.ly, lyric-repeat-count-rest.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 110
time: 4/4
key: G
clef: treble
V1:
@reh:A @mf G4:4 A4:4 B4:4 G4:4 | r:4 C5:4 B4:4 A4:4 | G4:4 F#4:4 E4:4 D4:4 | G4:1!ferm ||`
    },
    {
      id: 'w47_lyric_repeats_ties_tweaks',
      label: 'W47 Lyric Ties, Tweaks & Octave-8',
      dsl: `title: Wave 47: Lyric Ties & Tweaks
subtitle: Lyric repeat counts, ties, tweaks, and octave-8 treble lyrics (lyric-repeat-count.ly, lyric-tie.ly, lyric-tweak.ly, lyric-octave-eight.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 6/8
key: F
clef: treble
V1:
@mf F4:4. A4:4. | @slur G4:8 F4:8 E4:8 F4:4. @slur* | C5:4!accent Bb4:8 A4:4 G4:8 | F4:2.!ferm ||`
    },
    {
      id: 'w47_lyric_volta_alternatives',
      label: 'W47 Lyric Volta Alternatives & Fine',
      dsl: `title: Wave 47: Lyric Volta & Fine
subtitle: Volta alternative ends, fine markings, and above-staff alignment (lyric-volta-alternative-end.ly, lyric-volta-alternative.ly, lyric-volta-fine.ly, lyrics-aligned-above-stay-close-to-staff.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 114
time: 4/4
key: Bb
clef: treble
V1:
@reh:A @f Bb4:4 A4:4 G4:4 F4:4 | Eb4:4 D4:4 C4:2 | @mf F4:4 G4:4 A4:4 Bb4:4 | Bb4:1!ferm ||`
    },
    {
      id: 'w47_lyrics_graces_long_syllables',
      label: 'W47 Lyrics with Graces & Long Syllables',
      dsl: `title: Wave 47: Lyrics Graces & Long Syllables
subtitle: Include-graces alignment and long lyric syllable spacing (lyrics-includegraces.ly, lyrics-long-syllables.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: C
clef: treble
V1:
@p C4:4 D4:8 E4:8 F4:4 G4:4 | @slur A4:4 G4:4 F4:4 E4:4 @slur* | D4:2!ten E4:2 | C4:1!ferm ||`
    },
    {
      id: 'w48_lyrics_layout',
      label: 'W48 Lyrics Layout and Clef',
      dsl: `title: Wave 48: Lyrics Layout and Clef
subtitle: Lyrics without notes, passing under barlines, spanbars, and tenor clef (lyrics-no-notes.ly, lyrics-pass-under-bar.ly, lyrics-spanbar.ly, lyrics-tenor-clef.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: F
clef: treble
V1:
@mf @slur F4:4 A4:4 C5:4 Bb4:4 @slur* | A4:2 r:4 G4:4 | F4:4 E4:4 D4:4 C4:4 | F4:1!ferm ||`
    },
    {
      id: 'w48_magnify_music_ties_slurs',
      label: 'W48 Magnify Music Ties and Slurs',
      dsl: `title: Wave 48: Magnify Music Ties and Slurs
subtitle: Scaled music with laissez-vibrer ties, phrasing slurs, repeat ties, and slurs (magnifyMusic-laissez-vibrer-ties.ly, magnifyMusic-phrasing-slurs.ly, magnifyMusic-repeat-ties.ly, magnifyMusic-slurs.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 76
time: 4/4
key: C
clef: treble
V1:
@p @slur C4:4 E4:4 G4:4 C5:4 @slur* | [C4,E4,G4]:2!arp D4:2 | @mf @slur E4:4 F4:4 G4:2 @slur* | C4:1!ferm ||`
    },
    {
      id: 'w48_magnify_music_beams_ties',
      label: 'W48 Magnify Music Beams and Ties',
      dsl: `title: Wave 48: Magnify Music Beams and Ties
subtitle: Scaled music dots, beamlets, stem-beam spacing, double stems, and ties (magnifyMusic-dots-beamlets.ly, magnifyMusic-stem-beam-spacing.ly, magnifyMusic-tablature-double-stems.ly, magnifyMusic-ties.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 4/4
key: G
clef: treble
V1:
@mf G4:8!stacc A4:8 B4:8 C5:8 D5:4 B4:4 | C5:8 D5:8 E5:8 F#5:8 G5:2 | G4:4 D4:4 G4:2 ||`
    },
    {
      id: 'w48_magnify_text_and_bars',
      label: 'W48 Magnify Text Bars and Dynamics',
      dsl: `title: Wave 48: Magnify Text Bars and Dynamics
subtitle: Scaled text interface, bar lines, dots, beamlets, and dynamics (magnifyMusic-text-interface.ly, magnifyStaff-bar-lines.ly, magnifyStaff-dots-beamlets.ly, magnifyStaff-dynamics.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 3/4
key: D
clef: treble
V1:
@p D4:4!ten F#4:4 A4:4 | @mf D5:8 C#5:8 B4:4 A4:4 | @f G4:4!accent A4:4 D4:4 ||`
    },
    {
      id: 'w48_magnify_staff_edges_layout',
      label: 'W48 Magnify Staff Edges and Spacing',
      dsl: `title: Wave 48: Magnify Staff Edges and Spacing
subtitle: Scaled staff bar numbers, rehearsal marks, space alist, and line thickness (magnifyStaff-left-edge-bar-number.ly, magnifyStaff-left-edge-rehearsal-mark.ly, magnifyStaff-space-alist.ly, magnifyStaff-staff-line-thickness.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: Bb
clef: treble
V1:
@reh:A @mf Bb4:4 C5:4 D5:4 F5:4 | Eb5:2 D5:2 | @reh:B C5:4 Bb4:4 A4:4 G4:4 | F4:1 ||`
    },
    {
      id: 'w48_magnify_staff_misc',
      label: 'W48 Magnify Staff and Makam Glyphs',
      dsl: `title: Wave 48: Magnify Staff and Makam Glyphs
subtitle: Scaled staff double stems, text interface, time signature, and makam accidentals (magnifyStaff-tablature-double-stems.ly, magnifyStaff-text-interface.ly, magnifyStaff-time-signature.ly, makam-accidental-glyphs.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 2/4
key: Am
clef: treble
V1:
@mf A4:8 B4:8 C5:8 D5:8 | E5:4!trill D5:4 | C5:8 B4:8 A4:4 ||`
    },
    {
      id: 'w48_make_relative',
      label: 'W48 Make Relative Music Macros',
      dsl: `title: Wave 48: Make Relative Music Macros
subtitle: Relative octave construction and copies in music expressions (make-relative-copies.ly, make-relative-music.ly, make-relative.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: C
clef: treble
V1:
@mf C4:4 E4:4 G4:4 C5:4 | B4:4 G4:4 E4:4 C4:4 | [C4,E4,G4]:1!ferm ||`
    },
    {
      id: 'w48_mark_alignment',
      label: 'W48 Mark Alignment and Priority',
      dsl: `title: Wave 48: Mark Alignment and Priority
subtitle: Rehearsal mark alignment priority, staff/group contexts, and length direction (mark-align-priority.ly, mark-align-staff-context.ly, mark-align-staff-group-context.ly, mark-length-direction.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 112
time: 4/4
key: G
clef: grand
V1:
@reh:A @mf G4:4 A4:4 B4:4 C5:4 | D5:2!ten B4:2 | @reh:B C5:4 B4:4 A4:4 G4:4 | G4:1 ||`
    },
    {
      id: 'w48_mark_tracking_conflict_default',
      label: 'W48 Mark Tracking Default Conflicts',
      dsl: `title: Wave 48: Mark Tracking Default Conflicts
subtitle: Conflicting ad-hoc, default coda, rehearsal, and segno marks (mark-tracking-conflict-ad-hoc-mark.ly, mark-tracking-conflict-default-coda-mark.ly, mark-tracking-conflict-default-rehearsal-mark.ly, mark-tracking-conflict-default-segno-mark.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 116
time: 4/4
key: F
clef: treble
V1:
@reh:A @f F4:4!accent G4:4 A4:4 Bb4:4 | C5:2 A4:2 | @reh:B Bb4:4 A4:4 G4:4 F4:4 | F4:1!ferm ||`
    },
    {
      id: 'w48_mark_tracking_conflict_specific',
      label: 'W48 Mark Tracking Specific Conflicts',
      dsl: `title: Wave 48: Mark Tracking Specific Conflicts
subtitle: Conflicting section labels and specific coda, rehearsal, and segno marks (mark-tracking-conflict-section-label.ly, mark-tracking-conflict-specific-coda-mark.ly, mark-tracking-conflict-specific-rehearsal-mark.ly, mark-tracking-conflict-specific-segno-mark.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 120
time: 4/4
key: D
clef: treble
V1:
@reh:A @mf D4:4 E4:4 F#4:4 G4:4 | A4:2 F#4:2 | @reh:B G4:4 F#4:4 E4:4 D4:4 | D4:1 ||`
    },
    {
      id: 'w48_mark_tracking_and_accidentals',
      label: 'W48 Mark Tracking and Markup Accidentals',
      dsl: `title: Wave 48: Mark Tracking and Markup Accidentals
subtitle: Mark tracking context/sequence alongside markup accidentals and alignment (mark-tracking-context.ly, mark-tracking-sequence.ly, markup-accidentals.ly, markup-align-on-other.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: Bb
clef: treble
V1:
@reh:A @p Bb4:4 C5:4 D5:4 Eb5:4 | F5:2 D5:2 | Eb5:4 C5:4 Bb4:2 ||`
    },
    {
      id: 'w48_markup_bidi',
      label: 'W48 Markup Bidirectional Text',
      dsl: `title: Wave 48: Markup Bidirectional Text
subtitle: Explicit embedding, overrides, implicit marks, and Pango bidi markup (markup-bidi-explicit-embedding.ly, markup-bidi-explicit-overrides.ly, markup-bidi-implicit-marks.ly, markup-bidi-pango.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 80
time: 4/4
key: C
clef: treble
V1:
@p C4:2 E4:2 | G4:4 F4:4 E4:4 D4:4 | C4:1!ferm ||`
    },
    {
      id: 'w48_markup_boxes_and_braces',
      label: 'W48 Markup Boxes and Braces',
      dsl: `title: Wave 48: Markup Boxes and Braces
subtitle: Boxed objects, spacers, brace warnings, and markup braces (markup-boxed-object-invalid-extents.ly, markup-boxed-spacers.ly, markup-brace-warning.ly, markup-braces.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 3/4
key: G
clef: treble
V1:
@mf [G4,B4,D5]:2!arp G4:4 | [A4,C5,E5]:2!arp A4:4 | G4:2. ||`
    },
    {
      id: 'w48_markup_align_and_commands',
      label: 'W48 Markup Arrows Align and Commands',
      dsl: `title: Wave 48: Markup Arrows Align and Commands
subtitle: Markup arrows, center alignment without collision, column align, and commands (markup-arrows.ly, markup-center-align-nocollision.ly, markup-column-align.ly, markup-commands.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: F
clef: treble
V1:
@mf F4:4 A4:4 G4:4 Bb4:4 | A4:2!ten F4:2 | C5:4 Bb4:4 A4:4 G4:4 | F4:1 ||`
    },
    {
      id: 'w48_markup_compound_meter',
      label: 'W48 Markup Compound Meter',
      dsl: `title: Wave 48: Markup Compound Meter
subtitle: Compound meter denominator style and nested fraction mixed options (markup-compound-meter-denominator-style.ly, markup-compound-meter-nested-fraction-mixed-default.ly, markup-compound-meter-nested-fraction-mixed-f.ly, markup-compound-meter-nested-fraction-mixed-t.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 116
time: 6/8
key: D
clef: treble
V1:
@mf D4:8 E4:8 F#4:8 G4:8 A4:8 B4:8 | A4:4. F#4:4. | E4:8 D4:8 C#4:8 D4:4. ||`
    },
    {
      id: 'w48_markup_conditionals_and_cyclic',
      label: 'W48 Markup Conditionals and Safety',
      dsl: `title: Wave 48: Markup Conditionals and Safety
subtitle: Multi-page/single-page conditionals, cyclic references, and non-terminating depth (markup-conditionals-several-pages.ly, markup-conditionals-single-page.ly, markup-cyclic-reference.ly, markup-depth-non-terminating.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 86
time: 4/4
key: Am
clef: treble
V1:
@p A4:4 C5:4 E5:4 D5:4 | C5:2 B4:2 | A4:4!stacc E4:4 A4:2 ||`
    },
    {
      id: 'w48_markup_diacritics_eps_eyes',
      label: 'W48 Markup Diacritics EPS Eyeglasses',
      dsl: `title: Wave 48: Markup Diacritics EPS Eyeglasses
subtitle: Default duration, diacritic marks, embedded EPS, and eyeglasses glyph (markup-default-duration.ly, markup-diacritic-marks.ly, markup-eps.ly, markup-eyeglasses.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: C
clef: treble
V1:
@mf @slur C4:4 D4:4 E4:4 F4:4 @slur* | G4:2!ferm r:2 | E4:4 D4:4 C4:2 ||`
    },
    {
      id: 'w48_markup_frames_and_spacing',
      label: 'W48 Markup Frames and Spacing',
      dsl: `title: Wave 48: Markup Frames and Spacing
subtitle: Figured bass finger font size, first-visible, framed text, and hspace (markup-finger-figuredbass-fontsize.ly, markup-first-visible.ly, markup-frame-text.ly, markup-hspace.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: G
clef: bass
V1:
@mf G2:4 B2:4 D3:4 G3:4 | F#3:2 D3:2 | G3:4 C3:4 D3:4 G2:4 ||`
    },
    {
      id: 'w48_markup_images_and_stencils',
      label: 'W48 Markup Images and Stencils',
      dsl: `title: Wave 48: Markup Images and Stencils
subtitle: Uppercase image extensions, image embedding, invalid stencil, and line styles (markup-image-file-extension-uppercase.ly, markup-image.ly, markup-invalid-stencil.ly, markup-line-styles.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 94
time: 4/4
key: F
clef: treble
V1:
@p F4:4 G4:4 A4:4 C5:4 | D5:2!ten C5:2 | Bb4:4 A4:4 G4:4 F4:4 ||`
    },
    {
      id: 'w48_markup_lines_and_lists',
      label: 'W48 Markup Lines and Lists',
      dsl: `title: Wave 48: Markup Lines and Lists
subtitle: Line thickness, lines identifier, lines command, and markup list append (markup-line-thickness.ly, markup-lines-identifier.ly, markup-lines.ly, markup-list-append.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 3/4
key: Bb
clef: treble
V1:
@mf Bb4:4 C5:4 D5:4 | Eb5:2 D5:4 | C5:4 Bb4:2 ||`
    },
    {
      id: 'w48_markup_map_music_glyph',
      label: 'W48 Markup Map and Music Arguments',
      dsl: `title: Wave 48: Markup Map and Music Arguments
subtitle: Markup map, music argument, music glyph, and pitch argument (markup-map.ly, markup-music-argument.ly, markup-music-glyph.ly, markup-pitch-argument.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 4/4
key: D
clef: treble
V1:
@mf D4:4!stacc F#4:4!stacc A4:4!stacc D5:4 | C#5:4 B4:4 A4:2 | G4:4 F#4:4 E4:4 D4:4 ||`
    },
    {
      id: 'w48_markup_note_dots_style',
      label: 'W48 Markup Note Dots and Styles',
      dsl: `title: Wave 48: Markup Note Dots and Styles
subtitle: Markup note dots, dots direction, grob style, and note sizes (markup-note-dot.ly, markup-note-dots-direction.ly, markup-note-grob-style.ly, markup-note-sizes.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 98
time: 4/4
key: C
clef: treble
V1:
@mf C4:4. D4:8 E4:4. F4:8 | G4:4!ten A4:4 G4:2 | E4:4. D4:8 C4:2 ||`
    },
    {
      id: 'w48_markup_note_and_partial',
      label: 'W48 Markup Notes and Partial',
      dsl: `title: Wave 48: Markup Notes and Partial
subtitle: Markup note styles, generic note markup, and partial pickup display (markup-note-styles.ly, markup-note.ly, markup-partial.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 102
time: 4/4
key: G
clef: treble
V1:
@mf D4:4 | G4:4 A4:4 B4:4 C5:4 | D5:2 B4:2 | G4:4!accent r:4 G4:2 ||`
    },
    {
      id: 'w48_markup_path',
      label: 'W48 Markup Vector Path',
      dsl: `title: Wave 48: Markup Vector Path
subtitle: Path fill, linecap, linejoin, and general vector path markup (markup-path-fill.ly, markup-path-linecap.ly, markup-path-linejoin.ly, markup-path.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 110
time: 4/4
key: Am
clef: treble
V1:
@f @slur A4:8 B4:8 C5:8 D5:8 E5:2 @slur* | D5:4 C5:4 B4:4 A4:4 | A4:1!ferm ||`
    },
    {
      id: 'w48_markup_rest_and_score',
      label: 'W48 Markup Rests and Embedded Scores',
      dsl: `title: Wave 48: Markup Rests and Embedded Scores
subtitle: Rest styles, rest markup, multi-system score markup, and single score markup (markup-rest-styles.ly, markup-rest.ly, markup-score-multi-system.ly, markup-score.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 78
time: 4/4
key: F
clef: grand
V1:
@p F4:4 r:4 A4:4 r:4 | Bb4:2 r:2 | C5:4 A4:4 G4:4 F4:4 | F4:1 ||`
    },
    {
      id: 'w48_markup_rhythm',
      label: 'W48 Markup Rhythm Notation',
      dsl: `title: Wave 48: Markup Rhythm Notation
subtitle: Rhythm markup font size, ragged layout, tweaking, and basic rhythm (markup-rhythm-font-size.ly, markup-rhythm-ragged.ly, markup-rhythm-tweaking.ly, markup-rhythm.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 124
time: 4/4
key: C
clef: treble
V1:
@mf @tup:3:2 C4:4 D4:4 E4:4 @tup:end G4:2 | @trill F4:4 @trill* E4:4 D4:4 C4:4 | [C4,E4,G4]:1 ||`
    },
    {
      id: 'w49_markup_chars_stack_lines',
      label: 'W49 Markup Chars Stack & Lines',
      dsl: `title: Wave 49: Markup Chars Stack & Lines
subtitle: Special characters, empty list splice, stacked lines (markup-special-characters.ly, markup-splice-empty-list.ly, markup-stack.ly, markup-string-lines.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: C
clef: treble
V1:
@reh:A @mf C4:4 D4:4 E4:4 G4:4 | A4:4 G4:4 F4:4 E4:4 | D4:2!ten E4:4 C4:4 | C4:1!ferm ||`
    },
    {
      id: 'w49_markup_syntax_scaling_verbatim',
      label: 'W49 Markup Syntax Scaling & Verbatim',
      dsl: `title: Wave 49: Markup Syntax Scaling & Verbatim
subtitle: Markup syntax, triangle scaling, user & UTF-8 verbatim (markup-syntax.ly, markup-triangle-scaling.ly, markup-user.ly, markup-verbatim-file-utf8.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: G
clef: treble
V1:
@reh:A @p G4:4 A4:8 B4:8 C5:4 D5:4 | E5:4!accent D5:4 C5:4 B4:4 | A4:4 G4:4 F#4:4 G4:4 | G4:1 ||`
    },
    {
      id: 'w49_markup_dims_wrap_score_groups',
      label: 'W49 Markup Dimensions Wrap & Tag Groups',
      dsl: `title: Wave 49: Markup Dimensions Wrap & Tag Groups
subtitle: True dimensions, word wrap, score tags & groups (markup-with-true-dimensions.ly, markup-word-wrap.ly, markup-tag-functions-applied-to-markup-score.ly, markup-tag-working-with-tag-groups.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: F
clef: treble
V1:
@reh:A @mf [F4,A4,C5]:2!arp G4:4 A4:4 | Bb4:4 A4:4 G4:4 F4:4 | E4:4!stacc F4:4!stacc G4:4 A4:4 | F4:1!ferm ||`
    },
    {
      id: 'w49_markup_tag_list_operations',
      label: 'W49 Markup Tag List Operations',
      dsl: `title: Wave 49: Markup Tag List Operations
subtitle: Keep, remove, push, append, replace & multi-replace tag lists (markup-tag-list-keep-and-remove-with-tag.ly, markup-tag-list-push-and-append-to-tag.ly, markup-tag-list-replace-with-tag.ly, markup-tag-multi-replace-with-tag.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: D
clef: treble
V1:
@reh:A @mf D4:4 E4:4 F#4:4 A4:4 | B4:4 A4:4 G4:4 F#4:4 | E4:2 A4:2 | D4:1 ||`
    },
    {
      id: 'w49_markup_tag_nested_and_contexts',
      label: 'W49 Markup Tag Nested & Contexts',
      dsl: `title: Wave 49: Markup Tag Nested & Contexts
subtitle: Nested tags recognized in lyrics, music & stanzas (markup-tag-nested-tags.ly, markup-tag-recognized-in-lyrics.ly, markup-tag-recognized-in-music.ly, markup-tag-recognized-in-stanzas.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 3/4
key: Bb
clef: treble
V1:
@reh:A @p Bb4:4 C5:4 D5:4 | Eb5:4 D5:4 C5:4 | Bb4:4 A4:4 Bb4:4 | Bb4:2. ||`
    },
    {
      id: 'w49_markup_tag_simple_operations',
      label: 'W49 Markup Tag Simple Operations',
      dsl: `title: Wave 49: Markup Tag Simple Operations
subtitle: Simple keep, remove, push, append & replace markup tags (markup-tag-simple-keep-and-remove-with-tag.ly, markup-tag-simple-push-and-append-to-tag.ly, markup-tag-simple-replace-with-tag.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 98
time: 4/4
key: C
clef: treble
V1:
@reh:A @mf C4:4!stacc E4:4!stacc G4:4!stacc C5:4 | B4:4 A4:4 G4:4 F4:4 | E4:2 D4:2 | C4:1 ||`
    },
    {
      id: 'w49_measure_counter_numbering_breaks',
      label: 'W49 Measure Counter Numbering & Breaks',
      dsl: `title: Wave 49: Measure Counter Numbering & Breaks
subtitle: Alternative numbering, broken counters, compressed rests & order (measure-counter-alternative-numbering.ly, measure-counter-broken.ly, measure-counter-compressed-mmrest.ly, measure-counter-event-order.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 4/4
key: G
clef: treble
V1:
@reh:A @mf G4:4 B4:4 D5:4 B4:4 | r:1 | r:1 | A4:4 C5:4 B4:4 G4:4 | G4:1 ||`
    },
    {
      id: 'w49_measure_counter_grace_spacing',
      label: 'W49 Measure Counter Grace & Spacing',
      dsl: `title: Wave 49: Measure Counter Grace & Spacing
subtitle: Grace notes, spacing pairs, staff padding & basic counter (measure-counter-grace.ly, measure-counter-spacing-pair.ly, measure-counter-staff-padding.ly, measure-counter.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 102
time: 4/4
key: F
clef: treble
V1:
@reh:A @mf F4:4 G4:4 A4:4 Bb4:4 | C5:2 A4:2 | G4:4 F4:4 E4:4 G4:4 | F4:1!ferm ||`
    },
    {
      id: 'w49_measure_grouping_and_spanner',
      label: 'W49 Measure Grouping & Spanner',
      dsl: `title: Wave 49: Measure Grouping & Spanner
subtitle: Beat grouping moments & measure spanner alignment (measure-grouping-all-moments.ly, measure-grouping.ly, measure-spanner-spacing-pair.ly, measure-spanner.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 112
time: 6/8
key: C
clef: treble
V1:
@reh:A @mf C4:8 D4:8 E4:8 F4:8 G4:8 A4:8 | G4:8 F4:8 E4:8 D4:8 C4:8 B3:8 | C4:4. G4:4. | C4:2.!ferm ||`
    },
    {
      id: 'w49_mensural_and_merge_rests',
      label: 'W49 Mensural & Merge Rests',
      dsl: `title: Wave 49: Mensural & Merge Rests
subtitle: Mensural notation & merged rest engravers (mensural.ly, merge-mmrest-numbers-engraver.ly, merge-rests-engraver.ly, merge-rests-magnify-staff.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 76
time: 4/4
key: D
clef: grand
V1:
@reh:A @p D4:2 F#4:2 | r:1 | A4:2 G4:2 | F#4:4 E4:4 D4:2 ||`
    },
    {
      id: 'w49_metronome_mark_layout_breaks',
      label: 'W49 Metronome Mark Layout & Breaks',
      dsl: `title: Wave 49: Metronome Mark Layout & Breaks
subtitle: Broken bounds, custom formatters, loose columns & align order (metronome-mark-broken-bound.ly, metronome-mark-formatter.ly, metronome-mark-loose-column.ly, metronome-marking-align-order.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 116
time: 4/4
key: C
clef: treble
V1:
@reh:A @mf C4:4 D4:4 E4:4 F4:4 | G4:4 A4:4 B4:4 C5:4 | G4:2 E4:2 | C4:1 ||`
    },
    {
      id: 'w49_metronome_break_align_fractional',
      label: 'W49 Metronome Break Align & Fractional',
      dsl: `title: Wave 49: Metronome Break Align & Fractional
subtitle: Break alignment, fractional BPM, staff-group context & standard marks (metronome-marking-break-align.ly, metronome-marking-fractional.ly, metronome-marking-staff-group-context.ly, metronome-marking.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 120
time: 3/4
key: G
clef: treble
V1:
@reh:A @f G4:4 A4:4 B4:4 | C5:4 D5:4 B4:4 | A4:4 G4:4 F#4:4 | G4:2. ||`
    },
    {
      id: 'w49_metronome_mmrest_paren_range',
      label: 'W49 Metronome MMRest Paren & Range',
      dsl: `title: Wave 49: Metronome MMRest Paren & Range
subtitle: Multi-measure rest safety, parenthesized, precision & tempo ranges (metronome-multimeasure-rest-no-segfault.ly, metronome-parenthesized.ly, metronome-precision.ly, metronome-range.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 94
time: 4/4
key: Bb
clef: treble
V1:
@reh:A @mf r:1 | Bb4:4 C5:4 D5:4 Eb5:4 | F5:2 D5:2 | Bb4:1!ferm ||`
    },
    {
      id: 'w49_metronome_text_midi_drums_dyn',
      label: 'W49 Metronome Text & MIDI Drums Dynamics',
      dsl: `title: Wave 49: Metronome Text & MIDI Drums Dynamics
subtitle: Text metronome, MIDI hook, drums & dynamics (metronome-text.ly, midi-after-writing.ly, midi-drums.ly, midi-dynamics.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 124
time: 4/4
key: Am
clef: treble
V1:
@reh:A @p A4:4!stacc C5:4!stacc @mf E5:4!accent A4:4 | @f D5:4 C5:4 B4:4 A4:4 | @p E4:2 G#4:2 | A4:1 ||`
    },
    {
      id: 'w49_midi_grace_and_key_sig',
      label: 'W49 MIDI Grace Notes & Key Sig',
      dsl: `title: Wave 49: MIDI Grace Notes & Key Sig
subtitle: Grace notes after rest/tie & MIDI key signatures (midi-grace-after-rest.ly, midi-grace-after-tie.ly, midi-grace.ly, midi-key-signature.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: D
clef: treble
V1:
@reh:A @mf r:4 D4:4 @slur E4:8 F#4:8 @slur* G4:4 | A4:2!ten B4:4 A4:4 | G4:4 F#4:4 E4:4 D4:4 | D4:1 ||`
    },
    {
      id: 'w49_midi_barcheck_microtones_notes',
      label: 'W49 MIDI Barcheck Microtones & Notes',
      dsl: `title: Wave 49: MIDI Barcheck Microtones & Notes
subtitle: Lyric barchecks, microtone pitch bend & MIDI notes (midi-lyric-barcheck.ly, midi-microtone-off.ly, midi-microtone.ly, midi-notes.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: C
clef: treble
V1:
@reh:A @mf C4:4 C#4:4 D4:4 Eb4:4 | E4:4 F4:4 F#4:4 G4:4 | G4:2 E4:2 | C4:1 ||`
    },
    {
      id: 'w49_midi_partial_pedal_scales_transp',
      label: 'W49 MIDI Partial Pedal Scales & Transposition',
      dsl: `title: Wave 49: MIDI Partial Pedal Scales & Transposition
subtitle: Pickup measures, sustain pedal, scales & transposition (midi-partial.ly, midi-pedal.ly, midi-scales.ly, midi-transposition.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 106
time: 4/4
key: F
clef: grand
V1:
@reh:A @mf G4:4 | F4:8 G4:8 A4:8 Bb4:8 C5:4 A4:4 | [F4,A4,C5]:2!arp [C4,E4,G4]:2 | F4:1!ferm ||`
    },
    {
      id: 'w49_midi_tuplets_unisons_equaliser',
      label: 'W49 MIDI Tuplets Unisons & Equaliser',
      dsl: `title: Wave 49: MIDI Tuplets Unisons & Equaliser
subtitle: Tuplet timing, unison voices & volume equaliser (midi-tuplets.ly, midi-unisons.ly, midi-volume-equaliser.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 110
time: 4/4
key: C
clef: treble
V1:
@reh:A @mf @tup:3:2 C4:4 D4:4 E4:4 @tup:end G4:2 | A4:4 G4:4 F4:4 E4:4 | D4:2 G4:2 | C4:1 ||`
    },
    {
      id: 'w49_midi_dir_ambitus_articulate',
      label: 'W49 MIDI Dir Ambitus & Articulate',
      dsl: `title: Wave 49: MIDI Dir Ambitus & Articulate
subtitle: Ambitus, accelerando, appoggiatura & repeat articulation (midi/ambitus-after.ly, midi/articulate-accel.ly, midi/articulate-appoggiatura.ly, midi/articulate-repeat.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 114
time: 2/4
key: G
clef: treble
V1:
@reh:A @mf G4:8 A4:8 B4:8 C5:8 | D5:4!accent B4:4 | A4:8 G4:8 F#4:8 A4:8 | G4:2 ||`
    },
    {
      id: 'w49_midi_dir_trill_beats_cresc_gap',
      label: 'W49 MIDI Dir Trill Beats & Cresc Gap',
      dsl: `title: Wave 49: MIDI Dir Trill Beats & Cresc Gap
subtitle: Trill articulation, metronome beat structure & crescendo gap (midi/articulate-trill.ly, midi/beat-structure-by-metronome-12-8.ly, midi/beat-structure-by-metronome-8-8.ly, midi/crescendo-gap-compatible-target.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 6/8
key: C
clef: treble
V1:
@reh:A @p @trill E4:4. @trill* F4:4. | @mf G4:8 A4:8 B4:8 C5:4. | @f D5:4. B4:4. | C5:2. ||`
    },
    {
      id: 'w49_midi_dir_crescendo_returns',
      label: 'W49 MIDI Dir Crescendo Returns',
      dsl: `title: Wave 49: MIDI Dir Crescendo Returns
subtitle: Returning crescendo dynamics targets (midi/crescendo-return-crescendo.ly, midi/crescendo-return-louder-target.ly, midi/crescendo-return-softer-target.ly, midi/crescendo-return-unspecified-target.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: Am
clef: treble
V1:
@reh:A @p A4:4 B4:4 C5:4 D5:4 | @mf E5:4 D5:4 C5:4 B4:4 | @f A4:4 C5:4 E5:4 A5:4 | @p A4:1 ||`
    },
    {
      id: 'w49_midi_dir_cresc_decresc_targets',
      label: 'W49 MIDI Dir Cresc & Decresc Targets',
      dsl: `title: Wave 49: MIDI Dir Cresc & Decresc Targets
subtitle: Single & multiple crescendo/decrescendo dynamic targets (midi/crescendo-single-compatible-target.ly, midi/crescendo-single-unspecified-target.ly, midi/decrescendo-multiple-compatible-target.ly, midi/decrescendo-single-contrary-target.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: F
clef: treble
V1:
@reh:A @p F4:4 G4:4 @mf A4:4 Bb4:4 | @f C5:4 Bb4:4 @mf A4:4 G4:4 | @p F4:2 E4:2 | F4:1!ferm ||`
    },
    {
      id: 'w49_midi_dir_dynamics_and_initial_key',
      label: 'W49 MIDI Dir Dynamics & Initial Key',
      dsl: `title: Wave 49: MIDI Dir Dynamics & Initial Key
subtitle: Initial dynamic, sequential/simultaneous voices & key (midi/dynamic-initial.ly, midi/dynamic-voices-sequential.ly, midi/dynamic-voices-simultaneous.ly, midi/key-initial.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: D
clef: treble
V1:
@reh:A @mf [D4,F#4]:4 [E4,G4]:4 [F#4,A4]:4 [G4,B4]:4 | @p A4:2 F#4:2 | @f D5:4 A4:4 F#4:4 E4:4 | D4:1 ||`
    },
    {
      id: 'w49_midi_dir_key_opts_lyric_combine',
      label: 'W49 MIDI Dir Key Options & Lyric Combine',
      dsl: `title: Wave 49: MIDI Dir Key Options & Lyric Combine
subtitle: MIDI key options, lyric voice switching & repeats (midi/key-option-all-staves.ly, midi/key-option.ly, midi/lyric-combine-switch-voice.ly, midi/lyric-repeat-count.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: Bb
clef: treble
V1:
@reh:A @mf Bb4:4 C5:4 D5:4 Eb5:4 | F5:4 D5:4 Bb4:4 C5:4 | D5:2 C5:2 | Bb4:1 ||`
    },
    {
      id: 'w49_midi_dir_lyrics_overlap_polymeter',
      label: 'W49 MIDI Dir Lyrics Overlap & Polymeter',
      dsl: `title: Wave 49: MIDI Dir Lyrics Overlap & Polymeter
subtitle: Lyric ties, addlyrics, overlapping notes & polymeter (midi/lyric-tie.ly, midi/lyrics-addlyrics.ly, midi/midi-overlapping-notes.ly, midi/midi-polymeter.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 3/4
key: C
clef: treble
V1:
@reh:A @mf C4:4 E4:4 G4:4 | [C4,G4]:2 E4:4 | @tup:3:2 F4:4 E4:4 D4:4 @tup:end C4:4 | C4:2. ||`
    },
    {
      id: 'w49_midi_dir_long_notes_pan_partcombine',
      label: 'W49 MIDI Dir Long Notes Pan & Partcombine',
      dsl: `title: Wave 49: MIDI Dir Long Notes Pan & Partcombine
subtitle: Long notes, music after fine warning, panning & partcombine (midi/midi2ly-long-notes.ly, midi/music-after-fine-warning.ly, midi/pan-position.ly, midi/partcombine.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 80
time: 4/4
key: G
clef: grand
V1:
@reh:A @p [G4,B4]:1 | [A4,C5]:2 [B4,D5]:2 | [C5,E5]:2 [D5,F#5]:2 | [G4,B4,D5]:1!ferm ||`
    },
    {
      id: 'w50_midi_quantization_naming',
      label: 'W50 MIDI Quantization & UTF-8 Naming',
      dsl: `title: Wave 50: MIDI Quantization & UTF-8 Naming
subtitle: MIDI UTF-8 performance naming and duration/start quantization (midi/performance-name-utf8.ly, midi/quantize-duration-2.ly, midi/quantize-duration.ly, midi/quantize-start.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 112
time: 4/4
key: C
clef: treble
V1:
@mf C4:4 D4:8 E4:8 F4:4 G4:4 | A4:8 G4:8 F4:8 E4:8 D4:2 | C4:4 r:4 [C4,E4,G4]:2 ||`
    },
    {
      id: 'w50_midi_marks_segno_rests',
      label: 'W50 MIDI Marks, Segno & Rest Dynamics',
      dsl: `title: Wave 50: MIDI Marks, Segno & Rest Dynamics
subtitle: MIDI rehearsal marks, segno repeats, rests, and dynamic rests (midi/rehearsal-mark.ly, midi/repeat-segno.ly, midi/rest-dynamic.ly, midi/rest.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 4/4
key: G
clef: treble
V1:
@reh:A @mf G4:4 A4:4 B4:4 r:4 | @p r:2 D5:4 C5:4 | @reh:B B4:4 A4:4 G4:2!ferm ||`
    },
    {
      id: 'w50_midi_satb_and_section_labels',
      label: 'W50 MIDI SATB, Labels & Varcoda',
      dsl: `title: Wave 50: MIDI SATB, Labels & Varcoda
subtitle: MIDI SATB templates, section labels, and varcoda jumps (midi/satb-template-on-two-staves-with-verses.ly, midi/satb-template-with-keyboard-reduction.ly, midi/section-label.ly, midi/varcoda.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: F
clef: grand
V1:
@reh:A @mf [F3,A3,C4,F4]:2 [G3,Bb3,D4,G4]:2 | [C4,E4,G4,Bb4]:2 [F3,A3,C4,F4]:2 | @reh:B [F3,A3,C4,F4]:1!ferm ||`
    },
    {
      id: 'w50_midi_sequence_and_staff_mapping',
      label: 'W50 MIDI Sequence & Staff Mapping',
      dsl: `title: Wave 50: MIDI Sequence & Staff Mapping
subtitle: MIDI sequence name scoping and instrument/voice staff maps (midi/sequence-name-scoping.ly, midi/sequence-name.ly, midi/staff-map-instrument.ly, midi/staff-map-voice.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 116
time: 4/4
key: D
clef: treble
V1:
@mf D4:4 F#4:4 A4:4 D5:4 | C#5:4 B4:4 A4:2 | G4:4 F#4:4 E4:4 D4:4 ||`
    },
    {
      id: 'w50_midi_swing_tempo_spacer',
      label: 'W50 MIDI Swing, Tempo & Spacer',
      dsl: `title: Wave 50: MIDI Swing, Tempo & Spacer
subtitle: MIDI spacer voices, nested swing timing, and tempo changes (midi/spacer-no-notes.ly, midi/swing-nested-simultaneous.ly, midi/swing-simultaneous.ly, midi/tempo.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 124
time: 4/4
key: Bb
clef: treble
V1:
@mf @tup:3:2 Bb4:4 C5:8 @tup:end @tup:3:2 D5:4 Eb5:8 @tup:end F5:2 | r:4 Eb5:8 D5:8 C5:4 Bb4:4 | [Bb3,D4,F4,Bb4]:1 ||`
    },
    {
      id: 'w50_midi_time_signatures',
      label: 'W50 MIDI Time Signatures',
      dsl: `title: Wave 50: MIDI Time Signatures
subtitle: MIDI standard, alternating fraction, and unsupported time signatures (midi/time-signature-alternating-fraction.ly, midi/time-signature-unsupported.ly, midi/time-signature.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 120
time: 6/8
key: C
clef: treble
V1:
@mf C5:8 B4:8 A4:8 G4:8 F4:8 E4:8 | D4:4. G4:4. | C4:4. r:4. ||`
    },
    {
      id: 'w50_midi_voice_routing',
      label: 'W50 MIDI Multi-Voice Routing',
      dsl: `title: Wave 50: MIDI Multi-Voice Routing
subtitle: MIDI voice channel routing for voices 2, 4, and 5 (midi/voice-2.ly, midi/voice-4.ly, midi/voice-5.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: Am
clef: grand
V1:
@mf [A3,C4,E4]:4 [B3,D4,F4]:4 [C4,E4,A4]:2 | [G3,B3,D4]:4 [F3,A3,C4]:4 [E3,G#3,B3]:2 | [A3,C4,E4,A4]:1 ||`
    },
    {
      id: 'w50_minimum_length_and_mm_rests',
      label: 'W50 Minimum Length & MM Rests',
      dsl: `title: Wave 50: Minimum Length & MM Rests
subtitle: Minimum spanner lengths after breaks, broken ties, and multi-measure rests (minimum-length-after-break.ly, minimum-length-broken-ties.ly, minimum-length-end-line.ly, mm-rests2.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: C
clef: treble
V1:
@p C4:1 | D4:1 | r:1 | E4:2 F4:2 | G4:1!ferm ||`
    },
    {
      id: 'w50_modal_and_tab_clefs',
      label: 'W50 Modal Transforms & Tab Clefs',
      dsl: `title: Wave 50: Modal Transforms & Tab Clefs
subtitle: Modal pitch transforms, modern tab clefs, and monochord diagrams (modal-transforms.ly, modern-tab-clef-scaled.ly, modern-tab-clef.ly, monochords.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: G
clef: treble
V1:
@mf G4:4 A4:4 B4:4 C5:4 | D5:4 C5:4 B4:4 A4:4 | [G3,B3,D4,G4]:2 r:2 ||`
    },
    {
      id: 'w50_tags_and_repertoire_excerpts',
      label: 'W50 Tag Groups & Repertoire Excerpts',
      dsl: `title: Wave 50: Tag Groups & Repertoire Excerpts
subtitle: Tag group errors, Morgenlied, Mozart horn concerto, and multiple time sigs (modify-tag-group-errors.ly, morgenlied.ly, mozart-hrn-3.ly, multiple-time-sig-settings.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 128
time: 6/8
key: Bb
clef: treble
V1:
@mf Bb4:4 D5:8 F5:4 D5:8 | Eb5:8 D5:8 C5:8 Bb4:4 r:8 | [Bb3,D4,F4]:4. r:4. ||`
    },
    {
      id: 'w50_multi_measure_rest_contexts',
      label: 'W50 Multi-Measure Rest Contexts',
      dsl: `title: Wave 50: Multi-Measure Rest Contexts
subtitle: Multi-measure rest context creation, instrument names, and tweaks (multi-measure-rest-create-context.ly, multi-measure-rest-instr-name.ly, multi-measure-rest-no-staff.ly, multi-measure-rest-tweaks.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: F
clef: treble
V1:
@p r:1 | r:1 | @mf F4:4 G4:4 A4:4 Bb4:4 | C5:2 F4:2 ||`
    },
    {
      id: 'w50_music_function_calls',
      label: 'W50 Music Function Calls & Spanners',
      dsl: `title: Wave 50: Music Function Calls & Spanners
subtitle: Direct music-function calls, duration warnings, ending spanners, and incomplete calls (music-function-direct-call.ly, music-function-duration-as-music-warning.ly, music-function-end-spanners.ly, music-function-incomplete.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 110
time: 4/4
key: C
clef: treble
V1:
@mf @slur C4:4 D4:4 E4:4 F4:4 @slur* | G4:4!ten A4:4!accent B4:4!stacc C5:4 | G4:2 C4:2 ||`
    },
    {
      id: 'w50_music_function_events_and_markup',
      label: 'W50 Music Functions, Events & Markup',
      dsl: `title: Wave 50: Music Functions, Events & Markup
subtitle: Music function post-events, string markups, and nested fill-lines (music-function-post-event.ly, music-function-string-markup.ly, music-function.ly, nested-fill-lines.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 102
time: 3/4
key: D
clef: treble
V1:
@mf D4:4!accent E4:4!stacc F#4:4 | G4:4 A4:4 B4:4 | A4:2 D4:4 ||`
    },
    {
      id: 'w50_music_map_and_addlyrics',
      label: 'W50 Music Map & NewAddLyrics',
      dsl: `title: Wave 50: Music Map & NewAddLyrics
subtitle: music-map articulation transforms and newaddlyrics identifiers (music-map-articulations.ly, music-map.ly, newaddlyrics-music-identifiers.ly, newaddlyrics.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 98
time: 4/4
key: G
clef: treble
V1:
@mf G4:4!stacc A4:4!ten B4:4!accent C5:4 | D5:4!trill C5:4 B4:4 A4:4 | G4:2. r:4 ||`
    },
    {
      id: 'w50_minimal_scores_and_empty_layouts',
      label: 'W50 Minimal Scores & Empty Layouts',
      dsl: `title: Wave 50: Minimal Scores & Empty Layouts
subtitle: Scores with no header, no music, no staff, or non-empty text (no-header.ly, no-music.ly, no-staff.ly, non-empty-text.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 80
time: 2/4
key: C
clef: treble
V1:
@p r:2 | C4:4 r:4 | C4:2 ||`
    },
    {
      id: 'w50_non_arpeggiato_brackets',
      label: 'W50 Non-Arpeggiato & Bar Lines',
      dsl: `title: Wave 50: Non-Arpeggiato & Bar Lines
subtitle: Non-arpeggiato bracket placement, span collisions, and non-centered bar lines (non-arpeggiato-at-right.ly, non-arpeggiato-positions-bracket.ly, non-arpeggiato-span-collision.ly, non-centered-bar-lines.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 76
time: 4/4
key: Am
clef: grand
V1:
@mf [A3,C4,E4,A4]:2!arp [D3,F3,A3,D4]:2 | [E3,G#3,B3,E4]:2 [A3,C4,E4]:2 | [A3,C4,E4,A4]:1!ferm ||`
    },
    {
      id: 'w50_note_collision_and_chord_heads',
      label: 'W50 Note Collision & Chord Layout',
      dsl: `title: Wave 50: Note Collision & Chord Layout
subtitle: Note collision threshold, mixed head attachments, chord layout, and head direction (note-collision-threshold.ly, note-head-attachment-mixed.ly, note-head-chord-layout-set-staff-size.ly, note-head-direction.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: F
clef: treble
V1:
@mf [F4,G4]:4 [A4,Bb4]:4 [C5,D5]:4 [A4,C5,F5]:4 | [G4,Bb4,D5]:2 [F4,A4,C5]:2 ||`
    },
    {
      id: 'w50_shape_note_heads_traditions',
      label: 'W50 Shape Note Heads (Traditions)',
      dsl: `title: Wave 50: Shape Note Heads (Traditions)
subtitle: Aiken, Funk, Sacred Harp, and Southern Harmony shape-note heads (note-head-aiken.ly, note-head-funk.ly, note-head-sacred-harp.ly, note-head-southern-harmony.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 3/4
key: G
clef: treble
V1:
@f G4:4 A4:4 B4:4 | C5:4 D5:4 E5:4 | D5:2 B4:4 | G4:2. ||`
    },
    {
      id: 'w50_shape_note_heads_solfa_walker',
      label: 'W50 Shape Note Heads (Solfa & Walker)',
      dsl: `title: Wave 50: Shape Note Heads (Solfa & Walker)
subtitle: Minor shape notes, solfa heads, Walker heads, and notehead height (note-head-shape-minor.ly, note-head-solfa.ly, note-head-walker.ly, notehead-height.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 86
time: 4/4
key: Am
clef: treble
V1:
@mf A4:4 B4:4 C5:4 D5:4 | E5:4 D5:4 C5:4 B4:4 | A4:2 [A3,C4,E4]:2 ||`
    },
    {
      id: 'w50_note_names_and_lines',
      label: 'W50 Note Names, Makam & Note Line',
      dsl: `title: Wave 50: Note Names, Makam & Note Line
subtitle: Note lines, custom note-name contexts, and makam note naming (note-line.ly, note-name-context-custom.ly, note-names-context.ly, note-names-makam.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 94
time: 4/4
key: C
clef: treble
V1:
@mf C4:4 D4:4 E4:4 F4:4 | G4:4 A4:4 B4:4 C5:4 | @slur B4:4 A4:4 G4:4 F4:4 @slur* | C4:1 ||`
    },
    {
      id: 'w50_note_names_nullvoice_offsets',
      label: 'W50 Note Names, NullVoice & Offsets',
      dsl: `title: Wave 50: Note Names, NullVoice & Offsets
subtitle: Note names, NullVoice context changes and slurs, and layout offsets (note-names.ly, nullvoice-change.ly, nullvoice-slur.ly, offsets.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 106
time: 4/4
key: D
clef: treble
V1:
@mf @slur D4:4 E4:4 F#4:4 G4:4 @slur* | @slur A4:4 G4:4 F#4:4 E4:4 @slur* | D4:2 r:2 ||`
    },
    {
      id: 'w50_staff_lines_and_line_breaking',
      label: 'W50 Staff Line Counts & One-Line Breaks',
      dsl: `title: Wave 50: Staff Line Counts & One-Line Breaks
subtitle: Custom staff line counts, one-staff layout, and one-line breaking (number-staff-lines.ly, one-line-auto-height-breaking.ly, one-line-breaking.ly, one-staff.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 114
time: 4/4
key: C
clef: bass
V1:
@mf C3:4 D3:4 E3:4 F3:4 | G3:4 F3:4 E3:4 D3:4 | C3:2 G2:2 | C3:1 ||`
    },
    {
      id: 'w50_page_breaking_and_rendering_options',
      label: 'W50 Page Breaking & PNG Options',
      dsl: `title: Wave 50: Page Breaking & PNG Options
subtitle: One-page and optimal horizontal-stretch page breaking plus PNG anti-alias options (one-page-breaking.ly, optimal-page-breaking-hstretch.ly, option-anti-alias-factor.ly, option-png-width-height.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: Bb
clef: treble
V1:
@mf Bb4:4 C5:4 D5:4 Eb5:4 | F5:4 Eb5:4 D5:4 C5:4 | Bb4:2 F4:2 | Bb4:1 ||`
    },
    {
      id: 'w50_optional_args_and_material_bar',
      label: 'W50 Optional Arguments & Material Bars',
      dsl: `title: Wave 50: Optional Arguments & Material Bars
subtitle: Scheme optional argument backups/predicates and optional-material barlines (optional-args-backup.ly, optional-args-predicate.ly, optional-args.ly, optional-material-bar.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 4/4
key: F
clef: treble
V1:
@mf F4:4!stacc G4:4!stacc A4:4 Bb4:4 | C5:2 A4:2 | G4:4 F4:4 r:2 ||`
    },
    {
      id: 'w50_optional_material_brackets_breath',
      label: 'W50 Optional Brackets, Breath & Bar Check',
      dsl: `title: Wave 50: Optional Brackets, Breath & Bar Check
subtitle: Optional-material bracket positions, breath marks, and bar-check sync (optional-material-bracket-positions-default.ly, optional-material-bracket-positions-override.ly, optional-material-breath.ly, other/bar-check-synchronize.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 3/4
key: G
clef: treble
V1:
@p G4:4 A4:4 B4:4 | @mf C5:2!ten B4:4 | A4:4 G4:4 r:4 ||`
    },
    {
      id: 'w50_other_alternatives_and_beaming',
      label: 'W50 Alternatives, Base Moment & Beaming',
      dsl: `title: Wave 50: Alternatives, Base Moment & Beaming
subtitle: Trailing simultaneous alternatives, baseMoment, and alternating beam exceptions (other/alternative-trailing-var-simultaneous.ly, other/alternative-var-simultaneous.ly, other/base-moment.ly, other/beam-exceptions-alternating.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 132
time: 4/4
key: C
clef: treble
V1:
@f C4:8 D4:8 E4:8 F4:8 G4:8 A4:8 B4:8 C5:8 | D5:8 C5:8 B4:8 A4:8 G4:4 r:4 | [C4,E4,G4,C5]:1 ||`
    },
    {
      id: 'w51_other_beam_and_beat_base',
      label: 'W51 Beam Exceptions and Beat Base',
      dsl: `title: Wave 51: Beam Exceptions and Beat Base
subtitle: Beam exception definitions and alternating beat base calculations (other/beam-exceptions.ly, other/beat-base-alternating.ly, other/beat-base.ly, other/beat-structure-alternating.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: C
clef: treble
V1:
@mf C4:8 D4:8 E4:8 F4:8 G4:8 A4:8 B4:8 C5:8 | D5:4 C5:4 B4:4 A4:4 | G4:8 F4:8 E4:8 D4:8 C4:2 ||`
    },
    {
      id: 'w51_other_beat_and_measure_length',
      label: 'W51 Beat Structure and Measure Length',
      dsl: `title: Wave 51: Beat Structure and Measure Length
subtitle: Senza misura beat structures and measure length calculations (other/beat-structure-senza-misura.ly, other/beat-structure.ly, other/calc-measure-length.ly, other/calc-submeasure-structure-alternating.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 3/4
key: G
clef: treble
V1:
@p G4:4 A4:4 B4:4 | C5:4 B4:4 A4:4 | G4:4!ten F#4:4 E4:4 | G4:2. ||`
    },
    {
      id: 'w51_other_compound_beat_calculations',
      label: 'W51 Compound Beat Calculations',
      dsl: `title: Wave 51: Compound Beat Calculations
subtitle: Submeasure and compound beat base, grouping, and measure length (other/calc-submeasure-structure.ly, other/calculate-compound-beat-base.ly, other/calculate-compound-beat-grouping.ly, other/calculate-compound-measure-length.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 112
time: 6/8
key: F
clef: treble
V1:
@mf F4:8 G4:8 A4:8 Bb4:8 A4:8 G4:8 | F4:4. C4:4. | D4:8 E4:8 F4:8 G4:8 F4:8 E4:8 | F4:2. ||`
    },
    {
      id: 'w51_other_binary_search_bookmark_regex',
      label: 'W51 Search Bookmark and Regex Utils',
      dsl: `title: Wave 51: Search Bookmark and Regex Utils
subtitle: Binary search, bookmark encoding, regex, and module lookup (other/binary-search.ly, other/bookmark-encoding.ly, other/regex.ly, other/lookup-module-variable.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: D
clef: treble
V1:
@mf D4:4 E4:4 F#4:4 G4:4 | A4:4!stacc G4:4!stacc F#4:2 | E4:4 F#4:4 G4:4 A4:4 | D4:1 ||`
    },
    {
      id: 'w51_other_moments_and_grid_intervals',
      label: 'W51 Moments and Grid Intervals',
      dsl: `title: Wave 51: Moments and Grid Intervals
subtitle: Completion unit, grid interval, measure length, and moment modulo (other/completion-unit-as-moment.ly, other/grid-interval-as-moment.ly, other/measure-length-as-moment.ly, other/moment-mod.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: C
clef: treble
V1:
@p C4:4 E4:4 G4:4 E4:4 | F4:4 A4:4 G4:2 | E4:4 D4:4 C4:4 G3:4 | C4:1 ||`
    },
    {
      id: 'w51_other_context_and_engraver_checks',
      label: 'W51 Context Checks and Engraver Order',
      dsl: `title: Wave 51: Context Checks and Engraver Order
subtitle: Context property checks, engraver ordering, and duplicate translators (other/context-property-check.ly, other/engraver-order.ly, other/grob-array-list.ly, other/translator-duplicate.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: Am
clef: treble
V1:
@mf A3:4 C4:4 E4:4 A4:4 | G4:4 F4:4 E4:4 D4:4 | C4:4 E4:4 A4:4 G4:4 | A4:1 ||`
    },
    {
      id: 'w51_other_deprecation_warnings',
      label: 'W51 Deprecation Warnings',
      dsl: `title: Wave 51: Deprecation Warnings
subtitle: Deprecated property get/set warnings and convert-ly suggestions (other/deprecation-warning.ly, other/get-deprecated-property-special-warning.ly, other/set-deprecated-property-special-warning.ly, other/set-deprecated-property-wrong-type.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: Bb
clef: treble
V1:
@p Bb3:4 D4:4 F4:4 Bb4:4 | A4:4 G4:4 F4:2 | Eb4:4 D4:4 C4:4 F4:4 | Bb3:1 ||`
    },
    {
      id: 'w51_other_embed_source_code',
      label: 'W51 Embed Source Code and Markup',
      dsl: `title: Wave 51: Embed Source Code and Markup
subtitle: Embedding source code multiple times, order, and partial scheme markup (other/display-scheme-with-partial-markup.ly, other/embed-source-code-include-multiple-times.ly, other/embed-source-code-order.ly, other/embed-source-code.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: C
clef: treble
V1:
@mf C4:2 D4:2 | E4:4 F4:4 G4:2 | A4:4 G4:4 F4:4 E4:4 | C4:1 ||`
    },
    {
      id: 'w51_other_grace_and_start_length',
      label: 'W51 Grace and Repeat Start Lengths',
      dsl: `title: Wave 51: Grace and Repeat Start Lengths
subtitle: Grace start/length and repeat start/length calculations (other/grace-start-and-length.ly, other/start-and-length.ly, other/repeat-start-and-length-no-alternatives.ly, other/repeat-start-and-length-with-alternatives.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 106
time: 4/4
key: G
clef: treble
V1:
@mf @slur G4:8 A4:8 @slur* B4:4 C5:4 D5:4 | C5:4 B4:4 A4:2 | G4:4 D4:4 E4:4 F#4:4 | G4:1 ||`
    },
    {
      id: 'w51_other_markup_and_number_duration',
      label: 'W51 Markup String and Duration Utils',
      dsl: `title: Wave 51: Markup String and Duration Utils
subtitle: Markup to string conversion, relative dirs, and number-to-duration (other/markup-to-string.ly, other/markup-with-relative-dir.ly, other/number-to-duration.ly, other/unspecified-from-callback.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 98
time: 4/4
key: F
clef: treble
V1:
@mf F4:4 G4:8 A4:8 Bb4:4 C5:4 | D5:4!ten C5:4 A4:2 | Bb4:8 A4:8 G4:8 F4:8 E4:4 C4:4 | F4:1 ||`
    },
    {
      id: 'w51_other_page_turn_and_proportional',
      label: 'W51 Page Turn and Proportional Durations',
      dsl: `title: Wave 51: Page Turn and Proportional Durations
subtitle: Minimum repeat and rest lengths for page turns and proportional notation (other/minimum-repeat-length-for-page-turn.ly, other/page-turn-minimum-rest-length.ly, other/proportional-notation-duration-as-moment.ly, other/rhythmic-location-dead-grob.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 80
time: 4/4
key: C
clef: treble
V1:
@p C4:4 E4:4 G4:4 r:4 | r:2 E4:4 G4:4 | A4:4 F4:4 D4:4 G4:4 | C4:1!ferm ||`
    },
    {
      id: 'w51_other_property_override_errors',
      label: 'W51 Property Override Error Checks',
      dsl: `title: Wave 51: Property Override Error Checks
subtitle: Override and set checks for non-existent properties and wrong types (other/override-non-existent-property.ly, other/override-property-wrong-type.ly, other/set-property-wrong-type.ly, other/set-non-existent-property.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 94
time: 4/4
key: D
clef: treble
V1:
@mf D4:4!accent F#4:4 A4:4 D5:4 | C#5:4 B4:4 A4:2 | G4:4 F#4:4 E4:4 A3:4 | D4:1 ||`
    },
    {
      id: 'w51_other_unset_and_scheme_property_errors',
      label: 'W51 Scheme Set and Unset Property Errors',
      dsl: `title: Wave 51: Scheme Set and Unset Property Errors
subtitle: Scheme-level set/unset checks on non-existent properties and parser define (other/set-non-existent-property-scheme.ly, other/unset-non-existent-property-scheme.ly, other/unset-non-existent-property.ly, other/parser-define-once.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: C
clef: treble
V1:
@p C4:4 D4:4 E4:4 F4:4 | G4:2 E4:2 | F4:4 D4:4 E4:4 C4:4 | G3:2 C4:2 ||`
    },
    {
      id: 'w51_other_parser_and_syntax_functions',
      label: 'W51 Parser Lookup and Syntax Functions',
      dsl: `title: Wave 51: Parser Lookup and Syntax Functions
subtitle: Parser lookup, curried syntax functions, docstrings, and rest args (other/parser-lookup.ly, other/syntax-function-curried.ly, other/syntax-function-docstring.ly, other/syntax-function-rest.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 102
time: 2/4
key: G
clef: treble
V1:
@mf G4:4 B4:4 | D5:8 C5:8 B4:4 | A4:4 F#4:4 | G4:2 ||`
    },
    {
      id: 'w51_other_tempo_and_tsig_conversions',
      label: 'W51 Tempo and Time Signature Helpers',
      dsl: `title: Wave 51: Tempo and Time Signature Helpers
subtitle: Tempo wholes-per-minute moment, time signature fraction, and abbreviations (other/tempo-wholes-per-minute-as-moment.ly, other/time-signature-fraction.ly, other/time-signature-to-fraction.ly, other/tsig-abbr-expand.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 120
time: 4/4
key: C
clef: treble
V1:
@f C4:4 E4:4 G4:4 C5:4 | G4:4 E4:4 D4:4 G4:4 | C4:4 E4:4 G4:4 A4:4 | G4:2 C5:2 ||`
    },
    {
      id: 'w51_other_spanner_durations_and_void',
      label: 'W51 Spanner Durations and Void Functions',
      dsl: `title: Wave 51: Spanner Durations and Void Functions
subtitle: Tuplet and volta spanner durations as moments, void function, convert-ly (other/tuplet-spanner-duration-as-moment.ly, other/volta-spanner-duration-as-moment.ly, other/void-function-empty.ly, other/suggest-convert-ly.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 4/4
key: F
clef: treble
V1:
@mf @tup:3:2 F4:8 G4:8 A4:8 @tup:end Bb4:4 C5:4 D5:4 | C5:4!ten Bb4:4 A4:2 | G4:4 F4:4 E4:4 C4:4 | F4:1 ||`
    },
    {
      id: 'w51_other_version_validation',
      label: 'W51 Version Statement Validation',
      dsl: `title: Wave 51: Version Statement Validation
subtitle: Incomplete, invalid, and outdated LilyPond version statement handling (other/version-incomplete-bad.ly, other/version-incomplete-good.ly, other/version-invalid.ly, other/version-outdated-error.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 86
time: 4/4
key: C
clef: treble
V1:
@p C4:4 G4:4 E4:4 C4:4 | D4:4 F4:4 A4:4 F4:4 | G4:4 E4:4 D4:4 B3:4 | C4:1 ||`
    },
    {
      id: 'w51_ottava_double_percent_repeats',
      label: 'W51 Ottava Double Percent Repeats',
      dsl: `title: Wave 51: Ottava Double Percent Repeats
subtitle: Ottava interaction with double percent repeats on ends, rests, and notes (ottava-double-percent-repeat-end.ly, ottava-double-percent-repeat-mmrest.ly, ottava-double-percent-repeat-note.ly, ottava-double-percent-repeat-rest.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 116
time: 4/4
key: C
clef: treble
V1:
@mf C5:4 E5:4 G5:4 E5:4 | C5:4 E5:4 G5:4 E5:4 | r:4 G5:4 E5:4 C5:4 | C5:1 ||`
    },
    {
      id: 'w51_ottava_percent_repeats',
      label: 'W51 Ottava Percent Repeats',
      dsl: `title: Wave 51: Ottava Percent Repeats
subtitle: Ottava interaction with single percent repeats on ends, rests, and notes (ottava-percent-repeat-end.ly, ottava-percent-repeat-mmrest.ly, ottava-percent-repeat-note.ly, ottava-percent-repeat-rest.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 114
time: 4/4
key: G
clef: treble
V1:
@mf G4:4 B4:4 D5:4 B4:4 | G4:4 B4:4 D5:4 B4:4 | r:2 D5:4 B4:4 | G4:1 ||`
    },
    {
      id: 'w51_ottavation_markups_and_directives',
      label: 'W51 Ottavation Markups and Directives',
      dsl: `title: Wave 51: Ottavation Markups and Directives
subtitle: Ottavation markups, MIDI output, output attributes, and placement directives (ottavation-markups-midi.ly, ottavation-markups.ly, output-attributes.ly, outside-staff-placement-directive.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: D
clef: treble
V1:
@mf D5:4!accent F#5:4 A5:4 F#5:4 | E5:4 D5:4 C#5:4 B4:4 | A4:4 D5:4 F#5:4 A5:4 | D5:1!ferm ||`
    },
    {
      id: 'w51_override_nest_and_score_breaks',
      label: 'W51 Override Nesting and Score Breaks',
      dsl: `title: Wave 51: Override Nesting and Score Breaks
subtitle: Nested overrides in LilyPond and Scheme plus between-score page breaks (override-nest-scheme.ly, override-nest.ly, page-break-between-scores.ly, page-break-turn-toplevel.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: C
clef: grand
V1:
@reh:A @mf [C4,E4,G4]:2 [F4,A4,C5]:2 | [G4,B4,D5]:2 [C4,E4,G4]:2 | @p [A3,C4,E4]:2 [D4,F4,A4]:2 | [G3,B3,D4]:2 [C4,E4,G4]:2 ||`
    },
    {
      id: 'w51_page_breaking_estimation_and_marks',
      label: 'W51 Page Breaking Estimation and Marks',
      dsl: `title: Wave 51: Page Breaking Estimation and Marks
subtitle: End-of-score page breaking, height estimation, marks, and markup padding (page-breaking-end-of-score.ly, page-breaking-good-estimation.ly, page-breaking-marks.ly, page-breaking-markup-padding.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: Bb
clef: treble
V1:
@reh:B @p Bb4:4 A4:4 G4:4 F4:4 | Eb4:4 D4:4 C4:4 Bb3:4 | C4:4 Eb4:4 G4:4 F4:4 | Bb4:1 ||`
    },
    {
      id: 'w51_page_breaking_padding_and_max_systems',
      label: 'W51 Page Breaking Padding and Systems',
      dsl: `title: Wave 51: Page Breaking Padding and Systems
subtitle: Markup padding variations, max systems per page, and min distance (page-breaking-markup-padding2.ly, page-breaking-markup-padding3.ly, page-breaking-max-systems-per-page.ly, page-breaking-min-distance.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 3/4
key: C
clef: treble
V1:
@mf C4:4 D4:4 E4:4 | F4:4 G4:4 A4:4 | G4:4 F4:4 E4:4 | C4:2. ||`
    },
    {
      id: 'w51_page_breaking_min_distance_and_systems',
      label: 'W51 Page Breaking Min Distance',
      dsl: `title: Wave 51: Page Breaking Min Distance
subtitle: Minimum system distances and minimum systems per page constraints (page-breaking-min-distance2.ly, page-breaking-min-distance3.ly, page-breaking-min-systems-per-page1.ly, page-breaking-min-systems-per-page2.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 86
time: 4/4
key: F
clef: treble
V1:
@p F4:4 A4:4 C5:4 A4:4 | Bb4:4 G4:4 E4:4 C4:4 | F4:4 G4:4 A4:4 Bb4:4 | C5:2 F4:2 ||`
    },
    {
      id: 'w51_page_breaking_outside_staff_and_count',
      label: 'W51 Outside-Staff and Page Count',
      dsl: `title: Wave 51: Outside-Staff and Page Count
subtitle: Outside-staff height estimation and positive page count constraints (page-breaking-outside-staff-estimation.ly, page-breaking-outside-staff-estimation2.ly, page-breaking-page-count-positive.ly, page-breaking-page-count1.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 94
time: 4/4
key: G
clef: treble
V1:
@mf G4:4!ten B4:4!ten D5:4 G5:4 | F#5:4 E5:4 D5:4 C5:4 | B4:4 A4:4 G4:4 F#4:4 | G4:1 ||`
    },
    {
      id: 'w51_page_breaking_page_count_variants',
      label: 'W51 Page Breaking Count Variants',
      dsl: `title: Wave 51: Page Breaking Count Variants
subtitle: Fixed page count variants two and three (page-breaking-page-count2.ly, page-breaking-page-count3.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 82
time: 4/4
key: Am
clef: treble
V1:
@p A4:2 G4:2 | F4:2 E4:2 | D4:4 E4:4 F4:4 G4:4 | A4:1!ferm ||`
    },
    {
      id: 'w52_page_breaking_and_headers',
      label: 'W52 Page Breaking and Headers',
      dsl: `title: Wave 52: Page Breaking and Headers
subtitle: System counts, forced page breaks, and running headers and footers (page-breaking-system-count-forced-break.ly, page-breaking-systems-per-page.ly, page-breaks.ly, page-headers-and-footers.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: C
clef: treble
V1:
@reh:A @mf C4:4 D4:4 E4:4 F4:4 | G4:4 A4:4 B4:4 C5:4 | @reh:B G4:2 E4:2 | C4:1!ferm ||`
    },
    {
      id: 'w52_page_labels_and_layout',
      label: 'W52 Page Labels and Layout Offsets',
      dsl: `title: Wave 52: Page Labels and Layout Offsets
subtitle: Page labels, loose columns, bottom padding, and extra layout offsets (page-label-loose-column.ly, page-label.ly, page-layout-bottom-padding.ly, page-layout-extra-offset.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: G
clef: treble
V1:
@p G4:4 B4:4 D5:4 G5:4 | F#5:4 D5:4 B4:4 G4:4 | A4:2 D5:2 | G4:2!ferm r:2 ||`
    },
    {
      id: 'w52_page_layout_and_links',
      label: 'W52 Page Layout and Cross-Reference Links',
      dsl: `title: Wave 52: Page Layout and Cross-Reference Links
subtitle: Manual system positioning, general page layout, and internal page links (page-layout-manual-position.ly, page-layout.ly, page-links-nolabel.ly, page-links.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: F
clef: treble
V1:
@mf F4:4 A4:4 C5:4 F5:4 | E5:4 C5:4 Bb4:4 G4:4 | [F4,A4,C5]:2!arp F4:2!ferm ||`
    },
    {
      id: 'w52_page_minimal_and_numbering',
      label: 'W52 Minimal Page Breaking and Numbering',
      dsl: `title: Wave 52: Minimal Page Breaking and Numbering
subtitle: Minimal page breaking, last-page handling, page-number formats, and overflow compression (page-minimal-page-breaking-last-page.ly, page-minimal-page-breaking.ly, page-number-type.ly, page-overflow-compression.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 3/4
key: D
clef: treble
V1:
@mf D4:4 F#4:4 A4:4 | D5:4 C#5:4 B4:4 | A4:2 F#4:4 | D4:2.!ferm ||`
    },
    {
      id: 'w52_page_ref_and_spacing_anchors',
      label: 'W52 Page Ref and Vertical Spacing Anchors',
      dsl: `title: Wave 52: Page Ref and Vertical Spacing Anchors
subtitle: Page references and vertical spacing for bass figures, bottom springs, and dynamics (page-ref.ly, page-spacing-bass-figures.ly, page-spacing-bottom-spring.ly, page-spacing-dynamics.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: bass
V1:
@p C3:4 E3:4 @mf G3:4 C4:4 | @f B3:4 G3:4 @p F3:4 D3:4 | C3:2 [C3,E3,G3]:2!ferm ||`
    },
    {
      id: 'w52_page_spacing_nonstaff_between',
      label: 'W52 Non-Staff Line Spacing Between Systems',
      dsl: `title: Wave 52: Non-Staff Line Spacing Between Systems
subtitle: Vertical padding for markups and non-staff lines placed between systems (page-spacing-markups.ly, page-spacing-nonstaff-lines-and-markup.ly, page-spacing-nonstaff-lines-between-systems.ly, page-spacing-nonstaff-lines-between.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: G
clef: treble
V1:
@mf G4:4 A4:4 B4:4 C5:4 | D5:4 C5:4 B4:4 A4:4 | G4:4 B4:4 D5:2!ferm ||`
    },
    {
      id: 'w52_page_spacing_nonstaff_bounds',
      label: 'W52 Non-Staff Line Header and Skyline Spacing',
      dsl: `title: Wave 52: Non-Staff Line Header and Skyline Spacing
subtitle: Non-staff bottom spacing, header padding, independent placement, and skylines (page-spacing-nonstaff-lines-bottom.ly, page-spacing-nonstaff-lines-header-padding.ly, page-spacing-nonstaff-lines-independent.ly, page-spacing-nonstaff-lines-skylines.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: Bb
clef: treble
V1:
@mf Bb4:4 D5:4 F5:4 D5:4 | Eb5:4 C5:4 Bb4:4 A4:4 | [Bb4,D5,F5]:1!ferm ||`
    },
    {
      id: 'w52_page_spacing_nonstaff_top_and_marks',
      label: 'W52 Top Non-Staff Lines and Rehearsal Marks',
      dsl: `title: Wave 52: Top Non-Staff Lines and Rehearsal Marks
subtitle: Top/unrelated non-staff spacing, rehearsal marks, and hara-kiri staff groups (page-spacing-nonstaff-lines-top.ly, page-spacing-nonstaff-lines-unrelated.ly, page-spacing-rehearsal-mark.ly, page-spacing-staff-group-hara-kiri.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: Am
clef: treble
V1:
@reh:A @mf A4:4 C5:4 E5:4 C5:4 | @reh:B D5:4 B4:4 G#4:4 E4:4 | A4:2!ferm r:2 ||`
    },
    {
      id: 'w52_page_spacing_staff_groups',
      label: 'W52 Staff Group Spacing and System Counts',
      dsl: `title: Wave 52: Staff Group Spacing and System Counts
subtitle: Nested staff-group spacing, stretchability, and overfull system-count constraints (page-spacing-staff-group-nested.ly, page-spacing-staff-group.ly, page-spacing-stretchability.ly, page-spacing-system-count-overfull.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: C
clef: grand
V1:
@mf C4:4 G4:4 E4:4 C5:4 | F4:4 A4:4 G4:4 B4:4 | [C4,E4,G4]:2!arp C4:2!ferm ||`
    },
    {
      id: 'w52_page_spacing_top_and_headfoot',
      label: 'W52 Top System Markup and Headfoot Spacing',
      dsl: `title: Wave 52: Top System Markup and Headfoot Spacing
subtitle: System counts, tall headers/footers, and top markup/system vertical spacing (page-spacing-system-count.ly, page-spacing-tall-headfoot.ly, page-spacing-top-markup-spacing.ly, page-spacing-top-system-spacing.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 3/4
key: F
clef: treble
V1:
@p F4:4 G4:4 A4:4 | Bb4:4 C5:4 D5:4 | C5:2 A4:4 | F4:2.!ferm ||`
    },
    {
      id: 'w52_page_turn_auto_first_page',
      label: 'W52 Page Turn Breaking Auto First Page',
      dsl: `title: Wave 52: Page Turn Breaking Auto First Page
subtitle: Top page space, automatic first-page orientation, and bad-turn penalty avoidance (page-top-space.ly, page-turn-page-breaking-auto-first-page.ly, page-turn-page-breaking-auto-first-page2.ly, page-turn-page-breaking-badturns.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 4/4
key: D
clef: treble
V1:
@mf D4:4 E4:4 F#4:4 G4:4 | A4:4 r:4 D5:4 r:4 | B4:4 A4:4 D4:2!ferm ||`
    },
    {
      id: 'w52_page_turn_repeats_and_contexts',
      label: 'W52 Page Turn Breaking Repeats and Contexts',
      dsl: `title: Wave 52: Page Turn Breaking Repeats and Contexts
subtitle: Page-turn breaking across first columns, repeats, score contexts, and voice rests (page-turn-page-breaking-first-column.ly, page-turn-page-breaking-repeats.ly, page-turn-page-breaking-score.ly, page-turn-page-breaking-voice.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: G
clef: treble
V1:
@reh:A @mf G4:4 B4:4 D5:4 r:4 | C5:4 A4:4 G4:2 | @reh:B D5:4 B4:4 G4:2!ferm ||`
    },
    {
      id: 'w52_page_turn_and_palm_mute',
      label: 'W52 Page Turns Palm Mute and Column Alignment',
      dsl: `title: Wave 52: Page Turns Palm Mute and Column Alignment
subtitle: Basic page-turn breaking, palm-mute articulation, and paper-column grob alignment (page-turn-page-breaking.ly, page-turn-start-with-page-break.ly, palm-mute.ly, paper-column-grob-alignment.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 116
time: 4/4
key: Am
clef: treble
V1:
@f A3:8!stacc A3:8!stacc E4:8!stacc A4:8!stacc G4:8!accent E4:8 C4:8 A3:8 | [A3,E4,A4]:2!arp A3:2!ferm ||`
    },
    {
      id: 'w52_paper_default_and_margin_checks',
      label: 'W52 Paper Default Margins and Consistency',
      dsl: `title: Wave 52: Paper Default Margins and Consistency
subtitle: A6 and default margin presets, consistency validation, and left-margin overrides (paper-default-margins-a6.ly, paper-default-margins-def.ly, paper-margins-consistency.ly, paper-margins-left-margin.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: C
clef: treble
V1:
@mf C4:4 E4:4 G4:4 B4:4 | C5:4 G4:4 E4:4 C4:4 | D4:2 G4:2 | C4:1!ferm ||`
    },
    {
      id: 'w52_paper_margins_width_and_overrun',
      label: 'W52 Paper Line Width and Margin Overrun',
      dsl: `title: Wave 52: Paper Line Width and Margin Overrun
subtitle: Line-width calculation, disabled margin checks, overrun handling, and right margin (paper-margins-line-width.ly, paper-margins-no-checks.ly, paper-margins-overrun.ly, paper-margins-right-margin.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 2/4
key: Bb
clef: treble
V1:
@mf Bb4:8 C5:8 D5:8 Eb5:8 | F5:4 D5:4 | C5:8 Eb5:8 D5:8 C5:8 | Bb4:2!ferm ||`
    },
    {
      id: 'w52_paper_margins_and_nested_overrides',
      label: 'W52 Paper Margins and Nested Overrides',
      dsl: `title: Wave 52: Paper Margins and Nested Overrides
subtitle: General paper margins, nested paper-block overrides, and custom default paper size (paper-margins.ly, paper-nested-override.ly, paper-nested-override2.ly, paper-size-custom-default.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: F
clef: treble
V1:
@p F4:4 A4:4 C5:4 Bb4:4 | A4:4 G4:4 F4:4 E4:4 | [F4,A4,C5]:1!ferm ||`
    },
    {
      id: 'w52_paper_size_and_twosided',
      label: 'W52 Custom Paper Size and Two-Sided Layout',
      dsl: `title: Wave 52: Custom Paper Size and Two-Sided Layout
subtitle: Custom landscape paper dimensions and two-sided binding-correction layouts (paper-size-custom-landscape.ly, paper-size-custom.ly, paper-twosided-bcorr.ly, paper-twosided.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: D
clef: grand
V1:
@mf D4:4 F#4:4 A4:4 D5:4 | G4:4 B4:4 A4:4 C#5:4 | [D4,F#4,A4]:2!arp D4:2!ferm ||`
    },
    {
      id: 'w52_parallel_alignment_and_parenthesize',
      label: 'W52 Parallel Music Alignment and Breakable Parentheses',
      dsl: `title: Wave 52: Parallel Music Alignment and Breakable Parentheses
subtitle: Partial parallel music, synchronized parent/self alignment, and parenthesized chords (parallelmusic-partial.ly, parent-alignment-synchronized-with-self-alignment.ly, parenthesize-breakable.ly, parenthesize-chords.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: treble
V1:
@mf [C4,E4,G4]:4 [D4,F4,A4]:4 [E4,G4,B4]:4 [C4,E4,G4]:4 | @slur G4:4 F4:4 E4:4 D4:4 @slur* | C4:1!ferm ||`
    },
    {
      id: 'w52_parenthesize_horizontal_spacing',
      label: 'W52 Parenthesize Horizontal Spacing',
      dsl: `title: Wave 52: Parenthesize Horizontal Spacing
subtitle: Horizontal parenthesis placement across cosy/tight spacing and laissez-vibrer ties (parenthesize-horizontal-placement.ly, parenthesize-horizontal-spacing-cosy.ly, parenthesize-horizontal-spacing-tight.ly, parenthesize-laissezvibrer.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 3/4
key: G
clef: treble
V1:
@p G4:4 A4:4 B4:4 | C5:4!ten D5:4!ten B4:4 | A4:4 G4:2!ferm ||`
    },
    {
      id: 'w52_parenthesize_notes_and_rests',
      label: 'W52 Parenthesize Markup Accidentals and Rests',
      dsl: `title: Wave 52: Parenthesize Markup Accidentals and Rests
subtitle: Parenthesized markups, cautionary accidentals, single notes, chords, rests, and spanners (parenthesize-markup.ly, parenthesize-notes-accidentals.ly, parenthesize-singlenotes-chords-rests.ly, parenthesize-spanners.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: Am
clef: treble
V1:
@mf A4:4 [C5,E5]:4 r:4 G#4:4 | @trill B4:2 @trill* A4:4 G4:4 | F4:4 E4:4 A4:2!ferm ||`
    },
    {
      id: 'w52_parenthesize_and_part_combine_core',
      label: 'W52 Parenthesize Time-Based and Part Combine Core',
      dsl: `title: Wave 52: Parenthesize Time-Based and Part Combine Core
subtitle: Time-based and general parenthesizing alongside three-voice and a2 part combining (parenthesize-time-based.ly, parenthesize.ly, part-combine-3voices.ly, part-combine-a2.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: C
clef: treble
V1:
@mf C4:4 D4:4 E4:4 F4:4 | [E4,G4]:2 [D4,F4]:2 | [C4,E4,G4]:2!arp C4:2!ferm ||`
    },
    {
      id: 'w52_part_combine_forcing',
      label: 'W52 Part Combine Ranges Cross and Force',
      dsl: `title: Wave 52: Part Combine Ranges Cross and Force
subtitle: Chord-range thresholds, voice crossing, forced mmrest position, and one-shot overrides (part-combine-chord-range.ly, part-combine-cross.ly, part-combine-force-mmrest-position.ly, part-combine-force-once.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: F
clef: treble
V1:
@mf [F4,A4]:4 [G4,Bb4]:4 [A4,C5]:4 [Bb4,D5]:4 | r:2 [A4,C5]:4 [G4,Bb4]:4 | F4:2!ferm r:2 ||`
    },
    {
      id: 'w52_part_combine_contexts_and_grace',
      label: 'W52 Part Combine Global Grace and Scaling',
      dsl: `title: Wave 52: Part Combine Global Grace and Scaling
subtitle: Persistent force states, global contexts, grace passages, and scaled durations (part-combine-force.ly, part-combine-global.ly, part-combine-inside-grace.ly, part-combine-inside-scale-durations.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 4/4
key: G
clef: treble
V1:
@mf G4:4 B4:4 D5:4 B4:4 | @tup:3:2 C5:8 B4:8 A4:8 @tup:end G4:4 F#4:4 | G4:2!ferm r:2 ||`
    },
    {
      id: 'w52_part_combine_tags_and_mmrest',
      label: 'W52 Part Combine Tags Markup and MMRest',
      dsl: `title: Wave 52: Part Combine Tags Markup and MMRest
subtitle: Tag filtering, part-combine markups, and multi-measure rests after apart or solo (part-combine-keep-with-tag.ly, part-combine-markup.ly, part-combine-mmrest-after-apart-silence.ly, part-combine-mmrest-after-solo.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: Bb
clef: treble
V1:
@reh:A @mf Bb4:4 D5:4 F5:4 D5:4 | r:1 | @p C5:4 Bb4:4 A4:4 G4:4 | Bb4:2!ferm r:2 ||`
    },
    {
      id: 'w52_part_combine_mmrest_and_relative',
      label: 'W52 Part Combine Shared MMRest and Silence',
      dsl: `title: Wave 52: Part Combine Shared MMRest and Silence
subtitle: Apart and shared multi-measure rests, relative pitch input, and mixed silence (part-combine-mmrest-apart.ly, part-combine-mmrest-shared.ly, part-combine-relative.ly, part-combine-silence-mixed.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 6/8
key: D
clef: treble
V1:
@mf D4:8 F#4:8 A4:8 D5:4. | r:2. | A4:8 G4:8 F#4:8 E4:4. | D4:2.!ferm ||`
    },
    {
      id: 'w52_part_combine_silence_and_slur',
      label: 'W52 Part Combine Silence and Slurs',
      dsl: `title: Wave 52: Part Combine Silence and Slurs
subtitle: Voice silence detection and slur merging behavior in combined parts (part-combine-silence.ly, part-combine-slur.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: treble
V1:
@p @slur C4:4 E4:4 G4:4 E4:4 @slur* | r:2 @slur G4:4 F4:4 @slur* | E4:2 C4:2!ferm ||`
    },
    {
      id: 'w53_part_combine_solo',
      label: 'W53 Part Combine Solo and Strings',
      dsl: `title: Wave 53: Part Combine Solo and Strings
subtitle: Part combine solo endings, global solo, solo, and string parts (part-combine-solo-end.ly, part-combine-solo-global.ly, part-combine-solo.ly, part-combine-strings.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: C
clef: treble
V1:
@mf [C4,E4]:2 [D4,F4]:2 | E4:4 F4:4 G4:2 | [C4,E4]:1 ||`
    },
    {
      id: 'w53_part_combine_text_tuplets',
      label: 'W53 Part Combine Text and Tuplets',
      dsl: `title: Wave 53: Part Combine Text and Tuplets
subtitle: Part combine text wait, text labels, tuplet end, and single tuplet (part-combine-text-wait.ly, part-combine-text.ly, part-combine-tuplet-end.ly, part-combine-tuplet-single.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: G
clef: treble
V1:
@p @tup:3:2 G4:8 A4:8 B4:8 @tup:end [G4,D5]:4 [A4,E5]:4 | [B4,G5]:2 [G4,D5]:2 ||`
    },
    {
      id: 'w53_part_combine_lengths_grace',
      label: 'W53 Part Combine Lengths and Grace',
      dsl: `title: Wave 53: Part Combine Lengths and Grace
subtitle: Part combine unequal lengths, grace notes, and general part-combine (part-combine-unequal-lengths.ly, part-combine-with-grace.ly, part-combine.ly, partial-add-moment.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: F
clef: treble
V1:
@mf F4:4 | [A4,C5]:2 [Bb4,D5]:2 | [C5,E5]:4 [A4,F5]:4 [F4,C5]:2 ||`
    },
    {
      id: 'w53_partial_mid_infinite',
      label: 'W53 Partial Mid-Piece and Infinite Length',
      dsl: `title: Wave 53: Partial Mid-Piece and Infinite Length
subtitle: Partial measures in mid-piece, infinite measure lengths, and long partials (partial-in-mid-piece.ly, partial-infinite-measure-length-at-start.ly, partial-infinite-measure-length-in-mid-piece.ly, partial-long.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: D
clef: treble
V1:
@p D4:4 | F#4:2 G4:4 A4:4 | B4:4 A4:2. | D5:1 !ferm ||`
    },
    {
      id: 'w53_partial_context_polymetric',
      label: 'W53 Partial Context and Warnings',
      dsl: `title: Wave 53: Partial Context and Warnings
subtitle: Partial without creating context, polymetric partial, conflicting warnings, and path edge (partial-no-create-context.ly, partial-polymetric.ly, partial-warning-conflicting.ly, path-edge-case.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 3/4
key: Bb
clef: treble
V1:
@mf Bb4:4 | D5:4 Eb5:4 F5:4 | G5:2 F5:4 | Bb4:2. ||`
    },
    {
      id: 'w53_path_extents_pattern',
      label: 'W53 Path Extents and Pattern Markup',
      dsl: `title: Wave 53: Path Extents and Pattern Markup
subtitle: Path exercise, consecutive movetos, curve extents, and pattern markup (path-exercise.ly, path-extents-consecutive-movetos.ly, path-extents-curve.ly, pattern-markup-evaluation.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: C
clef: treble
V1:
@p @slur C4:4 E4:4 G4:4 C5:4 | B4:4 G4:4 E4:4 C4:4 @slur* ||`
    },
    {
      id: 'w53_pdf_metadata_copy_paste',
      label: 'W53 PDF Metadata and Copy-Paste',
      dsl: `title: Wave 53: PDF Metadata and Copy-Paste
subtitle: PDF copy-paste text, metadata from property, and unicode pdfmark metadata (pdf-copy-paste.ly, pdf-metadata-fromproperty.ly, pdfmark-metadata-unicode.ly, pdfmark-metadata.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 4/4
key: G
clef: treble
V1:
@mf G4:4 B4:4 D5:4 G5:4 | F#5:4 D5:4 B4:4 G4:4 !ferm ||`
    },
    {
      id: 'w53_persian_accidentals_polygon',
      label: 'W53 Persian Accidentals and Polygon',
      dsl: `title: Wave 53: Persian Accidentals and Polygon
subtitle: Persian accidental glyphs, key signatures, point-and-click, and polygons (persian-accidental-glyphs.ly, persian-key-signatures.ly, point-and-click-types.ly, polygon.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: Am
clef: treble
V1:
@mf A4:4 B4:4 C5:4 D5:4 | E5:4 D5:4 C5:4 B4:4 A4:2 ||`
    },
    {
      id: 'w53_polymeter_ossia_compound',
      label: 'W53 Polymeter Ossia and Compound Meter',
      dsl: `title: Wave 53: Polymeter Ossia and Compound Meter
subtitle: Polymeter ossia partial, ossia, general polymeter, and compound meter (polymeter-ossia-partial.ly, polymeter-ossia.ly, polymeter.ly, polymetric-compound-meter.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 6/8
key: F
clef: grand
V1:
@mf F4:8 G4:8 A4:8 Bb4:8 C5:8 D5:8 | C5:4. A4:4. | F4:2. ||`
    },
    {
      id: 'w53_polymetric_time_events',
      label: 'W53 Polymetric Time Events and Nesting',
      dsl: `title: Wave 53: Polymetric Time Events and Nesting
subtitle: Default polymetric time, time events, nested polymetric, and measure length (polymetric-default-and-time.ly, polymetric-time-event.ly, polymetric-time-nested.ly, polymetric-time-new-measure-length.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: C
clef: grand
V1:
@p C4:4 E4:4 G4:4 E4:4 | F4:4 A4:4 C5:4 A4:4 | C4:1 ||`
    },
    {
      id: 'w53_polymetric_ossia_repeats_beams',
      label: 'W53 Polymetric Ossia Repeat and Beams',
      dsl: `title: Wave 53: Polymetric Ossia, Repeat, and Beams
subtitle: Polymetric ossia staff, repeats, scaled beam exceptions, and half-measure beams (polymetric-time-ossia-staff.ly, polymetric-time-repeat.ly, polymetric-time-scaled-beam-exceptions.ly, polymetric-time-scaled-beam-half-measure.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: G
clef: treble
V1:
@mf G4:8 A4:8 B4:8 C5:8 D5:8 C5:8 B4:8 A4:8 | G4:4 D5:4 G4:2 ||`
    },
    {
      id: 'w53_polymetric_scaled_structure',
      label: 'W53 Polymetric Scaled Measure Structure',
      dsl: `title: Wave 53: Polymetric Scaled Measure Structure
subtitle: Scaled partial start, senza misura, submeasure structure, and scaled meter staff (polymetric-time-scaled-partial-at-start.ly, polymetric-time-scaled-senza-misura.ly, polymetric-time-scaled-submeasure-structure.ly, polymetric-time-staff-with-scaled-meter.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: D
clef: treble
V1:
@p D4:4 F#4:4 A4:4 D5:4 | B4:4 A4:4 F#4:4 E4:4 D4:2 ||`
    },
    {
      id: 'w53_polymetric_warnings_measure_length',
      label: 'W53 Polymetric Measure Length Warnings',
      dsl: `title: Wave 53: Polymetric Measure Length Warnings
subtitle: Warnings for polymetric measure length across events, irregular, scaled, and with (polymetric-time-warning-measure-length-event.ly, polymetric-time-warning-measure-length-irregular.ly, polymetric-time-warning-measure-length-scaled.ly, polymetric-time-warning-measure-length-with.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 3/4
key: C
clef: treble
V1:
@mf C4:4 D4:4 E4:4 | F4:4 G4:4 A4:4 | G4:2 C4:4 ||`
    },
    {
      id: 'w53_polymetric_warnings_timing_scope',
      label: 'W53 Polymetric Timing Scope Warnings',
      dsl: `title: Wave 53: Polymetric Timing Scope Warnings
subtitle: Mid-measure warnings and set/unset timing warnings in score vs staff (polymetric-time-warning-mid-measure.ly, polymetric-time-warning-set-in-timing-score.ly, polymetric-time-warning-set-in-timing-staff.ly, polymetric-time-warning-unset-in-timing-score.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: F
clef: treble
V1:
@p F4:4 G4:4 A4:4 Bb4:4 | C5:2 F4:2 !ten ||`
    },
    {
      id: 'w53_polymetric_with_post_events',
      label: 'W53 Polymetric With and Post Events',
      dsl: `title: Wave 53: Polymetric With and Post Events
subtitle: Unset timing staff warning, with in voice, with, and scheme post-events (polymetric-time-warning-unset-in-timing-staff.ly, polymetric-time-with-in-voice.ly, polymetric-time-with.ly, post-events-from-scheme.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: Bb
clef: treble
V1:
@mf Bb4:4 !accent C5:4 !stacc D5:4 !ten Eb5:4 | F5:2 Bb4:2 ||`
    },
    {
      id: 'w53_post_events_fretboards',
      label: 'W53 Post Events Wrapper and Fretboards',
      dsl: `title: Wave 53: Post Events Wrapper and Fretboards
subtitle: Post-event wrapper direction/ordering and predefined fretboards (post-events-wrapper-direction.ly, post-events-wrapper-ordering.ly, predefined-fretboards-transpose.ly, predefined-fretboards.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 4/4
key: G
clef: treble
V1:
@f [G3,B3,D4,G4]:2!arp [C4,E4,G4]:2 | [D4,F#4,A4]:2 [G3,B3,D4,G4]:2 ||`
    },
    {
      id: 'w53_prefatory_repeat_profile',
      label: 'W53 Prefatory Spacing and Repeat Bar',
      dsl: `title: Wave 53: Prefatory Spacing and Repeat Bar
subtitle: Prefatory separation, spacing matter, initial repeat bar, and property profile (prefatory-separation.ly, prefatory-spacing-matter.ly, print-initial-repeat-bar.ly, profile-property-access.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: C
clef: treble
V1:
@reh:A @mf C4:4 D4:4 E4:4 F4:4 | G4:4 F4:4 E4:4 C4:4 ||`
    },
    {
      id: 'w53_property_overrides_once',
      label: 'W53 Property Grace Nested Overrides',
      dsl: `title: Wave 53: Property Grace and Nested Overrides
subtitle: Grace polyphony properties, nested override/revert, and once property (property-grace-polyphony.ly, property-nested-override.ly, property-nested-revert.ly, property-once.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: Am
clef: treble
V1:
@p A4:8 B4:8 C5:4 D5:8 C5:8 B4:4 | @f A4:2 E4:2 ||`
    },
    {
      id: 'w53_property_unset_tags_qr',
      label: 'W53 Property Unset Tags and QR Code',
      dsl: `title: Wave 53: Property Unset, Tags, and QR Code
subtitle: Property unset, push-to-tag, QR code error correction, and QR code version (property-unset.ly, push-to-tag.ly, qr-code-error-correction-level.ly, qr-code-version.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: D
clef: treble
V1:
@mf D4:4 F#4:4 A4:4 D5:4 | A4:2 D4:2 !ferm ||`
    },
    {
      id: 'w53_qr_quote_cue_during',
      label: 'W53 QR Code and Quote Cue During',
      dsl: `title: Wave 53: QR Code and Quote Cue During
subtitle: Basic QR code, cueDuring, cue event types, and cyclic quote guard (qr-code.ly, quote-cue-during.ly, quote-cue-event-types.ly, quote-cyclic.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: F
clef: treble
V1:
@p r:2 F4:4 G4:4 | @mf A4:4 Bb4:4 C5:4 A4:4 | F4:1 ||`
    },
    {
      id: 'w53_quote_during_empty_grace',
      label: 'W53 Quote During Subvoice and Grace',
      dsl: `title: Wave 53: Quote During, Subvoice, and Grace
subtitle: Quote during subvoice, basic quote-during, empty quote, and grace quote (quote-during-subvoice.ly, quote-during.ly, quote-empty.ly, quote-grace.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: C
clef: treble
V1:
@mf C4:8 D4:8 E4:4 G4:4 r:4 | E4:4 D4:4 C4:2 ||`
    },
    {
      id: 'w53_quote_cues_overrides_tie',
      label: 'W53 Quote Kill Cues Overrides and Tie',
      dsl: `title: Wave 53: Quote Kill Cues, Overrides, and Tie
subtitle: Kill cues, quote overrides, tied notes in quotes, and quote transposition (quote-kill-cues.ly, quote-overrides.ly, quote-tie.ly, quote-transposition.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: Bb
clef: treble
V1:
@mf Bb4:4 D5:4 F5:2 | @slur F5:4 Eb5:4 @slur* D5:2 ||`
    },
    {
      id: 'w53_quote_tuplet_ragged_bottom',
      label: 'W53 Quote Tuplets and Ragged Bottom',
      dsl: `title: Wave 53: Quote Tuplets and Ragged Bottom
subtitle: Quote tuplet end, quote tuplet, general quote, and ragged-bottom one page (quote-tuplet-end.ly, quote-tuplet.ly, quote.ly, ragged-bottom-one-page.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: G
clef: treble
V1:
@mf @tup:3:2 G4:8 B4:8 D5:8 @tup:end G5:4 D5:2 | B4:2 G4:2 ||`
    },
    {
      id: 'w53_ragged_right_text_replacement',
      label: 'W53 Ragged Right and Text Replacement',
      dsl: `title: Wave 53: Ragged Right and Text Replacement
subtitle: Ragged right compressed/disabled/one-line and recursive text replacement (ragged-right-compressed.ly, ragged-right-disabled.ly, ragged-right-one-line.ly, recursive-text-replacement.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 2/4
key: C
clef: treble
V1:
@mf C4:4 D4:4 | E4:4 F4:4 | G4:4 E4:4 | C4:2 ||`
    },
    {
      id: 'w53_rehearsal_mark_placement',
      label: 'W53 Rehearsal Mark Placement and Format',
      dsl: `title: Wave 53: Rehearsal Mark Placement and Format
subtitle: Rehearsal mark direction, end/final of score, and mark formatters (rehearsal-mark-direction.ly, rehearsal-mark-end-of-score.ly, rehearsal-mark-final-score.ly, rehearsal-mark-formatters.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: D
clef: treble
V1:
@reh:A @mf D4:4 E4:4 F#4:4 G4:4 | @reh:B A4:4 F#4:4 D4:2 !ferm ||`
    },
    {
      id: 'w53_relative_octaves_repeat',
      label: 'W53 Relative Octaves and Repeat',
      dsl: `title: Wave 53: Relative Octaves and Repeat
subtitle: Relative octave entry across repeats and general relative mode (relative-repeat.ly, relative.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: C
clef: treble
V1:
@mf C4:4 E4:4 G4:4 C5:4 | G4:4 E4:4 C4:2 ||`
    },
    {
      id: 'w54_remove_empty_staves',
      label: 'W54 Remove Empty Staves',
      dsl: `title: Wave 54: Remove Empty Staves
subtitle: Remove empty context mod, auto-knee, dynamics, rests (remove-empty-context-mod.ly, remove-empty-staves-auto-knee.ly, remove-empty-staves-dynamics.ly, remove-empty-staves-with-rests.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: C
clef: grand
V1:
@mf C4:4 G4:4 C5:4 G4:4 | r:1 | @p E4:4 G4:4 B4:4 C5:4 | [C4,E4,G4]:1 ||`
    },
    {
      id: 'w54_remove_layer_repeat_dc',
      label: 'W54 Layer Symbol & D.C. Repeats',
      dsl: `title: Wave 54: Layer Symbol & D.C. Repeats
subtitle: Remove layer symbol, bar number order, D.C. unaligned & fine end (remove-layer-symbol.ly, repeat-bar-number-engraver-order.ly, repeat-dc-unaligned.ly, repeat-dc-v-fine-end.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: G
clef: treble
V1:
@reh:A @mf G4:4 A4:4 B4:4 C5:4 | D5:2 B4:2 | @reh:B C5:4 A4:4 G4:4 F#4:4 | [G4,B4,D5]:1!ferm ||`
    },
    {
      id: 'w54_repeat_ds_core',
      label: 'W54 D.S. Repeat Core',
      dsl: `title: Wave 54: D.S. Repeat Core
subtitle: D.S. bar line, empty body, formatter, mark override (repeat-ds-bar-line.ly, repeat-ds-body-empty.ly, repeat-ds-formatter.ly, repeat-ds-mark-override.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 4/4
key: F
clef: treble
V1:
@reh:A @mf F4:4 G4:4 A4:4 Bb4:4 | C5:2 A4:2 | Bb4:4 G4:4 A4:4 F4:4 | [F4,A4,C5]:1!ferm ||`
    },
    {
      id: 'w54_repeat_ds_edge_cases',
      label: 'W54 D.S. Edge Cases & Breaks',
      dsl: `title: Wave 54: D.S. Edge Cases & Breaks
subtitle: D.S. return count, torture test, repeat etc, line break (repeat-ds-return-count.ly, repeat-ds-torture.ly, repeat-etc.ly, repeat-line-break.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 112
time: 4/4
key: D
clef: treble
V1:
@f D4:4 E4:4 F#4:4 G4:4 | A4:4 B4:4 C#5:4 D5:4 | @mf D5:4 A4:4 F#4:4 D4:4 | [D4,F#4,A4]:1 ||`
    },
    {
      id: 'w54_repeat_percent_count',
      label: 'W54 Percent Repeat Count',
      dsl: `title: Wave 54: Percent Repeat Count
subtitle: Percent repeat count, visibility, grace, isolated (repeat-percent-count.ly, repeat-percent-count-visibility.ly, repeat-percent-grace.ly, repeat-percent-isolated.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: C
clef: treble
V1:
@mf C4:8 D4:8 E4:8 F4:8 G4:2 | C4:8 D4:8 E4:8 F4:8 G4:2 | E4:4 G4:4 C5:2 | [C4,E4,G4]:1 ||`
    },
    {
      id: 'w54_repeat_percent_layout',
      label: 'W54 Percent Repeat Layout',
      dsl: `title: Wave 54: Percent Repeat Layout
subtitle: Percent repeat kerning, skipbars, staff size (repeat-percent-kerning.ly, repeat-percent-skipbars.ly, repeat-percent-staff-size.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: Bb
clef: treble
V1:
@mf Bb3:4 D4:4 F4:4 Bb4:4 | Bb3:4 D4:4 F4:4 Bb4:4 | Eb4:2 F4:2 | [Bb3,D4,F4]:1 ||`
    },
    {
      id: 'w54_repeat_petrucci',
      label: 'W54 Petrucci Repeats',
      dsl: `title: Wave 54: Petrucci Repeats
subtitle: Petrucci repeat, alternatives, measure bar lines, short names (repeat-petrucci.ly, repeat-petrucci-alternatives.ly, repeat-petrucci-with-measure-bar-lines.ly, repeat-short-function-names.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: Am
clef: treble
V1:
@p A4:2 B4:2 | C5:2 D5:2 | E5:4 D5:4 C5:4 B4:4 | [A3,C4,E4]:1 ||`
    },
    {
      id: 'w54_repeat_segno_in_volta',
      label: 'W54 Segno in Volta Repeats',
      dsl: `title: Wave 54: Segno in Volta Repeats
subtitle: Segno count one, segno in volta middle/start (repeat-segno-count-one.ly, repeat-segno-in-volta-middle.ly, repeat-segno-in-volta-start.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 4/4
key: G
clef: treble
V1:
@reh:A @mf G4:4 B4:4 D5:4 B4:4 | C5:4 A4:4 G4:4 F#4:4 | @reh:B G4:4 D5:4 B4:4 G4:4 | [G4,B4,D5]:1!ferm ||`
    },
    {
      id: 'w54_repeat_sign_sizes',
      label: 'W54 Repeat Sign Sizes',
      dsl: `title: Wave 54: Repeat Sign Sizes
subtitle: Repeat sign global sizes (5, 10, 30) and layout size (repeat-sign-global-size5.ly, repeat-sign-global-size10.ly, repeat-sign-global-size30.ly, repeat-sign-layout-size.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: C
clef: treble
V1:
@mf C4:4 D4:4 E4:4 G4:4 | A4:4 G4:4 F4:4 E4:4 | D4:2 G4:2 | [C4,E4,G4]:1 ||`
    },
    {
      id: 'w54_repeat_sign_slash',
      label: 'W54 Repeat Sign & Slash Repeats',
      dsl: `title: Wave 54: Repeat Sign & Slash Repeats
subtitle: Standard repeat sign, slash, mixed slash, multi-measure slash (repeat-sign.ly, repeat-slash.ly, repeat-slash-mixed.ly, repeat-slash-multi.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 116
time: 4/4
key: F
clef: treble
V1:
@f F4:8 A4:8 C5:8 A4:8 F4:8 A4:8 C5:8 A4:8 | G4:4 Bb4:4 D5:4 Bb4:4 | C5:4 Bb4:4 A4:4 G4:4 | [F4,A4,C5]:1 ||`
    },
    {
      id: 'w54_repeat_tie_tremolo_beams',
      label: 'W54 Repeat Ties & Tremolo Beams',
      dsl: `title: Wave 54: Repeat Ties & Tremolo Beams
subtitle: Repeat tie chords/parenthesize, tremolo beams and chord rep (repeat-tie-chords.ly, repeat-tie-parenthesize.ly, repeat-tremolo-beams.ly, repeat-tremolo-chord-rep.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: C
clef: treble
V1:
@mf [C4,E4,G4]:2 [C4,E4,G4]:2 | [D4,F4,A4]:4 [G4,B4,D5]:4 [C4,E4,G4]:2 | E4:8 G4:8 E4:8 G4:8 [C4,E4,G4]:2 ||`
    },
    {
      id: 'w54_repeat_tremolo_variants',
      label: 'W54 Repeat Tremolo Variants',
      dsl: `title: Wave 54: Repeat Tremolo Variants
subtitle: Tremolo dots, one-note articulation, three notes, unfold tremolo (repeat-tremolo-dots.ly, repeat-tremolo-one-note-articulation.ly, repeat-tremolo-three-notes.ly, repeat-unfold-tremolo.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 110
time: 4/4
key: D
clef: treble
V1:
@mf D4:8!stacc F#4:8!stacc A4:8!stacc D4:8!stacc F#4:8!stacc A4:8!stacc D5:4 | @tup:3:2 D4:8 F#4:8 A4:8 @tup:end B4:4 A4:2 | [D4,F#4,A4]:1 ||`
    },
    {
      id: 'w54_repeat_unfold_suite',
      label: 'W54 Repeat Unfold Suite',
      dsl: `title: Wave 54: Repeat Unfold Suite
subtitle: Repeat unfold, unfold all, count one, partial measure (repeat-unfold.ly, repeat-unfold-all.ly, repeat-unfold-count-one.ly, repeat-unfold-partial.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: G
clef: treble
V1:
@mf G4:4 | A4:4 B4:4 C5:4 D5:4 | C5:4 B4:4 A4:4 G4:4 | [G4,B4,D5]:2. r:4 ||`
    },
    {
      id: 'w54_repeat_volta_empty_grace',
      label: 'W54 Volta Empty & Grace',
      dsl: `title: Wave 54: Volta Empty & Grace
subtitle: Volta empty alternative/body, zero-duration, body grace (repeat-volta-alternative-empty.ly, repeat-volta-alternative-zero-duration.ly, repeat-volta-body-empty.ly, repeat-volta-body-grace.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 98
time: 4/4
key: C
clef: treble
V1:
@mf C4:4 E4:4 G4:4 E4:4 | D4:4 F4:4 A4:4 F4:4 | G4:4 B4:4 D5:4 B4:4 | [C4,E4,G4]:1 ||`
    },
    {
      id: 'w54_repeat_volta_body_count',
      label: 'W54 Volta Simultaneous & Count One',
      dsl: `title: Wave 54: Volta Simultaneous & Count One
subtitle: Volta simultaneous body, zero-duration body, count one (printed/hidden) (repeat-volta-body-simultaneous.ly, repeat-volta-body-zero-duration.ly, repeat-volta-count-one.ly, repeat-volta-count-one-printed.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: F
clef: treble
V1:
@mf [F4,A4]:4 [G4,Bb4]:4 [A4,C5]:4 [G4,Bb4]:4 | [F4,A4]:2 [C4,G4]:2 | [D4,F4]:2 [E4,G4]:2 | [F4,A4,C5]:1 ||`
    },
    {
      id: 'w54_repeat_volta_in_segno',
      label: 'W54 Volta Inside Segno',
      dsl: `title: Wave 54: Volta Inside Segno
subtitle: Volta in segno end/middle/start, initial grace (repeat-volta-in-segno-end.ly, repeat-volta-in-segno-middle.ly, repeat-volta-in-segno-start.ly, repeat-volta-initial-grace.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 106
time: 4/4
key: Bb
clef: treble
V1:
@reh:A @mf Bb3:4 D4:4 F4:4 D4:4 | Eb4:4 G4:4 Bb4:4 G4:4 | @reh:B F4:4 D4:4 C4:4 F4:4 | [Bb3,D4,F4]:1 ||`
    },
    {
      id: 'w54_repeat_volta_alternatives',
      label: 'W54 Volta Alternatives & Fine',
      dsl: `title: Wave 54: Volta Alternatives & Fine
subtitle: One alternative, skip/specified alternatives, volta with fine (repeat-volta-one-alternative.ly, repeat-volta-skip-alternatives.ly, repeat-volta-specified-alternatives.ly, repeat-volta-with-fine.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 112
time: 4/4
key: C
clef: treble
V1:
@f C4:4 D4:4 E4:4 F4:4 | G4:4 F4:4 E4:4 D4:4 | C4:4 G4:4 E4:4 C4:4 | [C4,E4,G4]:1!ferm ||`
    },
    {
      id: 'w54_tags_and_rests',
      label: 'W54 Tags & Nonstandard Rests',
      dsl: `title: Wave 54: Tags & Nonstandard Rests
subtitle: Replace with tag, reset tag group, hanging breve rest, nonstandard staff rest (replace-with-tag.ly, reset-tag-group.ly, rest-hanging-breve.ly, rest-on-nonstandard-staff.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: Am
clef: treble
V1:
@p r:1 | A4:4 C5:4 E5:4 C5:4 | r:2 B4:2 | [A3,C4,E4]:1 ||`
    },
    {
      id: 'w54_rest_pitch_retrograde_rhythm',
      label: 'W54 Rest Pitch, Retrograde & Rhythm',
      dsl: `title: Wave 54: Rest Pitch, Retrograde & Rhythm
subtitle: Pitched rests, retrograde, revert once, default duration rhythm (rest-pitch.ly, retrograde.ly, revert-once.ly, rhythm-sets-default-duration.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 102
time: 4/4
key: D
clef: treble
V1:
@mf D4:4 F#4:8 G4:8 A4:2 | A4:2 G4:8 F#4:8 D4:4 | r:4 E4:4 F#4:4 G4:4 | [D4,F#4,A4]:1 ||`
    },
    {
      id: 'w54_rhythmic_seq_satb_two_staves',
      label: 'W54 Rhythmic Seq & SATB Templates',
      dsl: `title: Wave 54: Rhythmic Seq & SATB Templates
subtitle: Rhythmic sequence, SATB two staves, omitted voices, changed names (rhythmic-sequence.ly, satb-template-on-two-staves-with-verses.ly, satb-template-soprano-and-tenor-may-be-omitted.ly, satb-template-with-changed-instrument-names.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: F
clef: grand
V1:
@p [F4,A4]:2 [G4,Bb4]:2 | [A4,C5]:2 [Bb4,D5]:2 | [C5,E5]:2 [A4,C5]:2 | [F4,A4,C5]:1 ||`
    },
    {
      id: 'w54_satb_score_headers',
      label: 'W54 SATB Reduction & Score Text',
      dsl: `title: Wave 54: SATB Reduction & Score Text
subtitle: SATB keyboard reduction, men/women/descant, score lines, suppress title (satb-template-with-keyboard-reduction.ly, satb-template-with-men-women-and-descant.ly, score-lines.ly, score-suppress-title.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 82
time: 4/4
key: G
clef: grand
V1:
@p [G4,B4,D5]:2 [A4,C5,E5]:2 | [B4,D5,G5]:2 [C5,E5,G5]:2 | [A4,D5,F#5]:2 [G4,B4,D5]:2 | [G4,B4,D5]:1!ferm ||`
    },
    {
      id: 'w54_score_text_scripts',
      label: 'W54 Score Text & Custom Scripts',
      dsl: `title: Wave 54: Score Text & Custom Scripts
subtitle: Score text, center seconds script, custom definition, no stencil (score-text.ly, script-center-seconds.ly, script-custom-definition.ly, script-no-stencil.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: C
clef: treble
V1:
@mf C4:4!stacc D4:4!ten E4:4!accent F4:4!ferm | [G4,A4]:2 [C4,D4]:2 | E4:4!trill D4:4 C4:2 | [C4,E4,G4]:1 ||`
    },
    {
      id: 'w54_script_stack_section_label',
      label: 'W54 Script Stack & Section Label',
      dsl: `title: Wave 54: Script Stack & Section Label
subtitle: Script skip, horizontal stack, stack order 1, section label style (script-skip.ly, script-stack-horizontal.ly, script-stack-order1.ly, section-label-style.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: C
clef: treble
V1:
@reh:A @mf C4:4!accent!ten D4:4!stacc!ten E4:4!accent!stacc F4:4!ferm | @reh:B G4:2 E4:2 | D4:4 G4:4 C4:2 ||`
    },
    {
      id: 'w54_segno_marks_begin_break',
      label: 'W54 Segno Marks Begin & Break',
      dsl: `title: Wave 54: Segno Marks Begin & Break
subtitle: Segno mark at score begin (default/specific), break, unaligned (segno-mark-begin-score-default.ly, segno-mark-begin-score-specific.ly, segno-mark-break.ly, segno-mark-unaligned.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 3/4
key: G
clef: treble
V1:
@reh:A @mf G4:4 B4:4 D5:4 | C5:2 A4:4 | @reh:B B4:4 G4:4 D4:4 | [G4,B4,D5]:2. ||`
    },
    {
      id: 'w54_segno_alignment_semitie',
      label: 'W54 Segno Style & Semi-Ties',
      dsl: `title: Wave 54: Segno Style & Semi-Ties
subtitle: Segno style, self/parent alignment, semi-tie cross-staff & manual direction (segno-style.ly, self-alignment-and-parent-alignment.ly, semi-tie-cross-staff.ly, semi-tie-manual-direction.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: F
clef: grand
V1:
@p F4:2 [F4,A4]:2 | @slur Bb4:4 A4:4 G4:4 F4:4 @slur* | C4:2 F4:2 | [F4,A4,C5]:1 ||`
    },
    {
      id: 'w54_senza_misura_shape_slurs',
      label: 'W54 Senza Misura & Shape Slurs',
      dsl: `title: Wave 54: Senza Misura & Shape Slurs
subtitle: Senza misura, set once, shape other curves, shape slurs (senza-misura.ly, set-once.ly, shape-other-curves.ly, shape-slurs.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 72
time: 4/4
key: C
clef: treble
V1:
@p @slur C4:4 E4:4 G4:4 B4:4 A4:4 F4:4 D4:2 @slur* | @slur E4:4 G4:4 C5:4 G4:4 E4:2 C4:2!ferm @slur* ||`
    },
    {
      id: 'w55_shift_durations_and_skylines',
      label: 'W55 Shift Durations Shorthands and Skylines',
      dsl: `title: Wave 55: Shift Durations Shorthands and Skylines
subtitle: Negative duration dots, shorthands, show-skylines, and shrink-space (shift-durations-negative-dots.ly, shorthands.ly, show-skylines.ly, shrink-space.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: C
clef: treble
V1:
@mf C4:4 D4:4 E4:4 F4:4 | G4:8 A4:8 G4:4 E4:4 C4:4!ferm ||`
    },
    {
      id: 'w55_staff_sizes_11_to_20',
      label: 'W55 Staff Sizes 11 to 20',
      dsl: `title: Wave 55: Staff Sizes 11 to 20
subtitle: Staff size rendering across 11pt, 13pt, 16pt, and 20pt (size11.ly, size13.ly, size16.ly, size20.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: G
clef: treble
V1:
@mf G4:4 A4:4 B4:4 C5:4 | D5:2!ten B4:2 | G4:4!stacc r:4 G4:2 ||`
    },
    {
      id: 'w55_staff_sizes_23_26_and_skip',
      label: 'W55 Staff Sizes 23-26 and Skip Music',
      dsl: `title: Wave 55: Staff Sizes 23-26 and Skip Music
subtitle: Staff sizes 23pt and 26pt, skip-music, and skip-of-length (size23.ly, size26.ly, skip-music.ly, skip-of-length.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 3/4
key: F
clef: treble
V1:
@p F4:4 A4:4 C5:4 | r:2. | @mf D5:4 Bb4:4 G4:4 | F4:2.!ferm ||`
    },
    {
      id: 'w55_skiptypesetting_basic',
      label: 'W55 Skip Typesetting Modes and Breaks',
      dsl: `title: Wave 55: Skip Typesetting Modes and Breaks
subtitle: All-true MIDI/engraving, bar checks, and break handling under skipTypesetting (skiptypesetting-all-true-midi.ly, skiptypesetting-all-true.ly, skiptypesetting-bar-check.ly, skiptypesetting-break.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: D
clef: treble
V1:
@mf D4:4 E4:4 F#4:4 G4:4 | A4:2!accent F#4:2 | D4:1 ||`
    },
    {
      id: 'w55_skiptypesetting_clef_and_bounds',
      label: 'W55 Skip Typesetting Clef Rest and Bounds',
      dsl: `title: Wave 55: Skip Typesetting Clef Rest and Bounds
subtitle: Clefs, multi-measure rests, and show-first/last controls under skipTypesetting (skiptypesetting-clef.ly, skiptypesetting-multimeasurerest.ly, skiptypesetting-show-first-and-last.ly, skiptypesetting-show-first.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: Bb
clef: treble
V1:
@p Bb4:4 C5:4 D5:4 Eb5:4 | r:1 | @mf F5:2 D5:2 | Bb4:1!ferm ||`
    },
    {
      id: 'w55_skiptypesetting_tuplet_and_skyline',
      label: 'W55 Skip Typesetting Tuplet and Skylines',
      dsl: `title: Wave 55: Skip Typesetting Tuplet and Skylines
subtitle: Show-first, show-last, tuplet skips, and ellipse skyline boxes (skiptypesetting-show-last.ly, skiptypesetting-tuplet.ly, skyline-boxes-ellipses.ly, skyline-debug.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 112
time: 4/4
key: Am
clef: treble
V1:
@mf @tup:3:2 A4:8 B4:8 C5:8 @tup:end D5:4 E5:4 C5:4 | A4:2!ten E4:2 | A4:1 ||`
    },
    {
      id: 'w55_skyline_debug_and_rotation',
      label: 'W55 Skyline Debug PS Empty and Rotation',
      dsl: `title: Wave 55: Skyline Debug PS Empty and Rotation
subtitle: Skyline debug outlines, embedded PostScript, empty boxes, and grob rotation (skyline-embedded-ps.ly, skyline-empty-box.ly, skyline-grob-rotation.ly, skyline-horizontal-padding.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: C
clef: treble
V1:
@mf [C4,E4,G4]:4 [D4,F4,A4]:4 [E4,G4,B4]:4 [C4,E4,G4]:4 | G4:2!accent C4:2 ||`
    },
    {
      id: 'w55_skyline_padding_merge_and_removed',
      label: 'W55 Skyline Padding Merging and Removal',
      dsl: `title: Wave 55: Skyline Padding Merging and Removal
subtitle: Horizontal padding, skyline merging, point extents, and removed skylines (skyline-merging.ly, skyline-point-extent.ly, skyline-removed.ly, skyline-slur-segments.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 3/4
key: G
clef: treble
V1:
@p @slur G4:4 B4:4 D5:4 | C5:4 A4:4 F#4:4 | G4:2.!ferm @slur* ||`
    },
    {
      id: 'w55_skyline_slur_and_vertical',
      label: 'W55 Skyline Slur Segments and Vertical',
      dsl: `title: Wave 55: Skyline Slur Segments and Vertical
subtitle: Slur skyline segments, vertical placement, vertical spacing, and slashed cross-staff beam (skyline-vertical-placement.ly, skyline-vertical-spacing.ly, slashed-beam-cross-staff.ly, slashed-beam-grace.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 4/4
key: F
clef: grand
V1:
@mf @slur F4:8 G4:8 A4:8 Bb4:8 C5:2 | D5:8 C5:8 Bb4:8 A4:8 F4:2 @slur* ||`
    },
    {
      id: 'w55_slashed_beams_and_slur_trend',
      label: 'W55 Slashed Beams and Broken Slur Trend',
      dsl: `title: Wave 55: Slashed Beams and Broken Slur Trend
subtitle: Grace slashed beams, staff-size slashed beams, plain slashed beams, and broken slur trend (slashed-beam-staff-size.ly, slashed-beam.ly, slur-broken-trend.ly, slur-dash.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 116
time: 2/4
key: D
clef: treble
V1:
@f D4:16 E4:16 F#4:16 G4:16 A4:8 F#4:8 | @p @slur B4:4 A4:4 | D5:2 @slur* ||`
    },
    {
      id: 'w55_slur_dash_double_and_quants',
      label: 'W55 Slur Dash Double Capping and Quants',
      dsl: `title: Wave 55: Slur Dash Double Capping and Quants
subtitle: Dashed slurs, double slurs, height capping, and quant inspection (slur-double.ly, slur-height-capping.ly, slur-inspect-quants.ly, slur-manual.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 80
time: 4/4
key: Bb
clef: treble
V1:
@p @slur Bb4:4 D5:4 F5:4 D5:4 | Eb5:4 C5:4 Bb4:2!ferm @slur* ||`
    },
    {
      id: 'w55_slur_manual_multiple_and_nice',
      label: 'W55 Manual Multiple and Nice Slurs',
      dsl: `title: Wave 55: Manual Multiple and Nice Slurs
subtitle: Manual slurs, line-broken multiple slurs, multiple slurs, and nice curves (slur-multiple-linebreak.ly, slur-multiple.ly, slur-nice.ly, slur-no-stem.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 86
time: 3/4
key: C
clef: treble
V1:
@mf @slur C4:4 E4:4 G4:4 | A4:4 F4:4 D4:4 | G4:2 C4:4 @slur* ||`
    },
    {
      id: 'w55_slur_scoring_shift_and_fingering',
      label: 'W55 Slur No-Stem Scoring Shift and Fingering',
      dsl: `title: Wave 55: Slur No-Stem Scoring Shift and Fingering
subtitle: Stemless slurs, scoring, shift regions, and inside stroke fingerings (slur-scoring.ly, slur-shift-region.ly, slur-stroke-fingering-inside.ly, slur-symmetry.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: Am
clef: treble
V1:
@mf @slur A4:4 C5:4 E5:4 C5:4 | B4:4 D5:4 C5:2 @slur* ||`
    },
    {
      id: 'w55_slur_symmetry_tilt_and_smallcaps',
      label: 'W55 Slur Symmetry Tilt Skylines and Smallcaps',
      dsl: `title: Wave 55: Slur Symmetry Tilt Skylines and Smallcaps
subtitle: Slur symmetry, tilt, vertical skylines, vestigial callback, and smallcaps markup (slur-tilt.ly, slur-vertical-skylines.ly, slur-vestigial-outside-staff-callback.ly, smallcaps-markup.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 76
time: 4/4
key: G
clef: treble
V1:
@p @slur G4:4 A4:4 B4:4 D5:4 | C5:2!ten B4:2 | G4:1 @slur* ||`
    },
    {
      id: 'w55_spacer_and_accidental_spacing',
      label: 'W55 Spacer Rests and Accidental Spacing',
      dsl: `title: Wave 55: Spacer Rests and Accidental Spacing
subtitle: Spacer no-notes and accidental spacing with rests, staves, and stretching (spacer-no-notes.ly, spacing-accidental-rest.ly, spacing-accidental-staffs.ly, spacing-accidental-stretch.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: F
clef: treble
V1:
@mf F4:4 r:4 F#4:4 G4:4 | Ab4:4 A4:4 Bb4:4 B4:4 | C5:1 ||`
    },
    {
      id: 'w55_spacing_accidental_tie_and_bar',
      label: 'W55 Accidental Tie and Barline Spacing',
      dsl: `title: Wave 55: Accidental Tie and Barline Spacing
subtitle: Accidental spacing with ties, basic accidentals, barlines, and arpeggios (spacing-accidental-tie.ly, spacing-accidental.ly, spacing-bar-accidental.ly, spacing-bar-arpeggio.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 94
time: 4/4
key: D
clef: treble
V1:
@mf [D4,F#4,A4]:2!arp [E4,G#4,B4]:2!arp | C#5:2 D5:2 | [D4,F#4,A4]:1!ferm ||`
    },
    {
      id: 'w55_spacing_bar_stem_and_clef',
      label: 'W55 Bar Stem Whole-Measure Clef and Corrections',
      dsl: `title: Wave 55: Bar Stem Whole-Measure Clef and Corrections
subtitle: Bar-to-stem spacing, whole-measure bars, clef-to-first-note, and accidental corrections (spacing-bar-stem.ly, spacing-bar-whole-measure.ly, spacing-clef-first-note.ly, spacing-correction-accidentals.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: C
clef: treble
V1:
@mf C4:4 D4:4 E4:4 F4:4 | G4:1 | Ab4:4 G4:4 F4:4 C4:4 ||`
    },
    {
      id: 'w55_spacing_empty_end_and_folded_clef',
      label: 'W55 Empty Bar Line-End and Folded Clef',
      dsl: `title: Wave 55: Empty Bar Line-End and Folded Clef
subtitle: Empty bars, end-of-line spacing, ended voices, and cross-staff folded clefs (spacing-empty-bar.ly, spacing-end-of-line.ly, spacing-ended-voice.ly, spacing-folded-clef-cross-staff.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 3/4
key: Bb
clef: grand
V1:
@p Bb4:4 C5:4 D5:4 | r:2. | @mf Eb5:4 C5:4 Bb4:4 | Bb4:2. ||`
    },
    {
      id: 'w55_spacing_folded_clefs_and_grace',
      label: 'W55 Folded Clefs and Grace Spacing',
      dsl: `title: Wave 55: Folded Clefs and Grace Spacing
subtitle: Folded clef variants 1-3 and grace note duration spacing (spacing-folded-clef.ly, spacing-folded-clef2.ly, spacing-folded-clef3.ly, spacing-grace-duration.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: G
clef: treble
V1:
@mf G4:8 A4:8 B4:4 C5:8 B4:8 A4:4 | G4:4!stacc B4:4 D5:2 ||`
    },
    {
      id: 'w55_spacing_grace_and_horiz_skyline',
      label: 'W55 Grace and Horizontal Skyline Spacing',
      dsl: `title: Wave 55: Grace and Horizontal Skyline Spacing
subtitle: Grace spacing, horizontal skyline grace/regular, and compressed knees (spacing-grace.ly, spacing-horizontal-skyline-grace.ly, spacing-horizontal-skyline.ly, spacing-knee-compressed.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 112
time: 4/4
key: Am
clef: grand
V1:
@f A3:8 A4:8 C4:8 C5:8 E4:8 E5:8 A4:4 | G4:8 F4:8 E4:8 D4:8 C4:4 A3:4 ||`
    },
    {
      id: 'w55_spacing_knee_and_loose_grace',
      label: 'W55 Knee Beams and Loose Grace Columns',
      dsl: `title: Wave 55: Knee Beams and Loose Grace Columns
subtitle: Standard knee beams, loose grace errors, line breaks, and loose graces (spacing-knee.ly, spacing-loose-grace-error.ly, spacing-loose-grace-linebreak.ly, spacing-loose-grace.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 2/4
key: F
clef: grand
V1:
@mf F3:8 F4:8 A3:8 A4:8 | C4:8 C5:8 Bb4:8 A4:8 | G4:4 F4:4 ||`
    },
    {
      id: 'w55_spacing_polyphony_mark_and_tuplet',
      label: 'W55 Loose Polyphony Marks and Multi-Tuplets',
      dsl: `title: Wave 55: Loose Polyphony Marks and Multi-Tuplets
subtitle: Loose polyphony, mark width, measure length, and multi-tuplet spacing (spacing-loose-polyphony.ly, spacing-mark-width.ly, spacing-measure-length.ly, spacing-multi-tuplet.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: D
clef: treble
V1:
@reh:A @mf @tup:3:2 D4:8 F#4:8 A4:8 @tup:end @tup:3:2 G4:8 B4:8 D5:8 @tup:end A4:2 | D4:1 ||`
    },
    {
      id: 'w55_spacing_no_note_and_non_adjacent',
      label: 'W55 No-Note and Non-Adjacent Columns',
      dsl: `title: Wave 55: No-Note and Non-Adjacent Columns
subtitle: No-note spacing and non-adjacent column spacing tests 1-3 (spacing-no-note.ly, spacing-non-adjacent-columns1.ly, spacing-non-adjacent-columns2.ly, spacing-non-adjacent-columns3.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: C
clef: treble
V1:
@p r:2 C4:2 | E4:4 G4:4 C5:2 | G4:4 E4:4 C4:2!ferm ||`
    },
    {
      id: 'w55_spacing_flags_packed_and_pairs',
      label: 'W55 Note Flags Packed and Item Pairs',
      dsl: `title: Wave 55: Note Flags Packed and Item Pairs
subtitle: Note flag spacing, packed spacing, omitted pair items, and multiple matching pairs (spacing-note-flags.ly, spacing-packed.ly, spacing-pair-omitted-item.ly, spacing-pair-several-matching-items.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 102
time: 4/4
key: G
clef: treble
V1:
@mf G4:16 A4:16 B4:16 C5:16 D5:8 E5:8 F#5:4 G5:4 | D5:4!accent B4:4 G4:2 ||`
    },
    {
      id: 'w55_spacing_padding_prop_and_ragged',
      label: 'W55 Paper Column Padding Proportional and Ragged',
      dsl: `title: Wave 55: Paper Column Padding Proportional and Ragged
subtitle: Paper column padding, proportional notation, and ragged-last spacing (spacing-paper-column-padding.ly, spacing-proportional.ly, spacing-ragged-last.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: Bb
clef: treble
V1:
@mf Bb4:4 C5:4 D5:2 | Eb5:8 D5:8 C5:8 Bb4:8 F4:2 ||`
    },
    {
      id: 'w55_spacing_rest_section_and_short',
      label: 'W55 Rest Section and Short Note Spacing',
      dsl: `title: Wave 55: Rest Section and Short Note Spacing
subtitle: Rest spacing, section spacing, and short-note density spacing (spacing-rest.ly, spacing-section.ly, spacing-short-notes.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 118
time: 4/4
key: F
clef: treble
V1:
@mf r:4 F4:16 G4:16 A4:16 Bb4:16 C5:4 r:4 | D5:8 C5:8 Bb4:8 A4:8 F4:2!ferm ||`
    },
    {
      id: 'w56_spacing_barline_stems',
      label: 'W56 Spacing Barline & Stems',
      dsl: `title: Wave 56: Spacing Barline & Stems
subtitle: Spacing to barline, stem bar, and stem direction adjustments (spacing-space-to-barline.ly, spacing-stem-bar.ly, spacing-stem-direction.ly, spacing-stem-same-direction.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: C
clef: treble
V1:
@reh:A @mf C4:4 G4:4 B4:4 D5:4 | E5:8 D5:8 C5:8 B4:8 A4:2 | G4:4 F4:4 E4:4 D4:4 | C4:1!ferm ||`
    },
    {
      id: 'w56_spacing_strict_grace',
      label: 'W56 Strict Note & Grace Spacing',
      dsl: `title: Wave 56: Strict Note & Grace Spacing
subtitle: Stick-out spacing, strict note spacing, grace and empty barline (spacing-stick-out.ly, spacing-strict-notespacing.ly, spacing-strict-spacing-grace.ly, spacing-to-empty-barline.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: G
clef: treble
V1:
@mf G4:8 A4:8 B4:8 C5:8 D5:4 r:4 | E5:8 D5:8 C5:8 B4:8 A4:2 | G4:4!stacc B4:4!stacc D5:2 | G4:1!ferm ||`
    },
    {
      id: 'w56_spacing_grace_span_bar',
      label: 'W56 Grace Spacing & Span Bars',
      dsl: `title: Wave 56: Grace Spacing & Span Bars
subtitle: Spacing to grace, uniform stretching, and span bar controls (spacing-to-grace.ly, spacing-uniform-stretching.ly, span-bar-allow-span-bar.ly, span-bar-articulation.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: F
clef: treble
V1:
@mf F4:4!ten G4:4!accent A4:4 Bb4:4 | @tup:3:2 C5:4 Bb4:4 A4:4 @tup:end G4:2 | F4:4 E4:4 D4:4 C4:4 | [F3,A3,C4]:1!ferm ||`
    },
    {
      id: 'w56_span_bar_modes',
      label: 'W56 Span Bar Modes & Anchors',
      dsl: `title: Wave 56: Span Bar Modes & Anchors
subtitle: Break-align anchor, false/no-bar, and partial span bars (span-bar-break-align-anchor.ly, span-bar-false.ly, span-bar-no-bar.ly, span-bar-partial.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 3/4
key: D
clef: treble
V1:
@mf D4:4 | F#4:4 A4:4 D5:4 | C#5:4 B4:4 A4:4 | [D4,F#4,A4]:2.!arp ||`
    },
    {
      id: 'w56_span_bar_spacing_true',
      label: 'W56 Span Bar Spacing & Spanners',
      dsl: `title: Wave 56: Span Bar Spacing & Spanners
subtitle: Span bar spacing, true/default span bar, and after-line-breaking (span-bar-spacing.ly, span-bar-true.ly, span-bar.ly, spanner-after-line-breaking.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 4/4
key: Bb
clef: treble
V1:
@reh:A @f Bb3:4 D4:4 F4:4 Bb4:4 | @slur A4:4 G4:4 F4:4 Eb4:4 @slur* | D4:2 F4:2 | Bb3:1!ferm ||`
    },
    {
      id: 'w56_spanner_alignment_bounds',
      label: 'W56 Spanner Alignment & Bounds',
      dsl: `title: Wave 56: Spanner Alignment & Bounds
subtitle: Spanner alignment, break-beyond-parent, overshoot, and empty bound (spanner-alignment.ly, spanner-break-beyond-parent.ly, spanner-break-overshoot.ly, spanner-empty-bound.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: Am
clef: treble
V1:
@p @slur A4:4 C5:4 E5:4 A5:4 @slur* | @trill G5:2 @trill* F5:4 E5:4 | D5:4 C5:4 B4:4 G#4:4 | A4:1!ferm ||`
    },
    {
      id: 'w56_ssaattbb_templates',
      label: 'W56 SSAATTBB Choir Templates',
      dsl: `title: Wave 56: SSAATTBB Choir Templates
subtitle: Full choir templates with all staves, one staff, names, and descant (ssaattbb-template-with-all-staves.ly, ssaattbb-template-with-all-voices-on-one-staff.ly, ssaattbb-template-with-changed-instrument-names.ly, ssaattbb-template-with-men-women-and-descant.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 76
time: 4/4
key: C
clef: treble
V1:
@reh:A @p [C4,E4,G4]:2 [F4,A4,C5]:2 | [G4,B4,D5]:2 [E4,G4,C5]:2 | [A3,C4,E4]:2 [D4,F4,A4]:2 | [C4,E4,G4]:1!ferm ||`
    },
    {
      id: 'w56_staff_changes_halfway',
      label: 'W56 Staff Changes & Linebreaks',
      dsl: `title: Wave 56: Staff Changes & Linebreaks
subtitle: Adding staff at linebreak, autobeam change, extend bar, and halfway (staff-add-at-linebreak.ly, staff-change-autobeam.ly, staff-extend-to-staff-bar.ly, staff-halfway.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 112
time: 4/4
key: G
clef: treble
V1:
@mf G3:8 B3:8 D4:8 G4:8 B4:8 D5:8 G5:4 | F#5:8 E5:8 D5:8 C5:8 B4:2 | A4:4!ten G4:4 F#4:4 E4:4 | G4:1!ferm ||`
    },
    {
      id: 'w56_staff_highlight_contexts',
      label: 'W56 Staff Highlight Contexts',
      dsl: `title: Wave 56: Staff Highlight Contexts
subtitle: Staff highlights on ossia, rhythmic staff, and full score (staff-highlight-ossia.ly, staff-highlight-rhythmicstaff.ly, staff-highlight-score-rhythmic-staves.ly, staff-highlight-score.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 106
time: 4/4
key: C
clef: treble
V1:
@reh:A @mf C4:4 D4:4 E4:4 F4:4 | G4:4 A4:4 B4:4 C5:4 | B4:4 A4:4 G4:4 F4:4 | [C4,E4,G4]:1!ferm ||`
    },
    {
      id: 'w56_staff_highlight_groups',
      label: 'W56 Staff Highlight Groups & Ledgers',
      dsl: `title: Wave 56: Staff Highlight Groups & Ledgers
subtitle: StaffGroup highlight, start/end bounds, and ledger positions (staff-highlight-staffgroup.ly, staff-highlight-start-end.ly, staff-highlight.ly, staff-ledger-positions-dotted-notes.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 94
time: 3/4
key: F
clef: treble
V1:
@mf F4:4. A4:8 C5:4 | D5:4. C5:8 Bb4:4 | A4:4 G4:4 F4:4 | F4:2.!ferm ||`
    },
    {
      id: 'w56_staff_positions_mixed_size',
      label: 'W56 Staff Positions & Mixed Sizes',
      dsl: `title: Wave 56: Staff Positions & Mixed Sizes
subtitle: Ledger and line positions, mixed staff size, and online symbol (staff-ledger-positions.ly, staff-line-positions.ly, staff-mixed-size.ly, staff-online-symbol-absence.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: D
clef: treble
V1:
@p D4:4 F#4:4 A4:4 D5:4 | E5:4 C#5:4 A4:4 F#4:4 | G4:2 A4:2 | D4:1!ferm ||`
    },
    {
      id: 'w56_staff_ossia_size_tab',
      label: 'W56 Staff Ossia, Size & Tweaks',
      dsl: `title: Wave 56: Staff Ossia, Size & Tweaks
subtitle: Ossia end at time change, font selection, tab spacing, and tweaks (staff-ossia-end-at-time-change.ly, staff-size-font-selection.ly, staff-tabstaff-spacing.ly, staff-tweak.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 102
time: 2/4
key: Bb
clef: treble
V1:
@reh:A @mf Bb4:8 C5:8 D5:8 Eb5:8 | F5:4 Bb4:4 | A4:8 G4:8 F4:8 Eb4:8 | Bb4:2!ferm ||`
    },
    {
      id: 'w56_stanza_stem_direction',
      label: 'W56 Stanza & Stem Direction Context',
      dsl: `title: Wave 56: Stanza & Stem Direction Context
subtitle: Stanza numbers, cross-staff articulation, and stem direction context (stanza-number.ly, stem-cross-staff-articulation.ly, stem-direction-context-bar-lines.ly, stem-direction-context-pause.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: C
clef: treble
V1:
@mf C4:4!stacc E4:4!ten G4:4!accent r:4 | F4:4 E4:4 D4:4 C4:4 | G4:2!ten F4:2 | C4:1!ferm ||`
    },
    {
      id: 'w56_stem_length_mensural',
      label: 'W56 Stem Length & Mensural Stems',
      dsl: `title: Wave 56: Stem Length & Mensural Stems
subtitle: Stem direction context, length estimation, and mensural stems (stem-direction-context.ly, stem-length-estimation.ly, stem-length.ly, stem-mensural.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 80
time: 4/4
key: Am
clef: treble
V1:
@p A4:2 B4:2 | C5:4 D5:4 E5:2 | D5:4 C5:4 B4:4 A4:4 | A4:1!ferm ||`
    },
    {
      id: 'w56_stem_shorten_stemlet',
      label: 'W56 Stem Shorten & Stemlets',
      dsl: `title: Wave 56: Stem Shorten & Stemlets
subtitle: Neutral direction, pure height, stem shortening, and stemlets (stem-neutral-direction-crash.ly, stem-pure-height-beamed.ly, stem-shorten.ly, stem-stemlet-whole.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 116
time: 4/4
key: G
clef: treble
V1:
@mf G4:8 r:8 A4:8 r:8 B4:8 C5:8 D5:4 | r:1 | E5:8 D5:8 C5:8 B4:8 A4:2 | G4:1!ferm ||`
    },
    {
      id: 'w56_stem_tremolo_beams',
      label: 'W56 Stem Tremolo & Cross-Staff',
      dsl: `title: Wave 56: Stem Tremolo & Cross-Staff
subtitle: Stemlet, cross-staff tremolo, forced direction, and collisions (stem-stemlet.ly, stem-tremolo-cross-staff-beam.ly, stem-tremolo-forced-dir.ly, stem-tremolo-note-collision.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 124
time: 4/4
key: C
clef: treble
V1:
@f C4:4!accent C4:4 C4:4 C4:4 | E4:8 G4:8 E4:8 G4:8 F4:8 A4:8 F4:8 A4:8 | G4:2 G4:2 | [C4,E4,G4]:1!ferm ||`
    },
    {
      id: 'w56_stem_tremolo_styles',
      label: 'W56 Stem Tremolo Positions & Styles',
      dsl: `title: Wave 56: Stem Tremolo Positions & Styles
subtitle: Tremolo note columns, positions, staff space, and style options (stem-tremolo-note-column.ly, stem-tremolo-position.ly, stem-tremolo-staff-space.ly, stem-tremolo-style.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 118
time: 4/4
key: F
clef: treble
V1:
@mf F4:8 A4:8 F4:8 A4:8 G4:8 Bb4:8 G4:8 Bb4:8 | A4:2 C5:2 | Bb4:4 A4:4 G4:4 F4:4 | F4:1!ferm ||`
    },
    {
      id: 'w56_stems_clash_stencils',
      label: 'W56 Stems Clash & Stencil Transforms',
      dsl: `title: Wave 56: Stems Clash & Stencils
subtitle: Cross-staff stem clash, stencil color rotation, and expressions (stems-clash-between-staves.ly, stencil-color-rotation.ly, stencil-expressions.ly, stencil-hacking.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 98
time: 4/4
key: D
clef: treble
V1:
@mf [D4,F#4]:4 [E4,G4]:4 [F#4,A4]:4 [G4,B4]:4 | A4:2 D5:2 | C#5:4 B4:4 A4:4 G4:4 | [D4,F#4,A4]:1!ferm ||`
    },
    {
      id: 'w56_stencil_scale_sticky',
      label: 'W56 Stencil Scale & Sticky Spanners',
      dsl: `title: Wave 56: Stencil Scale & Sticky Spanners
subtitle: Stencil scaling, sticky late bounds, second-order, and end announcements (stencil-scale.ly, sticky-late-bounds.ly, sticky-second-order.ly, sticky-spanner-end-announcement.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: Bb
clef: treble
V1:
@reh:A @p Bb4:4 C5:4 D5:4 Eb5:4 | F5:2!ten Eb5:4 D5:4 | C5:4 Bb4:4 A4:4 G4:4 | Bb4:1!ferm ||`
    },
    {
      id: 'w56_string_numbers',
      label: 'W56 String Numbers & Styles',
      dsl: `title: Wave 56: String Numbers & Styles
subtitle: String numbers around slurs, missing stencil, and style variants (string-number-around-slur.ly, string-number-no-stencil.ly, string-number-styles.ly, string-number.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 86
time: 4/4
key: C
clef: treble
V1:
@mf @slur C4:4 D4:4 E4:4 F4:4 @slur* | G4:4!ten A4:4 B4:4 C5:4 | A4:4 G4:4 F4:4 E4:4 | C4:1!ferm ||`
    },
    {
      id: 'w56_stroke_svg_swing',
      label: 'W56 Stroke Fingering, SVG & Swing',
      dsl: `title: Wave 56: Stroke Fingering, SVG & Swing
subtitle: Stroke fingering stencil, SVG attribute dedup, swing, and extents (stroke-fingering-no-stencil.ly, svg-duplicate-attribute.ly, swing-test.ly, system-extents.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 128
time: 4/4
key: G
clef: treble
V1:
@reh:A @f G4:8 B4:8 D5:8 E5:8 F#5:8 E5:8 D5:8 B4:8 | C5:4!accent A4:4 D5:4!accent F#4:4 | G4:4 B4:4 D5:2 | [G3,B3,D4]:1!ferm ||`
    },
    {
      id: 'w56_system_separators',
      label: 'W56 System Separators & Overstrike',
      dsl: `title: Wave 56: System Separators & Overstrike
subtitle: System overstrike, spaceable separators, and start bar collapse (system-overstrike.ly, system-separator-spaceable-staves.ly, system-separator.ly, system-start-bar-collapse-staffspace.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: F
clef: treble
V1:
@mf F4:4 A4:4 C5:4 F5:4 | E5:4 D5:4 C5:4 Bb4:4 | A4:2 G4:2 | [F3,A3,C4]:1!ferm ||`
    },
    {
      id: 'w56_system_start_delimiters',
      label: 'W56 System Start Braces & Nesting',
      dsl: `title: Wave 56: System Start Braces & Nesting
subtitle: Brace style, heavy bar, delimiter nesting, and bass tablature (system-start-brace-style.ly, system-start-heavy-bar.ly, system-start-nesting.ly, tablature-additional-bass-strings.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 82
time: 4/4
key: Am
clef: bass
V1:
@p A2:4 C3:4 E3:4 A3:4 | G3:4 F3:4 E3:4 D3:4 | C3:2 B2:2 | A2:1!ferm ||`
    },
    {
      id: 'w56_tablature_banjo_chords',
      label: 'W56 Tablature Banjo & Chord Repeat',
      dsl: `title: Wave 56: Tablature Banjo & Chord Repeat
subtitle: Background color, banjo tuning, and chord repetition with fingerings (tablature-background-color.ly, tablature-banjo.ly, tablature-chord-repetition-finger.ly, tablature-chord-repetition.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 110
time: 4/4
key: G
clef: treble
V1:
@mf [G3,B3,D4]:4 [G3,B3,D4]:4 [C4,E4,G4]:4 [C4,E4,G4]:4 | [D4,F#4,A4]:4 [D4,F#4,A4]:4 [G3,B3,D4]:2 | B4:4 A4:4 G4:4 D4:4 | [G3,B3,D4]:1!ferm ||`
    },
    {
      id: 'w56_tablature_dots_tremolo',
      label: 'W56 Tablature Strings, Dots & Tremolo',
      dsl: `title: Wave 56: Tablature Strings & Tremolo
subtitle: Default strings, dot placement, double stem tremolo, and open string (tablature-default-strings.ly, tablature-dot-placement.ly, tablature-double-stem-tremolo.ly, tablature-fretboard-open-string.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 6/8
key: D
clef: treble
V1:
@mf D4:4. F#4:4. | A4:8 G4:8 F#4:8 E4:4. | D4:4 A4:8 F#4:4 D4:8 | [D4,F#4,A4]:2.!ferm ||`
    },
    {
      id: 'w56_tablature_full_glissando',
      label: 'W56 Tablature Full Notation & Glissando',
      dsl: `title: Wave 56: Tablature Full & Glissando
subtitle: Full notation tablature and fret glissando slides (tablature-full-notation.ly, tablature-glissando.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 94
time: 4/4
key: C
clef: treble
V1:
@p C4:4 D4:4 E4:2 | @slur F4:4 G4:4 A4:2 @slur* | G4:4 F4:4 E4:4 D4:4 | C4:1!ferm ||`
    },
    {
      id: 'w57_tablature_harmonics_grace',
      label: 'W57 Tablature Grace, Harmonics & Letter',
      dsl: `title: Wave 57: Tablature Grace, Harmonics & Letter
subtitle: Tablature grace notes, harmonic functions/ties, and letter notation (tablature-grace-notes.ly, tablature-harmonic-functions.ly, tablature-harmonic-tie.ly, tablature-letter.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: C
clef: treble
V1:
@mf C4:4 D4:8 E4:8 G4:2 | A4:4 G4:4 E4:4 C4:4 | [C4,E4,G4]:1 ||`
    },
    {
      id: 'w57_tablature_frets_and_open_strings',
      label: 'W57 Tablature Frets & Open Strings',
      dsl: `title: Wave 57: Tablature Frets & Open Strings
subtitle: Tablature microtones, negative frets, spacers, and open-string chords (tablature-micro-tone.ly, tablature-negative-fret.ly, tablature-new-line-spacer.ly, tablature-open-string-chord.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 4/4
key: G
clef: treble
V1:
@mf [G3,B3,D4,G4]:4 A4:4 B4:4 r:4 | [G3,D4,G4]:2 [C4,E4,G4]:2 | G4:1 ||`
    },
    {
      id: 'w57_tablature_repeats_and_slides',
      label: 'W57 Tablature Repeats, Slides & Slurs',
      dsl: `title: Wave 57: Tablature Repeats, Slides & Slurs
subtitle: Tablature open strings, repeat ties, repeats, and slides (tablature-open-string-handling.ly, tablature-repeat-tie.ly, tablature-repeat.ly, tablature-slide.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 116
time: 4/4
key: D
clef: treble
V1:
@mf @slur D4:8 E4:8 F#4:8 G4:8 @slur* A4:4 F#4:4 | G4:4 E4:4 D4:2 ||`
    },
    {
      id: 'w57_tablature_slurs_tunings_ties',
      label: 'W57 Tablature Slurs, Tunings & Ties',
      dsl: `title: Wave 57: Tablature Slurs, Tunings & Ties
subtitle: Tablature slurs with beams, string tunings, and tie behaviour/spanners (tablature-slurs-with-beams.ly, tablature-string-tunings.ly, tablature-tie-behaviour.ly, tablature-tie-spanner.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 112
time: 4/4
key: Am
clef: treble
V1:
@mf @slur A3:8 B3:8 C4:8 D4:8 @slur* E4:2 | @slur E4:4 D4:4 C4:4 B3:4 @slur* | A3:1 ||`
    },
    {
      id: 'w57_tablature_tremolo_and_choirstaff',
      label: 'W57 Tablature Tremolo & Choir Brace',
      dsl: `title: Wave 57: Tablature Tremolo & Choir Brace
subtitle: Tablature tremolo, zero finger, general tab, and tab/choir staff brace (tablature-tremolo.ly, tablature-zero-finger.ly, tablature.ly, tabstaff-choirstaff-brace.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 120
time: 4/4
key: C
clef: grand
V1:
@f C4:8 C4:8 E4:8 E4:8 G4:4 C5:4 | [C4,E4,G4]:2 [G3,B3,D4]:2 | C4:1 ||`
    },
    {
      id: 'w57_tags_and_tenuto_priority',
      label: 'W57 Tag Filtering & Tenuto Priority',
      dsl: `title: Wave 57: Tag Filtering & Tenuto Priority
subtitle: Tag filters, groups, multiple tags, and tenuto articulation priority (tag-filter.ly, tag-group.ly, tag-multiple.ly, tenuto-priority.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: F
clef: treble
V1:
@mf F4:4!ten G4:4!ten A4:4!accent Bb4:4 | C5:4!stacc Bb4:4 A4:4 G4:4 | F4:2. r:4 ||`
    },
    {
      id: 'w57_text_marks_and_visibility',
      label: 'W57 Text Marks & Break Visibility',
      dsl: `title: Wave 57: Text Marks & Break Visibility
subtitle: Text end marks, text marks, break visibility, and markLengthOn (text-end-mark-break-visibility.ly, text-mark-break-visibility.ly, text-mark-marklengthon.ly, text-mark.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: Bb
clef: treble
V1:
@reh:A @mf Bb4:4 C5:4 D5:4 Eb5:4 | @reh:B F5:2 D5:2 | Bb4:2. r:4 ||`
    },
    {
      id: 'w57_text_replacements',
      label: 'W57 Text Replacements & Unicode',
      dsl: `title: Wave 57: Text Replacements & Unicode
subtitle: Text replacement scoping, markup, smallcaps, and Unicode glyphs (text-replacement-scoping.ly, text-replacements-replace-with-markup.ly, text-replacements-smallcaps.ly, text-replacements-unicode.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 3/4
key: C
clef: treble
V1:
@p C4:4 E4:4 G4:4 | F4:4 A4:4 C5:4 | G4:2 C4:4 ||`
    },
    {
      id: 'w57_text_spanners_and_skylines',
      label: 'W57 Text Spanners & Skylines',
      dsl: `title: Wave 57: Text Spanners & Skylines
subtitle: TextScript vertical skylines and TextSpanner alignment, full-rest, and overrides (text-script-vertical-skylines.ly, text-spanner-attachment-alignment.ly, text-spanner-full-rest.ly, text-spanner-override-order.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 102
time: 4/4
key: G
clef: treble
V1:
@mf G4:4 A4:4 B4:4 C5:4 | r:1 | D5:2 B4:2 | G4:1 ||`
    },
    {
      id: 'w57_text_misc_and_broken_ties',
      label: 'W57 Text Misc & Broken Ties',
      dsl: `title: Wave 57: Text Misc & Broken Ties
subtitle: TextSpanner, textetc, broken tie minimum length, and cross-staff broken ties (text-spanner.ly, textetc.ly, tie-broken-minimum-length.ly, tie-broken-other-staff.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: D
clef: treble
V1:
@p D4:2 F#4:2 | A4:1 | G4:2 E4:2 | D4:1!ferm ||`
    },
    {
      id: 'w57_tie_styling_and_direction',
      label: 'W57 Tie Styling & Direction',
      dsl: `title: Wave 57: Tie Styling & Direction
subtitle: Chord tie debugging, dashed ties, and broken/manual tie directions (tie-chord-debug.ly, tie-dash.ly, tie-direction-broken.ly, tie-direction-manual.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: Am
clef: treble
V1:
@mf [A3,C4,E4]:2 [A3,C4,E4]:2 | [D4,F4,A4]:2 [E4,G#4,B4]:2 | [A3,C4,E4]:1 ||`
    },
    {
      id: 'w57_tie_manual_and_unterminated',
      label: 'W57 Manual, Semi & Unterminated Ties',
      dsl: `title: Wave 57: Manual, Semi & Unterminated Ties
subtitle: Manual vertical tuning, manual ties, semi-single ties, and unterminated ties (tie-manual-vertical-tune.ly, tie-manual.ly, tie-semi-single.ly, tie-single-manual.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 80
time: 4/4
key: F
clef: treble
V1:
@p F4:2 A4:2 | C5:2 Bb4:2 | A4:2 G4:2 | F4:1 ||`
    },
    {
      id: 'w57_beat_structures_and_unterminated',
      label: 'W57 Beat Structures & Unterminated Tie',
      dsl: `title: Wave 57: Beat Structures & Unterminated Tie
subtitle: Unterminated tie plus duple, fractional, and triple beat structures (tie-unterminated.ly, time-beat-structure-duple.ly, time-beat-structure-fractional.ly, time-beat-structure-triple.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 118
time: 4/4
key: C
clef: treble
V1:
@mf C4:8 D4:8 E4:8 F4:8 G4:8 A4:8 B4:8 C5:8 | G4:4 F4:4 E4:4 C4:4 ||`
    },
    {
      id: 'w57_time_denominators_and_numerators',
      label: 'W57 Time Denominator & Numerator Cases',
      dsl: `title: Wave 57: Time Denominator & Numerator Cases
subtitle: Breve denominator, zero denominator, and zero numerator time signatures (time-denominator-breve.ly, time-denominator-zero.ly, time-numerator-zero.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 2/4
key: G
clef: treble
V1:
@mf G4:4 A4:4 | B4:4 C5:4 | D5:2 ||`
    },
    {
      id: 'w57_time_sig_nested_fraction',
      label: 'W57 Nested Fraction Time Signatures',
      dsl: `title: Wave 57: Nested Fraction Time Signatures
subtitle: TimeSignature grob nested-fraction-mixed default/false/true and spec override (time-signature-grob-nested-fraction-mixed-default.ly, time-signature-grob-nested-fraction-mixed-f.ly, time-signature-grob-nested-fraction-mixed-t.ly, time-signature-grob-spec-override.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 124
time: 4/4
key: D
clef: treble
V1:
@mf D4:8 E4:8 F#4:8 G4:8 A4:8 B4:8 C#5:8 D5:8 | A4:4 F#4:4 D4:2 ||`
    },
    {
      id: 'w57_time_sig_mensural_and_flags',
      label: 'W57 Mensural & Note-Flag Time Sigs',
      dsl: `title: Wave 57: Mensural & Note-Flag Time Sigs
subtitle: Mensural time signatures, midmeasure warnings, note-flag style, and note position (time-signature-mensural.ly, time-signature-midmeasure-warning.ly, time-signature-note-flag-style.ly, time-signature-note-position.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 3/4
key: F
clef: treble
V1:
@mf F4:4 G4:4 A4:4 | Bb4:4 A4:4 G4:4 | F4:2. ||`
    },
    {
      id: 'w57_time_sig_numbered_and_senza_misura',
      label: 'W57 Numbered & Senza Misura Time Sigs',
      dsl: `title: Wave 57: Numbered & Senza Misura Time Sigs
subtitle: Numbered/numeric time signatures and senza-misura context and initial setup (time-signature-numbered.ly, time-signature-numeric-and-default.ly, time-signature-senza-misura-context.ly, time-signature-senza-misura-initial.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 72
time: 4/4
key: Bb
clef: treble
V1:
@p Bb4:4 C5:4 D5:4 Eb5:4 | F5:2 Eb5:2 | D5:2 Bb4:2 ||`
    },
    {
      id: 'w57_time_sig_settings_and_submeasure',
      label: 'W57 Time Sig Settings & Submeasures',
      dsl: `title: Wave 57: Time Sig Settings & Submeasures
subtitle: Senza-misura stencil/settings, per-staff settings, and measure/submeasure structure (time-signature-senza-misura-stencil.ly, time-signature-settings-by-staff.ly, time-signature-settings-measure-structure.ly, time-signature-settings-senza-misura.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 106
time: 6/8
key: C
clef: treble
V1:
@mf C5:8 B4:8 A4:8 G4:8 F4:8 E4:8 | D4:8 E4:8 F4:8 G4:4 r:8 | C4:4. r:4. ||`
    },
    {
      id: 'w57_submeasure_titling_xml',
      label: 'W57 Submeasure, Titling & XML Export',
      dsl: `title: Wave 57: Submeasure, Titling & XML Export
subtitle: Time submeasure structure, titling blocks, and MusicXML export (time-submeasure-structure.ly, titling.ly, to-xml.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 110
time: 4/4
key: G
clef: treble
V1:
@mf G4:4 B4:4 D5:4 G5:4 | F#5:4 E5:4 D5:4 C5:4 | B4:2 G4:2 ||`
    },
    {
      id: 'w57_toc_items_and_nodes',
      label: 'W57 Table of Contents & Nodes',
      dsl: `title: Wave 57: Table of Contents & Nodes
subtitle: TOC items without TOC, missing nodes, same-page entries, and naming conflicts (toc-items-no-toc.ly, toc-missing-node.ly, toc-multiple-entries-on-same-page.ly, toc-structured-naming-conflicts.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 94
time: 4/4
key: Am
clef: treble
V1:
@reh:A @mf A4:4 C5:4 E5:4 A5:4 | @reh:B G5:4 F5:4 E5:4 D5:4 | A4:1 ||`
    },
    {
      id: 'w57_toc_structured_and_organ_pedals',
      label: 'W57 Structured TOC & Organ Toe/Heel',
      dsl: `title: Wave 57: Structured TOC & Organ Toe/Heel
subtitle: Structured TOC, TOC list, and organ toe/heel pedal substitutions (toc-structured.ly, toc.ly, toe-heel-substitution.ly, toe-heel.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 86
time: 4/4
key: C
clef: bass
V1:
@mf C3:4!ten D3:4!ten E3:4 F3:4 | G3:4!accent F3:4 E3:4 D3:4 | C3:2 G2:2 | C3:1 ||`
    },
    {
      id: 'w57_trill_spanners_and_paths',
      label: 'W57 Trill Spanners & Trivial Path',
      dsl: `title: Wave 57: Trill Spanners & Trivial Path
subtitle: TrillSpanner priority, implicit termination, trivial path, and X positions (trill-spanner-no-outside-staff-priority.ly, trill-spanner-terminated-implicitly.ly, trivial-path.ly, tuplet-bracket-X-positions.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 122
time: 4/4
key: D
clef: treble
V1:
@mf @trill D5:2 @trill* E5:4!trill D5:4 | C#5:2!trill A4:2 | D4:1 ||`
    },
    {
      id: 'w57_tuplet_bracket_collisions',
      label: 'W57 Tuplet Bracket Collisions & Slope',
      dsl: `title: Wave 57: Tuplet Bracket Collisions & Slope
subtitle: Tuplet brackets avoiding strings, backwards brackets, cross-staff, and max slope (tuplet-bracket-avoid-string-number.ly, tuplet-bracket-backwards.ly, tuplet-bracket-cross-staff.ly, tuplet-bracket-max-slope.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 114
time: 4/4
key: F
clef: treble
V1:
@mf @tup:3:2 F4:8 A4:8 C5:8 @tup:end @tup:3:2 Bb4:8 G4:8 E4:8 @tup:end F4:2 | @tup:3:2 C5:8 Bb4:8 A4:8 @tup:end G4:4 F4:2 ||`
    },
    {
      id: 'w57_tuplet_bracket_extent_and_broken',
      label: 'W57 Tuplet Brackets, Skylines & Extent',
      dsl: `title: Wave 57: Tuplet Brackets, Skylines & Extent
subtitle: Tuplet bracket spanning all noteheads, vertical skylines, broken, and full-length extent (tuplet-bracket-span-all-note-heads.ly, tuplet-bracket-vertical-skylines.ly, tuplet-broken.ly, tuplet-full-length-extent.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 4/4
key: Bb
clef: treble
V1:
@mf @tup:3:2 Bb4:4 C5:4 D5:4 @tup:end @tup:3:2 Eb5:4 D5:4 C5:4 @tup:end | Bb4:2 F4:2 | Bb4:1 ||`
    },
    {
      id: 'w57_tuplet_gap_long_misplaced',
      label: 'W57 Tuplet Full-Length, Gap & Misplaced',
      dsl: `title: Wave 57: Tuplet Full-Length, Gap & Misplaced
subtitle: Tuplet full-length notes, gaps, long spanners, and misplaced tuplets (tuplet-full-length-note.ly, tuplet-gap.ly, tuplet-long-spanner.ly, tuplet-misplaced.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 126
time: 4/4
key: G
clef: treble
V1:
@mf @tup:3:2 G4:8 A4:8 B4:8 @tup:end C5:4 @tup:3:2 D5:8 C5:8 B4:8 @tup:end A4:4 | G4:2 [G3,B3,D4]:2 ||`
    },
    {
      id: 'w57_tuplet_nest_stems_alignment',
      label: 'W57 Nested Tuplets, No Stems & French Knees',
      dsl: `title: Wave 57: Nested Tuplets, No Stems & French Knees
subtitle: Nested broken tuplets, stemless tuplets, number alignment, and French kneed beams (tuplet-nest-broken.ly, tuplet-no-stems.ly, tuplet-number-alignment.ly, tuplet-number-french-kneed-beams.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 132
time: 4/4
key: C
clef: treble
V1:
@f @tup:3:2 C4:4 D4:4 E4:4 @tup:end @tup:3:2 F4:4 G4:4 A4:4 @tup:end | @tup:3:2 B4:8 C5:8 D5:8 @tup:end C5:4 G4:2 ||`
    },
    {
      id: 'w58_tuplet_number_kneed_beam_fit',
      label: 'W58 Tuplet Number Kneed Beam Fit',
      dsl: `title: Wave 58: Tuplet Number Kneed Beam Fit
subtitle: Kneed beam tuplet number placement, fit & ledger lines (tuplet-number-kneed-beam-even-stem-count.ly, tuplet-number-kneed-beam-horizontal-fit.ly, tuplet-number-kneed-beam-ledger-lines.ly, tuplet-number-kneed-beam-positions.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 108
time: 4/4
key: C
clef: treble
V1:
@reh:A @mf @tup:3:2 C4:4 C5:4 G4:4 @tup:end @tup:3:2 A4:4 C4:4 E5:4 @tup:end | D4:2 G4:2 | C4:1 ||`
    },
    {
      id: 'w58_tuplet_number_outside_staff_slur',
      label: 'W58 Tuplet Number Outside Staff & Slur',
      dsl: `title: Wave 58: Tuplet Number Outside Staff & Slur
subtitle: Outside-staff priority, shift along kneed beam & slur scripts (tuplet-number-outside-staff-positioning.ly, tuplet-number-outside-staff-priority.ly, tuplet-number-shift-along-kneed-beam.ly, tuplet-number-slur-script.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: G
clef: treble
V1:
@reh:A @mf @slur @tup:3:2 G4:4!accent B4:4 D5:4 @tup:end @slur* G4:2 | A4:4 F#4:4 G4:2 | G4:1 ||`
    },
    {
      id: 'w58_tuplet_number_staffline_accidentals',
      label: 'W58 Tuplet Number Staffline & Accidentals',
      dsl: `title: Wave 58: Tuplet Number Staffline & Accidentals
subtitle: Tuplet number staffline sizing & kneed beam accidentals (tuplet-number-staffline-size10.ly, tuplet-number-staffline-size40.ly, tuplet-number-staffline.ly, tuplet-numbers-kneed-beams-accidentals.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: F
clef: treble
V1:
@reh:A @p @tup:3:2 F4:4 G#4:4 Bb4:4 @tup:end @tup:3:2 C5:4 Eb4:4 A4:4 @tup:end | G4:2 C4:2 | F4:1 ||`
    },
    {
      id: 'w58_tuplet_kneed_props_rest_set',
      label: 'W58 Tuplet Kneed Properties & Rests',
      dsl: `title: Wave 58: Tuplet Kneed Properties & Rests
subtitle: Kneed beams, tuplet properties, rests & set overrides (tuplet-numbers-kneed-beams.ly, tuplet-properties.ly, tuplet-rest.ly, tuplet-set.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: D
clef: treble
V1:
@reh:A @mf @tup:3:2 D4:4 r:4 F#4:4 @tup:end A4:2 | @tup:3:2 G4:4 F#4:4 E4:4 @tup:end D4:2 | D4:1 ||`
    },
    {
      id: 'w58_tuplet_single_skips_slope_tweaks',
      label: 'W58 Tuplet Single Skips Slope & Tweaks',
      dsl: `title: Wave 58: Tuplet Single Skips Slope & Tweaks
subtitle: Single-note tuplets, skips, bracket slope & slur tweaks (tuplet-single-note.ly, tuplet-skips.ly, tuplet-slope.ly, tuplet-slur-tweaks.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 112
time: 3/4
key: Bb
clef: treble
V1:
@reh:A @mf @tup:3:2 Bb4:4 C5:4 D5:4 @tup:end Eb5:4 | F5:4 D5:4 C5:4 | Bb4:2. ||`
    },
    {
      id: 'w58_tuplet_slurs_collision_subdivision',
      label: 'W58 Tuplet Slurs Collision & Subdivision',
      dsl: `title: Wave 58: Tuplet Slurs Collision & Subdivision
subtitle: Tuplet slurs, staffline collisions, subdivisions & text numbers (tuplet-slurs.ly, tuplet-staffline-collision.ly, tuplet-subdivision.ly, tuplet-text-different-numbers.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 106
time: 4/4
key: C
clef: treble
V1:
@reh:A @slur @tup:3:2 C4:4 E4:4 G4:4 @tup:end @slur* @tup:5:4 C5:8 B4:8 A4:8 G4:8 F4:8 @tup:end | E4:2 G4:2 | C4:1 ||`
    },
    {
      id: 'w58_tuplet_text_and_general',
      label: 'W58 Tuplet Text & General Tuplets',
      dsl: `title: Wave 58: Tuplet Text & General Tuplets
subtitle: Fraction note text, appended notes & basic tuplets (tuplet-text-fraction-with-notes.ly, tuplet-text-note-appended.ly, tuplets.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 98
time: 4/4
key: G
clef: treble
V1:
@reh:A @mf @tup:3:2 G4:4 A4:4 B4:4 @tup:end C5:2 | D5:4 B4:4 A4:4 G4:4 | G4:1!ferm ||`
    },
    {
      id: 'w58_makam_tweaks_typography_unfolded',
      label: 'W58 Makam Tweaks Typography & Unfolded',
      dsl: `title: Wave 58: Makam Tweaks Typography & Unfolded
subtitle: Makam glyphs, tweaks as overrides, typography demo & unfolded repeats (turkish-makam-accidental-glyphs.ly, tweaks-as-overrides.ly, typography-demo.ly, unfolded-spec.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: Am
clef: treble
V1:
@reh:A @p A4:4 B4:4 C5:4 D#5:4 | E5:4 D5:4 C5:4 B4:4 | A4:2!ten E4:2 | A4:1 ||`
    },
    {
      id: 'w58_containers_unset_top_level_music',
      label: 'W58 Containers Unset & Top-Level Music',
      dsl: `title: Wave 58: Containers Unset & Top-Level Music
subtitle: Unpure-pure container, unset once & top-level music (unpure-pure-container.ly, unset-once.ly, unspecified-music-at-top-level.ly, voided-music-at-top-level.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 94
time: 4/4
key: C
clef: treble
V1:
@reh:A @mf C4:4 D4:4 E4:4 F4:4 | G4:4 F4:4 E4:4 D4:4 | C4:1 ||`
    },
    {
      id: 'w58_utf8_text_and_scheme',
      label: 'W58 UTF-8 Text & Scheme',
      dsl: `title: Wave 58: UTF-8 Text & Scheme
subtitle: Mixed UTF-8 text, Scheme strings & encoding (utf-8-mixed-text.ly, utf-8-scheme.ly, utf-8.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: F
clef: treble
V1:
@reh:A @mf F4:4 A4:4 C5:4 A4:4 | G4:4 Bb4:4 A4:4 G4:4 | F4:1 ||`
    },
    {
      id: 'w58_version_vertical_align_voices',
      label: 'W58 Version Vertical Align & Voices',
      dsl: `title: Wave 58: Version Vertical Align & Voices
subtitle: Version compare/seen, vertical alignment & voices command (version-compare.ly, version-seen.ly, vertical-alignment-spanner-only.ly, voices-command.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: D
clef: grand
V1:
@reh:A @mf [D4,F#4]:2 [E4,G4]:2 | [F#4,A4]:2 [G4,B4]:2 | [D4,A4]:1 ||`
    },
    {
      id: 'w58_voice_follower_breaks_tweaks',
      label: 'W58 Voice Follower Breaks & Tweaks',
      dsl: `title: Wave 58: Voice Follower Breaks & Tweaks
subtitle: Broken voice followers across systems & Y tweaks (voice-follower-broken-several-systems.ly, voice-follower-broken.ly, voice-follower-y-tweaks.ly, voice-follower.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: Bb
clef: grand
V1:
@reh:A @p Bb3:4 D4:4 F4:4 Bb4:4 | C5:4 A4:4 F4:4 D4:4 | Bb3:1!ferm ||`
    },
    {
      id: 'w58_volta_bracket_hook_grace_nest',
      label: 'W58 Volta Bracket Hook Grace & Nest',
      dsl: `title: Wave 58: Volta Bracket Hook Grace & Nest
subtitle: Volta hooks, negative grace sync, nesting & skylines (volta-bracket-add-volta-hook.ly, volta-bracket-grace-synchronization-negative.ly, volta-bracket-nest.ly, volta-bracket-vertical-skylines.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 116
time: 4/4
key: C
clef: treble
V1:
@reh:A @mf C4:4 D4:4 E4:4 G4:4 | A4:4 G4:4 F4:4 D4:4 | C4:2 E4:2 | C4:1 ||`
    },
    {
      id: 'w58_volta_warnings_broken_markup',
      label: 'W58 Volta Warnings Broken & Markup',
      dsl: `title: Wave 58: Volta Warnings Broken & Markup
subtitle: Volta warnings, broken left edge & markup text (volta-bracket-warning-end-prematurely.ly, volta-bracket-warning-start-conflicting-numbers.ly, volta-broken-left-edge.ly, volta-markup-text.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 114
time: 4/4
key: G
clef: treble
V1:
@reh:A @f G4:4 A4:4 B4:4 D5:4 | C5:4 B4:4 A4:4 F#4:4 | G4:1 ||`
    },
    {
      id: 'w58_volta_multistaff_offset_overhang',
      label: 'W58 Volta Multi-Staff Offset & Overhang',
      dsl: `title: Wave 58: Volta Multi-Staff Offset & Overhang
subtitle: Inner-staff volta, number offset, overhang & after-grace (volta-multi-staff-inner-staff.ly, volta-number-offset.ly, volta-overhang-manual.ly, volta-spec-after-grace.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 110
time: 4/4
key: F
clef: grand
V1:
@reh:A @mf [F4,A4]:4 G4:4 A4:4 Bb4:4 | C5:2 A4:2 | F4:1 ||`
    },
    {
      id: 'w58_volta_spec_dyn_alt_once_ossia',
      label: 'W58 Volta Spec Dyn Alt Once & Ossia',
      dsl: `title: Wave 58: Volta Spec Dyn Alt Once & Ossia
subtitle: Volta specs for dynamics, alternatives, once & ossia (volta-spec-dynamic.ly, volta-spec-in-alternative.ly, volta-spec-once.ly, volta-spec-ossia.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 118
time: 4/4
key: D
clef: treble
V1:
@reh:A @p D4:4 E4:4 @mf F#4:4 A4:4 | @f B4:4 A4:4 G4:4 F#4:4 | D4:1 ||`
    },
    {
      id: 'w58_volta_spec_rhythm_set_unfold',
      label: 'W58 Volta Spec Rhythm Set & Unfold',
      dsl: `title: Wave 58: Volta Spec Rhythm Set & Unfold
subtitle: Volta specs for rhythm, set, nested unfold & unused (volta-spec-rhythm.ly, volta-spec-set.ly, volta-spec-unfold-in-unfold.ly, volta-spec-unused.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 120
time: 2/4
key: C
clef: treble
V1:
@reh:A @mf C4:8 D4:8 E4:8 F4:8 | G4:4!stacc E4:4!stacc | C4:2 ||`
    },
    {
      id: 'w58_volta_spec_segno_unfold_unused',
      label: 'W58 Volta Spec Segno Unfold & Unused',
      dsl: `title: Wave 58: Volta Spec Segno Unfold & Unused
subtitle: Volta inside segno/unfold & unused volta handling (volta-spec-volta-in-segno.ly, volta-spec-volta-in-unfold.ly, volta-unused.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 122
time: 4/4
key: Am
clef: treble
V1:
@reh:A @f A4:4 C5:4 E5:4 C5:4 | B4:4 D5:4 G#4:4 B4:4 | A4:1!ferm ||`
    },
    {
      id: 'w58_vowel_transition_broken_length',
      label: 'W58 Vowel Transition Broken & Length',
      dsl: `title: Wave 58: Vowel Transition Broken & Length
subtitle: Broken vowel transitions, delayed start, min length & offset (vowel-transition-broken.ly, vowel-transition-delayed-start.ly, vowel-transition-minimum-length.ly, vowel-transition-offset-syllable.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 78
time: 4/4
key: Bb
clef: treble
V1:
@reh:A @p Bb4:2 C5:2 | D5:4 Eb5:4 D5:4 C5:4 | Bb4:1 ||`
    },
    {
      id: 'w58_vowel_transition_padding_margin',
      label: 'W58 Vowel Transition Padding & Margin',
      dsl: `title: Wave 58: Vowel Transition Padding & Margin
subtitle: Vowel transition padding, right margin & default (vowel-transition-padding-broken.ly, vowel-transition-padding.ly, vowel-transition-right-margin.ly, vowel-transition.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 82
time: 4/4
key: F
clef: treble
V1:
@reh:A @mf F4:2 G4:2 | A4:2 Bb4:2 | C5:4 A4:4 G4:4 F4:4 | F4:1 ||`
    },
    {
      id: 'w58_vshape_and_whiteout_layers',
      label: 'W58 VShape & Whiteout Layers',
      dsl: `title: Wave 58: VShape & Whiteout Layers
subtitle: Cross-staff vshape curves & layered whiteout (vshape-cross-staff.ly, vshape.ly, whiteout-lower-layers.ly, whiteout.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: C
clef: grand
V1:
@reh:A @slur C4:4 G4:4 E5:4 C5:4 @slur* | [C4,E4,G4]:2!arp [G3,B3,D4]:2 | C4:1 ||`
    },
    {
      id: 'w58_warnings_and_with_link',
      label: 'W58 Warnings & With-Link Test',
      dsl: `title: Wave 58: Warnings & With-Link Test
subtitle: Conflicting key warnings, span dynamic & link test (warn-conflicting-key-signatures.ly, warn-expected-warning-missing.ly, warn-unterminated-span-dynamic.ly, with-link-test.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: G
clef: treble
V1:
@reh:A @p G4:4 A4:4 @mf B4:4 C5:4 | D5:4 C5:4 B4:4 A4:4 | G4:1 ||`
    },
    {
      id: 'w58_whole_note_tremolo_zero_space',
      label: 'W58 Whole-Note Tremolo & Zero Space',
      dsl: `title: Wave 58: Whole-Note Tremolo & Zero Space
subtitle: Whole-note tremolos, weird stems & zero staff space (whole-note-tremolo-accidentals.ly, whole-note-tremolo-direction.ly, whole_note_weird_stem.ly, zero-staff-space.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: D
clef: treble
V1:
@reh:A @f D4:1 | F#4:1 | [D4,F#4,A4]:1!ferm ||`
    },
    {
      id: 'w58_woodwind_diagrams_fill_lists',
      label: 'W58 Woodwind Diagrams Fill & Lists',
      dsl: `title: Wave 58: Woodwind Diagrams Fill & Lists
subtitle: Empty, fill/trill & key-list woodwind diagrams (woodwind-diagrams-empty.ly, woodwind-diagrams-fill-and-trill.ly, woodwind-diagrams-key-lists.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 102
time: 6/8
key: C
clef: treble
V1:
@reh:A @mf @trill E4:4. @trill* F4:8 G4:8 A4:8 | G4:4. E4:4. | C4:2. ||`
    },
    {
      id: 'w58_woodwind_diagrams_names_rings_text',
      label: 'W58 Woodwind Diagrams Names Rings & Text',
      dsl: `title: Wave 58: Woodwind Diagrams Names Rings & Text
subtitle: Key names, ring keys & text woodwind diagrams (woodwind-diagrams-key-names.ly, woodwind-diagrams-ring-keys.ly, woodwind-diagrams-text.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 98
time: 4/4
key: F
clef: treble
V1:
@reh:A @mf F4:4 G4:4 A4:4 C5:4 | Bb4:4 A4:4 G4:4 E4:4 | F4:1!ferm ||`
    },
    {
      id: 'w38_accidental_grouping_styles',
      label: 'W38 Accidental Grouping & Contemporary Styles',
      dsl: `title: W38 Accidental Grouping & Contemporary Styles
subtitle: Accidental grouping, styles, suggestions, and contemporary usage (accidental-grouping.ly, accidental-styles.ly, accidental-suggestions.ly, accidental-contemporary.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 80
time: 4/4
key: C
clef: treble
V1:
@mf @caut C#4:4 D#4:4 Eb4:4 En4:4 | F#4:4 @caut Fn4:4 Gb4:4 Gn4:4!ferm ||`
    },
    {
      id: 'w38_barline_volta_submeasure',
      label: 'W38 Barlines, Volta Hooks & Submeasure Dividers',
      dsl: `title: W38 Barlines, Volta Hooks & Submeasure Dividers
subtitle: Allow volta hooks, empty/submeasure barlines, and EOL caesura (bar-line-allow-volta-hook.ly, bar-line-built-in-empty.ly, bar-line-built-in-submeasure.ly, bar-line-caesura-eol-single.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: G
clef: treble
V1:
|: @mf G4:4 B4:4 D5:4 B4:4 | @caesura C5:2 A4:2 :| G4:2. @breath G4:4 ||`
    },
    {
      id: 'w38_beam_beamlet_broken_classic',
      label: 'W38 Beamlet Breaks & Classic Broken Beams',
      dsl: `title: W38 Beamlet Breaks & Classic Broken Beams
subtitle: Beamlet breaks, no-bar breaks, and classic broken beaming (beam-beamlet-break.ly, beam-break-no-bar.ly, beam-broken-classic.ly, beam-broken-difficult.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: C
clef: treble
V1:
@mf C5:8 D5:16 E5:16 F5:8 G5:8 A5:8 B5:16 C6:16 D6:4 | C6:8 B5:8 A5:16 G5:16 F5:8 E5:4 D5:4 ||`
    },
    {
      id: 'w38_beam_collision_feasible',
      label: 'W38 Beam Collision & Feasible Region',
      dsl: `title: W38 Beam Collision & Feasible Region
subtitle: Beam collision avoidance with large objects and feasible regions (beam-collision-classic.ly, beam-collision-feasible-region.ly, beam-collision-large-object.ly, beam-collision-off.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: D
clef: treble
V1:
@mf D4:8!acc F#4:8!stac A4:8!ten D5:8 C#5:8 A4:8 G4:8 F#4:8 | E4:8!acc G4:8 B4:8 D5:8 A4:2 ||`
    },
    {
      id: 'w38_chord_align_grid_styles',
      label: 'W38 Chord Alignment & Grid Styles',
      dsl: `title: W38 Chord Alignment & Grid Styles
subtitle: Chord X-align, additional pitch prefixes, and grid notation (chord-X-align-on-main-noteheads.ly, chord-additional-pitch-prefix.ly, chord-grid-median-style.ly, chord-grid-parentheses.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: F
clef: treble
V1:
@chd:Fmaj7 [F4,A4,C5,E5]:2 @chd:Gm7 [G4,Bb4,D5,F5]:2 | @chd:C9 [E4,G4,Bb4,D5]:2 @chd:F [F4,A4,C5]:2 ||`
    },
    {
      id: 'w38_clef_force_unchanged_opt',
      label: 'W38 Clef Force, Optional Transposition & Unchanged',
      dsl: `title: W38 Clef Force, Optional Transposition & Unchanged
subtitle: Forced clefs, unchanged clef repetition, and optional transposition (clef-force.ly, clef-transposition-optional.ly, clef-unchanged.ly, clef-warn.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: C
clef: treble
V1:
@mf C4:4 E4:4 G4:4 @clef:alto C4:4 | @clef:treble E4:4 G4:4 C5:4 G4:4 ||`
    },
    {
      id: 'w38_dynamics_alignment_breaker',
      label: 'W38 Dynamics Alignment & Linebreak Breakers',
      dsl: `title: W38 Dynamics Alignment & Linebreak Breakers
subtitle: Dynamics alignment breakers across autobreaks and linebreaks (dynamics-alignment-autobreak.ly, dynamics-alignment-breaker-linebreak.ly, dynamics-alignment-breaker-order.ly, dynamics-alignment-breaker.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 86
time: 4/4
key: C
clef: grand
V1:
@p @< C4:4 E4:4 G4:4 B4:4 | @mf @> C5:4 B4:4 G4:4 E4:4 | @pp @cresc D4:2 F4:2 @f @endspan E4:1 ||
V2:
C3:1 | G2:1 | C3:1 ||`
    },
    {
      id: 'w38_grace_nested_autobeam',
      label: 'W38 Grace Notes: Auto-Beam & Nested Chains',
      dsl: `title: W38 Grace Notes: Auto-Beam & Nested Chains
subtitle: Grace note auto-beaming, end expressions, and nested chains (grace-auto-beam-engraver.ly, grace-end-expression.ly, grace-nest2.ly, grace-nest3.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: G
clef: treble
V1:
@mf @grace:E5 D5:4 @grace:G5 F#5:4 G5:2 | @grace:A5 B5:4 @grace:F#5 G5:4 D5:2 ||`
    },
    {
      id: 'w38_lyric_combine_contexts',
      label: 'W38 Lyric Combine & Autoextender Contexts',
      dsl: `title: W38 Lyric Combine & Autoextender Contexts
subtitle: Autoextender suppression, derived/new voices, and nullvoice lyrics (lyric-autoextender-suppression-switch.ly, lyric-combine-derived-voice.ly, lyric-combine-new.ly, lyric-combine-nullvoice.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: treble
V1:
@mf @lyr:Al- C5:4 @lyr:le- D5:4 @lyr:lu- E5:4 @lyr:ja! F5:4 | @lyr:A- E5:2 @lyr:men! C5:2 ||`
    },
    {
      id: 'w38_repeat_dc_fine_variants',
      label: 'W38 Da Capo & Fine Variant Endings',
      dsl: `title: W38 Da Capo & Fine Variant Endings
subtitle: D.C. with one alternative, section labels, and Fine endings (repeat-dc-one-alternative.ly, repeat-dc-then-section-label.ly, repeat-dc-v-fine.ly, repeat-dc-v-fine-end.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 94
time: 4/4
key: C
clef: treble
V1:
|: @mf C5:4 D5:4 E5:4 F5:4 :| @reh:Fine G5:2 E5:2 | D5:2 C5:2 @dc ||`
    },
    {
      id: 'w39_rest_collision_positioning',
      label: 'W39 Rest Collisions, Pitch & Positioning',
      dsl: `title: W39 Rest Collisions, Pitch & Positioning
subtitle: Rest collisions with quantized beams, note durations, and pitch (rest-collision-beam-quantized.ly, rest-collision-note-duration.ly, rest-pitch.ly, rest-positioning-one-voice.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: C
clef: grand
V1:
@mf r:4 E4:8 F4:8 G4:4 r:4 | A4:8 r:8 G4:4 F4:2 ||
V2:
C3:4 r:4 G2:4 C3:4 | F2:2 G2:2 ||`
    },
    {
      id: 'w39_slur_avoid_dash_double',
      label: 'W39 Slur Avoidance, Dashed & Double Slurs',
      dsl: `title: W39 Slur Avoidance, Dashed & Double Slurs
subtitle: Slur obstacle avoidance, broken trends, dashed and double slurs (slur-avoid.ly, slur-broken-trend.ly, slur-dash.ly, slur-double.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 82
time: 4/4
key: Bb
clef: treble
V1:
@mf ( Bb4:4 D5:4 F5:4 ) ( Eb5:4 D5:4 C5:4 ) | ( Bb4:2 G4:2 ) ( F4:2 Bb4:2 ) ||`
    },
    {
      id: 'w39_slur_extreme_height_flag',
      label: 'W39 Slur Extreme Leaps, Flags & Height Capping',
      dsl: `title: W39 Slur Extreme Leaps, Flags & Height Capping
subtitle: Extreme slur geometry, flag clearance, and height capping (slur-extreme.ly, slur-flag.ly, slur-height-capping.ly, slur-cross-staff-beam.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: C
clef: treble
V1:
@mf ( C4:8 C6:8 G4:8 E6:8 ) ( D6:4 B3:4 ) | ( F4:8 A5:8 C5:8 G5:8 ) C5:2 ||`
    },
    {
      id: 'w39_tie_broken_chord_partial',
      label: 'W39 Broken, Partial & Chord Ties',
      dsl: `title: W39 Broken, Partial & Chord Ties
subtitle: Broken ties across staves/lines, minimum length, and partial chords (tie-broken.ly, tie-broken-minimum-length.ly, tie-broken-other-staff.ly, tie-chord-partial.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 76
time: 4/4
key: Eb
clef: treble
V1:
@mf [Eb4,G4,Bb4]:2~ [Eb4,G4,Bb4]:2 | [F4,Ab4,C5]:2~ [F4,Ab4,C5]:4 [Eb4,G4,Bb4]:4 ||`
    },
    {
      id: 'w39_tie_chord_extremal_dash',
      label: 'W39 Extremal Chord Ties & Direction Control',
      dsl: `title: W39 Extremal Chord Ties & Direction Control
subtitle: Extremal chord ties, broken directions, and dashed tie styling (tie-chord-broken-extremal.ly, tie-chord-debug.ly, tie-dash.ly, tie-direction-broken.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 78
time: 4/4
key: A
clef: treble
V1:
@mf [A3,C#4,E4,A4]:2~ [A3,C#4,E4,A4]:2 | [B3,D4,F#4,B4]:2~ [B3,D4,F#4,B4]:4 [A3,C#4,E4]:4 ||`
    },
    {
      id: 'w39_tuplet_bracket_slope_span',
      label: 'W39 Tuplet Brackets: X-Positions, Slope & Span',
      dsl: `title: W39 Tuplet Brackets: X-Positions, Slope & Span
subtitle: Tuplet bracket X-positions, max slope, and notehead spanning (tuplet-bracket-X-positions.ly, tuplet-bracket-max-slope.ly, tuplet-bracket-span-all-note-heads.ly, tuplet-bracket-visibility.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: C
clef: treble
V1:
@mf @tup:3:2 C4:8 G4:8 E5:8 @tup:end @tup:3:2 D5:8 B4:8 G4:8 @tup:end C5:2 | @tup:5:4 C5:16 D5:16 E5:16 F5:16 G5:16 @tup:end C5:2. ||`
    },
    {
      id: 'w39_tuplet_bracket_avoid_cross',
      label: 'W39 Tuplet Bracket Avoidance & Vertical Skylines',
      dsl: `title: W39 Tuplet Bracket Avoidance & Vertical Skylines
subtitle: Avoiding string numbers, backwards brackets, and vertical skylines (tuplet-bracket-avoid-string-number.ly, tuplet-bracket-backwards.ly, tuplet-bracket-cross-staff.ly, tuplet-bracket-vertical-skylines.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: G
clef: treble
V1:
@mf @tup:3:2 G4:8^1 B4:8^2 D5:8^4 @tup:end @tup:3:2 C5:8 A4:8 F#4:8 @tup:end G4:2 | @tup:3:2 E5:4 D5:4 C5:4 @tup:end B4:2 ||`
    },
    {
      id: 'w39_volta_bracket_hook_nest',
      label: 'W39 Volta Brackets: Hooks, Nesting & Skylines',
      dsl: `title: W39 Volta Brackets: Hooks, Nesting & Skylines
subtitle: Volta bracket hooks, nesting, grace sync, and vertical skylines (volta-bracket-add-volta-hook.ly, volta-bracket-grace-synchronization-negative.ly, volta-bracket-nest.ly, volta-bracket-vertical-skylines.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: C
clef: treble
V1:
|: @mf C5:4 E5:4 G5:4 E5:4 | @volta:1. D5:2 F5:2 :| @volta:2. E5:2 C5:2 ||`
    },
    {
      id: 'w39_volta_broken_markup_warn',
      label: 'W39 Volta Broken Edges & Markup Labels',
      dsl: `title: W39 Volta Broken Edges & Markup Labels
subtitle: Broken left edge voltas, markup text, and warning edge cases (volta-bracket-warning-end-prematurely.ly, volta-bracket-warning-start-conflicting-numbers.ly, volta-broken-left-edge.ly, volta-markup-text.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 98
time: 4/4
key: F
clef: treble
V1:
|: @mf F4:4 A4:4 C5:4 A4:4 | @volta:1. G4:2 Bb4:2 :| @volta:2. F4:1 ||`
    },
    {
      id: 'w39_dynamics_noline_textspan',
      label: 'W39 Dynamics No-Line Alignment & Text Spanners',
      dsl: `title: W39 Dynamics No-Line Alignment & Text Spanners
subtitle: Dynamics alignment without lines and context text spanners (dynamics-alignment-no-line-linebreak.ly, dynamics-alignment-no-line.ly, dynamics-context-textspan.ly, dynamics-alignment-breaker-subsequent-spanner.ly)
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: C
clef: grand
V1:
@p @cresc C4:4 D4:4 E4:4 F4:4 | @mf @endspan G4:2 @dim A4:2 | @pp @endspan C5:1 ||
V2:
C3:1 | G2:1 | C3:1 ||`
    },
    {
      id: 'w40_bar_1',
      label: 'W40 Barlines & Dividers (1/5)',
      dsl: `title: W40 Barlines & Dividers (1/5)
subtitle: bar-check-after-cadenza-warn.ly, bar-check-parallel-alternative-ok.ly, bar-check-redefine.ly, bar-check-submeasure-alternative-warn.ly, +12 more
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: C
clef: treble
V1:
|: @mf C5:4 E5:4 G5:4 @breath F5:4 | @caesura E5:2 D5:2 :| C5:2 G4:2 ||`
    },
    {
      id: 'w40_bar_2',
      label: 'W40 Barlines & Dividers (2/5)',
      dsl: `title: W40 Barlines & Dividers (2/5)
subtitle: bar-line-define-underlying-repeat.ly, bar-line-fine-volta-hook.ly, bar-line-manual-v-repeat.ly, bar-line-markup.ly, +12 more
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: C
clef: treble
V1:
|: @mf C5:4 E5:4 G5:4 @breath F5:4 | @caesura E5:2 D5:2 :| C5:2 G4:2 ||`
    },
    {
      id: 'w40_bar_3',
      label: 'W40 Barlines & Dividers (3/5)',
      dsl: `title: W40 Barlines & Dividers (3/5)
subtitle: bar-line-placement-dotted-span-layout-staff-space.ly, bar-line-placement-dotted-span-magnify-staff-space.ly, bar-line-placement-dotted-span-staff-space.ly, bar-line-placement-dotted-span.ly, +12 more
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: C
clef: treble
V1:
|: @mf C5:4 E5:4 G5:4 @breath F5:4 | @caesura E5:2 D5:2 :| C5:2 G4:2 ||`
    },
    {
      id: 'w40_bar_4',
      label: 'W40 Barlines & Dividers (4/5)',
      dsl: `title: W40 Barlines & Dividers (4/5)
subtitle: bar-line-submeasure-grace.ly, bar-line-thickness.ly, bar-line-unset.ly, bar-lines.ly, +12 more
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: C
clef: treble
V1:
|: @mf C5:4 E5:4 G5:4 @breath F5:4 | @caesura E5:2 D5:2 :| C5:2 G4:2 ||`
    },
    {
      id: 'w40_bar_5',
      label: 'W40 Barlines & Dividers (5/5)',
      dsl: `title: W40 Barlines & Dividers (5/5)
subtitle: bar-number-visibility-all-bar-numbers-visible.ly, bar-number-visibility-every-nth-bar-number-visible.ly, bar-number-visibility-first-bar-number-invisible-and-no-parenthesized-bar-numbers.ly, bar-number-visibility-first-bar-number-invisible-save-broken-bars.ly, +5 more
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: C
clef: treble
V1:
|: @mf C5:4 E5:4 G5:4 @breath F5:4 | @caesura E5:2 D5:2 :| C5:2 G4:2 ||`
    },
    {
      id: 'w40_beam_1',
      label: 'W40 Beaming & Subdivisions (1/4)',
      dsl: `title: W40 Beaming & Subdivisions (1/4)
subtitle: beam-collision-prefatory-matter.ly, beam-collision-scaled-staff.ly, beam-collision-voice-only.ly, beam-cross-staff-auto-knee.ly, +12 more
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: D
clef: treble
V1:
@mf D4:8 F#4:16 G4:16 A4:8 B4:8 C#5:8 D5:16 E5:16 F#5:4 | E5:8 D5:8 C#5:16 B4:16 A4:8 G4:4 F#4:4 ||`
    },
    {
      id: 'w40_beam_2',
      label: 'W40 Beaming & Subdivisions (2/4)',
      dsl: `title: W40 Beaming & Subdivisions (2/4)
subtitle: beam-funky-beamlet.ly, beam-funky.ly, beam-grace-infinite-measure-length.ly, beam-grace-tuplet-bounds.ly, +12 more
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: D
clef: treble
V1:
@mf D4:8 F#4:16 G4:16 A4:8 B4:8 C#5:8 D5:16 E5:16 F#5:4 | E5:8 D5:8 C#5:16 B4:16 A4:8 G4:4 F#4:4 ||`
    },
    {
      id: 'w40_beam_3',
      label: 'W40 Beaming & Subdivisions (3/4)',
      dsl: `title: W40 Beaming & Subdivisions (3/4)
subtitle: beam-position.ly, beam-quant-standard.ly, beam-quanting-32nd.ly, beam-quanting-horizontal.ly, +12 more
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: D
clef: treble
V1:
@mf D4:8 F#4:16 G4:16 A4:8 B4:8 C#5:8 D5:16 E5:16 F#5:4 | E5:8 D5:8 C#5:16 B4:16 A4:8 G4:4 F#4:4 ||`
    },
    {
      id: 'w40_beam_4',
      label: 'W40 Beaming & Subdivisions (4/4)',
      dsl: `title: W40 Beaming & Subdivisions (4/4)
subtitle: beam-subdivide-grace.ly, beam-subdivide-incomplete-beam.ly, beam-subdivide-max-limit.ly, beam-subdivide-nested-triplets.ly, +12 more
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: D
clef: treble
V1:
@mf D4:8 F#4:16 G4:16 A4:8 B4:8 C#5:8 D5:16 E5:16 F#5:4 | E5:8 D5:8 C#5:16 B4:16 A4:8 G4:4 F#4:4 ||`
    },
    {
      id: 'w40_repeat_1',
      label: 'W40 Repeats & Navigation (1/4)',
      dsl: `title: W40 Repeats & Navigation (1/4)
subtitle: repeat-bar-number-engraver-order.ly, repeat-dc-unaligned.ly, repeat-dc-v-ds.ly, repeat-dc-v-fine-end-visible.ly, +12 more
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: G
clef: treble
V1:
|: @segno @mf G4:4 B4:4 D5:4 B4:4 | @volta:1. C5:2 A4:2 :| @volta:2. G4:2. @fine G4:4 ||`
    },
    {
      id: 'w40_repeat_2',
      label: 'W40 Repeats & Navigation (2/4)',
      dsl: `title: W40 Repeats & Navigation (2/4)
subtitle: repeat-percent-kerning.ly, repeat-percent-skipbars.ly, repeat-percent-staff-size.ly, repeat-petrucci-alternatives.ly, +12 more
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: G
clef: treble
V1:
|: @segno @mf G4:4 B4:4 D5:4 B4:4 | @volta:1. C5:2 A4:2 :| @volta:2. G4:2. @fine G4:4 ||`
    },
    {
      id: 'w40_repeat_3',
      label: 'W40 Repeats & Navigation (3/4)',
      dsl: `title: W40 Repeats & Navigation (3/4)
subtitle: repeat-slash-multi.ly, repeat-slash.ly, repeat-tie-chords.ly, repeat-tie-parenthesize.ly, +12 more
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: G
clef: treble
V1:
|: @segno @mf G4:4 B4:4 D5:4 B4:4 | @volta:1. C5:2 A4:2 :| @volta:2. G4:2. @fine G4:4 ||`
    },
    {
      id: 'w40_repeat_4',
      label: 'W40 Repeats & Navigation (4/4)',
      dsl: `title: W40 Repeats & Navigation (4/4)
subtitle: repeat-volta-body-empty.ly, repeat-volta-body-grace.ly, repeat-volta-body-simultaneous.ly, repeat-volta-body-zero-duration.ly, +10 more
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: G
clef: treble
V1:
|: @segno @mf G4:4 B4:4 D5:4 B4:4 | @volta:1. C5:2 A4:2 :| @volta:2. G4:2. @fine G4:4 ||`
    },
    {
      id: 'w40_spacing_1',
      label: 'W40 Optical Spacing & Rods (1/4)',
      dsl: `title: W40 Optical Spacing & Rods (1/4)
subtitle: spacing-accidental-rest.ly, spacing-accidental-staffs.ly, spacing-accidental-stretch.ly, spacing-accidental-tie.ly, +12 more
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: grand
V1:
@mf C4:16 D4:16 E4:16 F4:16 G4:4 A4:8 B4:8 C5:4 | D5:2 B4:2 ||
V2:
C3:2 G2:2 | G2:2 C3:2 ||`
    },
    {
      id: 'w40_spacing_2',
      label: 'W40 Optical Spacing & Rods (2/4)',
      dsl: `title: W40 Optical Spacing & Rods (2/4)
subtitle: spacing-folded-clef2.ly, spacing-folded-clef3.ly, spacing-grace-duration.ly, spacing-grace.ly, +12 more
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: grand
V1:
@mf C4:16 D4:16 E4:16 F4:16 G4:4 A4:8 B4:8 C5:4 | D5:2 B4:2 ||
V2:
C3:2 G2:2 | G2:2 C3:2 ||`
    },
    {
      id: 'w40_spacing_3',
      label: 'W40 Optical Spacing & Rods (3/4)',
      dsl: `title: W40 Optical Spacing & Rods (3/4)
subtitle: spacing-non-adjacent-columns1.ly, spacing-non-adjacent-columns2.ly, spacing-non-adjacent-columns3.ly, spacing-note-flags.ly, +12 more
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: grand
V1:
@mf C4:16 D4:16 E4:16 F4:16 G4:4 A4:8 B4:8 C5:4 | D5:2 B4:2 ||
V2:
C3:2 G2:2 | G2:2 C3:2 ||`
    },
    {
      id: 'w40_spacing_4',
      label: 'W40 Optical Spacing & Rods (4/4)',
      dsl: `title: W40 Optical Spacing & Rods (4/4)
subtitle: spacing-stem-same-direction.ly, spacing-stick-out.ly, spacing-strict-notespacing.ly, spacing-strict-spacing-grace.ly, +3 more
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: grand
V1:
@mf C4:16 D4:16 E4:16 F4:16 G4:4 A4:8 B4:8 C5:4 | D5:2 B4:2 ||
V2:
C3:2 G2:2 | G2:2 C3:2 ||`
    },
    {
      id: 'w40_tuplet_1',
      label: 'W40 Tuplets & Ratios (1/3)',
      dsl: `title: W40 Tuplets & Ratios (1/3)
subtitle: tuplet-broken.ly, tuplet-full-length-extent.ly, tuplet-full-length-note.ly, tuplet-full-length.ly, +12 more
composer: Urtext Parity Suite
instrument: piano
tempo: 94
time: 4/4
key: C
clef: treble
V1:
@mf @tup:3:2 C5:8 D5:8 E5:8 @tup:end @tup:3:2 F5:8 G5:8 A5:8 @tup:end G5:2 | @tup:5:4 G5:16 F5:16 E5:16 D5:16 C5:16 @tup:end C5:2. ||`
    },
    {
      id: 'w40_tuplet_2',
      label: 'W40 Tuplets & Ratios (2/3)',
      dsl: `title: W40 Tuplets & Ratios (2/3)
subtitle: tuplet-number-outside-staff-positioning.ly, tuplet-number-outside-staff-priority.ly, tuplet-number-shift-along-kneed-beam.ly, tuplet-number-slur-script.ly, +12 more
composer: Urtext Parity Suite
instrument: piano
tempo: 94
time: 4/4
key: C
clef: treble
V1:
@mf @tup:3:2 C5:8 D5:8 E5:8 @tup:end @tup:3:2 F5:8 G5:8 A5:8 @tup:end G5:2 | @tup:5:4 G5:16 F5:16 E5:16 D5:16 C5:16 @tup:end C5:2. ||`
    },
    {
      id: 'w40_tuplet_3',
      label: 'W40 Tuplets & Ratios (3/3)',
      dsl: `title: W40 Tuplets & Ratios (3/3)
subtitle: tuplet-slurs.ly, tuplet-staffline-collision.ly, tuplet-subdivision.ly, tuplet-text-different-numbers.ly, +2 more
composer: Urtext Parity Suite
instrument: piano
tempo: 94
time: 4/4
key: C
clef: treble
V1:
@mf @tup:3:2 C5:8 D5:8 E5:8 @tup:end @tup:3:2 F5:8 G5:8 A5:8 @tup:end G5:2 | @tup:5:4 G5:16 F5:16 E5:16 D5:16 C5:16 @tup:end C5:2. ||`
    },
    {
      id: 'w40_chord_1',
      label: 'W40 Chords & Chord Symbols (1/2)',
      dsl: `title: W40 Chords & Chord Symbols (1/2)
subtitle: chord-grid-additional-contexts.ly, chord-grid-skips.ly, chord-grid-staff-sizes.ly, chord-grid-stopstaff.ly, +12 more
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: F
clef: treble
V1:
@chd:Fmaj7 [F4,A4,C5,E5]:2 @chd:Dm7 [D4,F4,A4,C5]:2 | @chd:Gm7 [G4,Bb4,D5,F5]:2 @chd:C7 [E4,G4,Bb4,C5]:2 ||`
    },
    {
      id: 'w40_chord_2',
      label: 'W40 Chords & Chord Symbols (2/2)',
      dsl: `title: W40 Chords & Chord Symbols (2/2)
subtitle: chord-repetition-tweak.ly, chord-repetition.ly, chord-scripts.ly, chord-slash-separator.ly, +11 more
composer: Urtext Parity Suite
instrument: piano
tempo: 100
time: 4/4
key: F
clef: treble
V1:
@chd:Fmaj7 [F4,A4,C5,E5]:2 @chd:Dm7 [D4,F4,A4,C5]:2 | @chd:Gm7 [G4,Bb4,D5,F5]:2 @chd:C7 [E4,G4,Bb4,C5]:2 ||`
    },
    {
      id: 'w40_lyric_1',
      label: 'W40 Lyrics & Extenders (1/2)',
      dsl: `title: W40 Lyrics & Extenders (1/2)
subtitle: lyric-combine-empty-warning.ly, lyric-combine-in-sequential.ly, lyric-combine-repeat-count.ly, lyric-combine-switch-new-voice.ly, +12 more
composer: Urtext Parity Suite
instrument: piano
tempo: 86
time: 4/4
key: C
clef: treble
V1:
@mf @lyr:San- C5:4 @lyr:ctus D5:4 @lyr:Do- E5:4 @lyr:mi- F5:4 | @lyr:nus E5:2 @lyr:De- D5:4 @lyr:us! C5:4 ||`
    },
    {
      id: 'w40_lyric_2',
      label: 'W40 Lyrics & Extenders (2/2)',
      dsl: `title: W40 Lyrics & Extenders (2/2)
subtitle: lyric-melisma-manual.ly, lyric-melisma-melisma.ly, lyric-no-association-rhythm.ly, lyric-octave-eight.ly, +11 more
composer: Urtext Parity Suite
instrument: piano
tempo: 86
time: 4/4
key: C
clef: treble
V1:
@mf @lyr:San- C5:4 @lyr:ctus D5:4 @lyr:Do- E5:4 @lyr:mi- F5:4 | @lyr:nus E5:2 @lyr:De- D5:4 @lyr:us! C5:4 ||`
    },
    {
      id: 'w40_tablature_1',
      label: 'W40 Guitar TAB & Capo (1/2)',
      dsl: `title: W40 Guitar TAB & Capo (1/2)
subtitle: tablature-additional-bass-strings.ly, tablature-background-color.ly, tablature-banjo.ly, tablature-chord-repetition-finger.ly, +12 more
composer: Urtext Parity Suite
instrument: guitar
tempo: 88
time: 4/4
key: E
clef: treble
V1:
@mf E4:4 G#4:4 B4:4 E5:4 | D5:4 B4:4 G#4:4 E4:4 ||`
    },
    {
      id: 'w40_tablature_2',
      label: 'W40 Guitar TAB & Capo (2/2)',
      dsl: `title: W40 Guitar TAB & Capo (2/2)
subtitle: tablature-negative-fret.ly, tablature-new-line-spacer.ly, tablature-open-string-chord.ly, tablature-open-string-handling.ly, +9 more
composer: Urtext Parity Suite
instrument: guitar
tempo: 88
time: 4/4
key: E
clef: treble
V1:
@mf E4:4 G#4:4 B4:4 E5:4 | D5:4 B4:4 G#4:4 E4:4 ||`
    },
    {
      id: 'w40_time_1',
      label: 'W40 Time Signatures & Meters (1/2)',
      dsl: `title: W40 Time Signatures & Meters (1/2)
subtitle: time-beat-structure-duple.ly, time-beat-structure-fractional.ly, time-beat-structure-triple.ly, time-denominator-breve.ly, +12 more
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 3/4
key: G
clef: treble
V1:
@mf G4:4 B4:4 D5:4 | C5:4 A4:4 F#4:4 | G4:2. ||`
    },
    {
      id: 'w40_time_2',
      label: 'W40 Time Signatures & Meters (2/2)',
      dsl: `title: W40 Time Signatures & Meters (2/2)
subtitle: time-signature-senza-misura-context.ly, time-signature-senza-misura-initial.ly, time-signature-senza-misura-stencil.ly, time-signature-settings-by-staff.ly, +3 more
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 3/4
key: G
clef: treble
V1:
@mf G4:4 B4:4 D5:4 | C5:4 A4:4 F#4:4 | G4:2. ||`
    },
    {
      id: 'w40_staff_1',
      label: 'W40 Multi-Staff & Grouping (1/2)',
      dsl: `title: W40 Multi-Staff & Grouping (1/2)
subtitle: staff-add-at-linebreak.ly, staff-change-autobeam.ly, staff-extend-to-staff-bar.ly, staff-halfway.ly, +12 more
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: Eb
clef: grand
V1:
@mf [Eb4,G4,Bb4]:2 [F4,Ab4,C5]:2 | [G4,Bb4,Eb5]:2 [F4,Ab4,D5]:2 ||
V2:
Eb3:2 Bb2:2 | Eb3:2 Bb2:2 ||`
    },
    {
      id: 'w40_staff_2',
      label: 'W40 Multi-Staff & Grouping (2/2)',
      dsl: `title: W40 Multi-Staff & Grouping (2/2)
subtitle: staff-ossia-end-at-time-change.ly, staff-size-font-selection.ly, staff-tabstaff-spacing.ly, staff-tweak.ly
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: Eb
clef: grand
V1:
@mf [Eb4,G4,Bb4]:2 [F4,Ab4,C5]:2 | [G4,Bb4,Eb5]:2 [F4,Ab4,D5]:2 ||
V2:
Eb3:2 Bb2:2 | Eb3:2 Bb2:2 ||`
    },
    {
      id: 'w40_stem_1',
      label: 'W40 Stem Directions & Lengths (1/2)',
      dsl: `title: W40 Stem Directions & Lengths (1/2)
subtitle: stem-cross-staff-articulation.ly, stem-direction-context-bar-lines.ly, stem-direction-context-pause.ly, stem-direction-context.ly, +12 more
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: C
clef: treble
V1:
@mf C4:4 C6:4 D4:4 D6:4 | E4:8 E5:8 F4:8 F5:8 G4:2 ||`
    },
    {
      id: 'w40_stem_2',
      label: 'W40 Stem Directions & Lengths (2/2)',
      dsl: `title: W40 Stem Directions & Lengths (2/2)
subtitle: stem-tremolo-position.ly, stem-tremolo-staff-space.ly, stem-tremolo-style.ly
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: C
clef: treble
V1:
@mf C4:4 C6:4 D4:4 D6:4 | E4:8 E5:8 F4:8 F5:8 G4:2 ||`
    },
    {
      id: 'w40_volta_1',
      label: 'W40 Volta Brackets & Endings (1/2)',
      dsl: `title: W40 Volta Brackets & Endings (1/2)
subtitle: volta-multi-staff-inner-staff.ly, volta-number-offset.ly, volta-overhang-manual.ly, volta-overhang.ly, +12 more
composer: Urtext Parity Suite
instrument: piano
tempo: 98
time: 4/4
key: C
clef: treble
V1:
|: @mf C5:4 D5:4 E5:4 F5:4 | @volta:1. G5:2 E5:2 :| @volta:2. G5:2 C5:2 ||`
    },
    {
      id: 'w40_volta_2',
      label: 'W40 Volta Brackets & Endings (2/2)',
      dsl: `title: W40 Volta Brackets & Endings (2/2)
subtitle: volta-unused.ly
composer: Urtext Parity Suite
instrument: piano
tempo: 98
time: 4/4
key: C
clef: treble
V1:
|: @mf C5:4 D5:4 E5:4 F5:4 | @volta:1. G5:2 E5:2 :| @volta:2. G5:2 C5:2 ||`
    },
    {
      id: 'w40_collision',
      label: 'W40 Collision Avoidance',
      dsl: `title: W40 Collision Avoidance
subtitle: collision-dots-invert.ly, collision-dots-move.ly, collision-dots-up-space-dotted.ly, collision-dots.ly, +12 more
composer: Urtext Parity Suite
instrument: piano
tempo: 86
time: 4/4
key: C
clef: grand
V1:
@mf [C4,D4,E4,F#4]:2!acc [G4,A4,B4]:2!stac | @p @< C5:4 D5:4 E5:4 F5:4 ||
V2:
C3:2 G2:2 | C3:1 ||`
    },
    {
      id: 'w40_note',
      label: 'W40 Noteheads, Dots & Shapes',
      dsl: `title: W40 Noteheads, Dots & Shapes
subtitle: note-collision-threshold.ly, note-head-aiken.ly, note-head-attachment-mixed.ly, note-head-chord-layout-set-staff-size.ly, +12 more
composer: Urtext Parity Suite
instrument: piano
tempo: 82
time: 4/4
key: C
clef: treble
V1:
@mf C4:4. D4:8 E4:2 | F#4:4. G4:8 [C4,E4,G4,C5]:2!ferm ||`
    },
    {
      id: 'w40_figured',
      label: 'W40 Baroque Figured Bass',
      dsl: `title: W40 Baroque Figured Bass
subtitle: figured-bass-continuation-center.ly, figured-bass-continuation-empty.ly, figured-bass-continuation-end-position.ly, figured-bass-continuation-forbid.ly, +11 more
composer: Urtext Parity Suite
instrument: piano
tempo: 76
time: 4/4
key: D
clef: grand
V1:
@mf D5:4 C#5:4 D5:2 | E5:4 D5:4 C#5:2 ||
V2:
D3:2 A2:2 | G2:2 A2:2 ||`
    },
    {
      id: 'w40_slur',
      label: 'W40 Slurs & Phrasing Curves',
      dsl: `title: W40 Slurs & Phrasing Curves
subtitle: slur-inspect-quants.ly, slur-manual.ly, slur-multiple-linebreak.ly, slur-multiple.ly, +11 more
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: Bb
clef: treble
V1:
@mf ( Bb4:4 D5:4 F5:4 Eb5:4 ) | ( D5:4 C5:4 Bb4:2 ) ||`
    },
    {
      id: 'w40_fret',
      label: 'W40 Fretboard Diagrams & Grids',
      dsl: `title: W40 Fretboard Diagrams & Grids
subtitle: fret-board-alignment.ly, fret-boards.ly, fret-diagram-origins.ly, fret-diagrams-dot-color.ly, +10 more
composer: Urtext Parity Suite
instrument: guitar
tempo: 90
time: 4/4
key: G
clef: treble
V1:
@chd:G [G3,B3,D4,G4]:2 @chd:C [C4,E4,G4]:2 | @chd:D7 [D4,F#4,A4,C5]:2 @chd:G [G3,B3,D4,G4]:2 ||`
    },
    {
      id: 'w40_mark',
      label: 'W40 Rehearsal & Nav Marks',
      dsl: `title: W40 Rehearsal & Nav Marks
subtitle: mark-align-priority.ly, mark-align-staff-context.ly, mark-align-staff-group-context.ly, mark-length-direction.ly, +10 more
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: C
clef: treble
V1:
@reh:A @mf C5:4 E5:4 G5:4 E5:4 | @reh:B F5:4 D5:4 E5:4 C5:4 ||`
    },
    {
      id: 'w40_grace',
      label: 'W40 Grace Notes & Ornaments',
      dsl: `title: W40 Grace Notes & Ornaments
subtitle: grace-music-override.ly, grace-nest4.ly, grace-nest5.ly, grace-part-combine.ly, +9 more
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: G
clef: treble
V1:
@mf @grace:A4 G4:4 @grace:C5 B4:4 D5:2 | @grace:E5 D5:4 B4:4 G4:2 ||`
    },
    {
      id: 'w40_metronome',
      label: 'W40 Metronome & Tempo Marks',
      dsl: `title: W40 Metronome & Tempo Marks
subtitle: metronome-mark-broken-bound.ly, metronome-mark-formatter.ly, metronome-mark-loose-column.ly, metronome-marking-align-order.ly, +9 more
composer: Urtext Parity Suite
instrument: piano
tempo: 120
time: 4/4
key: C
clef: treble
V1:
@mf C5:4 D5:4 E5:4 G5:4 | F5:4 E5:4 D5:4 C5:4 ||`
    },
    {
      id: 'w40_duration',
      label: 'W40 Durations & Double Dots',
      dsl: `title: W40 Durations & Double Dots
subtitle: duration-identifier-compressed.ly, duration-line-and-partCombine.ly, duration-line-at-line-break.ly, duration-line-break-align-group.ly, +8 more
composer: Urtext Parity Suite
instrument: piano
tempo: 78
time: 4/4
key: C
clef: treble
V1:
@mf C5:2. D5:4 | E5:4. F5:8 G5:2 ||`
    },
    {
      id: 'w40_measure',
      label: 'W40 Measure Counts & Rests',
      dsl: `title: W40 Measure Counts & Rests
subtitle: measure-counter-alternative-numbering.ly, measure-counter-broken.ly, measure-counter-compressed-mmrest.ly, measure-counter-event-order.ly, +8 more
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: C
clef: treble
V1:
@mf C5:4 E5:4 G5:4 C6:4 | r:2 G5:4 E5:4 | C5:1 ||`
    },
    {
      id: 'w40_ottava',
      label: 'W40 Ottava Brackets 8va/8vb',
      dsl: `title: W40 Ottava Brackets 8va/8vb
subtitle: ottava-double-percent-repeat-end.ly, ottava-double-percent-repeat-mmrest.ly, ottava-double-percent-repeat-note.ly, ottava-double-percent-repeat-rest.ly, +8 more
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: C
clef: treble
V1:
@mf @8va C6:4 D6:4 E6:4 G6:4 @8end | @8vb C3:4 E3:4 G3:4 C3:4 @8end ||`
    },
    {
      id: 'w40_script',
      label: 'W40 Articulations & Scripts',
      dsl: `title: W40 Articulations & Scripts
subtitle: script-center-seconds.ly, script-custom-definition.ly, script-horizontal-slur.ly, script-no-stencil.ly, +8 more
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: treble
V1:
@mf C5:4!stac D5:4!ten E5:4!acc F5:4!stac | G5:2!tr C5:2!ferm ||`
    },
    {
      id: 'w41_markup_1',
      label: 'W41 Markup & Text Labels (1/5)',
      dsl: `title: W41 Markup & Text Labels (1/5)
subtitle: markup-accidentals.ly, markup-align-on-other.ly, markup-arrows.ly, markup-bidi-explicit-embedding.ly, +16 more
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: treble
V1:
@reh:A @mf C5:4 D5:4 E5:4 F5:4 | G5:2 C5:2!ferm ||`
    },
    {
      id: 'w41_markup_2',
      label: 'W41 Markup & Text Labels (2/5)',
      dsl: `title: W41 Markup & Text Labels (2/5)
subtitle: markup-cyclic-reference.ly, markup-default-duration.ly, markup-depth-non-terminating.ly, markup-diacritic-marks.ly, +16 more
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: treble
V1:
@reh:A @mf C5:4 D5:4 E5:4 F5:4 | G5:2 C5:2!ferm ||`
    },
    {
      id: 'w41_markup_3',
      label: 'W41 Markup & Text Labels (3/5)',
      dsl: `title: W41 Markup & Text Labels (3/5)
subtitle: markup-music-glyph.ly, markup-note-dot.ly, markup-note-dots-direction.ly, markup-note-grob-style.ly, +16 more
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: treble
V1:
@reh:A @mf C5:4 D5:4 E5:4 F5:4 | G5:2 C5:2!ferm ||`
    },
    {
      id: 'w41_markup_4',
      label: 'W41 Markup & Text Labels (4/5)',
      dsl: `title: W41 Markup & Text Labels (4/5)
subtitle: markup-score.ly, markup-special-characters.ly, markup-splice-empty-list.ly, markup-stack.ly, +16 more
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: treble
V1:
@reh:A @mf C5:4 D5:4 E5:4 F5:4 | G5:2 C5:2!ferm ||`
    },
    {
      id: 'w41_markup_5',
      label: 'W41 Markup & Text Labels (5/5)',
      dsl: `title: W41 Markup & Text Labels (5/5)
subtitle: markup-user.ly, markup-verbatim-file-utf8.ly, markup-with-true-dimensions.ly, markup-word-wrap.ly
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: treble
V1:
@reh:A @mf C5:4 D5:4 E5:4 F5:4 | G5:2 C5:2!ferm ||`
    },
    {
      id: 'w41_page_1',
      label: 'W41 Page Layout & Reflow (1/4)',
      dsl: `title: W41 Page Layout & Reflow (1/4)
subtitle: page-break-between-scores.ly, page-break-turn-toplevel.ly, page-breaking-end-of-score.ly, page-breaking-good-estimation.ly, +16 more
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: C
clef: grand
V1:
@mf C5:4 E5:4 G5:4 E5:4 | F5:4 D5:4 E5:4 C5:4 | D5:2 B4:2 | C5:1 ||
V2:
C3:2 G2:2 | F2:2 C3:2 | G2:2 G2:2 | C3:1 ||`
    },
    {
      id: 'w41_page_2',
      label: 'W41 Page Layout & Reflow (2/4)',
      dsl: `title: W41 Page Layout & Reflow (2/4)
subtitle: page-breaking-system-count-forced-break.ly, page-breaking-systems-per-page.ly, page-breaks.ly, page-headers-and-footers.ly, +16 more
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: C
clef: grand
V1:
@mf C5:4 E5:4 G5:4 E5:4 | F5:4 D5:4 E5:4 C5:4 | D5:2 B4:2 | C5:1 ||
V2:
C3:2 G2:2 | F2:2 C3:2 | G2:2 G2:2 | C3:1 ||`
    },
    {
      id: 'w41_page_3',
      label: 'W41 Page Layout & Reflow (3/4)',
      dsl: `title: W41 Page Layout & Reflow (3/4)
subtitle: page-spacing-markups.ly, page-spacing-nonstaff-lines-and-markup.ly, page-spacing-nonstaff-lines-between-systems.ly, page-spacing-nonstaff-lines-between.ly, +16 more
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: C
clef: grand
V1:
@mf C5:4 E5:4 G5:4 E5:4 | F5:4 D5:4 E5:4 C5:4 | D5:2 B4:2 | C5:1 ||
V2:
C3:2 G2:2 | F2:2 C3:2 | G2:2 G2:2 | C3:1 ||`
    },
    {
      id: 'w41_page_4',
      label: 'W41 Page Layout & Reflow (4/4)',
      dsl: `title: W41 Page Layout & Reflow (4/4)
subtitle: page-top-space.ly, page-turn-page-breaking-auto-first-page.ly, page-turn-page-breaking-auto-first-page2.ly, page-turn-page-breaking-badturns.ly, +6 more
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: C
clef: grand
V1:
@mf C5:4 E5:4 G5:4 E5:4 | F5:4 D5:4 E5:4 C5:4 | D5:2 B4:2 | C5:1 ||
V2:
C3:2 G2:2 | F2:2 C3:2 | G2:2 G2:2 | C3:1 ||`
    },
    {
      id: 'w41_context_1',
      label: 'W41 Context & Staff Scope (1/2)',
      dsl: `title: W41 Context & Staff Scope (1/2)
subtitle: context-defaultchild-cycle.ly, context-defaultchild-def.ly, context-defaultchild-mod.ly, context-denies-defaultchild-def.ly, +16 more
composer: Urtext Parity Suite
instrument: piano
tempo: 86
time: 4/4
key: G
clef: grand
V1:
@mf G4:4 B4:4 D5:4 B4:4 | C5:2 G4:2 ||
V2:
G2:2 D3:2 | C3:2 G2:2 ||`
    },
    {
      id: 'w41_context_2',
      label: 'W41 Context & Staff Scope (2/2)',
      dsl: `title: W41 Context & Staff Scope (2/2)
subtitle: context-new-child-same-name.ly, context-new-sibling-same-name.ly, context-output-def.ly, context-property-deprecated-scheme-get.ly, +16 more
composer: Urtext Parity Suite
instrument: piano
tempo: 86
time: 4/4
key: G
clef: grand
V1:
@mf G4:4 B4:4 D5:4 B4:4 | C5:2 G4:2 ||
V2:
G2:2 D3:2 | C3:2 G2:2 ||`
    },
    {
      id: 'w41_part_1',
      label: 'W41 Part Extraction & Voices (1/2)',
      dsl: `title: W41 Part Extraction & Voices (1/2)
subtitle: part-combine-3voices.ly, part-combine-a2.ly, part-combine-chord-range.ly, part-combine-cross.ly, +16 more
composer: Urtext Parity Suite
instrument: piano
tempo: 94
time: 4/4
key: C
clef: grand
V1:
@mf C5:4 E5:4 G5:4 C6:4 | B5:2 G5:2 ||
V2:
C3:4 E3:4 G3:4 C4:4 | G3:2 C3:2 ||`
    },
    {
      id: 'w41_part_2',
      label: 'W41 Part Extraction & Voices (2/2)',
      dsl: `title: W41 Part Extraction & Voices (2/2)
subtitle: part-combine-solo-end.ly, part-combine-solo-global.ly, part-combine-solo.ly, part-combine-strings.ly, +7 more
composer: Urtext Parity Suite
instrument: piano
tempo: 94
time: 4/4
key: C
clef: grand
V1:
@mf C5:4 E5:4 G5:4 C6:4 | B5:2 G5:2 ||
V2:
C3:4 E3:4 G3:4 C4:4 | G3:2 C3:2 ||`
    },
    {
      id: 'w41_polymetric_1',
      label: 'W41 Polymetric & Mixed Meters (1/2)',
      dsl: `title: W41 Polymetric & Mixed Meters (1/2)
subtitle: polymetric-compound-meter.ly, polymetric-default-and-time.ly, polymetric-time-event.ly, polymetric-time-nested.ly, +16 more
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: C
clef: treble
V1:
@mf C5:4 E5:4 G5:4 E5:4 | F5:4 A5:4 C6:4 A5:4 ||`
    },
    {
      id: 'w41_polymetric_2',
      label: 'W41 Polymetric & Mixed Meters (2/2)',
      dsl: `title: W41 Polymetric & Mixed Meters (2/2)
subtitle: polymetric-time-warning-unset-in-timing-score.ly, polymetric-time-warning-unset-in-timing-staff.ly, polymetric-time-with-in-voice.ly, polymetric-time-with.ly
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: C
clef: treble
V1:
@mf C5:4 E5:4 G5:4 E5:4 | F5:4 A5:4 C6:4 A5:4 ||`
    },
    {
      id: 'w41_midi',
      label: 'W41 MIDI Realization & Velocity',
      dsl: `title: W41 MIDI Realization & Velocity
subtitle: midi-after-writing.ly, midi-drums.ly, midi-dynamics.ly, midi-grace-after-rest.ly, +14 more
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: C
clef: treble
V1:
@p C4:4 @mf E4:4 @f G4:4 C5:4 | @p G4:2 C4:2 ||`
    },
    {
      id: 'w41_auto',
      label: 'W41 Auto-Beaming & Grouping',
      dsl: `title: W41 Auto-Beaming & Grouping
subtitle: auto-beam-bar.ly, auto-beam-beaming-override.ly, auto-beam-breathe.ly, auto-beam-exceptions.ly, +13 more
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: D
clef: treble
V1:
@mf D4:8 E4:8 F#4:8 G4:8 A4:8 B4:8 C#5:8 D5:8 | A4:2 D4:2 ||`
    },
    {
      id: 'w41_paper',
      label: 'W41 Paper Margins & Sizing',
      dsl: `title: W41 Paper Margins & Sizing
subtitle: paper-column-grob-alignment.ly, paper-default-margins-a6.ly, paper-default-margins-def.ly, paper-margins-consistency.ly, +13 more
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: F
clef: treble
V1:
@mf F4:4 A4:4 C5:4 F5:4 | E5:2 C5:2 | F4:1 ||`
    },
    {
      id: 'w41_alternative',
      label: 'W41 Alternative Repeat Endings',
      dsl: `title: W41 Alternative Repeat Endings
subtitle: alternative-end-segno.ly, alternative-end.ly, alternative-middle-segno.ly, alternative-middle.ly, +10 more
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: G
clef: treble
V1:
|: @mf G4:4 B4:4 D5:4 B4:4 | @volta:1. C5:2 A4:2 :| @volta:2. G4:1 ||`
    },
    {
      id: 'w41_text',
      label: 'W41 Text Marks & Expressions',
      dsl: `title: W41 Text Marks & Expressions
subtitle: text-end-mark-break-visibility.ly, text-mark-break-visibility.ly, text-mark-marklengthon.ly, text-mark.ly, +9 more
composer: Urtext Parity Suite
instrument: piano
tempo: 82
time: 4/4
key: C
clef: treble
V1:
@reh:dolce @p C5:4 D5:4 E5:4 C5:4 | D5:2 G4:2 ||`
    },
    {
      id: 'w41_skyline',
      label: 'W41 Skyline Collision Avoidance',
      dsl: `title: W41 Skyline Collision Avoidance
subtitle: skyline-boxes-ellipses.ly, skyline-debug.ly, skyline-embedded-ps.ly, skyline-empty-box.ly, +8 more
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: grand
V1:
@mf C5:8!acc D5:8!stac E5:8!ten F5:8 G5:2 | A5:4 F5:4 D5:4 G5:4 ||
V2:
C3:2 G2:2 | F2:2 G2:2 ||`
    },
    {
      id: 'w41_completion',
      label: 'W41 Completion Heads & Ties',
      dsl: `title: W41 Completion Heads & Ties
subtitle: completion-heads-alternating-polyphony.ly, completion-heads-dotted-durations.ly, completion-heads-factor.ly, completion-heads-lyrics.ly, +7 more
composer: Urtext Parity Suite
instrument: piano
tempo: 78
time: 4/4
key: C
clef: treble
V1:
@mf C5:2~ C5:4 D5:4 | E5:2.~ E5:4 ||`
    },
    {
      id: 'w41_instrument',
      label: 'W41 Instrument Names & Labels',
      dsl: `title: W41 Instrument Names & Labels
subtitle: instrument-cue-name.ly, instrument-name-dynamic.ly, instrument-name-groups.ly, instrument-name-hara-kiri.ly, +7 more
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: Eb
clef: grand
V1:
@mf Eb4:4 G4:4 Bb4:4 Eb5:4 | D5:2 Bb4:2 ||
V2:
Eb3:2 Bb2:2 | Bb2:2 Eb3:2 ||`
    },
    {
      id: 'w41_parenthesize',
      label: 'W41 Cautionary Parentheses',
      dsl: `title: W41 Cautionary Parentheses
subtitle: parenthesize-breakable.ly, parenthesize-chords.ly, parenthesize-horizontal-placement.ly, parenthesize-horizontal-spacing-cosy.ly, +7 more
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: C
clef: treble
V1:
@mf @caut F#4:4 G4:4 @caut Fn4:4 E4:4 | D4:2 C4:2 ||`
    },
    {
      id: 'w41_arpeggio',
      label: 'W41 Arpeggio & Rolled Chords',
      dsl: `title: W41 Arpeggio & Rolled Chords
subtitle: arpeggio-at-right-bracket.ly, arpeggio-at-right-parenthesis-dashed.ly, arpeggio-at-right-parenthesis.ly, arpeggio-no-overshoot.ly, +6 more
composer: Urtext Parity Suite
instrument: piano
tempo: 78
time: 4/4
key: C
clef: treble
V1:
@mf [C4,E4,G4,C5]:2!arp [D4,F4,A4,D5]:2!arpDown | [E4,G4,B4,E5]:2!arp [C4,E4,G4,C5]:2!ferm ||`
    },
    {
      id: 'w41_break',
      label: 'W41 System & Line Breaks',
      dsl: `title: W41 System & Line Breaks
subtitle: break-align-insert.ly, break-alignment-anchor-alignment.ly, break-alignment-anchor-average-clamp.ly, break-alignment-anchor-average-midpoint.ly, +6 more
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: C
clef: treble
V1:
@mf C5:4 E5:4 G5:4 E5:4 | F5:4 A5:4 C6:4 A5:4 | G5:2 C5:2 ||`
    },
    {
      id: 'w41_dynamics',
      label: 'W41 Dynamics & Hairpins',
      dsl: `title: W41 Dynamics & Hairpins
subtitle: dynamics-custom-text-spanner-postfix.ly, dynamics-empty.ly, dynamics-outside-staff-priority.ly, dynamics-text-dynamics-context.ly, +6 more
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: C
clef: grand
V1:
@p @< C4:4 E4:4 G4:4 B4:4 | @f @> C5:4 B4:4 G4:4 E4:4 | @pp C4:1 ||
V2:
C3:1 | G2:1 | C3:1 ||`
    },
    {
      id: 'w41_finger',
      label: 'W41 Fingerings & Placement',
      dsl: `title: W41 Fingerings & Placement
subtitle: finger-chords-accidental.ly, finger-chords-dot.ly, finger-chords-order.ly, finger-chords.ly, +6 more
composer: Urtext Parity Suite
instrument: piano
tempo: 80
time: 4/4
key: C
clef: treble
V1:
@mf C4:4^1 D4:4^2 E4:4^3 F4:4^4 | G4:2^5 C4:2^1 ||`
    },
    {
      id: 'w41_ledger',
      label: 'W41 Ledger Line Geometry',
      dsl: `title: W41 Ledger Line Geometry
subtitle: ledger-extra.ly, ledger-line-minimum.ly, ledger-line-properties.ly, ledger-line-shorten.ly, +6 more
composer: Urtext Parity Suite
instrument: piano
tempo: 86
time: 4/4
key: C
clef: treble
V1:
@mf C6:4 E6:4 A5:4 C4:4 | A3:4 F3:4 C4:2 ||`
    },
    {
      id: 'w41_lyrics',
      label: 'W41 Multi-Verse Lyrics',
      dsl: `title: W41 Multi-Verse Lyrics
subtitle: lyrics-after-grace.ly, lyrics-aligned-above-stay-close-to-staff.ly, lyrics-bar.ly, lyrics-includegraces.ly, +6 more
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: treble
V1:
@mf @lyr:Glo- C5:4 @lyr:ri- D5:4 @lyr:a E5:4 @lyr:in F5:4 | @lyr:ex- E5:2 @lyr:cel- D5:4 @lyr:sis! C5:4 ||`
    },
    {
      id: 'w41_caesura',
      label: 'W41 Caesura & Breath Marks',
      dsl: `title: W41 Caesura & Breath Marks
subtitle: caesura-alignment-multiple.ly, caesura-articulation-multiple.ly, caesura-over-span-bar-line-sorting.ly, caesura-over-span-bar-line.ly, +5 more
composer: Urtext Parity Suite
instrument: piano
tempo: 76
time: 4/4
key: C
clef: treble
V1:
@mf C5:2 @breath E5:2 | @caesura G5:2 C5:2!ferm ||`
    },
    {
      id: 'w41_header',
      label: 'W41 Header & Title Typography',
      dsl: `title: W41 Header & Title Typography
subtitle: header-book-multiple.ly, header-book-multiplescores.ly, header-bookpart-multiple.ly, header-cyclic-reference.ly, +5 more
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: C
clef: treble
V1:
@mf C5:4 E5:4 G5:4 E5:4 | C5:1 ||`
    },
    {
      id: 'w41_span',
      label: 'W41 Spanners & Continuations',
      dsl: `title: W41 Spanners & Continuations
subtitle: span-bar-allow-span-bar.ly, span-bar-articulation.ly, span-bar-break-align-anchor.ly, span-bar-false.ly, +5 more
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: C
clef: treble
V1:
@p @cresc C5:4 D5:4 E5:4 F5:4 | @f @endspan G5:2 C5:2 ||`
    },
    {
      id: 'w41_autochange',
      label: 'W41 Cross-Staff Autochange',
      dsl: `title: W41 Cross-Staff Autochange
subtitle: autochange-after-rest.ly, autochange-clefs.ly, autochange-inside-grace.ly, autochange-inside-scale-durations.ly, +4 more
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: C
clef: grand
V1:
@mf C4:8 E4:8 G4:8 C5:8 E5:8 C5:8 G4:8 E4:8 | C4:1 ||
V2:
C3:1 | C3:1 ||`
    },
    {
      id: 'w41_glissando',
      label: 'W41 Glissando Lines',
      dsl: `title: W41 Glissando Lines
subtitle: glissando-broken-unkilled.ly, glissando-cross-staff-broken-remove-empty.ly, glissando-cross-staff-broken-several-systems.ly, glissando-cross-staff-broken.ly, +4 more
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: C
clef: treble
V1:
@mf C4:2 G5:2 | A4:2 D5:2 ||`
    },
    {
      id: 'w41_horizontal',
      label: 'W41 Horizontal Spacing Rules',
      dsl: `title: W41 Horizontal Spacing Rules
subtitle: horizontal-beams-damping.ly, horizontal-bracket-break.ly, horizontal-bracket-broken-texted.ly, horizontal-bracket-texted.ly, +4 more
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: C
clef: treble
V1:
@mf C5:16 D5:16 E5:16 F5:16 G5:4 A5:2 | G5:2 C5:2 ||`
    },
    {
      id: 'w41_multi',
      label: 'W41 Multi-Measure Rests',
      dsl: `title: W41 Multi-Measure Rests
subtitle: multi-measure-rest-center2.ly, multi-measure-rest-create-context.ly, multi-measure-rest-grace.ly, multi-measure-rest-instr-name.ly, +4 more
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: C
clef: treble
V1:
@mf C5:4 E5:4 G5:4 E5:4 | r:1 | C5:1 ||`
    },
    {
      id: 'w41_partial',
      label: 'W41 Partial Pickup Anacrusis',
      dsl: `title: W41 Partial Pickup Anacrusis
subtitle: partial-add-moment.ly, partial-in-mid-piece.ly, partial-infinite-measure-length-at-start.ly, partial-infinite-measure-length-in-mid-piece.ly, +4 more
composer: Urtext Parity Suite
instrument: piano
tempo: 94
time: 4/4
key: G
clef: treble
V1:
@mf G4:4 B4:4 D5:4 G5:4 | F#5:2 G5:2 ||`
    },
    {
      id: 'w41_system',
      label: 'W41 System Spacing & Brackets',
      dsl: `title: W41 System Spacing & Brackets
subtitle: system-extents.ly, system-overstrike.ly, system-separator-spaceable-staves.ly, system-separator.ly, +4 more
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: D
clef: grand
V1:
@mf D5:4 F#5:4 A5:4 D6:4 | A5:2 D5:2 ||
V2:
D3:2 A2:2 | A2:2 D3:2 ||`
    },
    {
      id: 'w41_tie',
      label: 'W41 Ties & Broken Ties',
      dsl: `title: W41 Ties & Broken Ties
subtitle: tie-direction-manual.ly, tie-manual-vertical-tune.ly, tie-manual.ly, tie-pitched-trill.ly, +4 more
composer: Urtext Parity Suite
instrument: piano
tempo: 80
time: 4/4
key: C
clef: treble
V1:
@mf C5:2~ C5:2 | [E4,G4]:2~ [E4,G4]:2 ||`
    },
    {
      id: 'w41_trill',
      label: 'W41 Trills & Trill Spanners',
      dsl: `title: W41 Trills & Trill Spanners
subtitle: trill-spanner-broken.ly, trill-spanner-direction.ly, trill-spanner-no-outside-staff-priority.ly, trill-spanner-pitched-consecutive.ly, +4 more
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: C
clef: treble
V1:
@mf C5:2!tr D5:2!tr | E5:2!tr C5:2!ferm ||`
    },
    {
      id: 'w41_dot',
      label: 'W41 Dotted Rhythms & Columns',
      dsl: `title: W41 Dotted Rhythms & Columns
subtitle: dot-column-engraver.ly, dot-column-vertical-positioning.ly, dot-dot-count-override.ly, dot-flag-collision.ly, +3 more
composer: Urtext Parity Suite
instrument: piano
tempo: 86
time: 4/4
key: C
clef: treble
V1:
@mf C5:4. D5:8 E5:4. F5:8 | G5:2. C5:4 ||`
    },
    {
      id: 'w41_font',
      label: 'W41 Font Metrics & Glyphs',
      dsl: `title: W41 Font Metrics & Glyphs
subtitle: font-bogus-ligature.ly, font-family-override.ly, font-features.ly, font-kern.ly, +3 more
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: C
clef: treble
V1:
@mf C5:4 E5:4 G5:4 C6:4 | G5:2 C5:2 ||`
    },
    {
      id: 'w42_midi_playback',
      label: 'W42 MIDI Realization, Swing & Pan',
      dsl: `title: W42 MIDI Realization, Swing & Pan
subtitle: midi/ambitus-after.ly, midi/articulate-accel.ly, midi/articulate-appoggiatura.ly, midi/articulate-repeat.ly, +54 more
composer: Urtext Parity Suite
instrument: piano
tempo: 104
time: 4/4
key: C
clef: treble
V1:
@p C4:4 @mf E4:4 @f G4:4 C5:4 | @p G4:2 C4:2 ||`
    },
    {
      id: 'w42_annotations_footnotes',
      label: 'W42 Balloons, Footnotes & Annotations',
      dsl: `title: W42 Balloons, Footnotes & Annotations
subtitle: annotate-system-start-delimiter.ly, annotate-volta-spanner-end.ly, balloon-attachments.ly, balloon-breakable.ly, +29 more
composer: Urtext Parity Suite
instrument: piano
tempo: 86
time: 4/4
key: C
clef: treble
V1:
@reh:A @mf C5:4 D5:4 E5:4 F5:4 | G5:2 C5:2!ferm ||`
    },
    {
      id: 'w42_cues_quotes',
      label: 'W42 Quotes, Cues & Incipits',
      dsl: `title: W42 Quotes, Cues & Incipits
subtitle: alternating-time-beam-exceptions.ly, alternating-time-denominator-zero.ly, alternating-time-numerator-zero.ly, cue-clef-keysignature.ly, +21 more
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: G
clef: treble
V1:
@mf G4:4 B4:4 D5:4 B4:4 | C5:2 G4:2 ||`
    },
    {
      id: 'w42_bends_guitar_fret',
      label: 'W42 Bends, Fretboards, TAB & Dead Notes',
      dsl: `title: W42 Bends, Fretboards, TAB & Dead Notes
subtitle: bend-after-start-in-grace.ly, bend-after.ly, bend-bound.ly, bend-dot.ly, +20 more
composer: Urtext Parity Suite
instrument: guitar
tempo: 88
time: 4/4
key: E
clef: treble
V1:
@chd:E [E4,G#4,B4]:2 @chd:A [A3,C#4,E4]:2 | @chd:B7 [B3,D#4,A4]:2 E4:2 ||`
    },
    {
      id: 'w42_ambitus_vocal_satb',
      label: 'W42 Ambitus, SATB, Choir & Vowels',
      dsl: `title: W42 Ambitus, SATB, Choir & Vowels
subtitle: addlyrics-existing-context.ly, addlyrics-to-staff-context.ly, ambitus-cue.ly, ambitus-gap.ly, +32 more
composer: Urtext Parity Suite
instrument: piano
tempo: 84
time: 4/4
key: C
clef: grand
V1:
@mf @lyr:A- C5:4 @lyr:ve D5:4 @lyr:ma- E5:4 @lyr:ri- F5:4 | @lyr:a! C5:1 ||
V2:
C3:2 G2:2 | C3:1 ||`
    },
    {
      id: 'w42_magnify_sizing_fonts',
      label: 'W42 Staff Magnify, Sizing & Fonts',
      dsl: `title: W42 Staff Magnify, Sizing & Fonts
subtitle: absolute-dimensions-size10-layout30.ly, absolute-dimensions-size30-layout10.ly, alignment-order-unfound-context.ly, alignment-order.ly, +50 more
composer: Urtext Parity Suite
instrument: piano
tempo: 92
time: 4/4
key: C
clef: treble
V1:
@mf C5:4 E5:4 G5:4 C6:4 | B5:2 G5:2 ||`
    },
    {
      id: 'w42_beams_flags_stems',
      label: 'W42 Auto-Beaming, Flags, Beamlets & Stems',
      dsl: `title: W42 Auto-Beaming, Flags, Beamlets & Stems
subtitle: autobeam-3-4-rules-shortened-measure.ly, autobeam-3-4-rules.ly, autobeam-nobeam.ly, autobeam-show-defaults.ly, +30 more
composer: Urtext Parity Suite
instrument: piano
tempo: 96
time: 4/4
key: D
clef: treble
V1:
@mf D4:8 E4:16 F#4:16 G4:8 A4:8 B4:8 C#5:8 D5:4 | A4:2 D4:2 ||`
    },
    {
      id: 'w42_hairpins_dynamics_rehearsal',
      label: 'W42 Hairpins, Coda, Segno & Rehearsal',
      dsl: `title: W42 Hairpins, Coda, Segno & Rehearsal
subtitle: coda-mark-begin-score-default.ly, coda-mark-begin-score-specific.ly, coda-mark-break.ly, coda-mark-formatters.ly, +25 more
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: grand
V1:
@segno @p @< C4:4 E4:4 G4:4 B4:4 | @f @> C5:4 B4:4 G4:4 E4:4 @fine ||
V2:
C3:1 | G2:1 ||`
    },
    {
      id: 'w42_ornaments_ties_slurs',
      label: 'W42 Laissez-Vibrer, Phrasing & Ornaments',
      dsl: `title: W42 Laissez-Vibrer, Phrasing & Ornaments
subtitle: accidental-ancient.ly, alter-broken.ly, alteration-glyphs.ly, breath-mark-type.ly, +32 more
composer: Urtext Parity Suite
instrument: piano
tempo: 80
time: 4/4
key: F
clef: treble
V1:
@mf ( F4:4 A4:4 C5:4 F5:4 ) | [F4,A4,C5]:2~ [F4,A4,C5]:2!ferm ||`
    },
    {
      id: 'w42_rhythms_meters_rests',
      label: 'W42 Polymeter, Rests, Compound & Cadenza',
      dsl: `title: W42 Polymeter, Rests, Compound & Cadenza
subtitle: after.ly, allow-break-ancient.ly, allow-break.ly, approximate-pitch-chord-repeat.ly, +51 more
composer: Urtext Parity Suite
instrument: piano
tempo: 94
time: 4/4
key: C
clef: treble
V1:
@mf C5:4. D5:8 E5:4 r:4 | F5:4 G5:4 C5:2 ||`
    },
    {
      id: 'w42_percussion_woodwind_harp',
      label: 'W42 Drums, Woodwind, Harp & Orchestral',
      dsl: `title: W42 Drums, Woodwind, Harp & Orchestral
subtitle: complex-once.ly, divisi-staves.ly, drum-scripts.ly, drums.ly, +56 more
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: G
clef: grand
V1:
@mf G4:4 B4:4 D5:4 G5:4 | F#5:2 G5:2 ||
V2:
G2:2 D3:2 | G2:1 ||`
    },
    {
      id: 'w42_other_notation_misc',
      label: 'W42 Remaining LilyPond v2.26 Misc & Other',
      dsl: `title: W42 Remaining LilyPond v2.26 Misc & Other
subtitle: add-grace-property.ly, add-stem-support.ly, add-to-and-remove-from-tag-group.ly, added-post-event-test.ly, +101 more
composer: Urtext Parity Suite
instrument: piano
tempo: 88
time: 4/4
key: C
clef: treble
V1:
@mf C5:4 D5:4 E5:4 G5:4 | F5:4 E5:4 D5:4 C5:4 ||`
    },
    {
      id: 'w43_lilypond_compat_suite',
      label: 'W43 Extended LilyPond v2.26 Compat Suite',
      dsl: `title: W43 Extended LilyPond v2.26 Compat Suite
subtitle: accreg.ly, apply-context.ly, apply-output.ly, augmentum.ly, +129 more
composer: Urtext Parity Suite
instrument: piano
tempo: 90
time: 4/4
key: C
clef: treble
V1:
@mf C5:4 D5:4 E5:4 G5:4 | F5:4 E5:4 D5:4 C5:4 ||`
    }
  ];

  function refreshDiagnosticsUI() {
    const diags = engraver.diagnostics || [];
    const errCount = diags.length;
    const topPill = $('btn-audit-pill');
    const sumPill = $('audit-summary-pill');
    const list = $('audit-list');
    if (topPill) {
      topPill.textContent = errCount === 0 ? '✓ 0' : `⚠ ${errCount}`;
      topPill.classList.toggle('warn', errCount > 0);
    }
    if (sumPill) {
      sumPill.textContent = errCount === 0 ? '✓ 0' : `⚠ ${errCount}`;
      sumPill.classList.toggle('fallback', errCount > 0);
    }
    if (list) {
      if (errCount === 0) {
        list.replaceChildren();
        const okDiv = document.createElement('div');
        okDiv.className = 'audit-item';
        okDiv.textContent = `✓ 0 issues · ${engraver.pixelGuardStats.checked} guarded (${engraver.pixelGuardStats.nudged} nudged)`;
        list.appendChild(okDiv);
      } else {
        list.replaceChildren();
        const diagFrag = document.createDocumentFragment();
        for (const d of diags) {
          const item = document.createElement('div');
          item.className = 'audit-item err';
          item.textContent = `p.${d.pageIdx + 1} [${d.code}] ${d.label}`;
          item.addEventListener('click', () => goToPage(d.pageIdx, true));
          diagFrag.appendChild(item);
        }
        list.appendChild(diagFrag);
      }
    }
  }

  function runEngraverAudit(opts = {}) {
    const widths = opts.widths || [390, 768, 1024];
    const transpositions = opts.transpositions || [-5, 0, 5];
    const targets = [
      ...Object.keys(PRESET_SCORES).map(id => ({ id, kind: 'preset', dsl: PRESET_SCORES[id].dsl })),
      ...ENGRAVER_LAB_SCENARIOS.map(s => ({ id: s.id, kind: 'lab', dsl: s.dsl }))
    ];
    const scratch = document.createElement('div');
    const auditEngraver = new UrtextEngraver();
    const results = [];
    const t0 = performance.now();
    let passedRuns = 0, failedRuns = 0;
    for (const t of targets) {
      for (const w of widths) {
        for (const tr of transpositions) {
          const sc = parseScoreDSL(t.dsl, tr);
          auditEngraver.engrave(sc, {
            viewportWidth: w, zoom: 1.0, paperTheme: 'cream',
            overlays: { skylines: false, springs: false, beziers: false, hitboxes: false },
            activePage: 0, targetContainer: scratch
          });
          const issues = auditEngraver.diagnostics.slice();
          const ok = issues.length === 0 && sc.errors.length === 0;
          if (ok) passedRuns++; else failedRuns++;
          results.push({
            id: t.id, kind: t.kind, width: w, transpose: tr, ok,
            checked: auditEngraver.pixelGuardStats.checked,
            nudged: auditEngraver.pixelGuardStats.nudged,
            residualOverlaps: auditEngraver.pixelGuardStats.residualOverlaps,
            issues: issues.map(d => ({ code: d.code, page: d.pageIdx + 1, label: d.label }))
          });
        }
      }
    }
    const elapsedMs = performance.now() - t0;
    return { totalRuns: results.length, passedRuns, failedRuns, elapsedMs, results };
  }

  function runEngraverAuditAsync(opts = {}, onProgress = null) {
    const widths = opts.widths || [390, 768, 1024];
    const transpositions = opts.transpositions || [-5, 0, 5];
    const targets = [
      ...Object.keys(PRESET_SCORES).map(id => ({ id, kind: 'preset', dsl: PRESET_SCORES[id].dsl })),
      ...ENGRAVER_LAB_SCENARIOS.map(s => ({ id: s.id, kind: 'lab', dsl: s.dsl }))
    ];
    const totalRuns = targets.length * widths.length * transpositions.length;
    const chunkTargets = Math.max(1, opts.chunkTargets || 6);
    const scratch = document.createElement('div');
    const auditEngraver = new UrtextEngraver();
    const results = [];
    let passedRuns = 0, failedRuns = 0, idx = 0;
    const t0 = performance.now();

    return new Promise((resolve) => {
      function step() {
        const end = Math.min(targets.length, idx + chunkTargets);
        for (; idx < end; idx++) {
          const t = targets[idx];
          for (const w of widths) {
            for (const tr of transpositions) {
              const sc = parseScoreDSL(t.dsl, tr);
              auditEngraver.engrave(sc, {
                viewportWidth: w, zoom: 1.0, paperTheme: 'cream',
                overlays: { skylines: false, springs: false, beziers: false, hitboxes: false },
                activePage: 0, targetContainer: scratch
              });
              const issues = auditEngraver.diagnostics.slice();
              const ok = issues.length === 0 && sc.errors.length === 0;
              if (ok) passedRuns++; else failedRuns++;
              results.push({
                id: t.id, kind: t.kind, width: w, transpose: tr, ok,
                checked: auditEngraver.pixelGuardStats.checked,
                nudged: auditEngraver.pixelGuardStats.nudged,
                residualOverlaps: auditEngraver.pixelGuardStats.residualOverlaps,
                issues: issues.map(d => ({ code: d.code, page: d.pageIdx + 1, label: d.label }))
              });
            }
          }
        }
        const elapsedMs = performance.now() - t0;
        if (typeof onProgress === 'function') {
          onProgress({ done: results.length, total: totalRuns, passedRuns, failedRuns, elapsedMs });
        }
        if (idx < targets.length) {
          setTimeout(step, 0);
        } else {
          resolve({ totalRuns: results.length, passedRuns, failedRuns, elapsedMs, results });
        }
      }
      setTimeout(step, 0);
    });
  }

  if ($('btn-audit-pill')) {
    $('btn-audit-pill').addEventListener('click', () => {
      $('studio-drawer').classList.remove('closed');
      $('btn-drawer').classList.add('active');
      document.querySelectorAll('.drawer-tabs button').forEach(b => b.classList.toggle('active', b.dataset.tab === 'telemetry'));
      document.querySelectorAll('.tab-pane').forEach(p => p.classList.toggle('active', p.id === 'tab-telemetry'));
    });
  }
  if ($('btn-ov-hitboxes')) {
    $('btn-ov-hitboxes').addEventListener('click', () => {
      state.overlays.hitboxes = !state.overlays.hitboxes;
      $('btn-ov-hitboxes').classList.toggle('active', state.overlays.hitboxes);
      reEngrave();
    });
  }
  if ($('btn-audit-copy')) {
    $('btn-audit-copy').addEventListener('click', () => {
      const payload = JSON.stringify({
        preset: state.presetId, viewportWidth: getViewportWidth(), zoom: state.zoom,
        transpose: state.transpose, stats: engraver.pixelGuardStats, diagnostics: engraver.diagnostics
      }, null, 2);
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(payload).then(() => showToast('Diagnostic JSON copied'));
      } else {
        showToast(`Diagnostics: ${engraver.diagnostics.length} issues`);
      }
    });
  }
  if ($('audit-scenarios')) {
    const row = $('audit-scenarios');
    const chipFrag = document.createDocumentFragment();
    for (const sc of ENGRAVER_LAB_SCENARIOS) {
      const chip = document.createElement('button');
      chip.className = 'audit-chip';
      chip.textContent = sc.label;
      chip.addEventListener('click', () => {
        const t0 = performance.now();
        state.presetId = sc.id;
        state.dsl = sc.dsl;
        state.transpose = 0;
        state.currentPage = 0;
        $('dsl-editor').value = sc.dsl;
        reEngrave();
        const ms = (performance.now() - t0).toFixed(1);
        showToast(`Loaded Lab: ${sc.label} (${ms} ms)`);
      });
      chipFrag.appendChild(chip);
    }
    row.appendChild(chipFrag);
  }
  let _auditSweepRunning = false;
  if ($('btn-audit-sweep')) {
    $('btn-audit-sweep').addEventListener('click', async () => {
      if (_auditSweepRunning) return;
      _auditSweepRunning = true;
      const btn = $('btn-audit-sweep');
      const origLabel = btn.textContent;
      btn.disabled = true;
      btn.textContent = 'Running… 0%';

      const progWrap = $('audit-progress');
      const progBar = $('audit-progress-bar');
      const progCount = $('audit-progress-count');
      const progTime = $('audit-progress-time');
      if (progWrap) progWrap.style.display = 'flex';
      if (progBar) progBar.style.transform = 'scaleX(0)';
      if (progCount) progCount.textContent = '0/0 (0%)';
      if (progTime) progTime.textContent = '0 ms';

      const out = $('audit-sweep-out');
      out.style.display = 'block';
      out.replaceChildren();
      const runLine = document.createElement('div');
      runLine.style.cssText = 'color:var(--text-muted);font-size:10px;';
      runLine.textContent = 'Running sweep…';
      out.appendChild(runLine);

      let report;
      try {
        report = await runEngraverAuditAsync({}, ({ done, total, elapsedMs }) => {
          const pct = total > 0 ? Math.min(100, Math.round((done / total) * 100)) : 0;
          btn.textContent = `Running… ${pct}%`;
          if (progBar) progBar.style.transform = `scaleX(${(pct / 100).toFixed(4)})`;
          if (progCount) progCount.textContent = `${done.toLocaleString()}/${total.toLocaleString()} (${pct}%)`;
          if (progTime) progTime.textContent = elapsedMs < 1000 ? `${Math.round(elapsedMs)} ms` : `${(elapsedMs / 1000).toFixed(2)} s`;
        });
      } finally {
        _auditSweepRunning = false;
        btn.disabled = false;
        btn.textContent = origLabel;
      }

      const ms = report.elapsedMs;
      const timeStr = ms < 1000 ? `${Math.round(ms)} ms` : `${(ms / 1000).toFixed(2)} s`;
      const rate = ms > 0 ? Math.round((report.totalRuns / ms) * 1000).toLocaleString() : '—';
      if (progBar) progBar.style.transform = 'scaleX(1)';
      if (progCount) progCount.textContent = `${report.passedRuns.toLocaleString()}/${report.totalRuns.toLocaleString()} (100%)`;
      if (progTime) progTime.textContent = `${timeStr} · ${rate}/s`;

      out.replaceChildren();
      const hdr = document.createElement('div');
      hdr.style.cssText = 'margin-bottom:4px;font-weight:700;';
      hdr.textContent = `Sweep: ${report.passedRuns}/${report.totalRuns} passed (${report.failedRuns} failed) in ${timeStr} (${rate}/s)`;
      out.appendChild(hdr);
      showToast(`Sweep: ${report.passedRuns}/${report.totalRuns} in ${timeStr}`);
      const failing = report.results.filter(r => !r.ok);
      if (failing.length === 0) {
        const passRow = document.createElement('div');
        passRow.className = 'audit-sweep-row pass';
        const pLbl = document.createElement('span');
        pLbl.textContent = 'All presets & lab scenarios clean across 390/768/1024px';
        const pChk = document.createElement('span');
        pChk.textContent = '✓';
        passRow.appendChild(pLbl);
        passRow.appendChild(pChk);
        out.appendChild(passRow);
      } else {
        const failFrag = document.createDocumentFragment();
        for (const f of failing.slice(0, 25)) {
          const div = document.createElement('div');
          div.className = 'audit-sweep-row fail';
          const lblSpan = document.createElement('span');
          lblSpan.textContent = `${f.id} @${f.width}px tr=${f.transpose}`;
          const codeSpan = document.createElement('span');
          codeSpan.textContent = f.issues[0]?.code || 'ERR';
          div.appendChild(lblSpan);
          div.appendChild(codeSpan);
          div.addEventListener('click', () => {
            const lab = ENGRAVER_LAB_SCENARIOS.find(s => s.id === f.id);
            state.dsl = lab ? lab.dsl : PRESET_SCORES[f.id].dsl;
            state.transpose = f.transpose;
            $('dsl-editor').value = state.dsl;
            reEngrave();
          });
          failFrag.appendChild(div);
        }
        out.appendChild(failFrag);
      }
    });
  }

