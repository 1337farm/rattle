% Copyright (c) 2026 Daniel White (1337farm) — LicenseRef-DanielWhite-Mandatory-Attribution-1.0 — https://github.com/1337farm/licensing
\version "2.26.0"
\header { title = "Square Notehead Chant Study" }
{
    \clef alto
    \key c \major
    \time 4/4
    \tempo 4 = 64
    \override NoteHead.style = #'neomensural
    c'4 d'4 e'4 c'4 |
}
