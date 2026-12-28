// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Auto-generated from SCORE_TEXT_VOCAB_192 & _SPECIAL_TEXT_TOKENS
// in generate_hierarchical_omr_tree.py for zero train/serve drift.

pub const SCORE_TEXT_VOCAB_192: [&str; 192] = [
    "<blank>", // 0
    "<unk>", // 1
    " ", // 2
    "A", // 3
    "B", // 4
    "C", // 5
    "D", // 6
    "E", // 7
    "F", // 8
    "G", // 9
    "H", // 10
    "I", // 11
    "J", // 12
    "K", // 13
    "L", // 14
    "M", // 15
    "N", // 16
    "O", // 17
    "P", // 18
    "Q", // 19
    "R", // 20
    "S", // 21
    "T", // 22
    "U", // 23
    "V", // 24
    "W", // 25
    "X", // 26
    "Y", // 27
    "Z", // 28
    "a", // 29
    "b", // 30
    "c", // 31
    "d", // 32
    "e", // 33
    "f", // 34
    "g", // 35
    "h", // 36
    "i", // 37
    "j", // 38
    "k", // 39
    "l", // 40
    "m", // 41
    "n", // 42
    "o", // 43
    "p", // 44
    "q", // 45
    "r", // 46
    "s", // 47
    "t", // 48
    "u", // 49
    "v", // 50
    "w", // 51
    "x", // 52
    "y", // 53
    "z", // 54
    "0", // 55
    "1", // 56
    "2", // 57
    "3", // 58
    "4", // 59
    "5", // 60
    "6", // 61
    "7", // 62
    "8", // 63
    "9", // 64
    ".", // 65
    ",", // 66
    ":", // 67
    ";", // 68
    "!", // 69
    "?", // 70
    "'", // 71
    "-", // 72
    "(", // 73
    ")", // 74
    "/", // 75
    "[", // 76
    "]", // 77
    "+", // 78
    "=", // 79
    "#", // 80
    "&", // 81
    "\"", // 82
    "<ppp>", // 83
    "<pp>", // 84
    "<p>", // 85
    "<mp>", // 86
    "<mf>", // 87
    "<f>", // 88
    "<ff>", // 89
    "<fff>", // 90
    "<sf>", // 91
    "<sfz>", // 92
    "<sfp>", // 93
    "<fp>", // 94
    "<rf>", // 95
    "<rfz>", // 96
    "<fz>", // 97
    "<sffz>", // 98
    "<cresc>", // 99
    "<decresc>", // 100
    "<dim>", // 101
    "<rit>", // 102
    "<accel>", // 103
    "<a_tempo>", // 104
    "<legato>", // 105
    "<espr>", // 106
    "<dolce>", // 107
    "<cantabile>", // 108
    "<marcato>", // 109
    "<ped>", // 110
    "<ped*>", // 111
    "<uc>", // 112
    "<tc>", // 113
    "<sost>", // 114
    "<8va>", // 115
    "<8vb>", // 116
    "<15ma>", // 117
    "<15mb>", // 118
    "<8end>", // 119
    "<D.C.>", // 120
    "<D.S.>", // 121
    "<Fine>", // 122
    "<Coda>", // 123
    "<Segno>", // 124
    "<sim>", // 125
    "<subito>", // 126
    "<molto>", // 127
    "<poco>", // 128
    "<piu>", // 129
    "<meno>", // 130
    "<non>", // 131
    "<troppo>", // 132
    "<ma>", // 133
    "<con>", // 134
    "<moto>", // 135
    "<brio>", // 136
    "<fuoco>", // 137
    "<grazia>", // 138
    "<vivace>", // 139
    "<allegro>", // 140
    "<andante>", // 141
    "<adagio>", // 142
    "<largo>", // 143
    "<presto>", // 144
    "<moderato>", // 145
    "<lento>", // 146
    "<rubato>", // 147
    "<tutti>", // 148
    "<solo>", // 149
    "<divisi>", // 150
    "<unis>", // 151
    "<pizz>", // 152
    "<arco>", // 153
    "<arco_sim>", // 154
    "<muta>", // 155
    "<sord>", // 156
    "<senza>", // 157
    "<ord>", // 158
    "<sul>", // 159
    "<pont>", // 160
    "<tasto>", // 161
    "<loco>", // 162
    "<cut>", // 163
    "<res_164>", // 164
    "<res_165>", // 165
    "<res_166>", // 166
    "<res_167>", // 167
    "<res_168>", // 168
    "<res_169>", // 169
    "<res_170>", // 170
    "<res_171>", // 171
    "<res_172>", // 172
    "<res_173>", // 173
    "<res_174>", // 174
    "<res_175>", // 175
    "<res_176>", // 176
    "<res_177>", // 177
    "<res_178>", // 178
    "<res_179>", // 179
    "<res_180>", // 180
    "<res_181>", // 181
    "<res_182>", // 182
    "<res_183>", // 183
    "<res_184>", // 184
    "<res_185>", // 185
    "<res_186>", // 186
    "<res_187>", // 187
    "<res_188>", // 188
    "<res_189>", // 189
    "<res_190>", // 190
    "<res_191>", // 191
];

fn lookup_special(low: &str) -> Option<u16> {
    match low {
        "8va" => Some(115),
        "8vb" => Some(116),
        "<cut>" => Some(163),
        "a tempo" => Some(104),
        "accel." => Some(103),
        "adagio" => Some(142),
        "allegro" => Some(140),
        "andante" => Some(141),
        "arco" => Some(153),
        "cantabile" => Some(108),
        "coda" => Some(123),
        "cresc" => Some(99),
        "cresc." => Some(99),
        "cut" => Some(163),
        "d.c." => Some(120),
        "d.s." => Some(121),
        "decresc." => Some(100),
        "dim." => Some(101),
        "divisi" => Some(150),
        "dolce" => Some(107),
        "espr." => Some(106),
        "f" => Some(88),
        "ff" => Some(89),
        "fff" => Some(90),
        "fine" => Some(122),
        "fp" => Some(94),
        "fz" => Some(97),
        "largo" => Some(143),
        "legato" => Some(105),
        "lento" => Some(146),
        "marcato" => Some(109),
        "mf" => Some(87),
        "moderato" => Some(145),
        "mp" => Some(86),
        "p" => Some(85),
        "ped." => Some(110),
        "pizz." => Some(152),
        "pp" => Some(84),
        "ppp" => Some(83),
        "presto" => Some(144),
        "rfz" => Some(96),
        "rit." => Some(102),
        "rubato" => Some(147),
        "segno" => Some(124),
        "sf" => Some(91),
        "sffz" => Some(98),
        "sfp" => Some(93),
        "sfz" => Some(92),
        "solo" => Some(149),
        "tutti" => Some(148),
        "vivace" => Some(139),
        _ => None,
    }
}

fn lookup_exact(tok: &str) -> Option<u16> {
    let mut i = 1usize;
    while i < SCORE_TEXT_VOCAB_192.len() {
        if SCORE_TEXT_VOCAB_192[i] == tok {
            return Some(i as u16);
        }
        i += 1;
    }
    None
}

fn to_ascii_lower_buf(src: &str, buf: &mut [u8]) -> usize {
    let mut n = 0usize;
    for b in src.bytes() {
        if n >= buf.len() { break; }
        buf[n] = if b >= b'A' && b <= b'Z' { b + 32 } else { b };
        n += 1;
    }
    n
}

/// Encode UTF-8 score text/lyric/tempo string into SCORE_TEXT_VOCAB_192 IDs (never blank=0).
/// Matches `encode_score_text_tokens` in `generate_hierarchical_omr_tree.py`.
pub fn encode_score_text_tokens(text_utf8: &[u8], out_ids: &mut [u16]) -> i32 {
    for slot in out_ids.iter_mut() { *slot = 0; }
    if out_ids.is_empty() { return 0; }
    let Ok(raw) = core::str::from_utf8(text_utf8) else { return -1; };
    let mut words_buf: [&str; 64] = [""; 64];
    let mut n_words = 0usize;
    for w in raw.split_whitespace() {
        if n_words < words_buf.len() { words_buf[n_words] = w; n_words += 1; }
    }
    if n_words == 0 { return 0; }

    // Check full normalized string against special tokens
    let mut full_low = [0u8; 128];
    let mut flen = 0usize;
    let mut wi = 0usize;
    while wi < n_words {
        if wi > 0 && flen < full_low.len() { full_low[flen] = b' '; flen += 1; }
        flen += to_ascii_lower_buf(words_buf[wi], &mut full_low[flen..]);
        wi += 1;
    }
    if let Ok(low_s) = core::str::from_utf8(&full_low[..flen]) {
        if let Some(tid) = lookup_special(low_s) {
            out_ids[0] = tid;
            return 1;
        }
    }

    let max_len = out_ids.len();
    let mut out_n = 0usize;
    let mut w_low_buf = [0u8; 64];
    let mut ch_buf = [0u8; 4];
    wi = 0;
    while wi < n_words && out_n < max_len {
        if wi > 0 {
            out_ids[out_n] = 2; // ' '
            out_n += 1;
            if out_n >= max_len { break; }
        }
        let word = words_buf[wi];
        let wn = to_ascii_lower_buf(word, &mut w_low_buf);
        let matched_special = core::str::from_utf8(&w_low_buf[..wn]).ok().and_then(lookup_special);
        if let Some(tid) = matched_special {
            out_ids[out_n] = tid;
            out_n += 1;
        } else if let Some(tid) = lookup_exact(word) {
            out_ids[out_n] = tid;
            out_n += 1;
        } else {
            for ch in word.chars() {
                if out_n >= max_len { break; }
                let cs = ch.encode_utf8(&mut ch_buf);
                let tid = lookup_exact(cs).unwrap_or(1); // 1 = <unk>
                out_ids[out_n] = if tid != 0 { tid } else { 1 };
                out_n += 1;
            }
        }
        wi += 1;
    }
    out_n as i32
}
