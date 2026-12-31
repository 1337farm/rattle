//! Baked-in pure-`std` code complexity and risk assessment analyzer for Rust sources.

use crate::error::Result;
use crate::json_codec::Json;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RiskTier {
    Low,
    Medium,
    High,
    Critical,
}

impl RiskTier {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "LOW",
            Self::Medium => "MEDIUM",
            Self::High => "HIGH",
            Self::Critical => "CRITICAL",
        }
    }

    pub fn from_score(score: u32) -> Self {
        match score {
            0..=24 => Self::Low,
            25..=49 => Self::Medium,
            50..=74 => Self::High,
            _ => Self::Critical,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRiskMetrics {
    pub path: String,
    pub loc: usize,
    pub functions: usize,
    pub max_nesting_depth: usize,
    pub cyclomatic_complexity: usize,
    pub unsafe_blocks: usize,
    pub ffi_externs: usize,
    pub io_or_proc_ops: usize,
    pub risk_score: u32,
    pub tier: RiskTier,
}

impl FileRiskMetrics {
    pub fn to_json(&self) -> Json {
        let mut m = BTreeMap::new();
        m.insert("path".to_string(), Json::Str(self.path.clone()));
        m.insert("loc".to_string(), Json::Uint(self.loc as u64));
        m.insert("functions".to_string(), Json::Uint(self.functions as u64));
        m.insert(
            "max_nesting_depth".to_string(),
            Json::Uint(self.max_nesting_depth as u64),
        );
        m.insert(
            "cyclomatic_complexity".to_string(),
            Json::Uint(self.cyclomatic_complexity as u64),
        );
        m.insert(
            "unsafe_blocks".to_string(),
            Json::Uint(self.unsafe_blocks as u64),
        );
        m.insert(
            "ffi_externs".to_string(),
            Json::Uint(self.ffi_externs as u64),
        );
        m.insert(
            "io_or_proc_ops".to_string(),
            Json::Uint(self.io_or_proc_ops as u64),
        );
        m.insert("risk_score".to_string(), Json::Uint(self.risk_score as u64));
        m.insert("tier".to_string(), Json::Str(self.tier.as_str().to_string()));
        Json::Obj(m)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RiskReport {
    pub files: Vec<FileRiskMetrics>,
    pub total_loc: usize,
    pub total_functions: usize,
    pub total_unsafe: usize,
    pub total_ffi: usize,
    pub max_risk_score: u32,
    pub max_tier: RiskTier,
}

impl RiskReport {
    pub fn to_json(&self) -> Json {
        let mut m = BTreeMap::new();
        m.insert("file_count".to_string(), Json::Uint(self.files.len() as u64));
        m.insert("total_loc".to_string(), Json::Uint(self.total_loc as u64));
        m.insert(
            "total_functions".to_string(),
            Json::Uint(self.total_functions as u64),
        );
        m.insert(
            "total_unsafe".to_string(),
            Json::Uint(self.total_unsafe as u64),
        );
        m.insert("total_ffi".to_string(), Json::Uint(self.total_ffi as u64));
        m.insert(
            "max_risk_score".to_string(),
            Json::Uint(self.max_risk_score as u64),
        );
        m.insert(
            "max_tier".to_string(),
            Json::Str(self.max_tier.as_str().to_string()),
        );
        m.insert(
            "files".to_string(),
            Json::Arr(self.files.iter().map(FileRiskMetrics::to_json).collect()),
        );
        Json::Obj(m)
    }

    pub fn render_text(&self) -> String {
        let mut s = String::new();
        s.push_str(&format!(
            "Code Complexity & Risk Assessment ({} files, {} LOC, {} fn, unsafe={}, ffi={}, max={} [{}])\n",
            self.files.len(),
            self.total_loc,
            self.total_functions,
            self.total_unsafe,
            self.total_ffi,
            self.max_risk_score,
            self.max_tier.as_str(),
        ));
        for f in &self.files {
            s.push_str(&format!(
                "  [{tier:<8}] score={score:>3} loc={loc:>4} fn={fns:>2} cc={cc:>3} nest={nest:>2} unsafe={u} ffi={ffi} io={io} {path}\n",
                tier = f.tier.as_str(),
                score = f.risk_score,
                loc = f.loc,
                fns = f.functions,
                cc = f.cyclomatic_complexity,
                nest = f.max_nesting_depth,
                u = f.unsafe_blocks,
                ffi = f.ffi_externs,
                io = f.io_or_proc_ops,
                path = f.path,
            ));
        }
        s
    }
}

/// Bounded same-line char-literal skipper (`'a'`, `'\n'`, `'é'`, `'\x7d'`, `'\u{7d}'`)
/// that never confuses Rust lifetime tokens (`'a`, `'static`).
fn skip_char_literal(line: &str, bytes: &[u8], i: usize) -> Option<usize> {
    if i + 2 >= bytes.len() || bytes[i] != b'\'' {
        return None;
    }
    if bytes[i + 1] == b'\\' {
        if i + 3 < bytes.len() && bytes[i + 3] == b'\'' {
            return Some(i + 4);
        }
        if i + 5 < bytes.len()
            && bytes[i + 2] == b'x'
            && bytes[i + 3].is_ascii_hexdigit()
            && bytes[i + 4].is_ascii_hexdigit()
            && bytes[i + 5] == b'\''
        {
            return Some(i + 6);
        }
        if i + 5 < bytes.len() && bytes[i + 2] == b'u' && bytes[i + 3] == b'{' {
            let mut j = i + 4;
            let limit = (i + 12).min(bytes.len());
            while j < limit && (bytes[j].is_ascii_hexdigit() || bytes[j] == b'_') {
                j += 1;
            }
            if j > i + 4 && j + 1 < bytes.len() && bytes[j] == b'}' && bytes[j + 1] == b'\'' {
                return Some(j + 2);
            }
        }
        return None;
    }
    let ch = line[i + 1..].chars().next()?;
    let end = i + 1 + ch.len_utf8();
    if end < bytes.len() && bytes[end] == b'\'' {
        return Some(end + 1);
    }
    None
}

enum CfgTestSkip {
    None,
    Pending,
    Active {
        saw_brace: bool,
        brace: usize,
        bracket: usize,
        paren: usize,
    },
}

fn skip_attr_brackets(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) {
    let mut br = 0usize;
    for c in chars.by_ref() {
        if c == '[' {
            br += 1;
        } else if c == ']' {
            br = br.saturating_sub(1);
            if br == 0 {
                return;
            }
        }
    }
}

fn advance_cfg_test_skip(code: &str, state: &mut CfgTestSkip) {
    let mut chars = code.chars().peekable();
    while let Some(ch) = chars.next() {
        if matches!(state, CfgTestSkip::None) {
            return;
        }
        if matches!(state, CfgTestSkip::Pending) {
            if ch.is_whitespace() {
                continue;
            }
            if ch == '#' && chars.peek() == Some(&'[') {
                skip_attr_brackets(&mut chars);
                continue;
            }
            *state = CfgTestSkip::Active {
                saw_brace: false,
                brace: 0,
                bracket: 0,
                paren: 0,
            };
        }
        if let CfgTestSkip::Active {
            saw_brace,
            brace,
            bracket,
            paren,
        } = state
        {
            if update_skip_delims(ch, saw_brace, brace, bracket, paren) {
                *state = CfgTestSkip::None;
                return;
            }
        }
    }
}

fn update_skip_delims(
    ch: char,
    saw_brace: &mut bool,
    brace: &mut usize,
    bracket: &mut usize,
    paren: &mut usize,
) -> bool {
    match ch {
        '{' => {
            *saw_brace = true;
            *brace += 1;
            false
        }
        '}' => {
            *brace = brace.saturating_sub(1);
            *saw_brace && *brace == 0
        }
        '[' => {
            *bracket += 1;
            false
        }
        ']' => {
            *bracket = bracket.saturating_sub(1);
            false
        }
        '(' => {
            *paren += 1;
            false
        }
        ')' => {
            *paren = paren.saturating_sub(1);
            false
        }
        ';' => !*saw_brace && *brace == 0 && *bracket == 0 && *paren == 0,
        _ => false,
    }
}

#[derive(Default)]
struct ScanState {
    block_comment_depth: usize,
    in_string: bool,
    raw_hashes: Option<usize>,
}

/// Strip comments and string literal contents from a single line of Rust code so
/// keyword, brace, `unsafe`, and `extern` counts never trigger on text literals.
fn strip_comments_and_strings(line: &str, state: &mut ScanState) -> String {
    let bytes = line.as_bytes();
    let mut out = String::with_capacity(line.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if state.block_comment_depth > 0 {
            if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
                state.block_comment_depth += 1;
                i += 2;
            } else if i + 1 < bytes.len() && bytes[i] == b'*' && bytes[i + 1] == b'/' {
                state.block_comment_depth -= 1;
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }
        if let Some(hashes) = state.raw_hashes {
            if bytes[i] == b'"'
                && (0..hashes).all(|h| bytes.get(i + 1 + h) == Some(&b'#'))
            {
                state.raw_hashes = None;
                out.push(' ');
                i += 1 + hashes;
                continue;
            }
            i += 1;
            continue;
        }
        if state.in_string {
            if bytes[i] == b'\\' {
                i += 2;
                continue;
            }
            if bytes[i] == b'"' {
                state.in_string = false;
                out.push(' ');
            }
            i += 1;
            continue;
        }
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            break;
        }
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            state.block_comment_depth = 1;
            i += 2;
            continue;
        }
        // Raw string literals: `r"..."`, `r#"..."#`, `br"..."`, `br#"..."#`, `cr"..."`, `cr#"..."#`.
        let raw_r_pos = if bytes[i] == b'r' {
            Some(i)
        } else if (bytes[i] == b'b' || bytes[i] == b'c')
            && i + 1 < bytes.len()
            && bytes[i + 1] == b'r'
        {
            Some(i + 1)
        } else {
            None
        };
        if let Some(r_pos) = raw_r_pos {
            let mut j = r_pos + 1;
            while j < bytes.len() && bytes[j] == b'#' {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'"' {
                let prev_ident = i > 0
                    && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
                if !prev_ident {
                    state.raw_hashes = Some(j - (r_pos + 1));
                    out.push(' ');
                    i = j + 1;
                    continue;
                }
            }
        }
        if bytes[i] == b'"' {
            state.in_string = true;
            out.push(' ');
            i += 1;
            continue;
        }
        if bytes[i] == b'\'' {
            if let Some(next_i) = skip_char_literal(line, bytes, i) {
                out.push(' ');
                i = next_i;
                continue;
            }
        }
        if let Some(ch) = line[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    out
}

fn count_keyword_token(line: &str, kw: &str) -> usize {
    line.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|tok| *tok == kw)
        .count()
}

/// Analyze a single Rust source string (excluding `#[cfg(test)]` items).
pub fn analyze_rust_source(rel_path: &str, raw: &str) -> FileRiskMetrics {
    let mut loc = 0usize;
    let mut functions = 0usize;
    let mut depth = 0usize;
    let mut max_nesting_depth = 0usize;
    let mut cc = 1usize;
    let mut unsafe_blocks = 0usize;
    let mut ffi_externs = 0usize;
    let mut io_or_proc_ops = 0usize;
    let mut scan = ScanState::default();
    let mut cfg_skip = CfgTestSkip::None;

    for raw_line in raw.lines() {
        let clean_start = scan.block_comment_depth == 0 && !scan.in_string && scan.raw_hashes.is_none();
        let cleaned = strip_comments_and_strings(raw_line, &mut scan);
        let code = cleaned.trim();
        if code.is_empty() {
            continue;
        }
        if !matches!(cfg_skip, CfgTestSkip::None) {
            advance_cfg_test_skip(code, &mut cfg_skip);
            continue;
        }
        if clean_start && depth == 0 {
            if let Some(rest) = code.strip_prefix("#[cfg(test)]") {
                cfg_skip = CfgTestSkip::Pending;
                let rest_trimmed = rest.trim();
                if !rest_trimmed.is_empty() {
                    advance_cfg_test_skip(rest_trimmed, &mut cfg_skip);
                }
                continue;
            }
        }
        loc += 1;
        for ch in code.chars() {
            if ch == '{' {
                depth += 1;
                if depth > max_nesting_depth {
                    max_nesting_depth = depth;
                }
            } else if ch == '}' {
                depth = depth.saturating_sub(1);
            }
        }
        functions += count_keyword_token(code, "fn");
        for kw in ["if", "for", "while", "loop"] {
            cc += count_keyword_token(code, kw);
        }
        if code.contains("=>") {
            cc += 1;
        }
        cc += code.matches("&&").count();
        cc += code.matches("||").count();
        if count_keyword_token(code, "unsafe") > 0 {
            unsafe_blocks += 1;
        }
        if count_keyword_token(code, "extern") > 0 && count_keyword_token(code, "crate") == 0 {
            ffi_externs += 1;
        }
        for pat in [
            "Command::new",
            "fs::remove_",
            "fs::write",
            "fs::rename",
            "killpg",
            "setpgid",
            "prctl",
        ] {
            if code.contains(pat) {
                io_or_proc_ops += 1;
            }
        }
    }

    // Transparent weighted risk score clamped to 0..=100:
    // - complexity: min(35, cc / 4)
    // - nesting:    min(15, max_nesting_depth * 2)
    // - size:       min(15, loc / 60)
    // - unsafe:     min(20, unsafe_blocks * 6)
    // - ffi:        min(10, ffi_externs * 5)
    // - io/proc:    min(10, io_or_proc_ops * 2)
    let score = (cc / 4).min(35)
        + (max_nesting_depth * 2).min(15)
        + (loc / 60).min(15)
        + (unsafe_blocks * 6).min(20)
        + (ffi_externs * 5).min(10)
        + (io_or_proc_ops * 2).min(10);
    let risk_score = score.min(100) as u32;
    let tier = RiskTier::from_score(risk_score);

    FileRiskMetrics {
        path: rel_path.to_string(),
        loc,
        functions,
        max_nesting_depth,
        cyclomatic_complexity: cc,
        unsafe_blocks,
        ffi_externs,
        io_or_proc_ops,
        risk_score,
        tier,
    }
}

fn collect_rs_files(root: &Path, cur: &Path, out: &mut Vec<FileRiskMetrics>) -> Result<()> {
    let Ok(meta) = fs::symlink_metadata(cur) else {
        return Ok(());
    };
    if meta.file_type().is_symlink() {
        return Ok(());
    }
    if meta.file_type().is_file() {
        if cur.extension().and_then(|e| e.to_str()) == Some("rs") {
            let rel = cur
                .strip_prefix(root)
                .unwrap_or(cur)
                .to_string_lossy()
                .replace('\\', "/");
            let text = crate::fs_safe::read_to_string_bounded_nofollow(cur, 16 * 1024 * 1024)?;
            out.push(analyze_rust_source(&rel, &text));
        }
        return Ok(());
    }
    if !meta.file_type().is_dir() {
        return Ok(());
    }
    let mut entries = Vec::new();
    for ent in fs::read_dir(cur)? {
        entries.push(ent?.path());
    }
    entries.sort();
    for p in entries {
        collect_rs_files(root, &p, out)?;
    }
    Ok(())
}

/// Analyze all `.rs` files under `root` and sort descending by `risk_score`.
pub fn analyze_path(root: &Path) -> Result<RiskReport> {
    let mut files = Vec::new();
    collect_rs_files(root, root, &mut files)?;
    files.sort_by(|a, b| {
        b.risk_score
            .cmp(&a.risk_score)
            .then_with(|| a.path.cmp(&b.path))
    });
    let total_loc = files.iter().map(|f| f.loc).sum();
    let total_functions = files.iter().map(|f| f.functions).sum();
    let total_unsafe = files.iter().map(|f| f.unsafe_blocks).sum();
    let total_ffi = files.iter().map(|f| f.ffi_externs).sum();
    let max_risk_score = files.iter().map(|f| f.risk_score).max().unwrap_or(0);
    let max_tier = RiskTier::from_score(max_risk_score);
    Ok(RiskReport {
        files,
        total_loc,
        total_functions,
        total_unsafe,
        total_ffi,
        max_risk_score,
        max_tier,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scores_simple_low_and_unsafe_ffi_higher() {
        let simple = analyze_rust_source("simple.rs", "pub fn add(a: u64, b: u64) -> u64 { a + b }\n");
        assert_eq!(simple.tier, RiskTier::Low);
        assert_eq!(simple.unsafe_blocks, 0);

        let risky = analyze_rust_source(
            "risky.rs",
            r#"
extern "C" { fn killpg(p: i32, s: i32) -> i32; }
pub fn run_it(x: i32) {
    if x > 0 && x < 10 {
        for i in 0..x {
            if i % 2 == 0 || i == 3 {
                unsafe { let _ = killpg(i, 9); }
                let _ = std::process::Command::new("sh");
                let _ = std::fs::remove_file("tmp");
            }
        }
    }
}
"#,
        );
        assert!(risky.risk_score > simple.risk_score);
        assert!(risky.unsafe_blocks >= 1);
        assert!(risky.ffi_externs >= 1);
        assert!(risky.io_or_proc_ops >= 2);
    }
}
