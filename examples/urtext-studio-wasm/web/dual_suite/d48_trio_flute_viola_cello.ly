% Copyright (c) 2026 Daniel White (1337farm) — LicenseRef-DanielWhite-Mandatory-Attribution-1.0 — https://github.com/1337farm/licensing
\version "2.26.0"
\header { title = "Chamber Trio (Flute, Viola, Cello)" }
\new StaffGroup <<
  \new Staff {
    \clef treble
    \key d \major
    \time 4/4
    \tempo 4 = 96
    d''4\mf( e''4 fis''4 a''4 |
    g''2 fis''2) |
  }
  \new Staff {
    \clef alto
    \key d \major
    \time 4/4
    fis'2 a'2 |
    b'2 a'2 |
  }
  \new Staff {
    \clef bass
    \key d \major
    \time 4/4
    d2 d2 |
    g,2 d2 |
  }
>>
