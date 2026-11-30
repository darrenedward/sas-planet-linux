use std::collections::HashMap;

/// Compiles the deliberately small, deterministic subset of SAS.Planet URL
/// scripts that can be represented by the existing template downloader.
/// Anything conditional, dynamic, or unrecognised is rejected.
pub fn compile(script: &str, base: &str, version: &str) -> Option<String> {
    if script.trim().is_empty() {
        return valid(base.trim());
    }
    let script = without_comments(script);
    let mut values = HashMap::from([
        ("geturlbase".to_string(), base.trim().to_string()),
        ("version".to_string(), version.trim().to_string()),
    ]);
    for raw in split_outside(&script, ';', false) {
        let statement = clean_statement(&raw)?;
        if statement.is_empty() || starts_word(&statement, "var") {
            continue;
        }
        let (name, expression) = assignment(&statement)?;
        let name = name.trim().to_ascii_lowercase();
        if name == "requesthead" {
            continue;
        }
        let value = expression_template(expression, &values)?;
        values.insert(name, value);
    }
    values.remove("resulturl").and_then(|url| valid(&url))
}

fn valid(url: &str) -> Option<String> {
    let lower = url.to_ascii_lowercase();
    if !(lower.starts_with("https://") || lower.starts_with("http://"))
        || !url.contains("{x}")
        || !url.contains("{y}")
        || !url.contains("{z")
    {
        return None;
    }
    Some(url.to_string())
}

fn expression_template(expression: &str, values: &HashMap<String, String>) -> Option<String> {
    let mut out = String::new();
    for term in split_outside(expression, '+', true) {
        out.push_str(&term_template(term.trim(), values)?);
    }
    Some(out)
}

fn term_template(term: &str, values: &HashMap<String, String>) -> Option<String> {
    if term.len() >= 2 && term.starts_with('\'') && term.ends_with('\'') {
        return Some(term[1..term.len() - 1].replace("''", "'"));
    }
    if let Some(number) = term.strip_prefix('#') {
        let code = number.parse::<u32>().ok()?;
        return Some(char::from_u32(code)?.to_string());
    }
    if let Some(open) = term.find('(') {
        if !term.ends_with(')') || !term[..open].eq_ignore_ascii_case("inttostr") {
            return None;
        }
        return coordinate(&term[open + 1..term.len() - 1]);
    }
    values.get(&term.to_ascii_lowercase()).cloned()
}

/// SAS.Planet's `GetZ` is one-based; this application's `tile.z` is zero-based.
fn coordinate(expression: &str) -> Option<String> {
    let compact: String = expression.chars().filter(|c| !c.is_whitespace()).collect();
    let lower = compact.to_ascii_lowercase();
    match lower.as_str() {
        "getx" => return Some("{x}".into()),
        "gety" => return Some("{y}".into()),
        _ => {}
    }
    let offset = lower.strip_prefix("getz")?;
    if offset.is_empty() {
        return Some("{z+1}".into());
    }
    let (sign, number) = offset.split_at(1);
    let n = number.parse::<i32>().ok()?;
    let offset = match sign {
        "-" => 1 - n,
        "+" => 1 + n,
        _ => return None,
    };
    Some(match offset {
        0 => "{z}".into(),
        1 => "{z+1}".into(),
        n if n < 0 => format!("{{z{n}}}"),
        n => format!("{{z+{n}}}"),
    })
}

fn assignment(statement: &str) -> Option<(&str, &str)> {
    let bytes = statement.as_bytes();
    let mut quoted = false;
    let mut i = 0;
    while i + 1 < bytes.len() {
        match bytes[i] {
            b'\'' => {
                if quoted && bytes.get(i + 1) == Some(&b'\'') {
                    i += 2;
                    continue;
                }
                quoted = !quoted;
            }
            b':' if !quoted && bytes[i + 1] == b'=' => {
                return Some((&statement[..i], &statement[i + 2..]));
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn clean_statement(statement: &str) -> Option<String> {
    let mut s = statement.trim();
    loop {
        if starts_word(s, "begin") {
            s = s[5..].trim_start();
        } else if s.ends_with("end.") {
            s = s[..s.len() - 4].trim_end();
        } else if ends_word(s, "end") {
            s = s[..s.len() - 3].trim_end();
        } else {
            break;
        }
    }
    if s.contains('\0') {
        return None;
    }
    Some(s.to_string())
}

fn starts_word(s: &str, word: &str) -> bool {
    s.get(..word.len())
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(word))
        && s.as_bytes()
            .get(word.len())
            .is_none_or(|b| !b.is_ascii_alphanumeric() && *b != b'_')
}

fn ends_word(s: &str, word: &str) -> bool {
    s.get(s.len().saturating_sub(word.len())..)
        .is_some_and(|suffix| suffix.eq_ignore_ascii_case(word))
        && (s.len() == word.len()
            || !s.as_bytes()[s.len() - word.len() - 1].is_ascii_alphanumeric())
}

fn without_comments(script: &str) -> String {
    let mut out = String::new();
    for line in script.lines() {
        let bytes = line.as_bytes();
        let mut quoted = false;
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'\'' {
                if quoted && bytes.get(i + 1) == Some(&b'\'') {
                    out.push('\'');
                    out.push('\'');
                    i += 2;
                    continue;
                }
                quoted = !quoted;
            }
            if !quoted && bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'/') {
                break;
            }
            out.push(bytes[i] as char);
            i += 1;
        }
        out.push('\n');
    }
    out
}

fn split_outside(input: &str, delimiter: char, parentheses: bool) -> Vec<String> {
    let mut out = Vec::new();
    let mut quoted = false;
    let mut depth = 0usize;
    let mut start = 0;
    let mut chars = input.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        match c {
            '\'' => {
                if quoted && chars.peek().is_some_and(|(_, next)| *next == '\'') {
                    chars.next();
                } else {
                    quoted = !quoted;
                }
            }
            '(' if !quoted && parentheses => depth += 1,
            ')' if !quoted && parentheses => depth = depth.saturating_sub(1),
            _ => {}
        }
        if c == delimiter && !quoted && depth == 0 {
            out.push(input[start..i].to_string());
            start = i + c.len_utf8();
        }
    }
    out.push(input[start..].to_string());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiles_cmap_variables_literals_and_zoom() {
        let script = "var sat: string; begin\n\
            sat := GetURLBase + '?c-map_service=tile&c-map_layer=' + Version + '&c-map_level=';\n\
            ResultURL := sat + inttostr(GetZ-1) + '&c-map_idx=' + inttostr(GetX) + '&c-map_idy=' + inttostr(GetY);\n\
            end.";
        let url = compile(script, "https://4d-tiles.c-map.com/tiles.cmw", "VADs").unwrap();
        assert_eq!(url, "https://4d-tiles.c-map.com/tiles.cmw?c-map_service=tile&c-map_layer=VADs&c-map_level={z}&c-map_idx={x}&c-map_idy={y}");
    }

    #[test]
    fn supports_direct_templates_and_preserves_url_comments() {
        assert_eq!(
            compile("", "https://tile.openstreetmap.org/{z}/{x}/{y}.png", "").as_deref(),
            Some("https://tile.openstreetmap.org/{z}/{x}/{y}.png")
        );
        let script = "begin // comment\nResultURL := 'https://example.test/' + IntToStr(GetZ) + '/' + IntToStr(GetY) + '/' + IntToStr(GetX) + '.png'; end.";
        assert_eq!(
            compile(script, "", "").as_deref(),
            Some("https://example.test/{z+1}/{y}/{x}.png")
        );
    }

    #[test]
    fn rejects_dynamic_and_incomplete_scripts() {
        let conditional = "begin if GetZ < 9 then ResultURL := 'https://x/{z}/{x}/{y}'; end.";
        assert_eq!(compile(conditional, "", ""), None);
        let random =
            "begin ResultURL := 'https://' + Chr(Ord('a') + Random(3)) + '.x/{z}/{x}/{y}'; end.";
        assert_eq!(compile(random, "", ""), None);
        assert_eq!(
            compile("begin ResultURL := GetURLBase; end.", "https://x/", ""),
            None
        );
    }
}
