% Copyright (c) 2026 Daniel White (1337farm) — LicenseRef-DanielWhite-Mandatory-Attribution-1.0 — https://github.com/1337farm/licensing
\version "2.26.0"
\header { title = "SATB Choral Quartet (4-Staff)" }
\new StaffGroup <<
  \new Staff {
    \clef treble
    \key f \major
    \time 4/4
    \tempo 4 = 80
    f''2\p e''2 |
    f''1 |
  }
  \new Staff {
    \clef treble
    \key f \major
    \time 4/4
    a'2 g'2 |
    a'1 |
  }
  \new Staff {
    \clef tenor
    \key f \major
    \time 4/4
    c'2 c'2 |
    c'1 |
  }
  \new Staff {
    \clef bass
    \key f \major
    \time 4/4
    f,2 c2 |
    f,1 |
  }
>>
