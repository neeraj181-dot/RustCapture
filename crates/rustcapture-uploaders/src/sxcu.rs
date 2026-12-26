/*
 * ShareX Custom Uploader (.sxcu) parser & syntax evaluator
 * (compatible with ShareX.UploadersLib, Copyright (c) 2007-2026 ShareX Team, GPL-3.0).
 */

use base64::{engine::general_purpose::STANDARD, Engine};
use regex::Regex;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use reqwest::multipart::{Form, Part};
use reqwest::{Client, Method};
use rustcapture_core::{CaptureError, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CustomUploaderBody {
    #[default]
    None,
    MultipartFormData,
    FormURLEncoded,
    JSON,
    XML,
    Binary,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
pub struct CustomUploaderItem {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub destination_type: String,
    #[serde(default = "default_method")]
    pub request_method: String,
    #[serde(default, rename = "RequestURL")]
    pub request_url: String,
    #[serde(default)]
    pub parameters: BTreeMap<String, String>,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    #[serde(default)]
    pub body: CustomUploaderBody,
    #[serde(default)]
    pub arguments: BTreeMap<String, String>,
    #[serde(default)]
    pub file_form_name: Option<String>,
    #[serde(default)]
    pub data: Option<String>,
    #[serde(default, rename = "URL")]
    pub url: Option<String>,
    #[serde(default, rename = "ThumbnailURL")]
    pub thumbnail_url: Option<String>,
    #[serde(default, rename = "DeletionURL")]
    pub deletion_url: Option<String>,
    #[serde(default)]
    pub error_message: Option<String>,
}

fn default_method() -> String {
    "POST".to_string()
}

#[derive(Debug, Clone, Default)]
pub struct ResponseContext {
    pub response_text: String,
    pub response_url: String,
    pub headers: BTreeMap<String, String>,
    pub file_name: String,
    pub input_text: String,
}

impl CustomUploaderItem {
    pub fn from_json_str(raw: &str) -> Result<Self> {
        let mut item: Self = serde_json::from_str(raw)
            .map_err(|e| CaptureError::UploadError(format!("Invalid .sxcu JSON: {e}")))?;
        if item.name.trim().is_empty() {
            item.name = item.request_url.clone();
        }
        if item.request_url.trim().is_empty() {
            return Err(CaptureError::UploadError(
                "Custom uploader RequestURL cannot be empty".into(),
            ));
        }
        Ok(item)
    }
}

/// Evaluates ShareX syntax placeholders like `{json:data.link}`, `{regex:https://\S+}`,
/// `{header:Location}`, `{response}`, `{filename}`, `{input}`, `{base64:...}`.
pub fn evaluate_template(template: &str, ctx: &ResponseContext) -> String {
    let mut out = String::with_capacity(template.len());
    let chars: Vec<char> = template.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        if chars[i] == '{' {
            if let Some(rel_end) = chars[i + 1..].iter().position(|&c| c == '}') {
                let expr: String = chars[i + 1..i + 1 + rel_end].iter().collect();
                if let Some(val) = eval_expr(&expr, ctx) {
                    out.push_str(&val);
                    i += rel_end + 2;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn eval_expr(expr: &str, ctx: &ResponseContext) -> Option<String> {
    if expr.eq_ignore_ascii_case("response") {
        return Some(ctx.response_text.clone());
    }
    if expr.eq_ignore_ascii_case("responseurl") {
        return Some(ctx.response_url.clone());
    }
    if expr.eq_ignore_ascii_case("filename") {
        return Some(ctx.file_name.clone());
    }
    if expr.eq_ignore_ascii_case("input") {
        return Some(ctx.input_text.clone());
    }
    if let Some(rest) = expr.strip_prefix("json:") {
        let parsed: Value = serde_json::from_str(&ctx.response_text).ok()?;
        return extract_json_path(&parsed, rest);
    }
    if let Some(rest) = expr.strip_prefix("header:") {
        let target = rest.trim().to_ascii_lowercase();
        for (k, v) in &ctx.headers {
            if k.to_ascii_lowercase() == target {
                return Some(v.clone());
            }
        }
        return Some(String::new());
    }
    if let Some(rest) = expr.strip_prefix("regex:") {
        let (pattern, group_idx) = if let Some((p, g)) = rest.rsplit_once('|') {
            if let Ok(idx) = g.trim().parse::<usize>() {
                (p, idx)
            } else {
                (rest, 0)
            }
        } else {
            (rest, 0)
        };
        let re = Regex::new(pattern).ok()?;
        let caps = re.captures(&ctx.response_text)?;
        return caps.get(group_idx).map(|m| m.as_str().to_string());
    }
    if let Some(rest) = expr.strip_prefix("base64:") {
        let evaluated = evaluate_template(rest, ctx);
        return Some(STANDARD.encode(evaluated.as_bytes()));
    }
    None
}

fn extract_json_path(val: &Value, path: &str) -> Option<String> {
    let mut cur = val;
    for segment in path.split('.') {
        let seg = segment.trim();
        if seg.is_empty() {
            continue;
        }
        if let Some((name, rest)) = seg.split_once('[') {
            if !name.is_empty() {
                cur = cur.get(name)?;
            }
            let idx_str = rest.strip_suffix(']')?;
            let idx: usize = idx_str.parse().ok()?;
            cur = cur.get(idx)?;
        } else if let Ok(idx) = seg.parse::<usize>() {
            cur = cur.get(idx).or_else(|| cur.get(seg))?;
        } else {
            cur = cur.get(seg)?;
        }
    }
    match cur {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Null => Some(String::new()),
        other => Some(other.to_string()),
    }
}

pub async fn execute_sxcu(
    client: &Client,
    item: &CustomUploaderItem,
    file_name: &str,
    bytes: &[u8],
    text_input: Option<&str>,
) -> Result<(String, Option<String>, Option<String>)> {
    let req_ctx = ResponseContext {
        file_name: file_name.to_string(),
        input_text: text_input.unwrap_or_default().to_string(),
        ..Default::default()
    };

    let method = Method::from_bytes(item.request_method.trim().to_ascii_uppercase().as_bytes())
        .map_err(|e| CaptureError::UploadError(format!("Invalid HTTP method: {e}")))?;

    let mut url = evaluate_template(&item.request_url, &req_ctx);
    if !item.parameters.is_empty() {
        let pairs: Vec<String> = item
            .parameters
            .iter()
            .map(|(k, v)| {
                let ev = evaluate_template(v, &req_ctx);
                format!("{}={}", urlencoding::encode(k), urlencoding::encode(&ev))
            })
            .collect();
        let sep = if url.contains('?') { '&' } else { '?' };
        url = format!("{url}{sep}{}", pairs.join("&"));
    }

    let mut headers = HeaderMap::new();
    for (k, v) in &item.headers {
        let hk = HeaderName::from_bytes(k.as_bytes())
            .map_err(|e| CaptureError::UploadError(format!("Invalid header name '{k}': {e}")))?;
        let hv = HeaderValue::from_str(&evaluate_template(v, &req_ctx))
            .map_err(|e| CaptureError::UploadError(format!("Invalid header value: {e}")))?;
        headers.insert(hk, hv);
    }

    let mut req = client.request(method, &url).headers(headers);

    match item.body {
        CustomUploaderBody::None => {}
        CustomUploaderBody::MultipartFormData => {
            let mut form = Form::new();
            for (k, v) in &item.arguments {
                form = form.text(k.clone(), evaluate_template(v, &req_ctx));
            }
            if let Some(field) = item.file_form_name.as_deref().filter(|s| !s.is_empty()) {
                let part = Part::bytes(bytes.to_vec()).file_name(file_name.to_string());
                form = form.part(field.to_string(), part);
            }
            req = req.multipart(form);
        }
        CustomUploaderBody::FormURLEncoded => {
            let pairs: Vec<(String, String)> = item
                .arguments
                .iter()
                .map(|(k, v)| (k.clone(), evaluate_template(v, &req_ctx)))
                .collect();
            req = req.form(&pairs);
        }
        CustomUploaderBody::JSON | CustomUploaderBody::XML => {
            let body_str = item
                .data
                .as_deref()
                .map(|d| evaluate_template(d, &req_ctx))
                .unwrap_or_default();
            let ctype = if item.body == CustomUploaderBody::JSON {
                "application/json"
            } else {
                "application/xml"
            };
            req = req.header("Content-Type", ctype).body(body_str);
        }
        CustomUploaderBody::Binary => {
            req = req.body(bytes.to_vec());
        }
    }

    let resp = req
        .send()
        .await
        .map_err(|e| CaptureError::UploadError(format!("HTTP request failed: {e}")))?;

    let status = resp.status();
    let final_url = resp.url().to_string();
    let mut resp_headers = BTreeMap::new();
    for (k, v) in resp.headers() {
        if let Ok(vs) = v.to_str() {
            resp_headers.insert(k.to_string(), vs.to_string());
        }
    }
    let body_text = resp
        .text()
        .await
        .map_err(|e| CaptureError::UploadError(format!("Failed reading response body: {e}")))?;

    let resp_ctx = ResponseContext {
        response_text: body_text.clone(),
        response_url: final_url,
        headers: resp_headers,
        file_name: file_name.to_string(),
        input_text: text_input.unwrap_or_default().to_string(),
    };

    if !status.is_success() {
        let err_detail = item
            .error_message
            .as_deref()
            .map(|e| evaluate_template(e, &resp_ctx))
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("HTTP {status}: {body_text}"));
        return Err(CaptureError::UploadError(err_detail));
    }

    let result_url = item
        .url
        .as_deref()
        .map(|u| evaluate_template(u, &resp_ctx))
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| {
            if resp_ctx.response_text.trim().starts_with("http") {
                resp_ctx.response_text.trim().to_string()
            } else {
                resp_ctx.response_url.clone()
            }
        });

    let thumb_url = item
        .thumbnail_url
        .as_deref()
        .map(|u| evaluate_template(u, &resp_ctx))
        .filter(|s| !s.trim().is_empty());

    let delete_url = item
        .deletion_url
        .as_deref()
        .map(|u| evaluate_template(u, &resp_ctx))
        .filter(|s| !s.trim().is_empty());

    Ok((result_url, thumb_url, delete_url))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sxcu_and_evaluates_json_and_regex_templates() {
        let raw = r#"{
            "Version": "15.0.0",
            "Name": "Example Host",
            "DestinationType": "ImageUploader",
            "RequestMethod": "POST",
            "RequestURL": "https://upload.example.com/api",
            "Body": "MultipartFormData",
            "FileFormName": "file",
            "URL": "{json:data.files[0].url}",
            "DeletionURL": "https://upload.example.com/del/{regex:\"id\":\"([a-z0-9]+)\"|1}"
        }"#;
        let item = CustomUploaderItem::from_json_str(raw).unwrap();
        assert_eq!(item.name, "Example Host");
        assert_eq!(item.body, CustomUploaderBody::MultipartFormData);

        let ctx = ResponseContext {
            response_text:
                r#"{"data":{"files":[{"id":"abc123","url":"https://cdn.example.com/abc123.png"}]}}"#
                    .into(),
            ..Default::default()
        };
        assert_eq!(
            evaluate_template(item.url.as_deref().unwrap(), &ctx),
            "https://cdn.example.com/abc123.png"
        );
        assert_eq!(
            evaluate_template(item.deletion_url.as_deref().unwrap(), &ctx),
            "https://upload.example.com/del/abc123"
        );
    }
}
