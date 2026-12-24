% Copyright (c) 2026 Daniel White (1337farm) — LicenseRef-DanielWhite-Mandatory-Attribution-1.0 — https://github.com/1337farm/licensing
\version "2.26.0"
\header { title = "String Quartet A Major 66-Case Capstone" }
\new StaffGroup <<
  \new Staff {
    \clef treble
    \key a \major
    \time 4/4
    \tempo 4 = 96
    a'4\p( cis''4 e''4 a''4 |
    gis''2 e''2) |
  }
  \new Staff {
    \clef treble
    \key a \major
    \time 4/4
    e'2 a'2 |
    b'2 a'2 |
  }
  \new Staff {
    \clef alto
    \key a \major
    \time 4/4
    cis'2 e'2 |
    e'2 cis'2 |
  }
  \new Staff {
    \clef bass
    \key a \major
    \time 4/4
    a,2 a,2 |
    e,2 a,2 |
  }
>>
