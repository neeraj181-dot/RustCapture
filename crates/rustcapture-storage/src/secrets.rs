use base64::{engine::general_purpose::STANDARD, Engine};
use rustcapture_core::{CaptureError, Result};

const DPAPI_PREFIX: &str = "$DPAPI$";

#[cfg(windows)]
pub fn protect_secret(plain: &str) -> Result<String> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    if plain.is_empty() || plain.starts_with(DPAPI_PREFIX) {
        return Ok(plain.to_string());
    }

    let mut input_bytes = plain.as_bytes().to_vec();
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: input_bytes.len() as u32,
        pbData: input_bytes.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB::default();

    unsafe {
        CryptProtectData(
            &in_blob,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
        .map_err(|e| CaptureError::StorageError(format!("DPAPI CryptProtectData failed: {e}")))?;

        let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
        let encoded = format!("{DPAPI_PREFIX}{}", STANDARD.encode(slice));
        let _ = LocalFree(HLOCAL(out_blob.pbData as *mut core::ffi::c_void));
        Ok(encoded)
    }
}

#[cfg(windows)]
pub fn unprotect_secret(stored: &str) -> Result<String> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let Some(b64) = stored.strip_prefix(DPAPI_PREFIX) else {
        return Ok(stored.to_string());
    };
    let mut cipher_bytes = STANDARD
        .decode(b64)
        .map_err(|e| CaptureError::StorageError(format!("Invalid protected secret: {e}")))?;
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: cipher_bytes.len() as u32,
        pbData: cipher_bytes.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB::default();

    unsafe {
        CryptUnprotectData(
            &in_blob,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
        .map_err(|e| CaptureError::StorageError(format!("DPAPI CryptUnprotectData failed: {e}")))?;

        let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
        let text = String::from_utf8(slice.to_vec())
            .map_err(|e| CaptureError::StorageError(format!("Invalid UTF-8 secret: {e}")))?;
        let _ = LocalFree(HLOCAL(out_blob.pbData as *mut core::ffi::c_void));
        Ok(text)
    }
}

#[cfg(not(windows))]
pub fn protect_secret(plain: &str) -> Result<String> {
    Ok(plain.to_string())
}

#[cfg(not(windows))]
pub fn unprotect_secret(stored: &str) -> Result<String> {
    Ok(stored.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_secret_with_dpapi() {
        let secret = "sk-test-token-12345";
        let enc = protect_secret(secret).unwrap();
        #[cfg(windows)]
        assert!(enc.starts_with(DPAPI_PREFIX));
        let dec = unprotect_secret(&enc).unwrap();
        assert_eq!(dec, secret);
    }
}
