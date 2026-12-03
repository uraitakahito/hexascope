//! 訳の file（`locales/*.ftl`）と、コードが引く鍵の突き合わせ。
//!
//! - どの file も Fluent の書き方として読める。
//! - コードが `t("…")`・`t_args("…", …)` で引く鍵（字で書いた鍵）が、どの file にも在る（抜け）。file に在る鍵は、
//!   コードのどこかが引く（余り）。
//! - `t(`・`t_args(` の初めの引数は、いつも字（変数や `format!` で渡すと、ここで拾えず、抜けが黙って通るため）。
//! - `t_args` が渡す変数の名と、file の字が使う変数の名が同じ（どの file でも）。
// 試験の道具なので、file を同期で読む（server の async の断りは、ここには当たらない）。
#![allow(clippy::disallowed_methods)]
#![cfg(not(target_arch = "wasm32"))]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use fluent_syntax::ast::{Entry, Expression, InlineExpression, Pattern, PatternElement};

/// コードの 1 つの呼び出し（鍵と、`t_args` なら渡す変数の名）。
#[derive(Debug)]
struct Call {
    at: String,
    key: String,
    /// `t` なら無い（変数を渡さない）。
    vars: BTreeSet<String>,
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

/// 訳の file（言語の名と中身）。
fn locales() -> Vec<(String, String)> {
    let mut files: Vec<_> = fs::read_dir(root().join("locales"))
        .expect("locales を読む")
        .map(|entry| entry.expect("locales の file").path())
        .filter(|path| path.extension().is_some_and(|e| e == "ftl"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "訳の file が在る");
    files
        .into_iter()
        .map(|path| {
            let lang = path.file_stem().unwrap().to_string_lossy().into_owned();
            (lang, fs::read_to_string(&path).expect("訳の file を読む"))
        })
        .collect()
}

/// 訳の file の鍵と、その字が使う変数の名。
fn messages(lang: &str, source: &str) -> BTreeMap<String, BTreeSet<String>> {
    let resource = fluent_syntax::parser::parse(source).unwrap_or_else(|(_, errors)| {
        panic!("{lang}.ftl を Fluent の書き方として読めない: {errors:?}")
    });
    let mut out = BTreeMap::new();
    for entry in resource.body {
        if let Entry::Message(message) = entry {
            let mut vars = BTreeSet::new();
            if let Some(pattern) = &message.value {
                pattern_vars(pattern, &mut vars);
            }
            let fresh = out.insert(message.id.name.to_owned(), vars).is_none();
            assert!(fresh, "{lang}.ftl の鍵「{}」が 2 度在る", message.id.name);
        }
    }
    out
}

fn pattern_vars(pattern: &Pattern<&str>, vars: &mut BTreeSet<String>) {
    for element in &pattern.elements {
        if let PatternElement::Placeable { expression } = element {
            expression_vars(expression, vars);
        }
    }
}

fn expression_vars(expression: &Expression<&str>, vars: &mut BTreeSet<String>) {
    match expression {
        Expression::Inline(inline) => inline_vars(inline, vars),
        Expression::Select { selector, variants } => {
            inline_vars(selector, vars);
            for variant in variants {
                pattern_vars(&variant.value, vars);
            }
        }
    }
}

fn inline_vars(inline: &InlineExpression<&str>, vars: &mut BTreeSet<String>) {
    match inline {
        InlineExpression::VariableReference { id } => {
            vars.insert(id.name.to_owned());
        }
        InlineExpression::Placeable { expression } => expression_vars(expression, vars),
        _ => {}
    }
}

/// `crates/app/src` の Rust の file。
fn sources() -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).expect("src を読む") {
            let path = entry.expect("src の file").path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
    let mut out = Vec::new();
    walk(&root().join("src"), &mut out);
    out.sort();
    out
}

/// file の終わりの試験（`#[cfg(test)]` の後に `mod tests` が続く所）より前。`#[cfg(test)]` を、終わりの `mod tests`
/// のほかの所に置いていれば、その所を `bad` に入れる（そこから後の本番のコードを、黙って見落とさないため）。
fn before_tests(name: &str, text: &str, bad: &mut Vec<String>) -> String {
    const MARK: &str = "#[cfg(test)]";
    let mut from = 0;
    while let Some(found) = text[from..].find(MARK) {
        let at = from + found;
        if text[at + MARK.len()..]
            .trim_start()
            .starts_with("mod tests")
        {
            return text[..at].to_owned();
        }
        let line = text[..at].matches('\n').count() + 1;
        bad.push(format!(
            "{name}:{line}: #[cfg(test)] が mod tests の前でない"
        ));
        from = at + MARK.len();
    }
    text.to_owned()
}

/// 注釈（字の外の `//` から行の終わりまで）を空白にした字（位置と行は保つ）。字（`"…"`・`r#"…"#`）と、1 字の字
/// （`'"'` など）の中の `//` は注釈でない。
fn without_comments(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if c == '/' && next == Some('/') {
            while i < chars.len() && chars[i] != '\n' {
                out.push(' ');
                i += 1;
            }
            continue;
        }
        if c == 'r' && next == Some('#') && chars.get(i + 2) == Some(&'"') {
            // r#"…"#（中は何も数えない）。
            out.extend(&chars[i..i + 3]);
            i += 3;
            while i < chars.len() && !(chars[i] == '"' && chars.get(i + 1) == Some(&'#')) {
                out.push(chars[i]);
                i += 1;
            }
            // 閉じの "#。
            out.extend(chars.get(i..(i + 2).min(chars.len())).unwrap_or_default());
            i += 2;
            continue;
        }
        if c == '"' {
            out.push(c);
            i += 1;
            while i < chars.len() && chars[i] != '"' {
                if chars[i] == '\\' {
                    out.push(chars[i]);
                    i += 1;
                }
                if i < chars.len() {
                    out.push(chars[i]);
                    i += 1;
                }
            }
            if i < chars.len() {
                out.push('"');
                i += 1;
            }
            continue;
        }
        if c == '\'' {
            // 1 字の字（'x'・'\x'）。lifetime（'a）は、そのまま進む。
            let len = if next == Some('\\') { 4 } else { 3 };
            if chars.get(i + len - 1) == Some(&'\'') {
                out.extend(&chars[i..i + len]);
                i += len;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

/// コードから、`t(`・`t_args(` の呼び出しを拾う。初めの引数が字でない呼び出しは `bad` に入れる。
/// 注釈と、関数を定める所（`fn t(`）と、file の終わりの試験（[`before_tests`]）は見ない。呼び出しが行をまたいでもよい。
fn calls() -> (Vec<Call>, Vec<String>) {
    let mut calls = Vec::new();
    let mut bad = Vec::new();
    for path in sources() {
        let name = path.strip_prefix(root()).unwrap().display().to_string();
        let text = fs::read_to_string(&path).expect("src の file を読む");
        let code = without_comments(&before_tests(&name, &text, &mut bad));
        let bytes = code.as_bytes();
        for (name_len, with_args) in [(2, false), (7, true)] {
            let pattern = if with_args { "t_args(" } else { "t(" };
            let mut from = 0;
            while let Some(found) = code[from..].find(pattern) {
                let start = from + found;
                from = start + name_len;
                // 名の一部（`format(`・`set_t(`・`.t(` など）でない。
                if start > 0 {
                    let before = bytes[start - 1];
                    if before.is_ascii_alphanumeric() || before == b'_' || before == b'.' {
                        continue;
                    }
                }
                if code[..start].trim_end().ends_with("fn") {
                    continue;
                }
                let line = code[..start].matches('\n').count() + 1;
                let at = format!("{name}:{line}");
                let rest = code[start + name_len..].trim_start();
                let Some(literal) = rest.strip_prefix('"') else {
                    bad.push(at);
                    continue;
                };
                let key = literal.split('"').next().unwrap().to_owned();
                let mut vars = BTreeSet::new();
                if with_args {
                    // 呼び出しの閉じ括弧までの、`("名",` の名。
                    let body = &rest[..closing(rest)];
                    let mut tail = body;
                    while let Some(i) = tail.find("(\"") {
                        tail = &tail[i + 2..];
                        let var = tail.split('"').next().unwrap();
                        if tail[var.len() + 1..].trim_start().starts_with(',') {
                            vars.insert(var.to_owned());
                        }
                    }
                }
                calls.push(Call { at, key, vars });
            }
        }
    }
    (calls, bad)
}

/// `text`（呼び出しの開き括弧の後）の、対になる閉じ括弧の位置（字の中の括弧は数えない）。
fn closing(text: &str) -> usize {
    let mut depth = 1;
    let mut in_str = false;
    let mut escaped = false;
    for (i, c) in text.char_indices() {
        if in_str {
            match (escaped, c) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => in_str = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_str = true,
            '(' | '[' => depth += 1,
            ')' | ']' => {
                depth -= 1;
                if depth == 0 {
                    return i;
                }
            }
            _ => {}
        }
    }
    text.len()
}

#[test]
fn 鍵はいつも字で書く() {
    let (calls, bad) = calls();
    assert!(calls.len() > 50, "呼び出しを拾えている（{}）", calls.len());
    assert!(
        bad.is_empty(),
        "t(・t_args( の初めの引数が字でない（鍵は字で書く）か、試験の印の置き場が違う: {bad:?}"
    );
}

#[test]
fn コードの鍵と訳の_file_の鍵が同じ() {
    let (calls, _) = calls();
    let used: BTreeSet<&str> = calls.iter().map(|c| c.key.as_str()).collect();
    for (lang, source) in locales() {
        let keys: BTreeSet<String> = messages(&lang, &source).into_keys().collect();
        let keys: BTreeSet<&str> = keys.iter().map(String::as_str).collect();
        let missing: Vec<_> = used.difference(&keys).collect();
        let unused: Vec<_> = keys.difference(&used).collect();
        assert!(
            missing.is_empty(),
            "{lang}.ftl に無い鍵（抜け）: {missing:?}"
        );
        assert!(
            unused.is_empty(),
            "{lang}.ftl に在るがコードが引かない鍵（余り）: {unused:?}"
        );
    }
}

#[test]
fn 渡す変数と訳の字の変数が同じ() {
    let (calls, _) = calls();
    for (lang, source) in locales() {
        let messages = messages(&lang, &source);
        for call in &calls {
            let Some(want) = messages.get(&call.key) else {
                continue;
            };
            assert_eq!(
                &call.vars, want,
                "{}（{}）の変数と、{lang}.ftl の字の変数",
                call.at, call.key
            );
        }
    }
}

#[test]
fn 注釈の消し方は_字の中の斜線を残す() {
    let code = without_comments(
        "a(\"http://x\"); // t(\"old\")\nlet c = '\"'; // t(k)\nr#\"// 字\"#; b // c",
    );
    assert_eq!(
        code.lines().map(str::trim_end).collect::<Vec<_>>(),
        ["a(\"http://x\");", "let c = '\"';", "r#\"// 字\"#; b"]
    );
}

#[test]
fn 日本語でない言語の字に_かなと漢字が無い() {
    for (lang, source) in locales() {
        if lang == "ja" {
            continue;
        }
        for (n, line) in source.lines().enumerate() {
            // 注釈（# で始まる行）は、書き手のための日本語でよい。
            if line.trim_start().starts_with('#') {
                continue;
            }
            assert!(
                !line.chars().any(|c| matches!(c,
                    '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ff01}'..='\u{ff60}' | '\u{3000}'..='\u{303f}')),
                "{lang}.ftl の {} 行目に、かな・漢字・全角の約物が在る（訳し忘れ）: {line}",
                n + 1
            );
        }
    }
}

#[test]
fn 鍵の名は英小文字と数字とハイフン() {
    for (lang, source) in locales() {
        for key in messages(&lang, &source).keys() {
            assert!(
                key.starts_with(|c: char| c.is_ascii_lowercase())
                    && key
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
                "{lang}.ftl の鍵「{key}」"
            );
        }
    }
}
