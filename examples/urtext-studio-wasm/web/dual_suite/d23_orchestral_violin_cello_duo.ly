% Copyright (c) 2026 Daniel White (1337farm) — LicenseRef-DanielWhite-Mandatory-Attribution-1.0 — https://github.com/1337farm/licensing
\version "2.26.0"
\header { title = "Orchestral Violin & Cello Duo" }
\new StaffGroup <<
  \new Staff {
    \clef treble
    \key g \major
    \time 3/4
    \tempo 4 = 104
    g'4\f b'4 d''4 |
    g''2 fis''4 |
  }
  \new Staff {
    \clef bass
    \key g \major
    \time 3/4
    g,2 d4 |
    g,2 d,4 |
  }
>>
