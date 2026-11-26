use crate::{database::AppState, models::*, remote::Remote, security::shell_quote as q};
use serde::{Deserialize, Serialize};
use std::{
    net::{IpAddr, SocketAddr},
    sync::Arc,
    time::{Duration, Instant},
};
use tauri::State;
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    pub check: String,
    pub target: String,
    pub status: String,
    pub detail: String,
    pub duration_ms: u128,
}
fn result(check: &str, target: &str, status: &str, detail: String, started: Instant) -> Check {
    Check {
        check: check.into(),
        target: target.into(),
        status: status.into(),
        detail,
        duration_ms: started.elapsed().as_millis(),
    }
}
fn dns_name(bytes: &[u8], pos: &mut usize) -> std::result::Result<String, String> {
    let mut labels = Vec::new();
    let mut cursor = *pos;
    let mut jumped = false;
    let mut seen = std::collections::HashSet::new();
    loop {
        if !seen.insert(cursor) || seen.len() > 128 {
            return Err("DNS compression loop".into());
        }
        let b = *bytes.get(cursor).ok_or("Truncated DNS name")?;
        if b & 0xc0 == 0xc0 {
            let low = *bytes.get(cursor + 1).ok_or("Truncated DNS pointer")?;
            if !jumped {
                *pos = cursor + 2;
            }
            cursor = (((b & 63) as usize) << 8) | low as usize;
            jumped = true;
            continue;
        }
        if b & 0xc0 != 0 {
            return Err("Invalid DNS label".into());
        }
        cursor += 1;
        if b == 0 {
            if !jumped {
                *pos = cursor;
            }
            break;
        }
        let end = cursor + b as usize;
        let label = bytes.get(cursor..end).ok_or("Truncated DNS label")?;
        labels.push(String::from_utf8_lossy(label).into_owned());
        cursor = end;
    }
    Ok(labels.join("."))
}
fn u16_at(bytes: &[u8], pos: usize) -> std::result::Result<u16, String> {
    let s = bytes.get(pos..pos + 2).ok_or("Truncated DNS field")?;
    Ok(u16::from_be_bytes([s[0], s[1]]))
}
fn parse_dns(bytes: &[u8], id: [u8; 2], kind: u16) -> std::result::Result<String, String> {
    if bytes.len() < 12 || bytes[..2] != id || bytes[2] & 0x80 == 0 {
        return Err("Invalid DNS response identity".into());
    }
    if bytes[2] & 2 != 0 {
        return Err("DNS response truncated".into());
    }
    let rcode = bytes[3] & 15;
    if rcode != 0 {
        return Err(format!(
            "DNS RCODE {rcode}{}",
            if rcode == 3 { " (NXDOMAIN)" } else { "" }
        ));
    }
    let mut pos = 12;
    for _ in 0..u16_at(bytes, 4)? {
        dns_name(bytes, &mut pos)?;
        pos += 4;
    }
    let mut records = Vec::new();
    for _ in 0..u16_at(bytes, 6)? {
        let owner = dns_name(bytes, &mut pos)?;
        let rr = u16_at(bytes, pos)?;
        let length = u16_at(bytes, pos + 8)? as usize;
        pos += 10;
        let data = bytes.get(pos..pos + length).ok_or("Truncated DNS record")?;
        if rr == kind {
            let value = match rr {
                1 if length == 4 => {
                    IpAddr::V4(std::net::Ipv4Addr::new(data[0], data[1], data[2], data[3]))
                        .to_string()
                }
                28 if length == 16 => IpAddr::V6(std::net::Ipv6Addr::from(
                    <[u8; 16]>::try_from(data).unwrap(),
                ))
                .to_string(),
                2 | 5 => {
                    let mut p = pos;
                    dns_name(bytes, &mut p)?
                }
                16 => {
                    let mut offset = 0;
                    let mut parts = Vec::new();
                    while offset < data.len() {
                        let size = data[offset] as usize;
                        offset += 1;
                        parts.push(
                            String::from_utf8_lossy(
                                data.get(offset..offset + size)
                                    .ok_or("Invalid TXT length")?,
                            )
                            .into_owned(),
                        );
                        offset += size;
                    }
                    parts.join("")
                }
                257 if length >= 2 => {
                    let tag_len = data[1] as usize;
                    if tag_len + 2 > length {
                        return Err("Invalid CAA record".into());
                    }
                    format!(
                        "{} {} {}",
                        data[0],
                        String::from_utf8_lossy(&data[2..2 + tag_len]),
                        String::from_utf8_lossy(&data[2 + tag_len..])
                    )
                }
                _ => "Unsupported record encoding".into(),
            };
            records.push(format!("{owner}: {value}"));
        }
        pos += length;
    }
    Ok(if records.is_empty() {
        "No records".into()
    } else {
        records.join("\n")
    })
}
async fn dns_query(domain: &str, server: &str, kind: u16) -> std::result::Result<String, String> {
    let uuid = uuid::Uuid::new_v4();
    let id = [uuid.as_bytes()[0], uuid.as_bytes()[1]];
    let mut query = vec![id[0], id[1], 1, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for label in domain.split('.') {
        query.push(label.len() as u8);
        query.extend_from_slice(label.as_bytes());
    }
    query.push(0);
    query.extend_from_slice(&kind.to_be_bytes());
    query.extend_from_slice(&[0, 1]);
    let socket = tokio::net::UdpSocket::bind("0.0.0.0:0")
        .await
        .map_err(|e| e.to_string())?;
    socket
        .connect(format!("{server}:53"))
        .await
        .map_err(|e| e.to_string())?;
    socket.send(&query).await.map_err(|e| e.to_string())?;
    let mut buffer = vec![0u8; 65535];
    let n = tokio::time::timeout(Duration::from_secs(4), socket.recv(&mut buffer))
        .await
        .map_err(|_| "DNS timeout".to_string())?
        .map_err(|e| e.to_string())?;
    if n >= 12 && buffer[..2] == id && buffer[2] & 2 != 0 {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let task = async {
            let mut stream = tokio::net::TcpStream::connect(format!("{server}:53"))
                .await
                .map_err(|e| e.to_string())?;
            stream
                .write_all(&(query.len() as u16).to_be_bytes())
                .await
                .map_err(|e| e.to_string())?;
            stream.write_all(&query).await.map_err(|e| e.to_string())?;
            let length = stream.read_u16().await.map_err(|e| e.to_string())?;
            let mut response = vec![0u8; length as usize];
            stream
                .read_exact(&mut response)
                .await
                .map_err(|e| e.to_string())?;
            parse_dns(&response, id, kind)
        };
        return tokio::time::timeout(Duration::from_secs(5), task)
            .await
            .map_err(|_| "DNS TCP fallback timed out".to_string())?;
    }
    parse_dns(&buffer[..n], id, kind)
}
async fn http_check(
    domain: &str,
    scheme: &str,
    addresses: Option<Vec<SocketAddr>>,
    label: &str,
) -> Check {
    let start = Instant::now();
    let url = format!("{scheme}://{domain}/");
    let redirects = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let capture = redirects.clone();
    let mut builder = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(12))
        .redirect(reqwest::redirect::Policy::custom(move |attempt| {
            if attempt.previous().len() >= 5 {
                return attempt.error("Redirect limit exceeded");
            }
            if let Ok(mut history) = capture.lock() {
                history.push(attempt.url().to_string());
            }
            attempt.follow()
        }))
        .user_agent("STA-Proxy-Manager-Health");
    if let Some(addresses) = addresses {
        builder = builder.resolve_to_addrs(domain, &addresses);
    }
    let client = match builder.build() {
        Ok(c) => c,
        Err(e) => return result(label, &url, "error", e.to_string(), start),
    };
    match client.get(&url).send().await {
        Ok(response) => {
            let cdn = response.headers().contains_key("cf-ray")
                || response
                    .headers()
                    .get("server")
                    .is_some_and(|v| v.as_bytes() == b"cloudflare");
            let mut detail = format!(
                "HTTP {} · final URL: {}{}",
                response.status().as_u16(),
                response.url(),
                if cdn {
                    " · Cloudflare proxy detected: different DNS IP is expected"
                } else {
                    ""
                }
            );
            if let Ok(history) = redirects.lock() {
                if !history.is_empty() {
                    detail.push_str(&format!("\nRedirect chain: {}", history.join(" -> ")));
                }
            }
            result(
                label,
                &url,
                if response.status().is_success() {
                    "ok"
                } else {
                    "warning"
                },
                detail,
                start,
            )
        }
        Err(e) => result(
            label,
            &url,
            "error",
            if e.is_timeout() {
                "Connection timeout".into()
            } else if e.is_connect() {
                format!("Connection/TLS validation failed: {e}")
            } else {
                e.to_string()
            },
            start,
        ),
    }
}
async fn tls_check(domain: &str, address: SocketAddr, tls12: bool) -> Check {
    let start = Instant::now();
    let versions = if tls12 {
        vec![&rustls::version::TLS12]
    } else {
        vec![&rustls::version::TLS13]
    };
    let label = if tls12 { "TLS 1.2" } else { "TLS 1.3" };
    let task = async {
        let roots =
            rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let config = rustls::ClientConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_protocol_versions(&versions)
        .map_err(|e| e.to_string())?
        .with_root_certificates(roots)
        .with_no_client_auth();
        let name = rustls::pki_types::ServerName::try_from(domain.to_owned())
            .map_err(|e| e.to_string())?;
        let tcp = tokio::net::TcpStream::connect(address)
            .await
            .map_err(|e| e.to_string())?;
        let stream = tokio_rustls::TlsConnector::from(Arc::new(config))
            .connect(name, tcp)
            .await
            .map_err(|e| e.to_string())?;
        let session = stream.get_ref().1;
        let mut detail = format!("Verified hostname and chain · peer {address}");
        if let Some(cert) = session.peer_certificates().and_then(|c| c.first()) {
            use x509_parser::prelude::FromDer;
            if let Ok((_, cert)) =
                x509_parser::certificate::X509Certificate::from_der(cert.as_ref())
            {
                detail.push_str(&format!(
                    "\nIssuer: {}\nSubject: {}\nValid from: {}\nExpires: {}\nRemaining days: {}",
                    cert.issuer(),
                    cert.subject(),
                    cert.validity().not_before,
                    cert.validity().not_after,
                    (cert.validity().not_after.timestamp() - chrono::Utc::now().timestamp())
                        / 86400
                ));
                detail.push_str(&format!("\nSerial: {}", cert.raw_serial_as_string()));
                if let Ok(Some(san)) = cert.subject_alternative_name() {
                    detail.push_str(&format!("\nSAN: {:?}", san.value.general_names));
                }
            }
        }
        Ok::<_, String>(detail)
    };
    match tokio::time::timeout(Duration::from_secs(10), task).await {
        Ok(Ok(detail)) => result(label, domain, "ok", detail, start),
        Ok(Err(e)) => result(label, domain, "error", e, start),
        Err(_) => result(
            label,
            domain,
            "error",
            "TLS handshake timeout".into(),
            start,
        ),
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthRequest {
    pub domain: String,
    pub upstreams: Vec<String>,
}
#[tauri::command]
pub async fn check_domain_health(
    state: State<'_, AppState>,
    id: String,
    request: HealthRequest,
) -> Result<Vec<Check>> {
    if !crate::caddy_parser::valid_domain(&request.domain) || request.domain.contains('*') {
        return Err(AppError::new("Check a concrete domain, not a wildcard."));
    }
    let _workspace = state.workspace.lock().await;
    let node = state.node(&id)?;
    let mut checks = Vec::new();
    let start = Instant::now();
    let addresses = tokio::time::timeout(
        Duration::from_secs(6),
        tokio::net::lookup_host((request.domain.as_str(), 443)),
    )
    .await;
    let addresses = match addresses {
        Ok(Ok(addrs)) => addrs.collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    checks.push(result(
        "System DNS",
        &request.domain,
        if addresses.is_empty() { "error" } else { "ok" },
        if addresses.is_empty() {
            "DNS Resolution Failed".into()
        } else {
            addresses
                .iter()
                .map(|a| a.ip().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        },
        start,
    ));
    let node_addresses = tokio::time::timeout(
        Duration::from_secs(4),
        tokio::net::lookup_host((node.host.as_str(), node.port)),
    )
    .await;
    let node_ips = match node_addresses {
        Ok(Ok(items)) => items
            .map(|a| a.ip())
            .collect::<std::collections::HashSet<_>>(),
        _ => std::collections::HashSet::new(),
    };
    let matches = addresses.iter().any(|a| node_ips.contains(&a.ip()));
    checks.push(result("Domain / Node IP comparison",&request.domain,if matches{"ok"}else{"info"},if matches{"At least one domain address matches the SSH Node address.".into()}else{"Domain and SSH Node addresses differ or are unavailable. A CDN, proxy, NAT or separate frontend can make this normal; check the HTTP/CDN report before treating it as an error.".into()},Instant::now()));
    for server in ["1.1.1.1", "8.8.8.8", "9.9.9.9"] {
        let mut join = tokio::task::JoinSet::new();
        for (kind, label) in [
            (1, "A"),
            (28, "AAAA"),
            (5, "CNAME"),
            (16, "TXT"),
            (2, "NS"),
            (257, "CAA"),
        ] {
            let domain = request.domain.clone();
            join.spawn(async move {
                let start = Instant::now();
                match dns_query(&domain, server, kind).await {
                    Ok(value) => result(
                        &format!("DNS {label} via {server}"),
                        &domain,
                        "ok",
                        value,
                        start,
                    ),
                    Err(e) => result(
                        &format!("DNS {label} via {server}"),
                        &domain,
                        "error",
                        e,
                        start,
                    ),
                }
            });
            if join.len() >= 4 {
                if let Some(Ok(check)) = join.join_next().await {
                    checks.push(check);
                }
            }
        }
        while let Some(check) = join.join_next().await {
            if let Ok(check) = check {
                checks.push(check);
            }
        }
    }
    let answers = checks
        .iter()
        .filter(|c| c.check.starts_with("DNS A via") && c.status == "ok")
        .map(|c| c.detail.clone())
        .collect::<std::collections::HashSet<_>>();
    checks.push(result("DNS resolver comparison",&request.domain,if answers.len()>1{"warning"}else{"info"},if answers.len()>1{"Recursive resolvers returned different A answers. This can be TTL/propagation or geographic/CDN balancing; it does not by itself prove a DNS fault.".into()}else{"Compared Cloudflare, Google and Quad9 recursive resolvers. This samples those resolvers, not all authoritative servers worldwide.".into()},Instant::now()));
    checks.push(http_check(&request.domain, "http", None, "HTTP / redirects").await);
    checks.push(http_check(&request.domain, "https", None, "HTTPS / redirects").await);
    for ipv6 in [false, true] {
        let addrs = addresses
            .iter()
            .filter(|a| a.is_ipv6() == ipv6)
            .copied()
            .collect::<Vec<_>>();
        if addrs.is_empty() {
            checks.push(result(
                if ipv6 { "IPv6 HTTPS" } else { "IPv4 HTTPS" },
                &request.domain,
                "unavailable",
                "No address published for this family; this is not necessarily a domain failure."
                    .into(),
                Instant::now(),
            ));
        } else {
            checks.push(
                http_check(
                    &request.domain,
                    "https",
                    Some(addrs.clone()),
                    if ipv6 { "IPv6 HTTPS" } else { "IPv4 HTTPS" },
                )
                .await,
            );
            for tls12 in [false, true] {
                checks.push(tls_check(&request.domain, addrs[0], tls12).await);
            }
        }
    }
    if !request.upstreams.is_empty() {
        let form = crate::caddy_parser::DomainInput {
            domains: vec![request.domain.clone()],
            upstreams: request.upstreams.clone(),
            ssl: "auto".into(),
            certificate: None,
            private_key: None,
            compression: false,
            access_log: false,
        };
        crate::caddy_parser::render_domain(&form)?;
        let remote = Remote::open(&state, &node).await?;
        for upstream in request.upstreams {
            let start = Instant::now();
            let url = if upstream.contains("://") {
                upstream.clone()
            } else {
                format!("http://{upstream}")
            };
            let out=remote.shell(&format!("curl --noproxy '*' --silent --show-error --max-time 8 --output /dev/null --write-out 'HTTP %{{http_code}} · %{{time_total}} seconds' -- {}\n",q(&url))).await;
            checks.push(match out {
                Ok(o) => result(
                    "Backend from VPS",
                    &url,
                    if o.exit != 0 {
                        "error"
                    } else if o.stdout.starts_with("HTTP 2") || o.stdout.starts_with("HTTP 3") {
                        "ok"
                    } else {
                        "warning"
                    },
                    format!("{} {}", o.stdout, o.stderr),
                    start,
                ),
                Err(e) => result("Backend from VPS", &url, "error", e.message, start),
            });
        }
    }
    state.log(
        Some(&node),
        "domain.health",
        "INFO",
        "DNS/HTTP/HTTPS/TLS and requested backend checks completed; see detailed current report.",
    )?;
    Ok(checks)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dns_parser_rejects_loops_and_mismatched_ids() {
        let mut packet = vec![
            1, 2, 0x81, 0x80, 0, 1, 0, 0, 0, 0, 0, 0, 0xc0, 12, 0, 1, 0, 1,
        ];
        assert!(parse_dns(&packet, [1, 2], 1).is_err());
        packet[0] = 9;
        assert!(parse_dns(&packet, [1, 2], 1).is_err());
    }
    #[test]
    fn dns_parser_reads_a_record() {
        let packet = vec![
            1, 2, 0x81, 0x80, 0, 0, 0, 1, 0, 0, 0, 0, 1, b'a', 0, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4,
            127, 0, 0, 1,
        ];
        assert_eq!(parse_dns(&packet, [1, 2], 1).unwrap(), "a: 127.0.0.1");
    }
}
