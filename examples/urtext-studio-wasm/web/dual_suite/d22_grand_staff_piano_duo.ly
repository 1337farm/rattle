% Copyright (c) 2026 Daniel White (1337farm) — LicenseRef-DanielWhite-Mandatory-Attribution-1.0 — https://github.com/1337farm/licensing
\version "2.26.0"
\header { title = "Grand Staff Piano (Treble + Bass)" }
\new PianoStaff <<
  \new Staff {
    \clef treble
    \key c \major
    \time 4/4
    \tempo 4 = 100
    c''4\mf e''4 g''4 e''4 |
    f''4 d''4 c''2 |
  }
  \new Staff {
    \clef bass
    \key c \major
    \time 4/4
    c2 g2 |
    f4 g4 c2 |
  }
>>
