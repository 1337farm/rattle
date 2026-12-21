% Copyright (c) 2026 Daniel White (1337farm) — LicenseRef-DanielWhite-Mandatory-Attribution-1.0 — https://github.com/1337farm/licensing
\version "2.26.0"
\header { title = "Diamond Harmonic Noteheads" }
{
    \clef treble
    \key g \major
    \time 4/4
    \tempo 4 = 84
    \override NoteHead.style = #'harmonic
    g'4 b'4 d''4 g''4 |
}
