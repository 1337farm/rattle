% Copyright (c) 2026 Daniel White (1337farm) — LicenseRef-DanielWhite-Mandatory-Attribution-1.0 — https://github.com/1337farm/licensing
\version "2.26.0"
\header { title = "Multi-Staff Expressive Capstone (E Major)" }
\new StaffGroup <<
  \new Staff {
    \clef treble
    \key e \major
    \time 4/4
    \tempo 4 = 92
    e'4--\mf( gis'4-- b'4-- e''4-- |
    dis''4-- cis''4-- b'2--) |
  }
  \new Staff {
    \clef bass
    \key e \major
    \time 4/4
    e2-- b,2-- |
    a,4-- b,4-- e,2-- |
  }
>>
