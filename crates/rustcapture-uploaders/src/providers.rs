use crate::sxcu::{execute_sxcu, CustomUploaderItem};
use chrono::Utc;
use hmac::{Hmac, Mac};
use reqwest::multipart::{Form, Part};
use reqwest::Client;
use rustcapture_core::{CaptureError, Result};
use rustcapture_storage::{protect_secret, unprotect_secret};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UploaderKind {
    Imgur,
    GitHubGist,
    Pastebin,
    S3,
    CustomSxcu,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ImgurConfig {
    pub client_id: String,
    pub access_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GitHubGistConfig {
    pub token: String,
    pub public: bool,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PastebinConfig {
    pub api_dev_key: String,
    pub api_user_key: Option<String>,
    pub visibility: String,
    pub expiration: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct S3Config {
    pub endpoint: String,
    pub region: String,
    pub bucket: String,
    pub access_key_id: String,
    pub secret_access_key: String,
    pub key_prefix: String,
    pub public_base_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploaderProfile {
    pub id: String,
    pub name: String,
    pub kind: UploaderKind,
    pub imgur: Option<ImgurConfig>,
    pub gist: Option<GitHubGistConfig>,
    pub pastebin: Option<PastebinConfig>,
    pub s3: Option<S3Config>,
    pub sxcu: Option<CustomUploaderItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploadOutput {
    pub host: String,
    pub url: String,
    pub thumbnail_url: Option<String>,
    pub deletion_url: Option<String>,
}

pub struct UploaderStore {
    path: PathBuf,
}

impl UploaderStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn load(&self) -> Result<Vec<UploaderProfile>> {
        if !self.path.exists() {
            return Ok(Vec::new());
        }
        let raw = std::fs::read_to_string(&self.path)?;
        let mut profiles: Vec<UploaderProfile> = serde_json::from_str(&raw)
            .map_err(|e| CaptureError::StorageError(format!("Invalid uploaders.json: {e}")))?;
        for p in &mut profiles {
            unprotect_profile(p)?;
        }
        Ok(profiles)
    }

    pub fn save(&self, profiles: &[UploaderProfile]) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut protected = profiles.to_vec();
        for p in &mut protected {
            protect_profile(p)?;
        }
        let json = serde_json::to_string_pretty(&protected)
            .map_err(|e| CaptureError::StorageError(e.to_string()))?;
        let tmp = self.path.with_extension("json.tmp");
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, &self.path)?;
        Ok(())
    }

    pub fn load_or_empty(path: &Path) -> Result<Vec<UploaderProfile>> {
        Self::new(path.to_path_buf()).load()
    }
}

fn protect_profile(p: &mut UploaderProfile) -> Result<()> {
    if let Some(c) = &mut p.imgur {
        c.client_id = protect_secret(&c.client_id)?;
        if let Some(t) = &mut c.access_token {
            *t = protect_secret(t)?;
        }
    }
    if let Some(c) = &mut p.gist {
        c.token = protect_secret(&c.token)?;
    }
    if let Some(c) = &mut p.pastebin {
        c.api_dev_key = protect_secret(&c.api_dev_key)?;
        if let Some(u) = &mut c.api_user_key {
            *u = protect_secret(u)?;
        }
    }
    if let Some(c) = &mut p.s3 {
        c.access_key_id = protect_secret(&c.access_key_id)?;
        c.secret_access_key = protect_secret(&c.secret_access_key)?;
    }
    Ok(())
}

fn unprotect_profile(p: &mut UploaderProfile) -> Result<()> {
    if let Some(c) = &mut p.imgur {
        c.client_id = unprotect_secret(&c.client_id)?;
        if let Some(t) = &mut c.access_token {
            *t = unprotect_secret(t)?;
        }
    }
    if let Some(c) = &mut p.gist {
        c.token = unprotect_secret(&c.token)?;
    }
    if let Some(c) = &mut p.pastebin {
        c.api_dev_key = unprotect_secret(&c.api_dev_key)?;
        if let Some(u) = &mut c.api_user_key {
            *u = unprotect_secret(u)?;
        }
    }
    if let Some(c) = &mut p.s3 {
        c.access_key_id = unprotect_secret(&c.access_key_id)?;
        c.secret_access_key = unprotect_secret(&c.secret_access_key)?;
    }
    Ok(())
}

pub async fn upload_bytes(
    profile: &UploaderProfile,
    file_name: &str,
    bytes: &[u8],
) -> Result<UploadOutput> {
    let client = Client::builder()
        .user_agent("RustCapture/0.1")
        .build()
        .map_err(|e| CaptureError::UploadError(e.to_string()))?;

    match profile.kind {
        UploaderKind::Imgur => {
            let cfg = profile
                .imgur
                .as_ref()
                .ok_or_else(|| CaptureError::UploadError("Missing Imgur config".into()))?;
            upload_imgur(&client, cfg, file_name, bytes).await
        }
        UploaderKind::S3 => {
            let cfg = profile
                .s3
                .as_ref()
                .ok_or_else(|| CaptureError::UploadError("Missing S3 config".into()))?;
            upload_s3(&client, cfg, file_name, bytes).await
        }
        UploaderKind::CustomSxcu => {
            let item = profile
                .sxcu
                .as_ref()
                .ok_or_else(|| CaptureError::UploadError("Missing .sxcu definition".into()))?;
            let (url, thumb, del) = execute_sxcu(&client, item, file_name, bytes, None).await?;
            Ok(UploadOutput {
                host: profile.name.clone(),
                url,
                thumbnail_url: thumb,
                deletion_url: del,
            })
        }
        UploaderKind::GitHubGist | UploaderKind::Pastebin => Err(CaptureError::UploadError(
            "Selected uploader only accepts text content".into(),
        )),
    }
}

pub async fn upload_text(
    profile: &UploaderProfile,
    file_name: &str,
    text: &str,
) -> Result<UploadOutput> {
    let client = Client::builder()
        .user_agent("RustCapture/0.1")
        .build()
        .map_err(|e| CaptureError::UploadError(e.to_string()))?;

    match profile.kind {
        UploaderKind::GitHubGist => {
            let cfg = profile
                .gist
                .as_ref()
                .ok_or_else(|| CaptureError::UploadError("Missing GitHub Gist config".into()))?;
            upload_gist(&client, cfg, file_name, text).await
        }
        UploaderKind::Pastebin => {
            let cfg = profile
                .pastebin
                .as_ref()
                .ok_or_else(|| CaptureError::UploadError("Missing Pastebin config".into()))?;
            upload_pastebin(&client, cfg, file_name, text).await
        }
        UploaderKind::CustomSxcu => {
            let item = profile
                .sxcu
                .as_ref()
                .ok_or_else(|| CaptureError::UploadError("Missing .sxcu definition".into()))?;
            let (url, thumb, del) =
                execute_sxcu(&client, item, file_name, text.as_bytes(), Some(text)).await?;
            Ok(UploadOutput {
                host: profile.name.clone(),
                url,
                thumbnail_url: thumb,
                deletion_url: del,
            })
        }
        UploaderKind::S3 => {
            let cfg = profile
                .s3
                .as_ref()
                .ok_or_else(|| CaptureError::UploadError("Missing S3 config".into()))?;
            upload_s3(&client, cfg, file_name, text.as_bytes()).await
        }
        UploaderKind::Imgur => Err(CaptureError::UploadError(
            "Imgur uploader does not accept plain text".into(),
        )),
    }
}

async fn upload_imgur(
    client: &Client,
    cfg: &ImgurConfig,
    file_name: &str,
    bytes: &[u8],
) -> Result<UploadOutput> {
    let auth = if let Some(tok) = cfg.access_token.as_deref().filter(|s| !s.trim().is_empty()) {
        format!("Bearer {tok}")
    } else if !cfg.client_id.trim().is_empty() {
        format!("Client-ID {}", cfg.client_id.trim())
    } else {
        return Err(CaptureError::UploadError(
            "Imgur requires a Client ID or Access Token".into(),
        ));
    };

    let form = Form::new().part(
        "image",
        Part::bytes(bytes.to_vec()).file_name(file_name.to_string()),
    );
    let resp = client
        .post("https://api.imgur.com/3/image")
        .header("Authorization", auth)
        .multipart(form)
        .send()
        .await
        .map_err(|e| CaptureError::UploadError(format!("Imgur request failed: {e}")))?;

    let status = resp.status();
    let val: Value = resp
        .json()
        .await
        .map_err(|e| CaptureError::UploadError(format!("Invalid Imgur response: {e}")))?;
    if !status.is_success() {
        return Err(CaptureError::UploadError(format!(
            "Imgur error ({status}): {val}"
        )));
    }
    let link = val["data"]["link"]
        .as_str()
        .ok_or_else(|| CaptureError::UploadError("Missing Imgur data.link".into()))?
        .to_string();
    let del = val["data"]["deletehash"]
        .as_str()
        .map(|h| format!("https://imgur.com/delete/{h}"));

    Ok(UploadOutput {
        host: "Imgur".into(),
        url: link,
        thumbnail_url: None,
        deletion_url: del,
    })
}

async fn upload_gist(
    client: &Client,
    cfg: &GitHubGistConfig,
    file_name: &str,
    text: &str,
) -> Result<UploadOutput> {
    if cfg.token.trim().is_empty() {
        return Err(CaptureError::UploadError(
            "GitHub Gist requires a Personal Access Token".into(),
        ));
    }
    let body = serde_json::json!({
        "description": if cfg.description.is_empty() { "Uploaded by RustCapture" } else { &cfg.description },
        "public": cfg.public,
        "files": {
            file_name: {
                "content": text
            }
        }
    });
    let resp = client
        .post("https://api.github.com/gists")
        .header("Authorization", format!("Bearer {}", cfg.token.trim()))
        .header("Accept", "application/vnd.github+json")
        .json(&body)
        .send()
        .await
        .map_err(|e| CaptureError::UploadError(format!("Gist request failed: {e}")))?;

    let status = resp.status();
    let val: Value = resp
        .json()
        .await
        .map_err(|e| CaptureError::UploadError(format!("Invalid Gist response: {e}")))?;
    if !status.is_success() {
        return Err(CaptureError::UploadError(format!(
            "GitHub Gist error ({status}): {val}"
        )));
    }
    let url = val["html_url"]
        .as_str()
        .ok_or_else(|| CaptureError::UploadError("Missing html_url in Gist response".into()))?
        .to_string();
    Ok(UploadOutput {
        host: "GitHub Gist".into(),
        url,
        thumbnail_url: None,
        deletion_url: None,
    })
}

async fn upload_pastebin(
    client: &Client,
    cfg: &PastebinConfig,
    file_name: &str,
    text: &str,
) -> Result<UploadOutput> {
    if cfg.api_dev_key.trim().is_empty() {
        return Err(CaptureError::UploadError(
            "Pastebin requires an API Dev Key".into(),
        ));
    }
    let mut params = vec![
        ("api_dev_key", cfg.api_dev_key.trim().to_string()),
        ("api_option", "paste".to_string()),
        ("api_paste_code", text.to_string()),
        ("api_paste_name", file_name.to_string()),
        (
            "api_paste_private",
            if cfg.visibility.is_empty() {
                "1".to_string()
            } else {
                cfg.visibility.clone()
            },
        ),
        (
            "api_paste_expire_date",
            if cfg.expiration.is_empty() {
                "N".to_string()
            } else {
                cfg.expiration.clone()
            },
        ),
    ];
    if let Some(uk) = cfg.api_user_key.as_deref().filter(|s| !s.trim().is_empty()) {
        params.push(("api_user_key", uk.trim().to_string()));
    }

    let resp = client
        .post("https://pastebin.com/api/api_post.php")
        .form(&params)
        .send()
        .await
        .map_err(|e| CaptureError::UploadError(format!("Pastebin request failed: {e}")))?;
    let body = resp
        .text()
        .await
        .map_err(|e| CaptureError::UploadError(e.to_string()))?;
    if !body.starts_with("http") {
        return Err(CaptureError::UploadError(format!("Pastebin error: {body}")));
    }
    Ok(UploadOutput {
        host: "Pastebin".into(),
        url: body.trim().to_string(),
        thumbnail_url: None,
        deletion_url: None,
    })
}

pub fn build_s3_sigv4_authorization(
    cfg: &S3Config,
    object_key: &str,
    payload_sha256: &str,
    amz_date: &str,
    date_stamp: &str,
) -> Result<(String, String, String)> {
    let endpoint_clean = cfg.endpoint.trim_end_matches('/');
    let host = endpoint_clean
        .strip_prefix("https://")
        .or_else(|| endpoint_clean.strip_prefix("http://"))
        .unwrap_or(endpoint_clean);

    let canonical_uri = format!(
        "/{}/{}",
        cfg.bucket.trim_matches('/'),
        object_key.trim_start_matches('/')
    );
    let canonical_headers =
        format!("host:{host}\nx-amz-content-sha256:{payload_sha256}\nx-amz-date:{amz_date}\n");
    let signed_headers = "host;x-amz-content-sha256;x-amz-date";
    let canonical_request =
        format!("PUT\n{canonical_uri}\n\n{canonical_headers}\n{signed_headers}\n{payload_sha256}");

    let req_hash = hex::encode(Sha256::digest(canonical_request.as_bytes()));
    let scope = format!("{date_stamp}/{}/s3/aws4_request", cfg.region);
    let string_to_sign = format!("AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{req_hash}");

    let k_secret = format!("AWS4{}", cfg.secret_access_key);
    let k_date = hmac_sha256(k_secret.as_bytes(), date_stamp.as_bytes())?;
    let k_region = hmac_sha256(&k_date, cfg.region.as_bytes())?;
    let k_service = hmac_sha256(&k_region, b"s3")?;
    let k_signing = hmac_sha256(&k_service, b"aws4_request")?;
    let sig = hex::encode(hmac_sha256(&k_signing, string_to_sign.as_bytes())?);

    let auth = format!(
        "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={signed_headers}, Signature={sig}",
        cfg.access_key_id
    );
    let request_url = format!("{endpoint_clean}{canonical_uri}");
    Ok((request_url, host.to_string(), auth))
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> Result<Vec<u8>> {
    let mut mac = HmacSha256::new_from_slice(key)
        .map_err(|e| CaptureError::UploadError(format!("HMAC init failed: {e}")))?;
    mac.update(data);
    Ok(mac.finalize().into_bytes().to_vec())
}

async fn upload_s3(
    client: &Client,
    cfg: &S3Config,
    file_name: &str,
    bytes: &[u8],
) -> Result<UploadOutput> {
    if cfg.endpoint.is_empty() || cfg.bucket.is_empty() || cfg.access_key_id.is_empty() {
        return Err(CaptureError::UploadError(
            "S3 uploader requires endpoint, bucket, and credentials".into(),
        ));
    }

    let prefix = cfg.key_prefix.trim_matches('/');
    let key = if prefix.is_empty() {
        file_name.to_string()
    } else {
        format!("{prefix}/{file_name}")
    };

    let now = Utc::now();
    let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
    let date_stamp = now.format("%Y%m%d").to_string();
    let payload_hash = hex::encode(Sha256::digest(bytes));

    let (request_url, _host, auth) =
        build_s3_sigv4_authorization(cfg, &key, &payload_hash, &amz_date, &date_stamp)?;

    let resp = client
        .put(&request_url)
        .header("Authorization", auth)
        .header("x-amz-date", &amz_date)
        .header("x-amz-content-sha256", &payload_hash)
        .body(bytes.to_vec())
        .send()
        .await
        .map_err(|e| CaptureError::UploadError(format!("S3 PUT failed: {e}")))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let err = resp.text().await.unwrap_or_default();
        return Err(CaptureError::UploadError(format!(
            "S3 error ({status}): {err}"
        )));
    }

    let public_url = if let Some(base) = cfg.public_base_url.as_deref().filter(|s| !s.is_empty()) {
        format!("{}/{}", base.trim_end_matches('/'), key)
    } else {
        request_url
    };

    Ok(UploadOutput {
        host: "S3".into(),
        url: public_url,
        thumbnail_url: None,
        deletion_url: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_s3_sigv4_authorization_header() {
        let cfg = S3Config {
            endpoint: "https://s3.us-east-1.amazonaws.com".into(),
            region: "us-east-1".into(),
            bucket: "demo-bucket".into(),
            access_key_id: "AKIAEXAMPLE".into(),
            secret_access_key: "secret-key".into(),
            key_prefix: "shots".into(),
            public_base_url: None,
        };
        let payload_hash = hex::encode(Sha256::digest(b"hello"));
        let (url, host, auth) = build_s3_sigv4_authorization(
            &cfg,
            "shots/test.png",
            &payload_hash,
            "20261226T120000Z",
            "20261226",
        )
        .unwrap();
        assert_eq!(
            url,
            "https://s3.us-east-1.amazonaws.com/demo-bucket/shots/test.png"
        );
        assert_eq!(host, "s3.us-east-1.amazonaws.com");
        assert!(auth.starts_with(
            "AWS4-HMAC-SHA256 Credential=AKIAEXAMPLE/20261226/us-east-1/s3/aws4_request"
        ));
    }
}
