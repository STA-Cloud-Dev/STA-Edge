//! Byte-span lexer: edits replace only explicitly selected ranges, preserving all other bytes.
use crate::models::{AppError, Result};
use serde::{Deserialize, Serialize};
use std::ops::Range;

#[derive(Clone, Debug)]
pub struct Token {
    pub text: String,
    pub span: Range<usize>,
    pub line: usize,
    pub depth: usize,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Site {
    pub file: String,
    pub start: usize,
    pub end: usize,
    pub addresses: Vec<String>,
    pub upstreams: Vec<String>,
    pub simple: bool,
    pub body: String,
    pub ssl: String,
    pub compression: bool,
    pub access_log: bool,
    pub certificate: Option<String>,
    pub private_key: Option<String>,
}

pub fn lex(source: &str) -> Result<Vec<Token>> {
    let bytes = source.as_bytes();
    let mut i = 0;
    let mut line = 0;
    let mut depth = 0usize;
    let mut tokens = Vec::new();
    while i < bytes.len() {
        if bytes[i].is_ascii_whitespace() {
            if bytes[i] == b'\n' {
                line += 1;
            }
            i += 1;
            continue;
        }
        if bytes[i] == b'#' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        let start = i;
        let token_line = line;
        if bytes[i] == b'"' || bytes[i] == b'`' {
            let quote = bytes[i];
            i += 1;
            let mut text = String::new();
            let mut closed = false;
            while i < bytes.len() {
                if bytes[i] == quote {
                    i += 1;
                    closed = true;
                    break;
                }
                if bytes[i] == b'\\' && quote == b'"' && i + 1 < bytes.len() {
                    i += 1;
                }
                let ch = source[i..].chars().next().unwrap();
                if ch == '\n' {
                    line += 1;
                }
                text.push(ch);
                i += ch.len_utf8();
            }
            if !closed {
                return Err(AppError::new("Unterminated quoted string in Caddyfile."));
            }
            tokens.push(Token {
                text,
                span: start..i,
                line: token_line,
                depth,
            });
            continue;
        }
        if bytes[i] == b'{' && (i + 1 == bytes.len() || bytes[i + 1].is_ascii_whitespace()) {
            tokens.push(Token {
                text: "{".into(),
                span: i..i + 1,
                line,
                depth,
            });
            depth += 1;
            i += 1;
            continue;
        }
        if bytes[i] == b'}' && (i + 1 == bytes.len() || bytes[i + 1].is_ascii_whitespace()) {
            depth = depth
                .checked_sub(1)
                .ok_or_else(|| AppError::new("Unexpected closing brace in Caddyfile."))?;
            tokens.push(Token {
                text: "}".into(),
                span: i..i + 1,
                line,
                depth,
            });
            i += 1;
            continue;
        }
        // Placeholders and environment substitutions remain single opaque tokens.
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
            if bytes[i] == b'\\' && i + 1 < bytes.len() {
                i += 2;
            } else {
                i += 1;
            }
        }
        tokens.push(Token {
            text: source[start..i].into(),
            span: start..i,
            line: token_line,
            depth,
        });
    }
    if depth != 0 {
        return Err(AppError::new("Unclosed block in Caddyfile."));
    }
    Ok(tokens)
}

pub fn sites(file: &str, source: &str) -> Result<Vec<Site>> {
    let tokens = lex(source)?;
    let mut result = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i].depth != 0 {
            i += 1;
            continue;
        }
        let start = i;
        let mut open = i;
        while open < tokens.len() && tokens[open].text != "{" && tokens[open].depth == 0 {
            open += 1;
        }
        if open == tokens.len() {
            break;
        }
        // Top-level import/global lines before a site must not be swallowed into its header.
        let header_start = (start..open)
            .rev()
            .find(|j| {
                *j == start
                    || tokens[*j - 1].line < tokens[*j].line
                        && tokens[*j - 1].text != " ,"
                        && tokens[*j - 1].text != "import"
            })
            .unwrap_or(start);
        let mut actual = header_start;
        while actual > start && tokens[actual - 1].text.ends_with(',') {
            actual -= 1;
        }
        let addresses = tokens[actual..open]
            .iter()
            .flat_map(|t| t.text.split(','))
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect::<Vec<_>>();
        let close = (open + 1..tokens.len())
            .find(|j| tokens[*j].text == "}" && tokens[*j].depth == 0)
            .ok_or_else(|| AppError::new("Unclosed site."))?;
        if !addresses.is_empty() && !addresses[0].starts_with('(') && addresses[0] != "import" {
            let mut upstreams = Vec::new();
            let mut simple = true;
            let mut reverse_count = 0;
            for j in open + 1..close {
                let t = &tokens[j];
                if t.text == "reverse_proxy" && t.depth == 1 {
                    reverse_count += 1;
                    let args = tokens[j + 1..close]
                        .iter()
                        .take_while(|a| a.line == t.line)
                        .collect::<Vec<_>>();
                    if args.is_empty()
                        || args.iter().any(|a| {
                            a.text == "{" || a.text.starts_with('@') || a.text.contains('{')
                        })
                    {
                        simple = false;
                    }
                    upstreams.extend(
                        args.iter()
                            .filter(|a| a.text != "{")
                            .map(|a| a.text.clone()),
                    );
                } else if t.depth > 1
                    || t.text == "{"
                    || (!["reverse_proxy", "encode", "log", "tls"].contains(&t.text.as_str())
                        && (j == open + 1 || tokens[j - 1].line < t.line)
                        && t.depth == 1)
                {
                    simple = false;
                }
            }
            if reverse_count != 1 {
                simple = false;
            }
            if addresses.iter().any(|a| {
                !valid_domain(
                    a.strip_prefix("http://")
                        .or_else(|| a.strip_prefix("https://"))
                        .unwrap_or(a),
                )
            }) {
                simple = false;
            }
            let tls = tokens[open + 1..close]
                .iter()
                .position(|t| t.depth == 1 && t.text == "tls")
                .map(|p| p + open + 1);
            let tls_args = tls
                .map(|j| {
                    tokens[j + 1..close]
                        .iter()
                        .take_while(|a| a.line == tokens[j].line)
                        .map(|a| a.text.clone())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            if tls.is_some()
                && (tls_args.len() != 2 || tls_args.iter().any(|p| !p.starts_with('/')))
            {
                simple = false;
            }
            let ssl = if addresses.iter().all(|a| a.starts_with("http://")) {
                "http"
            } else if tls.is_some() {
                "custom"
            } else {
                "auto"
            }
            .into();
            let compression = tokens[open + 1..close]
                .iter()
                .any(|t| t.depth == 1 && t.text == "encode");
            let access_log = tokens[open + 1..close]
                .iter()
                .any(|t| t.depth == 1 && t.text == "log");
            result.push(Site {
                file: file.into(),
                start: tokens[actual].span.start,
                end: tokens[close].span.end,
                addresses,
                upstreams,
                simple,
                body: source[tokens[actual].span.start..tokens[close].span.end].into(),
                ssl,
                compression,
                access_log,
                certificate: tls_args.first().cloned(),
                private_key: tls_args.get(1).cloned(),
            });
        }
        i = close + 1;
    }
    Ok(result)
}

pub fn imports(source: &str) -> Result<Vec<(Range<usize>, String)>> {
    let tokens = lex(source)?;
    let mut result = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        if token.text == "import"
            && (i == 0 || tokens[i - 1].line < token.line || tokens[i - 1].text == "{")
        {
            if let Some(arg) = tokens.get(i + 1).filter(|a| a.line == token.line) {
                result.push((arg.span.clone(), arg.text.clone()));
            }
        }
    }
    Ok(result)
}

pub fn replace(source: &str, range: Range<usize>, replacement: &str) -> Result<String> {
    if range.end > source.len()
        || range.start > range.end
        || !source.is_char_boundary(range.start)
        || !source.is_char_boundary(range.end)
    {
        return Err(AppError::new(
            "Selected configuration block changed. Reload the file.",
        ));
    }
    Ok(format!(
        "{}{}{}",
        &source[..range.start],
        replacement,
        &source[range.end..]
    ))
}

pub fn valid_domain(value: &str) -> bool {
    let host = value.strip_prefix("*.").unwrap_or(value);
    host.len() <= 253
        && !host.is_empty()
        && host.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DomainInput {
    pub domains: Vec<String>,
    pub upstreams: Vec<String>,
    pub ssl: String,
    pub certificate: Option<String>,
    pub private_key: Option<String>,
    pub compression: bool,
    pub access_log: bool,
}
pub fn render_domain(form: &DomainInput) -> Result<String> {
    if form.domains.is_empty() || form.domains.len() > 50 {
        return Err(AppError::new("Provide 1–50 domains."));
    }
    let mut output = String::new();
    for domain in &form.domains {
        let mut single = form.clone();
        single.domains = vec![domain.clone()];
        output.push_str("#\n");
        output.push_str(&render_single(&single)?);
    }
    if output.is_empty() {
        return Err(AppError::new("Enter at least one domain."));
    }
    output.push_str("#\n");
    Ok(output)
}
pub fn append_domains(source: &str, form: &DomainInput) -> Result<String> {
    let rendered = render_domain(form)?;
    if source.is_empty() {
        return Ok(rendered);
    }
    let separator = if source.ends_with('\n') { "" } else { "\n" };
    let has_separator = source
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .is_some_and(|line| line.trim() == "#");
    Ok(format!(
        "{source}{separator}{}",
        if has_separator {
            rendered.strip_prefix("#\n").unwrap_or(&rendered)
        } else {
            &rendered
        }
    ))
}
fn render_single(form: &DomainInput) -> Result<String> {
    if form.domains.is_empty()
        || form.domains.len() > 50
        || form.domains.iter().any(|d| !valid_domain(d))
    {
        return Err(AppError::new(
            "Enter valid domain names (no scheme, path or whitespace).",
        ));
    }
    if form.upstreams.is_empty() || form.upstreams.len() > 20 {
        return Err(AppError::new("Provide 1–20 upstreams."));
    }
    for upstream in &form.upstreams {
        let value = upstream
            .strip_prefix("https://")
            .or_else(|| upstream.strip_prefix("http://"))
            .unwrap_or(upstream);
        let (host, port) = value
            .rsplit_once(':')
            .ok_or_else(|| AppError::new("Upstream requires IP/hostname:port."))?;
        let host = host.trim_start_matches('[').trim_end_matches(']');
        if (host.parse::<std::net::IpAddr>().is_err() && !valid_domain(host))
            || port.parse::<u16>().ok().filter(|p| *p > 0).is_none()
            || host.contains('*')
        {
            return Err(AppError::new(
                "Invalid upstream hostname/IP or port (1–65535).",
            ));
        }
    }
    if !["auto", "http", "custom", "certbot"].contains(&form.ssl.as_str()) {
        return Err(AppError::new("Unknown SSL mode."));
    }
    let addresses = form
        .domains
        .iter()
        .map(|d| {
            if form.ssl == "http" {
                format!("http://{d}")
            } else {
                d.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(", ");
    let mut result = format!(
        "{addresses} {{\n  reverse_proxy {}\n",
        form.upstreams.join(" ")
    );
    if form.compression {
        result.push_str("  encode zstd gzip\n");
    }
    if form.access_log {
        result.push_str("  log\n");
    }
    if ["custom", "certbot"].contains(&form.ssl.as_str()) {
        let cert = form.certificate.as_deref().unwrap_or("");
        let key = form.private_key.as_deref().unwrap_or("");
        for path in [cert, key] {
            if !path.starts_with('/')
                || path.split('/').any(|s| s == "..")
                || path
                    .chars()
                    .any(|c| c.is_control() || c == '"' || c == '\\' || c == '{' || c == '}')
            {
                return Err(AppError::new(
                    "Provide absolute certificate and private-key paths.",
                ));
            }
        }
        result.push_str(&format!("  tls \"{cert}\" \"{key}\"\n"));
    }
    result.push_str("}\n");
    Ok(result)
}

pub fn edit_simple(source: &str, site: &Site, form: &DomainInput) -> Result<String> {
    if !site.simple {
        return Err(AppError::new("This site contains advanced directives. Use the Advanced Editor to preserve its configuration."));
    }
    if form.domains.len() > 1 {
        // Renaming one simple site to several domains produces separate blocks.
        // Preserve comments from the old selected block once, outside the new blocks.
        let mut comments = String::new();
        for line in site.body.lines() {
            let mut quoted = false;
            let mut escaped = false;
            for (i, ch) in line.char_indices() {
                if escaped {
                    escaped = false;
                    continue;
                }
                if ch == '\\' {
                    escaped = true;
                    continue;
                }
                if ch == '"' {
                    quoted = !quoted;
                }
                if ch == '#' && !quoted {
                    comments.push_str(&line[i..]);
                    comments.push('\n');
                    break;
                }
            }
        }
        return replace(
            source,
            site.start..site.end,
            &format!("{}{}", comments, render_domain(form)?),
        );
    }
    let fresh = render_single(form)?;
    let desired = lex(&fresh)?;
    let old = lex(&site.body)?;
    let opening = old
        .iter()
        .position(|t| t.text == "{" && t.depth == 0)
        .unwrap();
    if old[..opening].iter().any(|t| t.line != old[0].line) {
        return Err(AppError::new(
            "Use Advanced Editor for multiline site addresses.",
        ));
    }
    let new_open = desired
        .iter()
        .position(|t| t.text == "{" && t.depth == 0)
        .unwrap();
    let mut edits = vec![(
        0..old[opening].span.start,
        fresh[..desired[new_open].span.start].to_owned(),
    )];
    let mut additions = String::new();
    for directive in ["reverse_proxy", "encode", "log", "tls"] {
        if directive == "encode" && site.compression && form.compression
            || directive == "log" && site.access_log && form.access_log
        {
            continue;
        }
        let old_start = old.iter().position(|t| t.depth == 1 && t.text == directive);
        let new_start = desired
            .iter()
            .position(|t| t.depth == 1 && t.text == directive);
        let new_text = new_start.map(|i| {
            let end = desired
                .iter()
                .skip(i)
                .take_while(|t| t.line == desired[i].line)
                .last()
                .unwrap()
                .span
                .end;
            fresh[desired[i].span.start..end].to_owned()
        });
        match (old_start, new_text) {
            (Some(i), text) => {
                let end = old
                    .iter()
                    .skip(i)
                    .take_while(|t| t.line == old[i].line)
                    .last()
                    .unwrap()
                    .span
                    .end;
                edits.push((old[i].span.start..end, text.unwrap_or_default()));
            }
            (None, Some(text)) => additions.push_str(&format!("    {text}\n")),
            _ => {}
        }
    }
    let closing = old
        .iter()
        .rfind(|t| t.text == "}" && t.depth == 0)
        .unwrap()
        .span
        .start;
    if !additions.is_empty() {
        edits.push((closing..closing, additions));
    }
    edits.sort_by_key(|(r, _)| std::cmp::Reverse(r.start));
    let mut body = site.body.clone();
    for (range, text) in edits {
        body = replace(&body, range, &text)?;
    }
    replace(source, site.start..site.end, &body)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_domains_follow_sta_caddyfile_style() {
        let form = DomainInput {
            domains: vec!["gonuts.cyou".into(), "www.gonuts.cyou".into()],
            upstreams: vec!["127.0.0.1:49999".into()],
            ssl: "auto".into(),
            certificate: None,
            private_key: None,
            compression: false,
            access_log: false,
        };
        assert_eq!(render_domain(&form).unwrap(),"#\ngonuts.cyou {\n  reverse_proxy 127.0.0.1:49999\n}\n#\nwww.gonuts.cyou {\n  reverse_proxy 127.0.0.1:49999\n}\n#\n");
    }
    #[test]
    fn append_keeps_existing_blocks_and_reuses_hash_separator() {
        let source = "#\ngonuts.cyou {\n  reverse_proxy 127.0.0.1:49999\n}\n#\n";
        let f = DomainInput {
            domains: vec!["www.gonuts.cyou".into()],
            upstreams: vec!["127.0.0.1:49999".into()],
            ssl: "auto".into(),
            certificate: None,
            private_key: None,
            compression: false,
            access_log: false,
        };
        let result = append_domains(source, &f).unwrap();
        assert_eq!(
            result,
            format!("{source}www.gonuts.cyou {{\n  reverse_proxy 127.0.0.1:49999\n}}\n#\n")
        );
    }
    #[test]
    fn preserves_nested_blocks_comments_quotes_and_placeholders() {
        let src="# keep\n{\n email a@b.test\n}\n(snippet) {\n header X-Test \"a { b } # c\"\n}\nimport sites/*.caddy\nexample.com {\n handle /x/* {\n  reverse_proxy {$HOST}:3000\n }\n}\n";
        let s = sites("Caddyfile", src).unwrap();
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].addresses, vec!["example.com"]);
        assert!(!s[0].simple);
        let changed = replace(src, s[0].start..s[0].end, "new.test {\n respond ok\n}").unwrap();
        assert!(changed.starts_with(&src[..s[0].start]));
        assert_eq!(imports(src).unwrap()[0].1, "sites/*.caddy");
    }
    #[test]
    fn rejects_domain_and_upstream_injection() {
        for host in ["a.test {", "x\nreboot", "a..test", "-x.test"] {
            assert!(!valid_domain(host));
        }
        let f = DomainInput {
            domains: vec!["a.test".into()],
            upstreams: vec!["127.0.0.1:80\nrespond hacked".into()],
            ssl: "auto".into(),
            certificate: None,
            private_key: None,
            compression: true,
            access_log: false,
        };
        assert!(render_domain(&f).is_err());
    }
    #[test]
    fn simple_sites_and_multiple_domains() {
        let s = sites(
            "x",
            "a.test, b.test {\n # retained\n reverse_proxy 127.0.0.1:3000\n}\n",
        )
        .unwrap();
        assert_eq!(s[0].addresses.len(), 2);
        assert!(s[0].simple);
    }
    #[test]
    fn edit_preserves_comments_and_unrelated_bytes() {
        let source="# outside\nexample.test {\n    # operator note\n    reverse_proxy 127.0.0.1:3000 # keep backend note\n    encode gzip # keep encoding note\n}\n# footer\n";
        let site = sites("/etc/caddy/Caddyfile", source).unwrap().remove(0);
        let form = DomainInput {
            domains: vec!["new.test".into()],
            upstreams: vec!["127.0.0.1:4000".into()],
            ssl: "auto".into(),
            certificate: None,
            private_key: None,
            compression: false,
            access_log: false,
        };
        let changed = edit_simple(source, &site, &form).unwrap();
        for comment in [
            "# outside",
            "# operator note",
            "# keep backend note",
            "# keep encoding note",
            "# footer",
        ] {
            assert!(changed.contains(comment));
        }
        assert!(changed.contains("127.0.0.1:4000"));
        assert!(!changed.contains("encode gzip"));
    }
}
