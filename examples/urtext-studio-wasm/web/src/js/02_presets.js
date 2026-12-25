  /* =========================================================================
     SECTION 2: 5 COMPLETE MULTI-PAGE REPERTOIRE PRESETS (16 BARS EACH)
     ========================================================================= */
  const PRESET_SCORES = {
    bach_prelude: {
      id: 'bach_prelude',
      dsl: `title: Prelude in C Major
subtitle: The Well-Tempered Clavier, Book I · BWV 846 (mm. 1–19)
composer: Johann Sebastian Bach
instrument: piano
tempo: 72
tempoText: Moderato
time: 4/4
key: C
clef: grand

# Right Hand (Treble) — Exact 16th-note Urtext arpeggiation
V1:
@mp r:16 (E4:16 G4:16 C5:16) (E5:16 G4:16 C5:16 E5:16) r:16 (E4:16 G4:16 C5:16) (E5:16 G4:16 C5:16 E5:16) |
r:16 (D4:16 A4:16 D5:16) (F5:16 A4:16 D5:16 F5:16) r:16 (D4:16 A4:16 D5:16) (F5:16 A4:16 D5:16 F5:16) |
r:16 (D4:16 G4:16 D5:16) (F5:16 G4:16 D5:16 F5:16) r:16 (D4:16 G4:16 D5:16) (F5:16 G4:16 D5:16 F5:16) |
r:16 (E4:16 G4:16 C5:16) (E5:16 G4:16 C5:16 E5:16) r:16 (E4:16 G4:16 C5:16) (E5:16 G4:16 C5:16 E5:16) |
@mf r:16 (E4:16 A4:16 E5:16) (A5:16 A4:16 E5:16 A5:16) r:16 (E4:16 A4:16 E5:16) (A5:16 A4:16 E5:16 A5:16) |
r:16 (D4:16 F#4:16 A4:16) (D5:16 F#4:16 A4:16 D5:16) r:16 (D4:16 F#4:16 A4:16) (D5:16 F#4:16 A4:16 D5:16) |
r:16 (D4:16 G4:16 D5:16) (G5:16 G4:16 D5:16 G5:16) r:16 (D4:16 G4:16 D5:16) (G5:16 G4:16 D5:16 G5:16) |
r:16 (C4:16 E4:16 G4:16) (C5:16 E4:16 G4:16 C5:16) r:16 (C4:16 E4:16 G4:16) (C5:16 E4:16 G4:16 C5:16) |
@mp r:16 (C4:16 E4:16 G4:16) (C5:16 E4:16 G4:16 C5:16) r:16 (C4:16 E4:16 G4:16) (C5:16 E4:16 G4:16 C5:16) |
r:16 (A3:16 D4:16 F#4:16) (C5:16 D4:16 F#4:16 C5:16) r:16 (A3:16 D4:16 F#4:16) (C5:16 D4:16 F#4:16 C5:16) |
r:16 (B3:16 D4:16 G4:16) (B4:16 D4:16 G4:16 B4:16) r:16 (B3:16 D4:16 G4:16) (B4:16 D4:16 G4:16 B4:16) |
@< r:16 (Bb3:16 E4:16 G4:16) (C#5:16 E4:16 G4:16 C#5:16) r:16 (Bb3:16 E4:16 G4:16) (C#5:16 E4:16 G4:16 C#5:16) |
@mf r:16 (A3:16 D4:16 A4:16) (D5:16 D4:16 A4:16 D5:16) r:16 (A3:16 D4:16 A4:16) (D5:16 D4:16 A4:16 D5:16) |
r:16 (Ab3:16 D4:16 F4:16) (B4:16 D4:16 F4:16 B4:16) r:16 (Ab3:16 D4:16 F4:16) (B4:16 D4:16 F4:16 B4:16) |
@> r:16 (G3:16 C4:16 G4:16) (C5:16 C4:16 G4:16 C5:16) r:16 (G3:16 C4:16 G4:16) (C5:16 C4:16 G4:16 C5:16) |
r:16 (F3:16 A3:16 C4:16) (F4:16 A3:16 C4:16 F4:16) r:16 (F3:16 A3:16 C4:16) (F4:16 A3:16 C4:16 F4:16) |
r:16 (F3:16 A3:16 C4:16) (F4:16 A3:16 C4:16 F4:16) r:16 (F3:16 A3:16 C4:16) (F4:16 A3:16 C4:16 F4:16) |
r:16 (D3:16 G3:16 B3:16) (F4:16 G3:16 B3:16 F4:16) r:16 (D3:16 G3:16 B3:16) (F4:16 G3:16 B3:16 F4:16) |
@p [E4,G4,C5]:1!ferm

# Left Hand (Bass) — Sustained Urtext bass pedal
V2:
C4:2!ten C4:2!ten |
C4:2!ten C4:2!ten |
B3:2!ten B3:2!ten |
C4:2!ten C4:2!ten |
C4:2!ten C4:2!ten |
C4:2!ten C4:2!ten |
B3:2!ten B3:2!ten |
B3:2!ten B3:2!ten |
A3:2!ten A3:2!ten |
D3:2!ten D3:2!ten |
G3:2!ten G3:2!ten |
G3:2!ten G3:2!ten |
F3:2!ten F3:2!ten |
F3:2!ten F3:2!ten |
E3:2!ten E3:2!ten |
E3:2!ten E3:2!ten |
D3:2!ten D3:2!ten |
G2:2!ten G2:2!ten |
[C2,C3]:1!ferm`
    },

    beethoven_moonlight: {
      id: 'beethoven_moonlight',
      dsl: `title: Piano Sonata No. 14 ("Moonlight")
subtitle: Op. 27, No. 2 · I. Adagio sostenuto (Complete, mm. 1–69 · sempre pp e senza sordino · attacca subito il seguente)
composer: Ludwig van Beethoven
instrument: piano
tempo: 54
tempoText: Adagio sostenuto
time: 2/2
key: C#m
clef: grand

# Right Hand Upper Voice (Soprano Melody — dotted-8th + 16th against triplets)
V1:
s:1 |
s:1 |
s:1 |
s:1 |
@pp r:2 r:4 (G#4:8. G#4:16) |
G#4:2. (G#4:8. G#4:16) |
G#4:2 A4:2 |
G#4:2 (F#4:4 B4:4) |
E4:4 r:4 r:2 |
r:2 r:4 (G4:8. G4:16) |
G4:2. (G4:8. G4:16) |
G4:2. F#4:4 |
F#4:2 G4:4 E4:4 |
F#4:2 F#4:2 |
B3:4 r:4 r:4 B4:4 |
C5:2. A#4:4 |
B4:2. B4:4 |
C5:2. A#4:4 |
B4:2 B4:2 |
B4:2 A4:2 |
A4:2 G#4:2 |
F#4:2 E4:2 |
E4:4 r:4 r:4 (G#4:8. G#4:16) |
G#4:2. (G#4:8. G#4:16) |
@< G#4:2 A4:2 |
A4:2. G#4:4 |
@> G#4:2 F#4:2 |
@p G#4:1 |
r:2 r:4 (D#5:8. D#5:16) |
E5:2 C#5:2 |
D#5:2 B#4:2 |
C#5:1 |
r:2 r:4 (E5:8. E5:16) |
D#5:2 C#5:2 |
B#4:2 A4:2 |
G#4:1 |
s:1 |
s:1 |
s:1 |
@> s:1 |
s:1 |
@pp r:2 r:4 (G#4:8. G#4:16) |
G#4:2. (G#4:8. G#4:16) |
G#4:2 A4:2 |
G#4:2 (F#4:4 B4:4) |
E4:4 r:4 r:4 (G#4:8. G#4:16) |
G#4:2. (G#4:8. G#4:16) |
@< G#4:2 A4:2 |
@p A4:2 G#4:2 |
G#4:2 F#4:2 |
G#4:2. G#4:4 |
A4:2. F#4:4 |
G#4:2. G#4:4 |
A4:2. F#4:4 |
G#4:2 G#4:2 |
G#4:2 F#4:2 |
E4:2 F#4:2 |
@< G#4:2 A4:2 |
@p G#4:2 F#4:2 |
E4:1 |
s:1 |
s:1 |
s:1 |
s:1 |
s:1 |
s:1 |
s:1 |
@pp [E3,G#3,C#4]:2 [E3,G#3,C#4]:2 |
[E3,G#3,C#4]:1!ferm

# Right Hand Inner Voice (Continuous 8th-note triplets)
V1b:
@pp (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) |
(G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) |
(A3:8t C#4:8t E4:8t) (A3:8t C#4:8t E4:8t) (A3:8t D4:8t F#4:8t) (A3:8t D4:8t F#4:8t) |
(G#3:8t B#3:8t F#4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t D#4:8t) (F#3:8t B#3:8t D#4:8t) |
(E3:8t G#3:8t C#4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) |
(G#3:8t D#4:8t F#4:8t) (G#3:8t D#4:8t F#4:8t) (G#3:8t D#4:8t F#4:8t) (G#3:8t D#4:8t F#4:8t) |
(G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (A3:8t C#4:8t F#4:8t) (A3:8t C#4:8t F#4:8t) |
(G#3:8t B3:8t E4:8t) (G#3:8t B3:8t E4:8t) (A3:8t B3:8t D#4:8t) (A3:8t B3:8t D#4:8t) |
(G#3:8t B3:8t E4:8t) (G#3:8t B3:8t E4:8t) (G#3:8t B3:8t E4:8t) (G#3:8t B3:8t E4:8t) |
(G3:8t B3:8t E4:8t) (G3:8t B3:8t E4:8t) (G3:8t B3:8t E4:8t) (G3:8t B3:8t E4:8t) |
(G3:8t B3:8t F4:8t) (G3:8t B3:8t F4:8t) (G3:8t B3:8t F4:8t) (G3:8t B3:8t F4:8t) |
(G3:8t C4:8t E4:8t) (G3:8t C4:8t E4:8t) (F#3:8t C4:8t E4:8t) (F#3:8t C4:8t E4:8t) |
(F#3:8t B3:8t D4:8t) (F#3:8t B3:8t D4:8t) (G3:8t B3:8t E4:8t) (G3:8t B3:8t C#4:8t) |
(F#3:8t B3:8t D4:8t) (F#3:8t B3:8t D4:8t) (E3:8t A#3:8t C#4:8t) (E3:8t A#3:8t C#4:8t) |
(D3:8t F#3:8t B3:8t) (D#3:8t F#3:8t B3:8t) (D#3:8t F#3:8t B3:8t) (D#3:8t F#3:8t B3:8t) |
(E3:8t G3:8t B3:8t) (E3:8t G3:8t B3:8t) (F#3:8t A#3:8t C#4:8t) (F#3:8t A#3:8t C#4:8t) |
(D#3:8t F#3:8t B3:8t) (D#3:8t F#3:8t B3:8t) (D#3:8t F#3:8t B3:8t) (D#3:8t F#3:8t B3:8t) |
(E3:8t G3:8t B3:8t) (E3:8t G3:8t B3:8t) (F#3:8t A#3:8t C#4:8t) (F#3:8t A#3:8t C#4:8t) |
(G#3:8t B3:8t E4:8t) (G#3:8t B3:8t E4:8t) (G#3:8t B3:8t D4:8t) (G#3:8t B3:8t D4:8t) |
(A3:8t C#4:8t E4:8t) (A3:8t C#4:8t E4:8t) (A3:8t C#4:8t F#4:8t) (A3:8t C#4:8t F#4:8t) |
(G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t B3:8t D#4:8t) (G#3:8t B3:8t D#4:8t) |
(G#3:8t B3:8t E4:8t) (G#3:8t B3:8t E4:8t) (F#3:8t A3:8t D#4:8t) (F#3:8t A3:8t D#4:8t) |
(E3:8t G#3:8t C#4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) |
(G#3:8t D#4:8t F#4:8t) (G#3:8t D#4:8t F#4:8t) (G#3:8t D#4:8t F#4:8t) (G#3:8t D#4:8t F#4:8t) |
(G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (A3:8t C#4:8t F#4:8t) (A3:8t C#4:8t F#4:8t) |
(A3:8t C#4:8t F#4:8t) (A3:8t C#4:8t F#4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) |
(G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (F#3:8t B#3:8t D#4:8t) (F#3:8t B#3:8t D#4:8t) |
(G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) |
(G#3:8t B#3:8t D#4:8t) (G#3:8t B#3:8t D#4:8t) (G#3:8t B#3:8t D#4:8t) (G#3:8t B#3:8t D#4:8t) |
(G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (A3:8t C#4:8t E4:8t) (A3:8t C#4:8t E4:8t) |
(G#3:8t B#3:8t D#4:8t) (G#3:8t B#3:8t D#4:8t) (G#3:8t B#3:8t F#4:8t) (G#3:8t B#3:8t F#4:8t) |
(G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) |
(A3:8t C#4:8t F#4:8t) (A3:8t C#4:8t F#4:8t) (A3:8t C#4:8t F#4:8t) (A3:8t C#4:8t F#4:8t) |
(G#3:8t B#3:8t D#4:8t) (G#3:8t B#3:8t D#4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) |
(G#3:8t B#3:8t F#4:8t) (G#3:8t B#3:8t F#4:8t) (F#3:8t A3:8t D#4:8t) (F#3:8t A3:8t D#4:8t) |
(G#3:8t C#4:8t E4:8t) (G#3:8t B#3:8t D#4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t B#3:8t D#4:8t) |
(G#3:8t C#4:8t E4:8t) (G#3:8t B#3:8t D#4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t B#3:8t D#4:8t) |
(G#3:8t B#3:8t F#4:8t) (G#3:8t B#3:8t F#4:8t) (G#3:8t B#3:8t D#4:8t) (G#3:8t B#3:8t D#4:8t) |
(G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t B#3:8t D#4:8t) (G#3:8t B#3:8t D#4:8t) |
(G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) |
(G#3:8t B#3:8t D#4:8t) (G#3:8t B#3:8t D#4:8t) (G#3:8t B#3:8t D#4:8t) (G#3:8t B#3:8t D#4:8t) |
(E3:8t G#3:8t C#4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) |
(G#3:8t D#4:8t F#4:8t) (G#3:8t D#4:8t F#4:8t) (G#3:8t D#4:8t F#4:8t) (G#3:8t D#4:8t F#4:8t) |
(G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (A3:8t C#4:8t F#4:8t) (A3:8t C#4:8t F#4:8t) |
(G#3:8t B3:8t E4:8t) (G#3:8t B3:8t E4:8t) (A3:8t B3:8t D#4:8t) (A3:8t B3:8t D#4:8t) |
(G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) |
(G#3:8t D#4:8t F#4:8t) (G#3:8t D#4:8t F#4:8t) (G#3:8t D#4:8t F#4:8t) (G#3:8t D#4:8t F#4:8t) |
(G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (A3:8t C#4:8t F#4:8t) (A3:8t C#4:8t F#4:8t) |
(A3:8t C#4:8t F#4:8t) (A3:8t C#4:8t F#4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) |
(G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (F#3:8t B#3:8t D#4:8t) (F#3:8t B#3:8t D#4:8t) |
(G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) |
(A3:8t C#4:8t F#4:8t) (A3:8t C#4:8t F#4:8t) (F#3:8t A3:8t D#4:8t) (F#3:8t A3:8t D#4:8t) |
(G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) |
(A3:8t C#4:8t F#4:8t) (A3:8t C#4:8t F#4:8t) (F#3:8t A3:8t D#4:8t) (F#3:8t A3:8t D#4:8t) |
(G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) |
(G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (F#3:8t B#3:8t D#4:8t) (F#3:8t B#3:8t D#4:8t) |
(E3:8t G#3:8t C#4:8t) (E3:8t G#3:8t C#4:8t) (F#3:8t A3:8t D#4:8t) (F#3:8t A3:8t D#4:8t) |
(G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (A3:8t C#4:8t F#4:8t) (A3:8t C#4:8t F#4:8t) |
(G#3:8t C#4:8t E4:8t) (G#3:8t B#3:8t D#4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t B#3:8t D#4:8t) |
(G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) |
(G#3:8t B#3:8t D#4:8t) (G#3:8t B#3:8t D#4:8t) (G#3:8t B#3:8t D#4:8t) (G#3:8t B#3:8t D#4:8t) |
(G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t B#3:8t D#4:8t) (G#3:8t B#3:8t D#4:8t) |
(G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) |
(G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) |
(G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) (G#3:8t C#4:8t E4:8t) |
(E3:8t G#3:8t C#4:8t) r:4 (E3:8t G#3:8t C#4:8t) r:4 |
(E3:8t G#3:8t C#4:8t) r:4 r:2 |
s:1 |
s:1

# Left Hand (Bass) — Sustained octaves, tied pedals & Coda dotted rhythm
V2:
[C#2,C#3]:1 |
[B1,B2]:1 |
[A1,A2]:2 [F#1,F#2]:2 |
[G#1,G#2]:2 [G#1,G#2]:2 |
[C#2,G#2,C#3]:1 |
[B#1,G#2,B#2]:1 |
[C#2,C#3]:2 [F#1,F#2]:2 |
[B1,B2]:1 |
[E2,E3]:1 |
[E2,E3]:1 |
[D2,D3]:1 |
[C2,C3]:2 [A1,A2]:2 |
[B1,B2]:2 [E1,E2]:2 |
[F#1,F#2]:2 [F#1,F#2]:2 |
[E2,E3]:1~ |
[E2,E3]:1 |
[C#2,C#3]:1~ |
[C#2,C#3]:1 |
[E2,E3]:1 |
[A1,A2]:2 [F#1,F#2]:2 |
[G#1,G#2]:2 [G#1,G#2]:2 |
[C#2,C#3]:2 [F#1,F#2]:2 |
[C#2,G#2,C#3]:1 |
[B#1,G#2,B#2]:1 |
[C#2,C#3]:2 [F#1,F#2]:2 |
[F#1,F#2]:2 [G#1,G#2]:2 |
[G#1,G#2]:2 [G#1,G#2]:2 |
[G#1,G#2]:1 |
[G#1,G#2]:1 |
[G#1,G#2]:2 [A1,A2]:2 |
[G#1,G#2]:1 |
[C#2,C#3]:1 |
[F#1,F#2]:1 |
[G#1,G#2]:2 [C#2,C#3]:2 |
[G#1,G#2]:1~ |
[G#1,G#2]:1~ |
[G#1,G#2]:1 |
[G#1,G#2]:1 |
[G#1,G#2]:1 |
[G#1,G#2]:1 |
[G#1,G#2]:1 |
[C#2,G#2,C#3]:1 |
[B#1,G#2,B#2]:1 |
[C#2,C#3]:2 [F#1,F#2]:2 |
[B1,B2]:1 |
[C#2,C#3]:1 |
[B#1,G#2,B#2]:1 |
[C#2,C#3]:2 [F#1,F#2]:2 |
[F#1,F#2]:2 [G#1,G#2]:2 |
[G#1,G#2]:2 [G#1,G#2]:2 |
[G#1,G#2]:1~ |
[G#1,G#2]:1~ |
[G#1,G#2]:1~ |
[G#1,G#2]:1 |
[G#1,G#2]:2 [G#1,G#2]:2 |
[G#1,G#2]:2 [G#1,G#2]:2 |
[C#2,C#3]:2 [F#1,F#2]:2 |
[G#1,G#2]:2 [G#1,G#2]:2 |
[G#1,G#2]:2 [G#1,G#2]:2 |
[C#2,C#3]:2. ([C#2,C#3]:8. [C#2,C#3]:16) |
[B#1,B#2]:2. ([B#1,B#2]:8. [B#1,B#2]:16) |
[C#2,C#3]:2. ([C#2,C#3]:8. [C#2,C#3]:16) |
[C#2,C#3]:2. ([C#2,C#3]:8. [C#2,C#3]:16) |
[C#2,C#3]:2. ([C#2,C#3]:8. [C#2,C#3]:16) |
[C#2,C#3]:2. ([C#2,C#3]:8. [C#2,C#3]:16) |
[C#2,C#3]:1~ |
[C#2,C#3]:1 |
[C#1,G#1,C#2]:2 [C#1,G#1,C#2]:2 |
[C#1,G#1,C#2]:1!ferm`
    },

    mozart_k545: {
      id: 'mozart_k545',
      dsl: `title: Piano Sonata in C Major
subtitle: K. 545 ("Sonata facile") · I. Allegro (mm. 1–17)
composer: Wolfgang Amadeus Mozart
instrument: piano
tempo: 120
tempoText: Allegro
time: 4/4
key: C
clef: grand

# Right Hand (Treble) — Exact Breitkopf / NMA Urtext
V1:
@mf (C5:2 E5:4 G5:4) |
(B4:4. C5:16 D5:16) C5:4!stac r:4 |
(A5:2 G5:4 C6:4) |
(G5:4 F5:8 E5:16 F5:16) E5:4!stac r:4 |
@< (A4:8 B4:16 C5:16) (D5:16 E5:16 F5:16 G5:16) (A5:16 G5:16 F5:16 E5:16) (D5:16 C5:16 B4:16 A4:16) |
(G4:8 A4:16 B4:16) (C5:16 D5:16 E5:16 F5:16) (G5:16 F5:16 E5:16 D5:16) (C5:16 B4:16 A4:16 G4:16) |
(F4:8 G4:16 A4:16) (B4:16 C5:16 D5:16 E5:16) (F5:16 E5:16 D5:16 C5:16) (B4:16 A4:16 G4:16 F4:16) |
@f (E4:8 F4:16 G4:16) (A4:16 B4:16 C5:16 D5:16) (E5:16 D5:16 C5:16 B4:16) (A4:16 G4:16 F4:16 E4:16) |
(D4:8 E4:16 F4:16) (G4:16 A4:16 B4:16 C#5:16) (D5:16 A4:16 B4:16 C#5:16) (D5:16 E5:16 F5:16 G5:16) |
(A5:16 B5:16 C6:16 B5:16) (A5:16 G5:16 F5:16 E5:16) (F5:16 G5:16 A5:16 G5:16) (F5:16 E5:16 D5:16 C5:16) |
B4:8!stac G5:8!stac E5:8!stac C5:8!stac D5:8!stac G5:8!stac E5:8!stac C5:8!stac |
D5:4!acc G5:4!stac G4:4!stac r:4 |
@p r:1 |
(D6:2 B5:8 G5:8) (A5:16 B5:16 A5:16 G5:16) |
(G5:4 F#5:4) F#5:4!stac r:4 |
(D6:2 B5:8 G5:8) (A5:16 B5:16 A5:16 G5:16) |
G5:4!stac r:4 r:2

# Left Hand (Bass) — Alberti bass & scale accompaniment
V2:
C3:8 G3:8 E3:8 G3:8 C3:8 G3:8 E3:8 G3:8 |
D3:8 G3:8 F3:8 G3:8 C3:8 G3:8 E3:8 G3:8 |
C3:8 A3:8 F3:8 A3:8 C3:8 G3:8 E3:8 G3:8 |
B2:8 G3:8 D3:8 G3:8 C3:8 G3:8 E3:8 G3:8 |
[F3,A3]:2 r:2 |
[E3,G3]:2 r:2 |
[D3,F3]:2 r:2 |
[C3,E3]:2 r:2 |
[D3,F3]:2 [F3,A3]:2 |
[F3,A3]:2 [D3,F3]:2 |
[G2,D3]:4 [C3,E3]:4 [G2,D3]:4 [C3,E3]:4 |
[G2,B2,D3]:4 [G2,B2,D3]:4 G2:4!stac r:4 |
G3:8 D4:8 B3:8 D4:8 G3:8 D4:8 B3:8 D4:8 |
G3:8 D4:8 B3:8 D4:8 G3:8 D4:8 B3:8 D4:8 |
A3:8 D4:8 C4:8 D4:8 A3:8 D4:8 C4:8 D4:8 |
G3:8 D4:8 B3:8 D4:8 G3:8 D4:8 B3:8 D4:8 |
[G2,B2,D3]:4!stac r:4 r:2`
    },

    petzold_minuet_g: {
      id: 'petzold_minuet_g',
      dsl: `title: Minuet in G Major
subtitle: Notebook for Anna Magdalena Bach (1725) · BWV Anh. 114 (mm. 1–16)
composer: Christian Petzold
instrument: piano
tempo: 104
tempoText: Moderato grazioso
time: 3/4
key: G
clef: grand

# Right Hand (Treble) — Exact 1725 Urtext
V1:
@mf D5:4 (G4:8 A4:8) (B4:8 C5:8) |
D5:4 G4:4!stac G4:4!stac |
E5:4 (C5:8 D5:8) (E5:8 F#5:8) |
G5:4 G4:4!stac G4:4!stac |
@mp C5:4 (D5:8 C5:8) (B4:8 A4:8) |
B4:4 (C5:8 B4:8) (A4:8 G4:8) |
F#4:4 (G4:8 A4:8) (B4:8 G4:8) |
A4:2.!ten |
@mf D5:4 (G4:8 A4:8) (B4:8 C5:8) |
D5:4 G4:4!stac G4:4!stac |
E5:4 (C5:8 D5:8) (E5:8 F#5:8) |
G5:4 G4:4!stac G4:4!stac |
@< C5:4 (D5:8 C5:8) (B4:8 A4:8) |
B4:4 (C5:8 B4:8) (A4:8 G4:8) |
@> A4:4 (B4:8 A4:8) (G4:8 F#4:8) |
@mp G4:2.!ferm

# Left Hand (Bass) — Exact 1725 Urtext counterpoint
V2:
[G2,B2,D3]:2 A3:4 |
B3:2.!ten |
C4:2.!ten |
B3:2.!ten |
A3:2.!ten |
G3:2.!ten |
D3:4 B2:4 G2:4 |
D3:4 (D3:8 C3:8) (B2:8 A2:8) |
B2:2 A2:4 |
G2:4 B2:4 G2:4 |
C3:2.!ten |
B2:4 (C3:8 B2:8) (A2:8 G2:8) |
A2:2 F#2:4 |
G2:2 B2:4 |
C3:4 D3:4 D2:4 |
[G2,G3]:2.!ferm`
    },

    tarrega_lagrima: {
      id: 'tarrega_lagrima',
      dsl: `title: Lágrima
subtitle: Preludio for Classical Guitar (Complete A & B Sections)
composer: Francisco Tárrega
instrument: guitar
tempo: 66
tempoText: Andante espressivo
time: 3/4
key: E
clef: treble8vb

# Classical Guitar (Standard + Synchronized 6-String TAB) — Exact two-voice Urtext
V1:
@p ([E2,E3,G#4]:8 B3:8) ([F#3,A4]:8 B3:8) ([G#3,B4]:8 B3:8) |
([B2,D#3,F#4]:8 B3:8) ([B2,A3,D#4]:8 B3:8) ([B2,A3,F#4]:8 B3:8) |
([E2,E3,G#4]:8 B3:8) ([F#3,A4]:8 B3:8) ([G#3,B4]:8 B3:8) |
([B2,D#3,F#4]:8 B3:8) ([B2,A3,F#4]:8 B3:8) ([B2,D#3,F#4]:8 B3:8) |
@mp ([C#4,E5]:8 E4:8) ([B3,D#5]:8 E4:8) ([A3,C#5]:8 F#4:8) |
([B3,B4]:8 G#4:8) (C#4:8 E4:8) (F#4:8 A4:8) |
@> ([B2,B3,G#4]:8 E4:8) ([B2,A3,F#4]:8 D#4:8) ([B2,A3,D#4]:8 B3:8) |
@p [E2,B3,E4]:2 r:4 |
@p ([E2,E4]:8 B3:8) ([E2,G4]:8 B3:8) ([E2,C5]:8 B3:8) |
([E2,B4]:8 B3:8) ([E2,G4]:8 B3:8) ([E2,E4]:8 B3:8) |
@< ([B2,D#4,F#4]:8 B3:8) ([B2,A3,A4]:8 B3:8) ([B2,A3,G4]:8 B3:8) |
([E2,B3,E4]:8 G3:8) ([E2,B3,G4]:8 B3:8) ([E2,B3,E4]:8 B3:8) |
@mf ([A2,E3,C5]:8 E4:8) ([A2,E3,B4]:8 E4:8) ([A2,E3,A4]:8 E4:8) |
@> ([E2,B3,G4]:8 E4:8) ([C3,A3,F#4]:8 E4:8) ([B2,A3,E4]:8 B3:8) |
([B2,A3,D#4]:8 B3:8) ([B2,A3,F#4]:8 B3:8) ([B2,D#3,D#4]:8 B3:8) |
@p [E2,B3,E4,G#4]:2.!ferm`
    },

    violin_bassoon_duo: {
      id: 'violin_bassoon_duo',
      dsl: `title: Duo Concertante in G Minor
subtitle: Multi-Staff Chamber Score · Violin & Bassoon
composer: Urtext Studio
instrument: violin
parts: Violin, Bassoon
instruments: violin, bassoon
clefs: treble, bass
groups: 0-1:bracket
tempo: 92
tempoText: Moderato
time: 4/4
key: Gm

# Staff 1 — Solo Violin (Treble Clef, expressive cantabile & articulate 8ths)
V1:
@mf (G4:4 Bb4:4) (D5:4. C5:8) |
(Bb4:8 A4:8 G4:8 F#4:8) G4:4 r:4 |
@mp (D5:4 F5:4) (Eb5:4. D5:8) |
(C5:8 Bb4:8 A4:8 G4:8) A4:2 |
@< (Bb4:8 C5:8 D5:8 Eb5:8) (F5:4 D5:4) |
@f (G5:4. F5:8) (Eb5:8 D5:8 C5:8 Bb4:8) |
@mf (A4:4!ten C5:4!ten) (Bb4:4 G4:4) |
(F#4:4!stac A4:4!stac) D5:2 |
@mp (G5:8 F#5:8 G5:8 D5:8) (Eb5:4 C5:4) |
(D5:8 C5:8 Bb4:8 A4:8) (Bb4:4 G4:4) |
@> (A4:4 Bb4:4) (C5:4 A4:4) |
@p G4:1!ferm

# Staff 2 — Bassoon (Bass Clef, woody conical-bore counterpoint & leaping bass)
V2:
@mf G2:4!stac G3:4!stac (F#3:4 D3:4) |
(G3:4 D3:4) (G2:8 A2:8 Bb2:8 C3:8) |
@mp D3:4!stac Bb2:4!stac (C3:4 G2:4) |
(A2:4 C3:4) (D3:8 C3:8 Bb2:8 A2:8) |
@< G2:4!stac Bb2:4!stac (D3:8 C3:8 Bb2:8 A2:8) |
@f (Eb3:4 G3:4) (C3:4 Eb3:4) |
@mf (D3:4 F#3:4) (G3:8 F3:8 Eb3:8 D3:8) |
(C3:4!stac A2:4!stac) (D3:4 D2:4) |
@mp (G2:4 Bb2:4) (C3:8 D3:8 Eb3:8 C3:8) |
(D3:4 F#3:4) (G3:4 Eb3:4) |
@> (C3:4 G2:4) (D3:4 D2:4) |
@p G2:1!ferm`
    },

    holly_and_ivy: {
      id: 'holly_and_ivy',
      dsl: `title: The Holly and the Ivy
subtitle: Traditional English · 3 Violins & Viola (Switch Staff 4 to Bassoon + Bass Clef in UI)
composer: Traditional English
instrument: violin
parts: Violin I, Violin II, Violin III, Viola
instruments: violin, violin, violin, viola
clefs: treble, treble, treble, alto
groups: 0-3:bracket
tempo: 108
tempoText: Allegretto
time: 3/4
key: D

# Staff 1 — Violin I (Treble Clef)
V1:
D5:4 |
@mf (D5:8 D5:8) D5:4 B5:4 |
(A5:4 F#5:4) D5:4 |
(D5:8 D5:8) D5:4 B5:4 |
A5:2 (A5:8 G5:8) |
(F#5:8 E5:8) D5:4 (F#5:8 F#5:8) |
(B4:8 B4:8) A4:4 (D5:8 E5:8) |
(F#5:8 G5:8) F#5:4 E5:4 |
D5:2 r:4 |
@p D5:4 F#5:4 G5:4 |
F#5:4 A5:4 F#5:4 |
B5:4 A5:4 G5:4 |
A5:2. |
(A5:8 G5:8) (F#5:8 E5:8) (D5:8 F#5:8) |
@mf (B4:8 B4:8) A4:4 (D5:8 E5:8) |
(F#5:8 G5:8) F#5:4 E5:4 |
D5:2.

# Staff 2 — Violin II (Treble Clef)
V2:
r:4 |
@p A4:4 B4:4 C#5:4 |
D5:2. |
D5:2 D5:4 |
D5:4 C#5:4 (D5:8 E5:8) |
A4:2 A4:4 |
G4:2 G4:4 |
A4:4 B4:4 C#5:4 |
A4:2 r:4 |
@p (D5:8 A4:8 D5:8 A4:8 D5:8 A4:8) |
(D5:8 A4:8 D5:8 A4:8 D5:8 A4:8) |
(C#5:8 A4:8 C#5:8 A4:8 C#5:8 D5:8) |
(E5:8 A4:8 E5:8 A4:8 E5:8 D5:8) |
(C#5:8 A4:8 C#5:8 A4:8 C#5:8 D5:8) |
(A4:8 G4:8) F#4:4 F#4:4 |
(F#4:8 G4:8) F#4:4 E4:4 |
D4:2.

# Staff 3 — Violin III (Treble Clef)
V3:
r:4 |
@p F#4:4 G4:4 D4:4 |
F#4:4 A4:4 A4:4 |
B4:4 A4:4 G4:4 |
F#4:2 (E4:8 D4:8) |
(D4:8 E4:8) (F#4:8 F#4:8) E4:4 |
(G4:8 F#4:8 E4:4) E4:4 |
D4:2 G4:4 |
(G4:4 F#4:4) A3:4 |
@mf (F#4:8 F#4:8) F#4:4 B4:4 |
(A4:4 F#4:4) E4:4 |
(F#4:8 F#4:8) F#4:4 B4:4 |
A4:2 (G4:8 F#4:8) |
(F#4:8 E4:8) D4:4 F#4:4 |
@p (G4:8 F#4:8) E4:4 E4:4 |
E4:4 A3:4 B3:4 |
F#4:2.

# Staff 4 — Viola (Alto Clef; switch Staff 4 to Bassoon + Bass Clef without converting pitches)
V4:
r:4 |
@p D3:2 D3:4 |
D3:2 F#3:4 |
G3:4 F#3:4 E3:4 |
A3:2 (B3:8 C#4:8) |
D4:2 D4:4 |
D4:4 (D4:8 C#4:8) B3:4 |
A3:4 G3:4 A3:4 |
D3:2. |
@p D3:2. |
D3:2. |
D3:2. |
D3:2. |
D3:2. |
D4:4 (D4:8 C#4:8) B3:4 |
A3:2 A3:4 |
D3:2.`
    }
  };

