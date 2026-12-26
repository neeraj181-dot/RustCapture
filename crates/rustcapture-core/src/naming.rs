/*
 * File naming pattern parser inspired by ShareX's NameParser
 * (Copyright (c) 2007-2026 ShareX Team, GPL-3.0).
 */

use chrono::{DateTime, Datelike, Local, Timelike};
use uuid::Uuid;

#[derive(Debug, Clone, Default)]
pub struct NameParserContext {
    pub window_title: Option<String>,
    pub process_name: Option<String>,
    pub width: u32,
    pub height: u32,
    pub auto_increment: u64,
    pub timestamp: Option<DateTime<Local>>,
    pub max_title_length: usize,
}

pub struct NameParser;

impl NameParser {
    /// Expands ShareX-style tokens (`%y`, `%mo`, `%d`, `%h`, `%mi`, `%s`, `%t`, `%pn`, `%i`, `%rn{n}`, etc.)
    /// and sanitizes invalid filename characters when `is_path` is false.
    pub fn parse(pattern: &str, ctx: &NameParserContext, is_path: bool) -> String {
        let now = ctx.timestamp.unwrap_or_else(Local::now);
        let max_len = if ctx.max_title_length == 0 {
            64
        } else {
            ctx.max_title_length
        };

        let mut out = String::with_capacity(pattern.len() + 32);
        let chars: Vec<char> = pattern.chars().collect();
        let mut idx = 0;

        while idx < chars.len() {
            if chars[idx] != '%' {
                out.push(chars[idx]);
                idx += 1;
                continue;
            }

            let rest: String = chars[idx..].iter().collect();

            if let Some((token_len, expanded)) = Self::match_token(&rest, ctx, now, max_len) {
                out.push_str(&expanded);
                idx += token_len;
            } else {
                out.push(chars[idx]);
                idx += 1;
            }
        }

        if is_path {
            Self::sanitize_path(&out)
        } else {
            Self::sanitize_filename(&out)
        }
    }

    fn match_token(
        rest: &str,
        ctx: &NameParserContext,
        now: DateTime<Local>,
        max_title_len: usize,
    ) -> Option<(usize, String)> {
        // Longer prefixes first so %yy matches before %y, %mi before %m, %mon before %mo, etc.
        if rest.starts_with("%width") {
            return Some((6, ctx.width.to_string()));
        }
        if rest.starts_with("%height") {
            return Some((7, ctx.height.to_string()));
        }
        if rest.starts_with("%unix") {
            return Some((5, now.timestamp().to_string()));
        }
        if rest.starts_with("%guid") || rest.starts_with("%GUID") {
            let g = Uuid::new_v4().to_string();
            return Some((
                5,
                if rest.starts_with("%GUID") {
                    g.to_uppercase()
                } else {
                    g
                },
            ));
        }
        if rest.starts_with("%mon") {
            return Some((4, now.format("%B").to_string()));
        }
        if rest.starts_with("%mo") {
            return Some((3, format!("{:02}", now.month())));
        }
        if rest.starts_with("%mi") {
            return Some((3, format!("{:02}", now.minute())));
        }
        if rest.starts_with("%ms") {
            return Some((3, format!("{:03}", now.timestamp_subsec_millis())));
        }
        if rest.starts_with("%yy") {
            return Some((3, format!("{:02}", now.year() % 100)));
        }
        if rest.starts_with("%y") {
            return Some((2, format!("{:04}", now.year())));
        }
        if rest.starts_with("%d") {
            return Some((2, format!("{:02}", now.day())));
        }
        if rest.starts_with("%h") {
            return Some((2, format!("{:02}", now.hour())));
        }
        if rest.starts_with("%s") {
            return Some((2, format!("{:02}", now.second())));
        }
        if rest.starts_with("%pn") {
            let pn = ctx.process_name.as_deref().unwrap_or("desktop");
            return Some((3, Self::sanitize_filename(pn)));
        }
        if rest.starts_with("%t") {
            let title = ctx.window_title.as_deref().unwrap_or("capture");
            let truncated: String = title.chars().take(max_title_len).collect();
            return Some((2, Self::sanitize_filename(truncated.trim())));
        }
        if rest.starts_with("%un") {
            let user = std::env::var("USERNAME")
                .or_else(|_| std::env::var("USER"))
                .unwrap_or_else(|_| "user".to_string());
            return Some((3, Self::sanitize_filename(&user)));
        }
        if rest.starts_with("%cn") {
            let comp = std::env::var("COMPUTERNAME")
                .or_else(|_| std::env::var("HOSTNAME"))
                .unwrap_or_else(|_| "pc".to_string());
            return Some((3, Self::sanitize_filename(&comp)));
        }

        // Parameterized %i{n} or %i
        if rest.starts_with("%i{") {
            if let Some(end) = rest.find('}') {
                let inner = &rest[3..end];
                if let Ok(pad) = inner.parse::<usize>() {
                    let padded = format!("{:0width$}", ctx.auto_increment, width = pad.min(16));
                    return Some((end + 1, padded));
                }
            }
        }
        if rest.starts_with("%i") {
            return Some((2, format!("{:04}", ctx.auto_increment)));
        }

        // Random digits %rn{n}, alphanumeric %ra{n}, hex %rx{n}
        for (prefix, alphabet) in [
            ("%rn{", "0123456789"),
            (
                "%ra{",
                "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ",
            ),
            ("%rx{", "0123456789abcdef"),
            ("%rX{", "0123456789ABCDEF"),
        ] {
            if rest.starts_with(prefix) {
                if let Some(end) = rest.find('}') {
                    if let Ok(count) = rest[4..end].parse::<usize>() {
                        return Some((end + 1, Self::random_from(alphabet, count.min(64))));
                    }
                }
            }
        }

        None
    }

    fn random_from(alphabet: &str, count: usize) -> String {
        let bytes = alphabet.as_bytes();
        let mut out = String::with_capacity(count);
        for i in 0..count {
            let u = Uuid::new_v4();
            let b = u.as_bytes()[i % 16] as usize;
            out.push(bytes[b % bytes.len()] as char);
        }
        out
    }

    pub fn sanitize_filename(input: &str) -> String {
        let mut s: String = input
            .chars()
            .map(|c| match c {
                '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
                c if c.is_control() => '_',
                c => c,
            })
            .collect();
        s = s.trim().trim_matches('.').to_string();
        if s.is_empty() {
            "capture".to_string()
        } else {
            s
        }
    }

    pub fn sanitize_path(input: &str) -> String {
        input
            .chars()
            .map(|c| match c {
                '<' | '>' | ':' | '"' | '|' | '?' | '*' => '_',
                c if c.is_control() => '_',
                c => c,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn expands_date_dimensions_and_counter() {
        let ts = Local.with_ymd_and_hms(2026, 12, 26, 14, 5, 9).unwrap();
        let ctx = NameParserContext {
            window_title: Some("App: Report/2026?".to_string()),
            process_name: Some("code.exe".to_string()),
            width: 1920,
            height: 1080,
            auto_increment: 42,
            timestamp: Some(ts),
            max_title_length: 32,
        };
        let result = NameParser::parse(
            "Shot_%y-%mo-%d_%h-%mi-%s_%widthx%height_%pn_%t_%i{5}",
            &ctx,
            false,
        );
        assert_eq!(
            result,
            "Shot_2026-12-26_14-05-09_1920x1080_code.exe_App_ Report_2026__00042"
        );
    }

    #[test]
    fn generates_random_tokens_with_requested_length() {
        let ctx = NameParserContext::default();
        let result = NameParser::parse("%ra{8}-%rx{6}", &ctx, false);
        let parts: Vec<&str> = result.split('-').collect();
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0].len(), 8);
        assert_eq!(parts[1].len(), 6);
        assert!(parts[1].chars().all(|c| c.is_ascii_hexdigit()));
    }
}
