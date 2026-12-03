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

/// コードから、`t(`・`t_args(` の呼び出しを拾う。初めの引数が字でない呼び出しは `bad` に入れる。
/// 行の注釈（`//` の後）と、関数を定める所（`fn t(`）と、file の中の試験（`#[cfg(test)]` から後）は見ない。
/// 呼び出しが行をまたいでもよい。
fn calls() -> (Vec<Call>, Vec<String>) {
    let mut calls = Vec::new();
    let mut bad = Vec::new();
    for path in sources() {
        let name = path.strip_prefix(root()).unwrap().display().to_string();
        let text = fs::read_to_string(&path).expect("src の file を読む");
        let text = text.split("#[cfg(test)]").next().unwrap_or_default();
        // 注釈を空白にする（位置は保つ。注釈の中の `t(` を拾わない）。
        let code: String = text
            .lines()
            .map(|line| match line.find("//") {
                Some(at) if !line[..at].contains('"') => {
                    format!("{}{}", &line[..at], " ".repeat(line.len() - at))
                }
                _ => line.to_owned(),
            })
            .collect::<Vec<_>>()
            .join("\n");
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
        "t(・t_args( の初めの引数が字でない（鍵は字で書く）: {bad:?}"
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
