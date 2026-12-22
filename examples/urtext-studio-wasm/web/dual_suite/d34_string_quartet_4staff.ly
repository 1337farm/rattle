% Copyright (c) 2026 Daniel White (1337farm) — LicenseRef-DanielWhite-Mandatory-Attribution-1.0 — https://github.com/1337farm/licensing
\version "2.26.0"
\header { title = "String Quartet (4-Staff Score)" }
\new StaffGroup <<
  \new Staff {
    \clef treble
    \key g \major
    \time 4/4
    \tempo 4 = 100
    g''2\mf fis''2 |
    g''1 |
  }
  \new Staff {
    \clef treble
    \key g \major
    \time 4/4
    b'2 a'2 |
    b'1 |
  }
  \new Staff {
    \clef alto
    \key g \major
    \time 4/4
    d'2 d'2 |
    d'1 |
  }
  \new Staff {
    \clef bass
    \key g \major
    \time 4/4
    g,2 d2 |
    g,1 |
  }
>>
