use crate::models::{AppError, Node, Result};

pub fn validate_node(n: &Node) -> Result<()> {
    if n.name.trim().is_empty() || n.name.len() > 100 {
        return Err(AppError::new("Node name must contain 1–100 characters."));
    }
    let valid_host = n.host.parse::<std::net::IpAddr>().is_ok()
        || (n.host.len() <= 253
            && n.host.split('.').all(|label| {
                !label.is_empty()
                    && label.len() <= 63
                    && !label.starts_with('-')
                    && !label.ends_with('-')
                    && label
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            }));
    if !valid_host {
        return Err(AppError::new("Invalid hostname or IP address."));
    }
    if n.port == 0 || !(3..=120).contains(&n.timeout) {
        return Err(AppError::new(
            "Port must be 1–65535; timeout must be 3–120 seconds.",
        ));
    }
    if n.username.is_empty()
        || n.username.len() > 64
        || !n
            .username
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-.$".contains(&b))
    {
        return Err(AppError::new("Invalid SSH username."));
    }
    if !["password", "key"].contains(&n.auth.as_str()) {
        return Err(AppError::new("Unsupported authentication method."));
    }
    if n.service.is_empty()
        || n.service.len() > 100
        || !n
            .service
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-.@".contains(&b))
    {
        return Err(AppError::new("Invalid systemd service name."));
    }
    if !n.caddyfile.starts_with('/')
        || n.caddyfile.len() > 1024
        || n.caddyfile.split('/').any(|s| s == "..")
        || n.caddyfile.chars().any(|c| c.is_control())
    {
        return Err(AppError::new(
            "Caddyfile path must be absolute and contain no traversal or control characters.",
        ));
    }
    if n.description.len() > 2000 || n.tags.len() > 500 {
        return Err(AppError::new("Description or tags too long."));
    }
    Ok(())
}

pub fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

#[cfg(windows)]
pub fn protect(data: &[u8], decrypt: bool) -> Result<Vec<u8>> {
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::Cryptography::{
            CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
        },
    };
    let input = CRYPT_INTEGER_BLOB {
        cbData: data
            .len()
            .try_into()
            .map_err(|_| AppError::new("Secret too large."))?,
        pbData: data.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    // DPAPI is bound to the signed-in Windows user. The buffer is released with LocalFree.
    unsafe {
        let ok = if decrypt {
            CryptUnprotectData(
                &input,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptProtectData(
                &input,
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 {
            return Err(AppError::new("Windows could not access the encrypted credential. Use the Windows account that saved it."));
        }
        let result = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        std::ptr::write_bytes(output.pbData, 0, output.cbData as usize);
        LocalFree(output.pbData.cast());
        Ok(result)
    }
}
#[cfg(target_os = "android")]
pub fn protect(data: &[u8], decrypt: bool) -> Result<Vec<u8>> {
    tauri_plugin_sta_mobile::protect(data,decrypt).map_err(|_|AppError::new("Android Keystore could not access this credential. Use the original application installation."))
}
#[cfg(not(any(windows, target_os = "android")))]
pub fn protect(_data: &[u8], _decrypt: bool) -> Result<Vec<u8>> {
    Err(AppError::new(
        "This build supports secure storage on Windows only.",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn node() -> Node {
        Node {
            id: "".into(),
            name: "Test".into(),
            host: "127.0.0.1".into(),
            port: 22,
            username: "root".into(),
            auth: "password".into(),
            key_id: None,
            caddyfile: "/etc/caddy/Caddyfile".into(),
            service: "caddy".into(),
            description: "".into(),
            tags: "".into(),
            enabled: true,
            timeout: 15,
            updated_at: "".into(),
        }
    }
    #[test]
    fn rejects_shell_injection_and_traversal() {
        for host in ["a;id", "a\nwhoami", "$(id)", "-bad.test", ""] {
            let mut n = node();
            n.host = host.into();
            assert!(validate_node(&n).is_err());
        }
        for path in ["/etc/../shadow", "relative", "/etc/a\nb"] {
            let mut n = node();
            n.caddyfile = path.into();
            assert!(validate_node(&n).is_err());
        }
        let mut n = node();
        n.service = "caddy;reboot".into();
        assert!(validate_node(&n).is_err());
    }
    #[test]
    fn quotes_shell_values() {
        assert_eq!(shell_quote("a'b"), "'a'\\''b'");
    }
    #[test]
    fn accepts_ipv6() {
        let mut n = node();
        n.host = "2001:db8::1".into();
        assert!(validate_node(&n).is_ok());
    }
    #[cfg(windows)]
    #[test]
    fn dpapi_roundtrip() {
        let s = b"test-secret-not-a-real-password";
        let enc = protect(s, false).unwrap();
        assert_ne!(enc, s);
        assert_eq!(protect(&enc, true).unwrap(), s);
    }
}
