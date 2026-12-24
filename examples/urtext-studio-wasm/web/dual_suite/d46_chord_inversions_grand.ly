% Copyright (c) 2026 Daniel White (1337farm) — LicenseRef-DanielWhite-Mandatory-Attribution-1.0 — https://github.com/1337farm/licensing
\version "2.26.0"
\header { title = "Grand Staff Chord Inversions" }
\new StaffGroup <<
  \new Staff {
    \clef treble
    \key c \major
    \time 4/4
    \tempo 4 = 84
    <c' e' g'>2 <e' g' c''>2 |
    <g' c'' e''>1 |
  }
  \new Staff {
    \clef bass
    \key c \major
    \time 4/4
    c2 e2 |
    g,2 c2 |
  }
>>
