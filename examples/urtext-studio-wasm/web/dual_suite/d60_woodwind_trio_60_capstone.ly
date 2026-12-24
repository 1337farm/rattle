% Copyright (c) 2026 Daniel White (1337farm) — LicenseRef-DanielWhite-Mandatory-Attribution-1.0 — https://github.com/1337farm/licensing
\version "2.26.0"
\header { title = "Woodwind Trio 60-Case Capstone" }
\new StaffGroup <<
  \new Staff {
    \clef treble
    \key ees \major
    \time 4/4
    \tempo 4 = 96
    ees''4\f( g''4 bes''4 g''4 |
    f''2 ees''2) |
  }
  \new Staff {
    \clef treble
    \key ees \major
    \time 4/4
    g'2 bes'2 |
    aes'2 g'2 |
  }
  \new Staff {
    \clef bass
    \key ees \major
    \time 4/4
    ees2 ees2 |
    bes,2 ees2 |
  }
>>
