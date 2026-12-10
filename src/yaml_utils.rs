use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::engine::general_purpose::{STANDARD as B64, URL_SAFE, URL_SAFE_NO_PAD};
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use url::Url;

const INCY_KEY_B64: &str = "9tQOoMioiZ18aC0Jug1BZd/is91F5rs+JcsjPPAMJGI=";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProxyNode {
    pub name: String,
    #[serde(rename = "type")]
    pub proxy_type: String,
    pub server: String,
    pub port: u16,
    #[serde(default)]
    pub uuid: String,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub cipher: String,
    #[serde(default)]
    pub network: String,
    #[serde(default)]
    pub tls: bool,
    #[serde(default)]
    pub udp: bool,
    #[serde(default)]
    pub flow: String,
    #[serde(default)]
    pub servername: String,
    #[serde(default)]
    pub client_fingerprint: String,
    #[serde(default)]
    pub skip_cert_verify: bool,
    #[serde(default)]
    pub reality_public_key: String,
    #[serde(default)]
    pub reality_short_id: String,
    #[serde(default)]
    pub ws_path: String,
    #[serde(default)]
    pub ws_host: String,
    #[serde(default)]
    pub grpc_service_name: String,
    #[serde(default)]
    pub alter_id: u16,
    #[serde(default)]
    pub alpn: Vec<String>,
    #[serde(default)]
    pub sni: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderOptions {
    #[serde(default)]
    pub device_name: String,
    #[serde(default)]
    pub hwid: String,
    #[serde(default)]
    pub client_preset: String,
    #[serde(default)]
    pub user_agent: String,
    #[serde(default)]
    pub device_os: String,
    #[serde(default)]
    pub ver_os: String,
    #[serde(default)]
    pub device_model: String,
    #[serde(default)]
    pub headers: HashMap<String, String>,
    #[serde(default = "def_group_type")]
    pub group_type: String,
    #[serde(default = "def_group_url")]
    pub group_url: String,
    #[serde(default = "def_300")]
    pub group_interval: u32,
    #[serde(default = "def_50")]
    pub group_tolerance: u32,
    #[serde(default = "def_strategy")]
    pub group_strategy: String,
    #[serde(default = "def_true")]
    pub group_lazy: bool,
    #[serde(default)]
    pub group_expected_status: String,
}

fn def_group_type() -> String {
    "url-test".to_string()
}
fn def_group_url() -> String {
    "http://www.gstatic.com/generate_204".to_string()
}
fn def_300() -> u32 {
    300
}
fn def_50() -> u32 {
    50
}
fn def_strategy() -> String {
    "consistent-hashing".to_string()
}
fn def_true() -> bool {
    true
}

impl Default for ProviderOptions {
    fn default() -> Self {
        Self {
            device_name: String::new(),
            hwid: String::new(),
            client_preset: String::new(),
            user_agent: String::new(),
            device_os: String::new(),
            ver_os: String::new(),
            device_model: String::new(),
            headers: HashMap::new(),
            group_type: def_group_type(),
            group_url: def_group_url(),
            group_interval: 300,
            group_tolerance: 50,
            group_strategy: def_strategy(),
            group_lazy: true,
            group_expected_status: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderConfigEntry {
    pub name: String,
    pub url: String,
    pub path: String,
    pub interval: u32,
    pub device_name: String,
    pub hwid: String,
    pub user_agent: String,
    pub device_os: String,
    pub ver_os: String,
    pub device_model: String,
    pub client_preset: String,
    pub headers: HashMap<String, String>,
    pub group_type: String,
    pub group_url: String,
    pub group_interval: u32,
    pub group_tolerance: u32,
    pub group_strategy: String,
    pub group_lazy: bool,
    pub group_expected_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DynamicRule {
    #[serde(rename = "type")]
    pub rule_type: String,
    pub value: String,
    pub target: String,
    #[serde(default)]
    pub no_resolve: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AllRuleEntry {
    #[serde(rename = "type")]
    pub rule_type: String,
    pub value: String,
    pub target: String,
    pub no_resolve: bool,
    pub dynamic: bool,
    pub line_index: usize,
    pub original_line: String,
}

pub fn decode_b64_flexible(raw: &str) -> Option<Vec<u8>> {
    let clean = raw.trim().replace('-', "+").replace('_', "/");
    let mut padded = clean;
    while padded.len() % 4 != 0 {
        padded.push('=');
    }
    B64.decode(padded.as_bytes())
        .or_else(|_| URL_SAFE.decode(raw.trim()))
        .or_else(|_| URL_SAFE_NO_PAD.decode(raw.trim()))
        .ok()
}

pub fn decrypt_incy_link(link: &str) -> Option<Value> {
    let clean = link.trim();
    let prefix = "incy://crypt1/";
    let b64_part = clean.strip_prefix(prefix)?;
    let buf = decode_b64_flexible(b64_part)?;
    if buf.len() < 28 {
        return None;
    }
    let key_bytes = B64.decode(INCY_KEY_B64.as_bytes()).ok()?;
    let cipher = Aes256Gcm::new_from_slice(&key_bytes).ok()?;
    let nonce = Nonce::from_slice(&buf[..12]);
    let plaintext = cipher.decrypt(nonce, &buf[12..]).ok()?;
    serde_json::from_slice(&plaintext).ok()
}

pub fn normalize_subscription_url(url: &str, local_port: u16) -> String {
    let mut clean = url.trim().to_string();
    if clean.starts_with("incy://crypt1/") {
        if let Some(v) = decrypt_incy_link(&clean) {
            if let Some(u) = v.get("url").and_then(|x| x.as_str()) {
                return u.to_string();
            }
        }
    }
    if clean.starts_with("happ://") || clean.starts_with("v2raytun://") {
        return format!("https://happy-decoder.cc/p/mihomo/{}", clean);
    }
    if clean.contains("github.com") || clean.contains("raw.githubusercontent.com") {
        clean = clean
            .replace("https://github.com/", "https://raw.githubusercontent.com/")
            .replace("/raw/refs/heads/", "/")
            .replace("/raw/main/", "/main/")
            .replace("/raw/master/", "/master/")
            .replace("/refs/heads/", "/");
    }
    if clean.ends_with(".txt") || clean.contains("/githubmirror/") {
        return format!(
            "http://127.0.0.1:{}/api/sub_cleaner?url={}",
            local_port,
            urlencoding::encode(&clean)
        );
    }
    clean
}

pub fn parse_proxy_uri(raw: &str) -> Option<ProxyNode> {
    let uri = raw.trim();
    if uri.is_empty() || uri.starts_with('#') {
        return None;
    }

    if let Some(b64_part) = uri.strip_prefix("vmess://") {
        let decoded = decode_b64_flexible(b64_part.split('#').next().unwrap_or(b64_part))?;
        let v: Value = serde_json::from_slice(&decoded).ok()?;
        let server = v.get("add")?.as_str()?.to_string();
        let port = match v.get("port") {
            Some(Value::Number(n)) => n.as_u64()? as u16,
            Some(Value::String(s)) => s.parse::<u16>().ok()?,
            _ => return None,
        };
        let uuid = v.get("id")?.as_str()?.to_string();
        let name = v
            .get("ps")
            .and_then(|x| x.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(&server)
            .to_string();
        let tls = v.get("tls").and_then(|x| x.as_str()).unwrap_or("") == "tls";
        let network = v
            .get("net")
            .and_then(|x| x.as_str())
            .unwrap_or("tcp")
            .to_string();
        return Some(ProxyNode {
            name,
            proxy_type: "vmess".to_string(),
            server,
            port,
            uuid,
            network,
            tls,
            udp: true,
            servername: v
                .get("sni")
                .or_else(|| v.get("host"))
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string(),
            ws_path: v.get("path").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            ws_host: v.get("host").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            alter_id: v
                .get("aid")
                .and_then(|x| x.as_u64())
                .unwrap_or(0) as u16,
            cipher: "auto".to_string(),
            ..Default::default()
        });
    }

    if let Some(rest) = uri.strip_prefix("ss://") {
        let (main_part, frag_part) = match rest.split_once('#') {
            Some((m, f)) => (m, Some(f)),
            None => (rest, None),
        };
        if !main_part.contains('@') {
            let clean_b64 = main_part.split('?').next().unwrap_or(main_part);
            if let Some(dec) = decode_b64_flexible(clean_b64).and_then(|b| String::from_utf8(b).ok()) {
                if let Some((creds, host_port)) = dec.rsplit_once('@') {
                    if let (Some((cipher, password)), Some((server, port_s))) =
                        (creds.split_once(':'), host_port.rsplit_once(':'))
                    {
                        if let Ok(port) = port_s.parse::<u16>() {
                            let name = frag_part
                                .map(|f| {
                                    urlencoding::decode(f)
                                        .map(|c| c.into_owned())
                                        .unwrap_or_else(|_| f.to_string())
                                })
                                .filter(|s| !s.is_empty())
                                .unwrap_or_else(|| server.to_string());
                            return Some(ProxyNode {
                                name,
                                proxy_type: "ss".to_string(),
                                server: server.to_string(),
                                port,
                                cipher: cipher.to_string(),
                                password: password.to_string(),
                                udp: true,
                                ..Default::default()
                            });
                        }
                    }
                }
            }
        }
    }

    let parsed = Url::parse(uri).ok()?;
    let scheme = parsed.scheme().to_lowercase();
    let tag = parsed
        .fragment()
        .map(|f| urlencoding::decode(f).map(|c| c.into_owned()).unwrap_or_else(|_| f.to_string()))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("{}-{}", scheme, parsed.host_str().unwrap_or("node")));

    let params: HashMap<String, String> = parsed
        .query_pairs()
        .map(|(k, v)| (k.to_lowercase(), v.into_owned()))
        .collect();

    let server = parsed.host_str()?.trim_matches(|c| c == '[' || c == ']').to_string();

    match scheme.as_str() {
        "vless" => {
            let port = parsed.port().unwrap_or(443);
            let uuid = urlencoding::decode(parsed.username())
                .map(|c| c.into_owned())
                .unwrap_or_else(|_| parsed.username().to_string());
            let security = params.get("security").map(|s| s.to_lowercase()).unwrap_or_default();
            let tls = security == "tls" || security == "reality";
            let network = params.get("type").cloned().unwrap_or_else(|| "tcp".to_string());
            Some(ProxyNode {
                name: tag,
                proxy_type: "vless".to_string(),
                server,
                port,
                uuid,
                network,
                tls,
                udp: true,
                flow: params.get("flow").cloned().unwrap_or_default(),
                servername: params.get("sni").cloned().unwrap_or_default(),
                client_fingerprint: params
                    .get("fp")
                    .cloned()
                    .unwrap_or_else(|| "chrome".to_string()),
                skip_cert_verify: params.get("allowinsecure").map(|v| v == "1" || v == "true").unwrap_or(false),
                reality_public_key: params.get("pbk").cloned().unwrap_or_default(),
                reality_short_id: params.get("sid").cloned().unwrap_or_default(),
                ws_path: params.get("path").cloned().unwrap_or_default(),
                ws_host: params.get("host").cloned().unwrap_or_default(),
                grpc_service_name: params
                    .get("servicename")
                    .or_else(|| params.get("serviceName"))
                    .cloned()
                    .unwrap_or_default(),
                ..Default::default()
            })
        }
        "trojan" => {
            let port = parsed.port().unwrap_or(443);
            let password = urlencoding::decode(parsed.username())
                .map(|c| c.into_owned())
                .unwrap_or_else(|_| parsed.username().to_string());
            let security = params.get("security").map(|s| s.to_lowercase()).unwrap_or_else(|| "tls".to_string());
            Some(ProxyNode {
                name: tag,
                proxy_type: "trojan".to_string(),
                server,
                port,
                password,
                network: params.get("type").cloned().unwrap_or_else(|| "tcp".to_string()),
                tls: security != "none",
                udp: true,
                sni: params.get("sni").cloned().unwrap_or_default(),
                servername: params.get("sni").cloned().unwrap_or_default(),
                client_fingerprint: params.get("fp").cloned().unwrap_or_default(),
                skip_cert_verify: params.get("allowinsecure").map(|v| v == "1" || v == "true").unwrap_or(false),
                ws_path: params.get("path").cloned().unwrap_or_default(),
                ws_host: params.get("host").cloned().unwrap_or_default(),
                grpc_service_name: params.get("servicename").cloned().unwrap_or_default(),
                ..Default::default()
            })
        }
        "ss" => {
            let port = parsed.port().unwrap_or(8388);
            let user_raw = urlencoding::decode(parsed.username())
                .map(|c| c.into_owned())
                .unwrap_or_else(|_| parsed.username().to_string());
            let (cipher, password) = if let Some(pass) = parsed.password() {
                let pass_dec = urlencoding::decode(pass)
                    .map(|c| c.into_owned())
                    .unwrap_or_else(|_| pass.to_string());
                (user_raw, pass_dec)
            } else {
                let decoded_bytes = decode_b64_flexible(&user_raw)?;
                let decoded = String::from_utf8(decoded_bytes).ok()?;
                let (c, p) = decoded.split_once(':')?;
                (c.to_string(), p.to_string())
            };
            Some(ProxyNode {
                name: tag,
                proxy_type: "ss".to_string(),
                server,
                port,
                cipher,
                password,
                udp: true,
                ..Default::default()
            })
        }
        "hysteria2" | "hy2" => {
            let port = parsed.port().unwrap_or(443);
            let password = urlencoding::decode(parsed.username())
                .map(|c| c.into_owned())
                .unwrap_or_else(|_| parsed.username().to_string());
            Some(ProxyNode {
                name: tag,
                proxy_type: "hysteria2".to_string(),
                server,
                port,
                password,
                tls: true,
                udp: true,
                sni: params.get("sni").cloned().unwrap_or_default(),
                skip_cert_verify: params.get("insecure").map(|v| v == "1" || v == "true").unwrap_or(false),
                ..Default::default()
            })
        }
        "tuic" => {
            let port = parsed.port().unwrap_or(443);
            Some(ProxyNode {
                name: tag,
                proxy_type: "tuic".to_string(),
                server,
                port,
                uuid: parsed.username().to_string(),
                password: parsed.password().unwrap_or("").to_string(),
                tls: true,
                udp: true,
                sni: params.get("sni").cloned().unwrap_or_default(),
                skip_cert_verify: params.get("allow_insecure").map(|v| v == "1" || v == "true").unwrap_or(false),
                ..Default::default()
            })
        }
        _ => None,
    }
}

pub fn parse_v2ray_or_singbox_json(text: &str) -> Vec<ProxyNode> {
    let trimmed = text.trim();
    if !trimmed.starts_with('{') && !trimmed.starts_with('[') {
        return Vec::new();
    }
    let Ok(val) = serde_json::from_str::<Value>(trimmed) else {
        return Vec::new();
    };
    let mut nodes = Vec::new();

    if let Some(arr) = val.as_array() {
        for item in arr {
            if let Some(n) = parse_json_config_object(item) {
                nodes.push(n);
            }
        }
    } else if let Some(outbounds) = val.get("outbounds").and_then(|v| v.as_array()) {
        for ob in outbounds {
            if let Some(n) = parse_singbox_or_xray_outbound(ob) {
                nodes.push(n);
            }
        }
    } else if let Some(n) = parse_json_config_object(&val) {
        nodes.push(n);
    }

    nodes
}

fn parse_json_config_object(obj: &Value) -> Option<ProxyNode> {
    let outbounds = obj.get("outbounds")?.as_array()?;
    for ob in outbounds {
        if let Some(n) = parse_singbox_or_xray_outbound(ob) {
            return Some(n);
        }
    }
    None
}

fn parse_singbox_or_xray_outbound(ob: &Value) -> Option<ProxyNode> {
    let proto = ob
        .get("protocol")
        .or_else(|| ob.get("type"))
        .and_then(|v| v.as_str())?
        .to_lowercase();

    if ["freedom", "blackhole", "dns", "loopback", "direct", "block", "selector", "urltest"]
        .contains(&proto.as_str())
    {
        return None;
    }

    // Sing-box style (has server/server_port directly)
    if let Some(server) = ob.get("server").and_then(|v| v.as_str()) {
        let port = ob.get("server_port").and_then(|v| v.as_u64()).unwrap_or(443) as u16;
        let name = ob
            .get("tag")
            .and_then(|v| v.as_str())
            .unwrap_or(server)
            .to_string();
        let tls_obj = ob.get("tls");
        let tls = tls_obj
            .and_then(|t| t.get("enabled"))
            .and_then(|e| e.as_bool())
            .unwrap_or(false);
        let sni = tls_obj
            .and_then(|t| t.get("server_name"))
            .and_then(|s| s.as_str())
            .unwrap_or("")
            .to_string();
        let reality_pbk = tls_obj
            .and_then(|t| t.get("reality"))
            .and_then(|r| r.get("public_key"))
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let reality_sid = tls_obj
            .and_then(|t| t.get("reality"))
            .and_then(|r| r.get("short_id"))
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let uuid = ob.get("uuid").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let password = ob.get("password").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let cipher = ob.get("method").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let flow = ob.get("flow").and_then(|v| v.as_str()).unwrap_or("").to_string();

        return Some(ProxyNode {
            name,
            proxy_type: if proto == "shadowsocks" { "ss".to_string() } else { proto },
            server: server.to_string(),
            port,
            uuid,
            password,
            cipher,
            network: "tcp".to_string(),
            tls,
            udp: true,
            flow,
            servername: sni,
            reality_public_key: reality_pbk,
            reality_short_id: reality_sid,
            ..Default::default()
        });
    }

    // Xray / V2Ray style
    let settings = ob.get("settings")?;
    let name = ob
        .get("tag")
        .and_then(|v| v.as_str())
        .unwrap_or("Proxy")
        .to_string();

    if proto == "vless" || proto == "vmess" {
        let vnext = settings.get("vnext")?.as_array()?.first()?;
        let server = vnext.get("address")?.as_str()?.to_string();
        let port = vnext.get("port")?.as_u64()? as u16;
        let user = vnext.get("users")?.as_array()?.first()?;
        let uuid = user.get("id")?.as_str()?.to_string();
        let flow = user.get("flow").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let ss = ob.get("streamSettings");
        let network = ss
            .and_then(|s| s.get("network"))
            .and_then(|v| v.as_str())
            .unwrap_or("tcp")
            .to_string();
        let sec = ss
            .and_then(|s| s.get("security"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let tls = sec == "tls" || sec == "reality";
        let reality = ss.and_then(|s| s.get("realitySettings"));
        let tls_s = ss.and_then(|s| s.get("tlsSettings"));
        let sni = reality
            .or(tls_s)
            .and_then(|r| r.get("serverName"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let pbk = reality
            .and_then(|r| r.get("publicKey"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let sid = reality
            .and_then(|r| r.get("shortId"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        return Some(ProxyNode {
            name,
            proxy_type: proto,
            server,
            port,
            uuid,
            network,
            tls,
            udp: true,
            flow,
            servername: sni,
            reality_public_key: pbk,
            reality_short_id: sid,
            cipher: "auto".to_string(),
            ..Default::default()
        });
    }

    None
}

pub fn serialize_proxy_to_yaml(p: &ProxyNode) -> String {
    let safe_name = p.name.replace('"', "\\\"");
    let mut lines = vec![
        format!("  - name: \"{}\"", safe_name),
        format!("    type: {}", p.proxy_type),
        format!("    server: {}", p.server),
        format!("    port: {}", p.port),
    ];

    if p.proxy_type == "vless" || p.proxy_type == "vmess" || p.proxy_type == "tuic" {
        if !p.uuid.is_empty() {
            lines.push(format!("    uuid: {}", p.uuid));
        }
    }
    if !p.password.is_empty() {
        lines.push(format!("    password: \"{}\"", p.password.replace('"', "\\\"")));
    }
    if !p.cipher.is_empty() {
        lines.push(format!("    cipher: {}", p.cipher));
    }
    if p.proxy_type == "vmess" {
        lines.push(format!("    alterId: {}", p.alter_id));
    }
    if !p.network.is_empty() {
        lines.push(format!("    network: {}", p.network));
    }
    if p.tls {
        lines.push("    tls: true".to_string());
    }
    if p.udp {
        lines.push("    udp: true".to_string());
    }
    if !p.flow.is_empty() {
        lines.push(format!("    flow: {}", p.flow));
    }
    if !p.servername.is_empty() {
        lines.push(format!("    servername: {}", p.servername));
    } else if !p.sni.is_empty() {
        lines.push(format!("    sni: {}", p.sni));
    }
    if !p.client_fingerprint.is_empty() {
        lines.push(format!("    client-fingerprint: {}", p.client_fingerprint));
    }
    if p.skip_cert_verify {
        lines.push("    skip-cert-verify: true".to_string());
    }
    if !p.reality_public_key.is_empty() {
        lines.push("    reality-opts:".to_string());
        lines.push(format!("      public-key: {}", p.reality_public_key));
        if !p.reality_short_id.is_empty() {
            lines.push(format!("      short-id: {}", p.reality_short_id));
        }
    }
    if p.network == "ws" && (!p.ws_path.is_empty() || !p.ws_host.is_empty()) {
        lines.push("    ws-opts:".to_string());
        if !p.ws_path.is_empty() {
            lines.push(format!("      path: {}", p.ws_path));
        }
        if !p.ws_host.is_empty() {
            lines.push("      headers:".to_string());
            lines.push(format!("        Host: {}", p.ws_host));
        }
    }
    if p.network == "grpc" && !p.grpc_service_name.is_empty() {
        lines.push("    grpc-opts:".to_string());
        lines.push(format!("      grpc-service-name: {}", p.grpc_service_name));
    }

    lines.join("\n")
}

pub fn serialize_proxy_to_uri(p: &ProxyNode) -> String {
    let encoded_name = urlencoding::encode(&p.name);
    match p.proxy_type.as_str() {
        "vless" => {
            let net = if p.network.is_empty() { "tcp" } else { &p.network };
            let mut uri = format!("vless://{}@{}:{}?type={}", p.uuid, p.server, p.port, net);
            if p.tls {
                if !p.reality_public_key.is_empty() {
                    uri.push_str(&format!(
                        "&security=reality&pbk={}&sid={}",
                        p.reality_public_key, p.reality_short_id
                    ));
                } else {
                    uri.push_str("&security=tls");
                }
            }
            if !p.flow.is_empty() {
                uri.push_str(&format!("&flow={}", p.flow));
            }
            if !p.servername.is_empty() {
                uri.push_str(&format!("&sni={}", p.servername));
            }
            if !p.client_fingerprint.is_empty() {
                uri.push_str(&format!("&fp={}", p.client_fingerprint));
            }
            uri.push('#');
            uri.push_str(&encoded_name);
            uri
        }
        "ss" => {
            let userinfo = B64.encode(format!("{}:{}", p.cipher, p.password).as_bytes());
            format!("ss://{}@{}:{}#{}", userinfo, p.server, p.port, encoded_name)
        }
        "trojan" => {
            let sec = if p.tls { "tls" } else { "none" };
            format!(
                "trojan://{}@{}:{}?security={}#{}",
                p.password, p.server, p.port, sec, encoded_name
            )
        }
        _ => String::new(),
    }
}

pub fn extract_proxies_from_yaml(yaml_text: &str) -> Vec<ProxyNode> {
    let mut nodes = Vec::new();
    let mut in_proxies = false;
    let mut current: Option<ProxyNode> = None;
    let mut sub = "";

    for line in yaml_text.lines() {
        let trimmed = line.trim();
        if trimmed == "proxies:" {
            in_proxies = true;
            continue;
        }
        if !in_proxies {
            continue;
        }
        if !line.is_empty() && !line.starts_with(' ') && !line.starts_with('-') && !trimmed.starts_with('#') {
            break;
        }
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.starts_with("- name:") || (line.starts_with("  -") && line.contains("name:")) {
            if let Some(c) = current.take() {
                if !c.name.is_empty() && !c.server.is_empty() {
                    nodes.push(c);
                }
            }
            let mut node = ProxyNode {
                udp: true,
                ..Default::default()
            };
            if let Some((_, v)) = trimmed.split_once("name:") {
                node.name = unquote_scalar(v);
            }
            current = Some(node);
            sub = "";
            continue;
        }
        let Some(ref mut node) = current else { continue };
        let indent = line.chars().take_while(|c| *c == ' ').count();
        if indent == 4 {
            sub = "";
            if let Some((k, v)) = trimmed.split_once(':') {
                let key = k.trim();
                let val = unquote_scalar(v);
                match key {
                    "type" => node.proxy_type = val,
                    "server" => node.server = val,
                    "port" => node.port = val.parse().unwrap_or(0),
                    "uuid" => node.uuid = val,
                    "password" => node.password = val,
                    "cipher" => node.cipher = val,
                    "network" => node.network = val,
                    "tls" => node.tls = val == "true",
                    "udp" => node.udp = val == "true",
                    "flow" => node.flow = val,
                    "servername" => node.servername = val,
                    "sni" => node.sni = val,
                    "client-fingerprint" => node.client_fingerprint = val,
                    "skip-cert-verify" => node.skip_cert_verify = val == "true",
                    "reality-opts" => sub = "reality",
                    "ws-opts" => sub = "ws",
                    "grpc-opts" => sub = "grpc",
                    _ => {}
                }
            }
        } else if indent >= 6 {
            if let Some((k, v)) = trimmed.split_once(':') {
                let key = k.trim();
                let val = unquote_scalar(v);
                match (sub, key) {
                    ("reality", "public-key") => node.reality_public_key = val,
                    ("reality", "short-id") => node.reality_short_id = val,
                    ("ws", "path") => node.ws_path = val,
                    ("ws", "Host") => node.ws_host = val,
                    ("grpc", "grpc-service-name") => node.grpc_service_name = val,
                    _ => {}
                }
            }
        }
    }
    if let Some(c) = current {
        if !c.name.is_empty() && !c.server.is_empty() {
            nodes.push(c);
        }
    }
    nodes
}

pub fn inject_proxy_into_config(lines: &mut Vec<String>, proxy_yaml: &str) {
    let insert_lines: Vec<String> = proxy_yaml.lines().map(|l| l.to_string()).collect();
    if let Some(idx) = lines.iter().position(|l| l.trim() == "proxies:") {
        let mut insert_at = idx + 1;
        while insert_at < lines.len() {
            let l = &lines[insert_at];
            let t = l.trim();
            if !l.is_empty() && !l.starts_with(' ') && !l.starts_with('-') && !t.starts_with('#') {
                break;
            }
            insert_at += 1;
        }
        lines.splice(insert_at..insert_at, insert_lines);
    } else {
        let idx = lines
            .iter()
            .position(|l| l.trim().starts_with("proxy-groups:"))
            .unwrap_or(lines.len());
        let mut block = vec!["proxies:".to_string()];
        block.extend(insert_lines);
        block.push(String::new());
        lines.splice(idx..idx, block);
    }
}

pub fn inject_proxy_into_group(lines: &mut Vec<String>, group_name: &str, proxy_name: &str) {
    let mut in_groups = false;
    let mut in_target = false;
    let mut in_proxies_list = false;
    let mut insert_idx = None;
    let mut found_proxies_key = false;

    for i in 0..lines.len() {
        let line = &lines[i];
        let t = line.trim();
        if t == "proxy-groups:" {
            in_groups = true;
            continue;
        }
        if !in_groups {
            continue;
        }
        if !line.is_empty() && !line.starts_with(' ') && !line.starts_with('-') && !t.starts_with('#') {
            break;
        }
        if t.starts_with("- name:") {
            if in_target {
                insert_idx = Some(i);
                break;
            }
            let gname = unquote_scalar(t.trim_start_matches("- name:"));
            if gname == group_name {
                in_target = true;
            }
            continue;
        }
        if in_target {
            if t == "proxies:" {
                in_proxies_list = true;
                found_proxies_key = true;
                continue;
            }
            if in_proxies_list {
                if t.starts_with('-') {
                    let existing = unquote_scalar(t.trim_start_matches('-'));
                    if existing == proxy_name {
                        return;
                    }
                } else if t.contains(':') && !t.is_empty() {
                    insert_idx = Some(i);
                    break;
                }
            }
        }
    }

    if in_target {
        let entry = format!("      - \"{}\"", proxy_name.replace('"', "\\\""));
        if found_proxies_key {
            let at = insert_idx.unwrap_or(lines.len());
            lines.insert(at, entry);
        } else {
            let at = insert_idx.unwrap_or(lines.len());
            lines.splice(at..at, ["    proxies:".to_string(), entry]);
        }
    }
}

pub fn get_global_groups_from_config(yaml_text: &str) -> Vec<String> {
    let mut in_global = false;
    let mut in_proxies = false;
    let mut out = Vec::new();
    for line in yaml_text.lines() {
        let t = line.trim();
        if in_global && t.starts_with("- name:") && !t.contains("GLOBAL") {
            break;
        }
        if t.replace(['\'', '"'], "") == "- name: GLOBAL" {
            in_global = true;
            continue;
        }
        if in_global {
            if t.starts_with("proxies:") {
                in_proxies = true;
                continue;
            }
            if in_proxies {
                if let Some(rest) = t.strip_prefix('-') {
                    let g = unquote_scalar(rest);
                    if !g.is_empty() && g != "GLOBAL" {
                        out.push(g);
                    }
                } else if t.contains(':') && !t.is_empty() {
                    in_proxies = false;
                }
            }
        }
    }
    out
}

pub fn get_all_groups_from_config(yaml_text: &str) -> Vec<String> {
    let mut in_groups = false;
    let mut out = Vec::new();
    for line in yaml_text.lines() {
        let t = line.trim();
        if t == "proxy-groups:" {
            in_groups = true;
            continue;
        }
        if in_groups {
            if !line.is_empty() && !line.starts_with(' ') && !line.starts_with('-') && !t.starts_with('#') {
                break;
            }
            if let Some(rest) = t.strip_prefix("- name:") {
                let g = unquote_scalar(rest);
                if !g.is_empty() && g != "GLOBAL" && !out.contains(&g) {
                    out.push(g);
                }
            }
        }
    }
    out
}

pub fn get_group_card_name_for_provider(provider_name: &str) -> String {
    format!("⚡ {}", provider_name)
}

pub fn get_proxy_providers_from_config(yaml_text: &str) -> Vec<ProviderConfigEntry> {
    let lines: Vec<&str> = yaml_text.lines().collect();
    let mut in_pp = false;
    let mut in_headers = false;
    let mut in_hc = false;
    let mut current: Option<ProviderConfigEntry> = None;
    let mut list: Vec<ProviderConfigEntry> = Vec::new();

    for line in &lines {
        let t = line.trim();
        if t == "proxy-providers:" {
            in_pp = true;
            continue;
        }
        if !in_pp {
            continue;
        }
        if !line.is_empty() && !line.starts_with(' ') && !t.starts_with('#') {
            break;
        }
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let indent = line.chars().take_while(|c| *c == ' ').count();
        if indent == 2 && t.ends_with(':') {
            if let Some(c) = current.take() {
                list.push(c);
            }
            let name = t.trim_end_matches(':').trim().to_string();
            let slug = sanitize_slug(&name);
            current = Some(ProviderConfigEntry {
                path: format!("./proxy_providers/{}.yaml", slug),
                name,
                url: String::new(),
                interval: 3600,
                device_name: String::new(),
                hwid: String::new(),
                user_agent: String::new(),
                device_os: String::new(),
                ver_os: String::new(),
                device_model: String::new(),
                client_preset: String::new(),
                headers: HashMap::new(),
                group_type: "url-test".to_string(),
                group_url: "http://www.gstatic.com/generate_204".to_string(),
                group_interval: 300,
                group_tolerance: 50,
                group_strategy: "consistent-hashing".to_string(),
                group_lazy: true,
                group_expected_status: String::new(),
            });
            in_headers = false;
            in_hc = false;
            continue;
        }
        let Some(ref mut prov) = current else { continue };
        if indent == 4 {
            in_headers = false;
            in_hc = false;
            if let Some((k, v)) = t.split_once(':') {
                let key = k.trim();
                let val = unquote_scalar(v);
                match key {
                    "url" => prov.url = val,
                    "path" => prov.path = val,
                    "interval" => prov.interval = val.parse().unwrap_or(3600),
                    "header" => in_headers = true,
                    "health-check" => in_hc = true,
                    _ => {}
                }
            }
        } else if indent >= 6 {
            if in_headers {
                if let Some((k, v)) = t.split_once(':') {
                    let hk = k.trim();
                    let hv = unquote_scalar(v);
                    match hk.to_lowercase().as_str() {
                        "user-agent" => prov.user_agent = hv.clone(),
                        "x-hwid" => prov.hwid = hv.clone(),
                        "x-device-os" => prov.device_os = hv.clone(),
                        "x-ver-os" => prov.ver_os = hv.clone(),
                        "x-device-model" => prov.device_model = hv.clone(),
                        "device-name" => prov.device_name = hv.clone(),
                        _ => {
                            prov.headers.insert(hk.to_string(), hv);
                        }
                    }
                }
            } else if in_hc {
                if let Some((k, v)) = t.split_once(':') {
                    let val = unquote_scalar(v);
                    match k.trim() {
                        "url" => prov.group_url = val,
                        "interval" => prov.group_interval = val.parse().unwrap_or(300),
                        "tolerance" => prov.group_tolerance = val.parse().unwrap_or(50),
                        "lazy" => prov.group_lazy = val == "true",
                        "expected-status" => prov.group_expected_status = val,
                        _ => {}
                    }
                }
            }
        }
    }
    if let Some(c) = current {
        list.push(c);
    }

    // Merge group options from proxy-groups if matching card exists
    let group_meta = parse_proxy_groups_meta(yaml_text);
    for prov in &mut list {
        let card = get_group_card_name_for_provider(&prov.name);
        if let Some(gm) = group_meta.get(&card).or_else(|| group_meta.get(&prov.name)) {
            if !gm.group_type.is_empty() {
                prov.group_type = gm.group_type.clone();
            }
            if !gm.url.is_empty() {
                prov.group_url = gm.url.clone();
            }
            if gm.interval > 0 {
                prov.group_interval = gm.interval;
            }
            prov.group_tolerance = gm.tolerance;
            if !gm.strategy.is_empty() {
                prov.group_strategy = gm.strategy.clone();
            }
            prov.group_lazy = gm.lazy;
            if !gm.expected_status.is_empty() {
                prov.group_expected_status = gm.expected_status.clone();
            }
        }
    }
    list
}

#[derive(Default)]
struct GroupMeta {
    group_type: String,
    url: String,
    interval: u32,
    tolerance: u32,
    strategy: String,
    lazy: bool,
    expected_status: String,
}

fn parse_proxy_groups_meta(yaml_text: &str) -> HashMap<String, GroupMeta> {
    let mut map = HashMap::new();
    let mut in_groups = false;
    let mut curr_name = String::new();
    let mut curr = GroupMeta {
        lazy: true,
        tolerance: 50,
        interval: 300,
        ..Default::default()
    };

    for line in yaml_text.lines() {
        let t = line.trim();
        if t == "proxy-groups:" {
            in_groups = true;
            continue;
        }
        if !in_groups {
            continue;
        }
        if !line.is_empty() && !line.starts_with(' ') && !line.starts_with('-') && !t.starts_with('#') {
            break;
        }
        if let Some(rest) = t.strip_prefix("- name:") {
            if !curr_name.is_empty() {
                map.insert(curr_name, curr);
            }
            curr_name = unquote_scalar(rest);
            curr = GroupMeta {
                lazy: true,
                tolerance: 50,
                interval: 300,
                ..Default::default()
            };
        } else if !curr_name.is_empty() {
            if let Some((k, v)) = t.split_once(':') {
                let val = unquote_scalar(v);
                match k.trim() {
                    "type" => curr.group_type = val,
                    "url" => curr.url = val,
                    "interval" => curr.interval = val.parse().unwrap_or(300),
                    "tolerance" => curr.tolerance = val.parse().unwrap_or(50),
                    "strategy" => curr.strategy = val,
                    "lazy" => curr.lazy = val == "true",
                    "expected-status" => curr.expected_status = val,
                    _ => {}
                }
            }
        }
    }
    if !curr_name.is_empty() {
        map.insert(curr_name, curr);
    }
    map
}

fn build_provider_block_lines(
    name: &str,
    url: &str,
    interval: u32,
    opts: &ProviderOptions,
) -> Vec<String> {
    let slug = sanitize_slug(name);
    let mut out = vec![
        format!("  {}:", name),
        "    type: http".to_string(),
        format!("    url: \"{}\"", url),
        format!("    interval: {}", interval),
        format!("    path: ./proxy_providers/{}.yaml", slug),
    ];

    let mut hdrs: Vec<(String, String)> = Vec::new();
    if !opts.user_agent.is_empty() {
        hdrs.push(("User-Agent".to_string(), opts.user_agent.clone()));
    }
    if !opts.hwid.is_empty() {
        hdrs.push(("x-hwid".to_string(), opts.hwid.clone()));
    }
    if !opts.device_os.is_empty() {
        hdrs.push(("x-device-os".to_string(), opts.device_os.clone()));
    }
    if !opts.ver_os.is_empty() {
        hdrs.push(("x-ver-os".to_string(), opts.ver_os.clone()));
    }
    if !opts.device_model.is_empty() {
        hdrs.push(("x-device-model".to_string(), opts.device_model.clone()));
    }
    if !opts.device_name.is_empty() {
        hdrs.push(("Device-Name".to_string(), opts.device_name.clone()));
    }
    for (k, v) in &opts.headers {
        if !k.trim().is_empty() && !v.trim().is_empty() {
            hdrs.push((k.trim().to_string(), v.trim().to_string()));
        }
    }
    if !hdrs.is_empty() {
        out.push("    header:".to_string());
        for (k, v) in hdrs {
            out.push(format!("      {}:", k));
            out.push(format!("        - \"{}\"", v.replace('"', "\\\"")));
        }
    }

    out.push("    health-check:".to_string());
    out.push("      enable: true".to_string());
    out.push(format!(
        "      url: {}",
        if opts.group_url.is_empty() {
            "http://www.gstatic.com/generate_204"
        } else {
            &opts.group_url
        }
    ));
    out.push(format!("      interval: {}", opts.group_interval));
    out.push(format!("      tolerance: {}", opts.group_tolerance));
    out
}

pub fn add_provider_to_config(
    yaml_text: &str,
    name: &str,
    url: &str,
    interval: u32,
    opts: &ProviderOptions,
) -> String {
    let mut lines: Vec<String> = yaml_text.lines().map(|l| l.to_string()).collect();
    let block = build_provider_block_lines(name, url, interval, opts);

    if let Some(pp_idx) = lines.iter().position(|l| l.trim() == "proxy-providers:") {
        let mut insert_at = pp_idx + 1;
        while insert_at < lines.len() {
            let l = &lines[insert_at];
            let t = l.trim();
            if !l.is_empty() && !l.starts_with(' ') && !t.starts_with('#') {
                break;
            }
            insert_at += 1;
        }
        lines.splice(insert_at..insert_at, block);
    } else {
        let idx = lines
            .iter()
            .position(|l| l.trim().starts_with("proxies:") || l.trim().starts_with("proxy-groups:"))
            .unwrap_or(lines.len());
        let mut full = vec!["proxy-providers:".to_string()];
        full.extend(block);
        full.push(String::new());
        lines.splice(idx..idx, full);
    }

    ensure_provider_group_in_lines(&mut lines, name, opts);
    lines.join("\n")
}

pub fn update_provider_in_config(
    yaml_text: &str,
    target_name: &str,
    url: &str,
    interval: u32,
    opts: &ProviderOptions,
) -> String {
    let mut lines: Vec<String> = yaml_text.lines().map(|l| l.to_string()).collect();
    let mut start = None;
    let mut end = None;
    let mut in_pp = false;

    for (i, line) in lines.iter().enumerate() {
        let t = line.trim();
        if t == "proxy-providers:" {
            in_pp = true;
            continue;
        }
        if !in_pp {
            continue;
        }
        if !line.is_empty() && !line.starts_with(' ') && !t.starts_with('#') {
            if start.is_some() && end.is_none() {
                end = Some(i);
            }
            break;
        }
        let indent = line.chars().take_while(|c| *c == ' ').count();
        if indent == 2 && t.ends_with(':') {
            let nm = t.trim_end_matches(':').trim();
            if start.is_some() && end.is_none() {
                end = Some(i);
                break;
            }
            if nm == target_name {
                start = Some(i);
            }
        }
    }
    if start.is_some() && end.is_none() {
        end = Some(lines.len());
    }

    let block = build_provider_block_lines(target_name, url, interval, opts);
    if let (Some(s), Some(e)) = (start, end) {
        lines.splice(s..e, block);
    }
    ensure_provider_group_in_lines(&mut lines, target_name, opts);
    lines.join("\n")
}

pub fn ensure_provider_group_in_lines(
    lines: &mut Vec<String>,
    provider_name: &str,
    opts: &ProviderOptions,
) {
    let card_name = get_group_card_name_for_provider(provider_name);
    let g_type = if opts.group_type.is_empty() {
        "url-test"
    } else {
        &opts.group_type
    };
    let mut group_block = vec![
        format!("  - name: '{}'", card_name),
        format!("    type: {}", g_type),
        "    use:".to_string(),
        format!("      - {}", provider_name),
    ];
    if g_type != "select" {
        group_block.push(format!(
            "    url: {}",
            if opts.group_url.is_empty() {
                "http://www.gstatic.com/generate_204"
            } else {
                &opts.group_url
            }
        ));
        group_block.push(format!("    interval: {}", opts.group_interval));
        if g_type == "url-test" {
            group_block.push(format!("    tolerance: {}", opts.group_tolerance));
        }
        if g_type == "load-balance" && !opts.group_strategy.is_empty() {
            group_block.push(format!("    strategy: {}", opts.group_strategy));
        }
        group_block.push(format!("    lazy: {}", opts.group_lazy));
        if !opts.group_expected_status.is_empty() {
            group_block.push(format!("    expected-status: {}", opts.group_expected_status));
        }
    }

    // Check if card already exists in proxy-groups
    let mut in_groups = false;
    let mut existing_start = None;
    let mut existing_end = None;
    let mut first_group_idx = None;

    for (i, line) in lines.iter().enumerate() {
        let t = line.trim();
        if t == "proxy-groups:" {
            in_groups = true;
            continue;
        }
        if !in_groups {
            continue;
        }
        if !line.is_empty() && !line.starts_with(' ') && !line.starts_with('-') && !t.starts_with('#') {
            if existing_start.is_some() && existing_end.is_none() {
                existing_end = Some(i);
            }
            break;
        }
        if let Some(rest) = t.strip_prefix("- name:") {
            if first_group_idx.is_none() {
                first_group_idx = Some(i);
            }
            if existing_start.is_some() && existing_end.is_none() {
                existing_end = Some(i);
                break;
            }
            let nm = unquote_scalar(rest);
            if nm == card_name || nm == provider_name {
                existing_start = Some(i);
            }
        }
    }
    if existing_start.is_some() && existing_end.is_none() {
        existing_end = Some(lines.len());
    }

    if let (Some(s), Some(e)) = (existing_start, existing_end) {
        lines.splice(s..e, group_block);
    } else if let Some(at) = first_group_idx {
        lines.splice(at..at, group_block);
    }

    // Ensure card is referenced in GLOBAL and 🚀Auto-Best
    inject_proxy_into_group(lines, "GLOBAL", &card_name);
    inject_proxy_into_group(lines, "🚀Auto-Best", &card_name);
}

pub fn add_use_to_group_in_lines(lines: &mut Vec<String>, group_name: &str, provider_name: &str) {
    let mut in_groups = false;
    let mut in_target = false;
    let mut in_use = false;
    let mut insert_at = None;
    let mut has_use = false;

    for i in 0..lines.len() {
        let l = &lines[i];
        let t = l.trim();
        if t == "proxy-groups:" {
            in_groups = true;
            continue;
        }
        if !in_groups {
            continue;
        }
        if !l.is_empty() && !l.starts_with(' ') && !l.starts_with('-') && !t.starts_with('#') {
            break;
        }
        if let Some(rest) = t.strip_prefix("- name:") {
            if in_target {
                insert_at = Some(i);
                break;
            }
            if unquote_scalar(rest) == group_name {
                in_target = true;
            }
            continue;
        }
        if in_target {
            if t == "use:" {
                in_use = true;
                has_use = true;
                continue;
            }
            if in_use {
                if t.starts_with('-') {
                    if unquote_scalar(t.trim_start_matches('-')) == provider_name {
                        return;
                    }
                } else if t.contains(':') {
                    insert_at = Some(i);
                    break;
                }
            }
        }
    }
    if in_target {
        let entry = format!("      - {}", provider_name);
        let at = insert_at.unwrap_or(lines.len());
        if has_use {
            lines.insert(at, entry);
        } else {
            lines.splice(at..at, ["    use:".to_string(), entry]);
        }
    }
}

pub fn purge_provider_from_config(yaml_text: &str, provider_name: &str) -> String {
    let card_name = get_group_card_name_for_provider(provider_name);
    let mut lines: Vec<String> = yaml_text.lines().map(|l| l.to_string()).collect();

    // 1. Remove from proxy-providers
    let mut in_pp = false;
    let mut start = None;
    let mut end = None;
    for (i, line) in lines.iter().enumerate() {
        let t = line.trim();
        if t == "proxy-providers:" {
            in_pp = true;
            continue;
        }
        if !in_pp {
            continue;
        }
        if !line.is_empty() && !line.starts_with(' ') && !t.starts_with('#') {
            if start.is_some() && end.is_none() {
                end = Some(i);
            }
            break;
        }
        let indent = line.chars().take_while(|c| *c == ' ').count();
        if indent == 2 && t.ends_with(':') {
            if start.is_some() && end.is_none() {
                end = Some(i);
                break;
            }
            if t.trim_end_matches(':').trim() == provider_name {
                start = Some(i);
            }
        }
    }
    if start.is_some() && end.is_none() {
        end = Some(lines.len());
    }
    if let (Some(s), Some(e)) = (start, end) {
        lines.drain(s..e);
    }

    // 2. Remove its dedicated group card from proxy-groups
    let mut in_groups = false;
    let mut g_start = None;
    let mut g_end = None;
    for (i, line) in lines.iter().enumerate() {
        let t = line.trim();
        if t == "proxy-groups:" {
            in_groups = true;
            continue;
        }
        if !in_groups {
            continue;
        }
        if !line.is_empty() && !line.starts_with(' ') && !line.starts_with('-') && !t.starts_with('#') {
            if g_start.is_some() && g_end.is_none() {
                g_end = Some(i);
            }
            break;
        }
        if let Some(rest) = t.strip_prefix("- name:") {
            if g_start.is_some() && g_end.is_none() {
                g_end = Some(i);
                break;
            }
            let nm = unquote_scalar(rest);
            if nm == card_name || nm == provider_name {
                g_start = Some(i);
            }
        }
    }
    if g_start.is_some() && g_end.is_none() {
        g_end = Some(lines.len());
    }
    if let (Some(s), Some(e)) = (g_start, g_end) {
        lines.drain(s..e);
    }

    // 3. Remove list references to provider_name or card_name inside proxy-groups
    lines.retain(|line| {
        let t = line.trim();
        if t.starts_with('-') && !t.starts_with("- name:") {
            let item = unquote_scalar(t.trim_start_matches('-'));
            if item == provider_name || item == card_name {
                return false;
            }
        }
        true
    });

    lines.join("\n")
}

pub fn reorder_providers_in_config(yaml_text: &str, order: &[String]) -> String {
    let lines: Vec<String> = yaml_text.lines().map(|l| l.to_string()).collect();
    let Some(pp_idx) = lines.iter().position(|l| l.trim() == "proxy-providers:") else {
        return yaml_text.to_string();
    };
    let mut pp_end = pp_idx + 1;
    while pp_end < lines.len() {
        let l = &lines[pp_end];
        let t = l.trim();
        if !l.is_empty() && !l.starts_with(' ') && !t.starts_with('#') {
            break;
        }
        pp_end += 1;
    }

    let mut blocks: Vec<(String, Vec<String>)> = Vec::new();
    let mut cur_name: Option<String> = None;
    let mut cur_lines: Vec<String> = Vec::new();
    for line in &lines[pp_idx + 1..pp_end] {
        let t = line.trim();
        let indent = line.chars().take_while(|c| *c == ' ').count();
        if indent == 2 && t.ends_with(':') {
            if let Some(nm) = cur_name.take() {
                blocks.push((nm, cur_lines));
            }
            cur_name = Some(t.trim_end_matches(':').trim().to_string());
            cur_lines = vec![line.clone()];
        } else if cur_name.is_some() {
            cur_lines.push(line.clone());
        }
    }
    if let Some(nm) = cur_name {
        blocks.push((nm, cur_lines));
    }

    let mut reordered: Vec<String> = Vec::new();
    let mut used = HashSet::new();
    for name in order {
        if let Some((_, blk)) = blocks.iter().find(|(n, _)| n == name) {
            reordered.extend(blk.clone());
            used.insert(name.clone());
        }
    }
    for (n, blk) in blocks {
        if !used.contains(&n) {
            reordered.extend(blk);
        }
    }

    let mut result = lines[..=pp_idx].to_vec();
    result.extend(reordered);
    result.extend(lines[pp_end..].to_vec());
    result.join("\n")
}

pub fn parse_dynamic_rules(yaml_text: &str) -> Vec<DynamicRule> {
    let mut in_block = false;
    let mut rules = Vec::new();
    for line in yaml_text.lines() {
        let t = line.trim();
        if t == "# --- DYNAMIC RULES ---" {
            in_block = true;
            continue;
        }
        if t == "# --- END DYNAMIC RULES ---" {
            in_block = false;
            continue;
        }
        if in_block && t.starts_with('-') {
            let clean = t.trim_start_matches('-').trim();
            let parts: Vec<&str> = clean.split(',').map(|s| s.trim()).collect();
            if parts.len() >= 3 {
                rules.push(DynamicRule {
                    rule_type: parts[0].to_string(),
                    value: parts[1].to_string(),
                    target: parts[2].to_string(),
                    no_resolve: parts.contains(&"no-resolve"),
                });
            }
        }
    }
    rules
}

pub fn update_dynamic_rules_in_yaml(yaml_text: &str, new_rules: &[DynamicRule]) -> String {
    let mut lines: Vec<String> = yaml_text.lines().map(|l| l.to_string()).collect();
    let start_idx = lines.iter().position(|l| l.trim() == "# --- DYNAMIC RULES ---");
    let end_idx = lines.iter().position(|l| l.trim() == "# --- END DYNAMIC RULES ---");

    let mut rule_lines = vec!["  # --- DYNAMIC RULES ---".to_string()];
    for r in new_rules {
        let mut s = format!("  - {},{},{}", r.rule_type, r.value, r.target);
        if r.no_resolve {
            s.push_str(",no-resolve");
        }
        rule_lines.push(s);
    }
    rule_lines.push("  # --- END DYNAMIC RULES ---".to_string());

    if let (Some(s), Some(e)) = (start_idx, end_idx) {
        if s <= e {
            lines.splice(s..=e, rule_lines);
            return lines.join("\n");
        }
    }

    if let Some(rules_idx) = lines.iter().position(|l| l.trim() == "rules:") {
        lines.splice(rules_idx + 1..rules_idx + 1, rule_lines);
    } else {
        lines.push("rules:".to_string());
        lines.extend(rule_lines);
    }
    lines.join("\n")
}

pub fn parse_all_rules(yaml_text: &str) -> Vec<AllRuleEntry> {
    let mut rules = Vec::new();
    let mut in_rules = false;
    let mut in_dynamic = false;

    for (i, line) in yaml_text.lines().enumerate() {
        let t = line.trim();
        if t == "# --- DYNAMIC RULES ---" {
            in_dynamic = true;
            continue;
        }
        if t == "# --- END DYNAMIC RULES ---" {
            in_dynamic = false;
            continue;
        }
        if t == "rules:" {
            in_rules = true;
            continue;
        }
        if !in_rules {
            continue;
        }
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if !line.starts_with(' ') && !line.starts_with('-') {
            break;
        }
        if let Some(rest) = t.strip_prefix('-') {
            let rule_part = rest.trim();
            let clean = match rule_part.find('#') {
                Some(idx) => rule_part[..idx].trim(),
                None => rule_part,
            };
            let parts: Vec<&str> = clean.split(',').map(|p| p.trim()).collect();
            if parts.len() >= 2 {
                let rule_type = parts[0].to_string();
                let mut no_resolve = false;
                let (value, target) = if rule_type == "MATCH" {
                    (String::new(), parts[1].to_string())
                } else if *parts.last().unwrap_or(&"") == "no-resolve" && parts.len() >= 3 {
                    no_resolve = true;
                    (
                        parts[1..parts.len() - 2].join(","),
                        parts[parts.len() - 2].to_string(),
                    )
                } else {
                    (
                        parts[1..parts.len() - 1].join(","),
                        parts[parts.len() - 1].to_string(),
                    )
                };
                rules.push(AllRuleEntry {
                    rule_type,
                    value,
                    target,
                    no_resolve,
                    dynamic: in_dynamic,
                    line_index: i,
                    original_line: line.to_string(),
                });
            }
        }
    }
    rules
}

pub fn modify_rule_line(original_line: &str, new_target: &str) -> String {
    let trimmed = original_line.trim();
    if !trimmed.starts_with('-') {
        return original_line.to_string();
    }
    let indent_len = original_line.len() - original_line.trim_start().len();
    let indent = &original_line[..indent_len];
    let rule_part = trimmed.trim_start_matches('-').trim();
    let (clean, comment) = match rule_part.find('#') {
        Some(idx) => (rule_part[..idx].trim(), format!(" {}", &rule_part[idx..])),
        None => (rule_part, String::new()),
    };
    let mut parts: Vec<String> = clean.split(',').map(|p| p.trim().to_string()).collect();
    if parts.len() < 2 {
        return original_line.to_string();
    }
    if parts.last().map(|s| s.as_str()) == Some("no-resolve") && parts.len() >= 3 {
        let idx = parts.len() - 2;
        parts[idx] = new_target.to_string();
    } else {
        let idx = parts.len() - 1;
        parts[idx] = new_target.to_string();
    }
    format!("{}- {}{}", indent, parts.join(","), comment)
}

pub fn get_match_target(yaml_text: &str) -> Option<String> {
    for line in yaml_text.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("- MATCH,") {
            let clean = rest.split('#').next().unwrap_or(rest).trim();
            if !clean.is_empty() {
                return Some(clean.to_string());
            }
        }
    }
    None
}

pub fn set_match_target(yaml_text: &str, target: &str) -> String {
    let mut lines: Vec<String> = yaml_text.lines().map(|l| l.to_string()).collect();
    let mut replaced = false;
    for line in &mut lines {
        let t = line.trim();
        if t.starts_with("- MATCH,") {
            let indent_len = line.len() - line.trim_start().len();
            let indent = &line[..indent_len];
            *line = format!("{}- MATCH,{}", indent, target);
            replaced = true;
            break;
        }
    }
    if !replaced {
        lines.push(format!("  - MATCH,{}", target));
    }
    lines.join("\n")
}

pub fn extract_outbound_rules(yaml_text: &str) -> String {
    let mut out = vec!["payload:".to_string()];
    let mut in_rules = false;
    for line in yaml_text.lines() {
        let t = line.trim();
        if t == "rules:" {
            in_rules = true;
            continue;
        }
        if !in_rules {
            continue;
        }
        if !line.is_empty() && !line.starts_with(' ') && !line.starts_with('-') && !t.starts_with('#') {
            break;
        }
        if t.starts_with('-') && !t.contains("SRC-IP-CIDR") && !t.contains("SRC-PORT") {
            out.push(format!("  {}", t));
        }
    }
    out.join("\n")
}

pub fn strip_routing_rules(yaml_text: &str) -> String {
    let mut out = Vec::new();
    let mut in_rules = false;
    for line in yaml_text.lines() {
        let t = line.trim();
        if t == "rules:" {
            in_rules = true;
            out.push(line.to_string());
            out.push("  - MATCH,🚀Auto-Best".to_string());
            continue;
        }
        if in_rules {
            if !line.is_empty() && !line.starts_with(' ') && !line.starts_with('-') && !t.starts_with('#') {
                in_rules = false;
                out.push(line.to_string());
            }
            continue;
        }
        out.push(line.to_string());
    }
    out.join("\n")
}

pub fn strip_local_rules(yaml_text: &str) -> String {
    let mut out = Vec::new();
    let mut in_rules = false;
    for line in yaml_text.lines() {
        let t = line.trim();
        if t == "rules:" {
            in_rules = true;
            out.push(line.to_string());
            continue;
        }
        if in_rules {
            if !line.is_empty() && !line.starts_with(' ') && !line.starts_with('-') && !t.starts_with('#') {
                in_rules = false;
                out.push(line.to_string());
                continue;
            }
            if t.contains("SRC-IP-CIDR")
                || t.contains("SRC-PORT")
                || t.contains("CLIENTS BYPASS RULES")
                || t.contains("CLIENTS VPN RULES")
                || t.contains("CLIENTS ZAPRET RULES")
            {
                continue;
            }
        }
        out.push(line.to_string());
    }
    out.join("\n")
}

pub fn get_group_name_key(group_name: &str) -> String {
    let lower = group_name.to_lowercase();
    let slug: String = lower
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let trimmed = slug.trim_matches('_');
    format!("custom_{}", if trimmed.is_empty() { "group" } else { trimmed })
}

pub fn parse_domain_or_ip(input: &str) -> String {
    let d = input.trim().to_lowercase();
    if d.parse::<std::net::Ipv4Addr>().is_ok() {
        return format!("IP-CIDR,{}/32,no-resolve", d);
    }
    if d.contains('/') && d.split('/').next().and_then(|ip| ip.parse::<std::net::Ipv4Addr>().ok()).is_some() {
        return format!("IP-CIDR,{},no-resolve", d);
    }
    format!("DOMAIN-SUFFIX,{}", d)
}

pub fn ensure_custom_rule_providers_in_config(
    yaml_text: &str,
    entries: &[(String, String)],
) -> (String, bool) {
    let mut lines: Vec<String> = yaml_text.lines().map(|l| l.to_string()).collect();
    let mut changed = false;

    for (key, group) in entries {
        let provider_key = format!("{}:", key);
        if !yaml_text.contains(&provider_key) {
            if let Some(rp_idx) = lines.iter().position(|l| l.trim() == "rule-providers:") {
                let block = vec![
                    format!("  {}:", key),
                    "    type: file".to_string(),
                    "    behavior: classical".to_string(),
                    format!("    path: ./rules/{}.yaml", key),
                ];
                lines.splice(rp_idx + 1..rp_idx + 1, block);
                changed = true;
            }
        }
        let rule_line = format!("  - RULE-SET,{},{}", key, group);
        if !lines.iter().any(|l| l.trim() == rule_line.trim()) {
            if let Some(dyn_idx) = lines.iter().position(|l| l.trim() == "# --- DYNAMIC RULES ---") {
                lines.insert(dyn_idx + 1, rule_line);
                changed = true;
            } else if let Some(rules_idx) = lines.iter().position(|l| l.trim() == "rules:") {
                lines.insert(rules_idx + 1, rule_line);
                changed = true;
            }
        }
    }

    (lines.join("\n"), changed)
}

pub fn sanitize_slug(name: &str) -> String {
    let s: String = name
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = s.trim_matches('_');
    if trimmed.is_empty() {
        "provider".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn unquote_scalar(raw: &str) -> String {
    raw.trim()
        .trim_matches(|c| c == '"' || c == '\'')
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_vless_trojan_ss_uris() {
        let vless = parse_proxy_uri("vless://11111111-1111-1111-1111-111111111111@1.2.3.4:443?security=reality&pbk=ABC&sid=1234&sni=google.com&flow=xtls-rprx-vision#MyNode").unwrap();
        assert_eq!(vless.proxy_type, "vless");
        assert_eq!(vless.server, "1.2.3.4");
        assert_eq!(vless.port, 443);
        assert!(vless.tls);
        assert_eq!(vless.reality_public_key, "ABC");
        assert_eq!(vless.name, "MyNode");

        let trojan = parse_proxy_uri("trojan://secretpass@example.com:443?sni=example.com#Trj").unwrap();
        assert_eq!(trojan.proxy_type, "trojan");
        assert_eq!(trojan.password, "secretpass");

        let userinfo = B64.encode(b"aes-256-gcm:pass123");
        let ss = parse_proxy_uri(&format!("ss://{}@5.6.7.8:8388#SSNode", userinfo)).unwrap();
        assert_eq!(ss.proxy_type, "ss");
        assert_eq!(ss.cipher, "aes-256-gcm");
        assert_eq!(ss.password, "pass123");
    }

    #[test]
    fn decrypts_incy_crypt1_link() {
        let key_bytes = B64.decode(INCY_KEY_B64.as_bytes()).unwrap();
        let cipher = Aes256Gcm::new_from_slice(&key_bytes).unwrap();
        let iv = [1u8; 12];
        let nonce = Nonce::from_slice(&iv);
        let payload = br#"{"n":"TestSub","url":"https://example.com/sub"}"#;
        let ct = cipher.encrypt(nonce, payload.as_ref()).unwrap();
        let mut combined = iv.to_vec();
        combined.extend_from_slice(&ct);
        let link = format!("incy://crypt1/{}", URL_SAFE_NO_PAD.encode(&combined));
        let dec = decrypt_incy_link(&link).unwrap();
        assert_eq!(dec["n"], "TestSub");
        assert_eq!(dec["url"], "https://example.com/sub");
    }

    #[test]
    fn dynamic_rules_and_match_target_roundtrip() {
        let yaml = "rules:\n  # --- DYNAMIC RULES ---\n  # --- END DYNAMIC RULES ---\n  - MATCH,DIRECT\n";
        let rules = vec![DynamicRule {
            rule_type: "DOMAIN-SUFFIX".to_string(),
            value: "example.com".to_string(),
            target: "🚀Auto-Best".to_string(),
            no_resolve: false,
        }];
        let updated = update_dynamic_rules_in_yaml(yaml, &rules);
        let parsed = parse_dynamic_rules(&updated);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].value, "example.com");

        let m_updated = set_match_target(&updated, "🚀Auto-Best");
        assert_eq!(get_match_target(&m_updated).as_deref(), Some("🚀Auto-Best"));
    }
}
