use crate::config::AppConfig;
use crate::logger::{log_error, log_info};
use crate::mihomo::MihomoClient;
use chrono::Local;
use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ClientDbRecord {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub group: String,
    #[serde(default = "default_zapret")]
    pub zapret_mode: String,
}

fn default_zapret() -> String {
    "default".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TrafficBucket {
    #[serde(default)]
    pub vpn_download: u64,
    #[serde(default)]
    pub vpn_upload: u64,
    #[serde(default)]
    pub direct_download: u64,
    #[serde(default)]
    pub direct_upload: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ClientTrafficEntry {
    #[serde(default)]
    pub monthly: HashMap<String, TrafficBucket>,
    #[serde(default)]
    pub total: TrafficBucket,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TrafficDbFile {
    #[serde(default)]
    pub last_updated: String,
    #[serde(default)]
    pub clients: HashMap<String, ClientTrafficEntry>,
}

#[derive(Debug, Clone)]
pub struct HotspotHost {
    pub mac: String,
    pub ip: String,
    pub hostname: String,
    pub name: String,
    pub active: bool,
}

#[derive(Debug, Clone)]
pub struct ArpEntry {
    pub ip: String,
    pub mac: String,
    pub reachable: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientView {
    pub ip: String,
    pub mac: String,
    pub name: String,
    pub group: String,
    pub zapret_mode: String,
    pub vpn_enabled: bool,
    pub active: bool,
    pub down_speed: u64,
    pub up_speed: u64,
    pub vpn_download: u64,
    pub vpn_upload: u64,
    pub direct_download: u64,
    pub direct_upload: u64,
    pub vpn_download_total: u64,
    pub vpn_upload_total: u64,
    pub direct_download_total: u64,
    pub direct_upload_total: u64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub alt_ips: Vec<String>,
}

#[derive(Deserialize)]
struct ConnSnapshot<'a> {
    #[serde(borrow, default)]
    connections: Vec<ConnLite<'a>>,
}

#[derive(Deserialize)]
struct ConnLite<'a> {
    #[serde(borrow)]
    id: Cow<'a, str>,
    #[serde(default)]
    download: u64,
    #[serde(default)]
    upload: u64,
    #[serde(borrow, default)]
    chains: Vec<Cow<'a, str>>,
    #[serde(borrow, default)]
    metadata: ConnMetaLite<'a>,
}

#[derive(Deserialize, Default)]
struct ConnMetaLite<'a> {
    #[serde(borrow, rename = "sourceIP", default)]
    source_ip: Cow<'a, str>,
}

fn hash_conn_id(id: &str) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in id.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

struct TrackedConn {
    download: u64,
    upload: u64,
}

struct ClientsState {
    clients_db: HashMap<String, ClientDbRecord>,
    traffic_db: TrafficDbFile,
    cumulative_traffic: HashMap<String, TrafficBucket>,
    last_saved_traffic: HashMap<String, TrafficBucket>,
    current_speeds: HashMap<String, (u64, u64)>,
    ip_to_mac: HashMap<String, String>,
    tracked_conns: HashMap<u64, TrackedConn>,
    cached_hotspot: Vec<HotspotHost>,
    last_hotspot_fetch: Option<Instant>,
    cached_arp: Vec<ArpEntry>,
    last_arp_fetch: Option<Instant>,
    router_ips: HashSet<String>,
}

pub struct ClientsManager {
    cfg: AppConfig,
    mihomo: MihomoClient,
    state: Arc<Mutex<ClientsState>>,
}

impl ClientsManager {
    pub fn new(cfg: AppConfig, mihomo: MihomoClient) -> Arc<Self> {
        let clients_db = load_clients_db(&cfg.clients_db_path);
        let traffic_db = load_traffic_db(&cfg.traffic_db_path);
        let router_ips = collect_router_ips();

        let state = Arc::new(Mutex::new(ClientsState {
            clients_db,
            traffic_db,
            cumulative_traffic: HashMap::new(),
            last_saved_traffic: HashMap::new(),
            current_speeds: HashMap::new(),
            ip_to_mac: HashMap::new(),
            tracked_conns: HashMap::new(),
            cached_hotspot: Vec::new(),
            last_hotspot_fetch: None,
            cached_arp: Vec::new(),
            last_arp_fetch: None,
            router_ips,
        }));

        let mgr = Arc::new(Self {
            cfg,
            mihomo,
            state,
        });

        let mgr_poll = Arc::clone(&mgr);
        tokio::spawn(async move {
            let mut last_poll = Instant::now();
            let mut interval = tokio::time::interval(Duration::from_secs(10));
            loop {
                interval.tick().await;
                let now = Instant::now();
                let delta_sec = now.duration_since(last_poll).as_secs_f64().max(0.5);
                last_poll = now;
                mgr_poll.poll_connections_tick(delta_sec).await;
            }
        });

        let mgr_save = Arc::clone(&mgr);
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(300));
            interval.tick().await;
            loop {
                interval.tick().await;
                mgr_save.save_traffic_db_sync();
            }
        });

        mgr
    }

    async fn poll_connections_tick(&self, delta_sec: f64) {
        let Ok(resp) = self.mihomo.get_connections().await else {
            return;
        };
        if resp.status != 200 {
            return;
        }
        let Ok(snapshot) = serde_json::from_str::<ConnSnapshot>(&resp.body) else {
            return;
        };
        if snapshot.connections.is_empty() {
            let mut st = self.state.lock().unwrap();
            st.tracked_conns.clear();
            if st.tracked_conns.capacity() > 128 {
                st.tracked_conns.shrink_to(64);
            }
            st.current_speeds.clear();
            return;
        }

        let mut st = self.state.lock().unwrap();
        let mut active_ids = HashSet::with_capacity(snapshot.connections.len());
        let mut speeds_tick: HashMap<String, (u64, u64)> = HashMap::new();
        let router_ips = st.router_ips.clone();

        for conn in &snapshot.connections {
            let id_ref = conn.id.as_ref();
            let ip_raw = conn.metadata.source_ip.as_ref();
            if id_ref.is_empty() || ip_raw.is_empty() {
                continue;
            }
            let ip = ip_raw.strip_prefix("::ffff:").unwrap_or(ip_raw);
            if ip.is_empty() || is_router_or_loopback(ip, &router_ips) {
                continue;
            }

            let id_hash = hash_conn_id(id_ref);
            active_ids.insert(id_hash);

            let dl = conn.download;
            let ul = conn.upload;

            // In Mihomo, chains[0] is the actual outbound node (DIRECT, REJECT, ByeDPI, or VPN proxy)
            let is_vpn = conn
                .chains
                .first()
                .map(|main| {
                    let m = main.as_ref();
                    m != "DIRECT"
                        && m != "REJECT"
                        && !m.starts_with("⚡ ByeDPI")
                        && !m.starts_with("⚡ NFQWS")
                })
                .unwrap_or(false);

            let (d_dl, d_ul) = if let Some(prev) = st.tracked_conns.get_mut(&id_hash) {
                let d_d = dl.saturating_sub(prev.download);
                let d_u = ul.saturating_sub(prev.upload);
                prev.download = dl;
                prev.upload = ul;
                (d_d, d_u)
            } else {
                st.tracked_conns.insert(
                    id_hash,
                    TrackedConn {
                        download: dl,
                        upload: ul,
                    },
                );
                (dl, ul)
            };

            if d_dl > 0 || d_ul > 0 {
                if let Some(accum) = st.cumulative_traffic.get_mut(ip) {
                    if is_vpn {
                        accum.vpn_download = accum.vpn_download.saturating_add(d_dl);
                        accum.vpn_upload = accum.vpn_upload.saturating_add(d_ul);
                    } else {
                        accum.direct_download = accum.direct_download.saturating_add(d_dl);
                        accum.direct_upload = accum.direct_upload.saturating_add(d_ul);
                    }
                } else {
                    let mut accum = TrafficBucket::default();
                    if is_vpn {
                        accum.vpn_download = d_dl;
                        accum.vpn_upload = d_ul;
                    } else {
                        accum.direct_download = d_dl;
                        accum.direct_upload = d_ul;
                    }
                    st.cumulative_traffic.insert(ip.to_string(), accum);
                }

                if let Some(spd) = speeds_tick.get_mut(ip) {
                    spd.0 = spd.0.saturating_add(d_dl);
                    spd.1 = spd.1.saturating_add(d_ul);
                } else {
                    speeds_tick.insert(ip.to_string(), (d_dl, d_ul));
                }
            } else if !st.cumulative_traffic.contains_key(ip) {
                st.cumulative_traffic.insert(ip.to_string(), TrafficBucket::default());
            }
        }

        st.tracked_conns.retain(|id, _| active_ids.contains(id));
        if st.tracked_conns.capacity() > 256 && st.tracked_conns.capacity() > st.tracked_conns.len() * 4 {
            let target = st.tracked_conns.len().max(64);
            st.tracked_conns.shrink_to(target);
        }

        st.current_speeds.clear();
        for (ip, (down_b, up_b)) in speeds_tick {
            st.current_speeds.insert(
                ip,
                (
                    (down_b as f64 / delta_sec).round() as u64,
                    (up_b as f64 / delta_sec).round() as u64,
                ),
            );
        }
    }

    pub fn save_traffic_db_sync(&self) {
        let month_key = Local::now().format("%Y-%m").to_string();
        let snapshot_to_write: Option<TrafficDbFile> = {
            let mut st = self.state.lock().unwrap();
            let mut updated = false;
            let entries: Vec<(String, TrafficBucket)> = st
                .cumulative_traffic
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();

            for (ip, current) in entries {
                let last = st.last_saved_traffic.get(&ip).cloned().unwrap_or_default();
                let d_vpn_dn = current.vpn_download.saturating_sub(last.vpn_download);
                let d_vpn_up = current.vpn_upload.saturating_sub(last.vpn_upload);
                let d_dir_dn = current.direct_download.saturating_sub(last.direct_download);
                let d_dir_up = current.direct_upload.saturating_sub(last.direct_upload);

                if d_vpn_dn > 0 || d_vpn_up > 0 || d_dir_dn > 0 || d_dir_up > 0 {
                    let key = st
                        .ip_to_mac
                        .get(&ip)
                        .map(|m| m.to_uppercase())
                        .unwrap_or_else(|| ip.clone());
                    let entry = st.traffic_db.clients.entry(key).or_default();
                    let m = entry.monthly.entry(month_key.clone()).or_default();
                    m.vpn_download += d_vpn_dn;
                    m.vpn_upload += d_vpn_up;
                    m.direct_download += d_dir_dn;
                    m.direct_upload += d_dir_up;

                    entry.total.vpn_download += d_vpn_dn;
                    entry.total.vpn_upload += d_vpn_up;
                    entry.total.direct_download += d_dir_dn;
                    entry.total.direct_upload += d_dir_up;

                    st.last_saved_traffic.insert(ip, current);
                    updated = true;
                }
            }
            if updated {
                st.traffic_db.last_updated = Local::now().to_rfc3339();
                Some(st.traffic_db.clone())
            } else {
                None
            }
        };

        if let Some(db) = snapshot_to_write {
            if let Ok(json) = serde_json::to_string_pretty(&db) {
                if let Err(e) = fs::write(&self.cfg.traffic_db_path, json) {
                    log_error(format!("Ошибка сохранения traffic_db.json: {}", e));
                }
            }
        }
    }

    async fn fetch_hotspot_hosts(&self) -> Vec<HotspotHost> {
        {
            let st = self.state.lock().unwrap();
            if let Some(last) = st.last_hotspot_fetch {
                if last.elapsed() < Duration::from_secs(15) && !st.cached_hotspot.is_empty() {
                    return st.cached_hotspot.clone();
                }
            }
        }

        let mut hosts = Vec::new();
        // 1. Keenetic RCI API (no subprocess, native aarch64)
        if let Ok(resp) = self
            .mihomo
            .shared_http()
            .get("http://127.0.0.1:79/rci/show/ip/hotspot")
            .timeout(Duration::from_secs(2))
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(text) = resp.text().await {
                    hosts = parse_rci_hotspot_json(&text);
                }
            }
        }

        // 2. Fallback to ndmq if RCI returned nothing
        #[cfg(target_os = "linux")]
        if hosts.is_empty() {
            if let Ok(out) = tokio::process::Command::new("sh")
                .arg("-c")
                .arg(r#"/opt/bin/ndmq -x -p "show ip hotspot" 2>/dev/null || /bin/ndmq -x -p "show ip hotspot" 2>/dev/null"#)
                .output()
                .await
            {
                let xml = String::from_utf8_lossy(&out.stdout);
                hosts = parse_ndmq_hotspot_xml(&xml);
            }
        }

        let mut st = self.state.lock().unwrap();
        if !hosts.is_empty() {
            st.cached_hotspot = hosts.clone();
        }
        st.last_hotspot_fetch = Some(Instant::now());
        if hosts.is_empty() {
            st.cached_hotspot.clone()
        } else {
            hosts
        }
    }

    async fn fetch_arp_entries(&self) -> Vec<ArpEntry> {
        {
            let st = self.state.lock().unwrap();
            if let Some(last) = st.last_arp_fetch {
                if last.elapsed() < Duration::from_secs(15) && !st.cached_arp.is_empty() {
                    return st.cached_arp.clone();
                }
            }
        }

        #[allow(unused_mut)]
        let mut entries = if let Ok(arp_text) = fs::read_to_string("/proc/net/arp") {
            parse_proc_net_arp(&arp_text)
        } else {
            Vec::new()
        };

        #[cfg(target_os = "linux")]
        if entries.is_empty() {
            if let Ok(out) = tokio::process::Command::new("ip")
                .args(["neigh", "show"])
                .output()
                .await
            {
                let text = String::from_utf8_lossy(&out.stdout);
                entries = parse_ip_neigh(&text);
            }
        }

        let mut st = self.state.lock().unwrap();
        if !entries.is_empty() {
            st.cached_arp = entries.clone();
        }
        st.last_arp_fetch = Some(Instant::now());
        entries
    }

    pub async fn get_clients_list(&self) -> Vec<ClientView> {
        let hotspot = self.fetch_hotspot_hosts().await;
        let arp = self.fetch_arp_entries().await;
        let active_rules = self.get_client_rules_from_config();

        let mut host_by_mac: HashMap<String, HotspotHost> = HashMap::new();
        let mut host_by_ip: HashMap<String, HotspotHost> = HashMap::new();
        for h in &hotspot {
            if !h.mac.is_empty() {
                host_by_mac.insert(h.mac.to_uppercase(), h.clone());
            }
            if !h.ip.is_empty() && h.ip != "0.0.0.0" {
                host_by_ip.insert(h.ip.clone(), h.clone());
            }
        }

        let mut st = self.state.lock().unwrap();
        for h in &hotspot {
            if !h.ip.is_empty() && !h.mac.is_empty() && h.ip != "0.0.0.0" {
                st.ip_to_mac.insert(h.ip.clone(), h.mac.to_uppercase());
            }
        }
        for a in &arp {
            if !a.mac.is_empty() {
                st.ip_to_mac.insert(a.ip.clone(), a.mac.to_uppercase());
            }
        }

        let router_ips = st.router_ips.clone();
        let mut raw_clients: HashMap<String, ClientView> = HashMap::new();

        let make_client = |ip: &str, mac: &str, active: bool, st: &ClientsState| -> ClientView {
            let norm_mac = mac.to_uppercase();
            let custom_mac = st.clients_db.get(&norm_mac);
            let custom_ip = st.clients_db.get(ip);

            let name = custom_mac
                .filter(|r| !r.name.is_empty())
                .map(|r| r.name.clone())
                .or_else(|| custom_ip.filter(|r| !r.name.is_empty()).map(|r| r.name.clone()))
                .or_else(|| {
                    host_by_mac
                        .get(&norm_mac)
                        .or_else(|| host_by_ip.get(ip))
                        .map(|h| {
                            if !h.name.is_empty() {
                                h.name.clone()
                            } else {
                                h.hostname.clone()
                            }
                        })
                })
                .unwrap_or_default();

            let saved_group = custom_mac
                .filter(|r| !r.group.is_empty())
                .map(|r| r.group.clone())
                .or_else(|| custom_ip.filter(|r| !r.group.is_empty()).map(|r| r.group.clone()))
                .unwrap_or_default();

            let rule_group = active_rules.get(ip).cloned().unwrap_or_default();
            let vpn_enabled = rule_group != "DIRECT";

            let mut group = if !saved_group.is_empty() {
                saved_group
            } else if !rule_group.is_empty() && rule_group != "DIRECT" {
                rule_group
            } else {
                "🚀Auto-Best".to_string()
            };
            if group == "default" {
                group = "🚀Auto-Best".to_string();
            }

            let zapret_mode = custom_mac
                .map(|r| r.zapret_mode.clone())
                .filter(|m| m != "default")
                .or_else(|| custom_ip.map(|r| r.zapret_mode.clone()))
                .unwrap_or_else(|| "default".to_string());

            ClientView {
                ip: ip.to_string(),
                mac: norm_mac,
                name,
                group,
                zapret_mode,
                vpn_enabled,
                active,
                down_speed: 0,
                up_speed: 0,
                vpn_download: 0,
                vpn_upload: 0,
                direct_download: 0,
                direct_upload: 0,
                vpn_download_total: 0,
                vpn_upload_total: 0,
                direct_download_total: 0,
                direct_upload_total: 0,
                alt_ips: Vec::new(),
            }
        };

        for a in &arp {
            if !is_router_or_loopback(&a.ip, &router_ips) {
                raw_clients.insert(a.ip.clone(), make_client(&a.ip, &a.mac, a.reachable, &st));
            }
        }

        for h in &hotspot {
            if !h.ip.is_empty() && h.ip != "0.0.0.0" && !is_router_or_loopback(&h.ip, &router_ips) {
                if let Some(existing) = raw_clients.get_mut(&h.ip) {
                    existing.active = h.active;
                    if existing.mac.is_empty() && !h.mac.is_empty() {
                        existing.mac = h.mac.to_uppercase();
                    }
                } else {
                    raw_clients.insert(h.ip.clone(), make_client(&h.ip, &h.mac, h.active, &st));
                }
            }
        }

        let traffic_ips: Vec<String> = st.cumulative_traffic.keys().cloned().collect();
        for ip in traffic_ips {
            if !raw_clients.contains_key(&ip) && !is_router_or_loopback(&ip, &router_ips) {
                let mac = host_by_ip
                    .get(&ip)
                    .map(|h| h.mac.clone())
                    .or_else(|| st.ip_to_mac.get(&ip).cloned())
                    .unwrap_or_default();
                raw_clients.insert(ip.clone(), make_client(&ip, &mac, false, &st));
            }
        }

        // Filter out non-LAN / unknown no-MAC external ISP neighbors & link-local IPv6
        let mut filtered: Vec<ClientView> = raw_clients
            .into_values()
            .filter_map(|mut c| {
                let has_custom = st.clients_db.get(&c.mac).map(|r| !r.name.is_empty()).unwrap_or(false)
                    || st.clients_db.get(&c.ip).map(|r| !r.name.is_empty()).unwrap_or(false);
                let in_hotspot = !c.mac.is_empty() && host_by_mac.contains_key(&c.mac);
                let is_local = is_private_ipv4(&c.ip);

                if c.mac.is_empty() && !has_custom {
                    return None;
                }
                if !in_hotspot && !has_custom && !is_local {
                    return None;
                }
                if c.ip.to_lowercase().starts_with("fe80:") && !in_hotspot && !has_custom {
                    return None;
                }
                if let Some((dn, up)) = st.current_speeds.get(&c.ip) {
                    c.down_speed = *dn;
                    c.up_speed = *up;
                    if *dn > 0 || *up > 0 {
                        c.active = true;
                    }
                }
                Some(c)
            })
            .collect();

        // Merge duplicate IPv6 entries by MAC
        let mut by_mac: HashMap<String, Vec<ClientView>> = HashMap::new();
        let mut merged = Vec::new();
        for c in filtered.drain(..) {
            if c.mac.is_empty() {
                merged.push(c);
            } else {
                by_mac.entry(c.mac.clone()).or_default().push(c);
            }
        }
        for (_, mut grp) in by_mac {
            if grp.len() == 1 {
                merged.push(grp.remove(0));
            } else {
                let main_idx = grp
                    .iter()
                    .position(|c| !c.ip.contains(':'))
                    .or_else(|| grp.iter().position(|c| !c.ip.to_lowercase().starts_with("fe80:")))
                    .unwrap_or(0);
                let mut main_c = grp.remove(main_idx);
                for other in grp {
                    main_c.alt_ips.push(other.ip);
                    main_c.down_speed += other.down_speed;
                    main_c.up_speed += other.up_speed;
                    if other.active {
                        main_c.active = true;
                    }
                }
                merged.push(main_c);
            }
        }

        // Fill monthly & total traffic
        let month_key = Local::now().format("%Y-%m").to_string();
        for c in &mut merged {
            let key = if c.mac.is_empty() { &c.ip } else { &c.mac };
            if let Some(entry) = st.traffic_db.clients.get(key) {
                if let Some(m) = entry.monthly.get(&month_key) {
                    c.vpn_download = m.vpn_download;
                    c.vpn_upload = m.vpn_upload;
                    c.direct_download = m.direct_download;
                    c.direct_upload = m.direct_upload;
                }
                c.vpn_download_total = entry.total.vpn_download;
                c.vpn_upload_total = entry.total.vpn_upload;
                c.direct_download_total = entry.total.direct_download;
                c.direct_upload_total = entry.total.direct_upload;
            }
            let mut ips = vec![c.ip.clone()];
            ips.extend(c.alt_ips.clone());
            for ip in ips {
                if let Some(cur) = st.cumulative_traffic.get(&ip) {
                    let last = st.last_saved_traffic.get(&ip).cloned().unwrap_or_default();
                    let u_vd = cur.vpn_download.saturating_sub(last.vpn_download);
                    let u_vu = cur.vpn_upload.saturating_sub(last.vpn_upload);
                    let u_dd = cur.direct_download.saturating_sub(last.direct_download);
                    let u_du = cur.direct_upload.saturating_sub(last.direct_upload);
                    c.vpn_download += u_vd;
                    c.vpn_upload += u_vu;
                    c.direct_download += u_dd;
                    c.direct_upload += u_du;
                    c.vpn_download_total += u_vd;
                    c.vpn_upload_total += u_vu;
                    c.direct_download_total += u_dd;
                    c.direct_upload_total += u_du;
                }
            }
        }

        merged.sort_by(|a, b| {
            b.active.cmp(&a.active).then_with(|| {
                let a_v6 = a.ip.contains(':');
                let b_v6 = b.ip.contains(':');
                a_v6.cmp(&b_v6).then_with(|| match (a.ip.parse::<IpAddr>(), b.ip.parse::<IpAddr>()) {
                    (Ok(ia), Ok(ib)) => ia.cmp(&ib),
                    _ => a.ip.cmp(&b.ip),
                })
            })
        });

        merged
    }

    pub fn read_clients_rules_text(&self) -> String {
        let cr_path = &self.cfg.clients_rules_path;
        if cr_path.exists() {
            if let Ok(t) = fs::read_to_string(cr_path) {
                return t;
            }
        }
        let default = [
            "# ============================================================",
            "#   Mihomo Controller — Правила маршрутизации устройств (Clients)",
            "# ============================================================",
            "",
            "# --- CLIENTS BYPASS RULES ---",
            "# --- END CLIENTS BYPASS RULES ---",
            "",
            "# --- CLIENTS ZAPRET RULES ---",
            "# --- END CLIENTS ZAPRET RULES ---",
            "",
            "# --- CLIENTS VPN RULES ---",
            "# --- END CLIENTS VPN RULES ---",
            "",
        ]
        .join("\n");
        let _ = fs::write(cr_path, &default);
        default
    }

    pub fn get_client_rules_from_config(&self) -> HashMap<String, String> {
        let mut map = HashMap::new();
        let text = self.read_clients_rules_text();
        let mut in_block = false;
        for raw in text.lines() {
            let line = raw.trim();
            if line == "# --- CLIENTS BYPASS RULES ---" || line == "# --- CLIENTS VPN RULES ---" {
                in_block = true;
                continue;
            }
            if line == "# --- END CLIENTS BYPASS RULES ---" || line == "# --- END CLIENTS VPN RULES ---" {
                in_block = false;
                continue;
            }
            if in_block && line.starts_with("- SRC-IP-CIDR,") {
                let parts: Vec<&str> = line.split(',').collect();
                if parts.len() >= 3 {
                    let ip = parts[1].trim().split('/').next().unwrap_or("").to_string();
                    let group = parts[2].trim().trim_matches(|c| c == '"' || c == '\'').to_string();
                    if !ip.is_empty() {
                        map.insert(ip, group);
                    }
                }
            }
        }
        map
    }

    pub fn sync_clients_rules_to_config(&self) -> Result<(), String> {
        let cr_text = self.read_clients_rules_text();
        let mut bypass_rules = Vec::new();
        let mut zapret_rules = Vec::new();
        let mut vpn_rules = Vec::new();

        let mut block = "";
        for raw in cr_text.lines() {
            let t = raw.trim();
            match t {
                "# --- CLIENTS BYPASS RULES ---" => block = "bypass",
                "# --- CLIENTS ZAPRET RULES ---" => block = "zapret",
                "# --- CLIENTS VPN RULES ---" => block = "vpn",
                "# --- END CLIENTS BYPASS RULES ---"
                | "# --- END CLIENTS ZAPRET RULES ---"
                | "# --- END CLIENTS VPN RULES ---" => block = "",
                _ => {
                    if t.starts_with('-') {
                        let line = format!("  {}", t);
                        match block {
                            "bypass" => bypass_rules.push(line),
                            "zapret" => zapret_rules.push(line),
                            "vpn" => vpn_rules.push(line),
                            _ => {}
                        }
                    }
                }
            }
        }

        let active_cfg = self.cfg.active_config_path();
        if active_cfg.exists() {
            let cfg_text = fs::read_to_string(&active_cfg).map_err(|e| e.to_string())?;
            let available = collect_available_targets(&cfg_text);
            let safe_vpn: Vec<String> = vpn_rules
                .into_iter()
                .filter(|r| rule_target_is_available(r, &available))
                .collect();
            let safe_zapret: Vec<String> = zapret_rules
                .into_iter()
                .filter(|r| rule_target_is_available(r, &available))
                .collect();

            let mut lines: Vec<String> = cfg_text.lines().map(|l| l.to_string()).collect();
            update_config_rules_block(
                &mut lines,
                "# --- CLIENTS BYPASS RULES ---",
                "# --- END CLIENTS BYPASS RULES ---",
                &bypass_rules,
                BlockAnchor::AfterAdblockReject,
                true,
            );
            update_config_rules_block(
                &mut lines,
                "# --- CLIENTS ZAPRET RULES ---",
                "# --- END CLIENTS ZAPRET RULES ---",
                &safe_zapret,
                BlockAnchor::BeforeKeyword("RULE-SET,youtube@domain"),
                false,
            );
            update_config_rules_block(
                &mut lines,
                "# --- CLIENTS VPN RULES ---",
                "# --- END CLIENTS VPN RULES ---",
                &safe_vpn,
                BlockAnchor::BeforeKeyword("MATCH,"),
                true,
            );
            let new_text = lines.join("\n");
            if new_text != cfg_text {
                fs::write(&active_cfg, &new_text).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    pub async fn set_client_rules_in_config(&self, ips: &[String], target_group: &str) -> Result<(), String> {
        if ips.is_empty() {
            return Ok(());
        }
        let text = self.read_clients_rules_text();
        let mut lines: Vec<String> = text.lines().map(|l| l.to_string()).collect();
        ensure_client_markers(&mut lines);

        let is_direct = target_group.eq_ignore_ascii_case("direct");
        for ip in ips {
            if ip.contains(':') {
                continue;
            }
            let prefix = format!("- SRC-IP-CIDR,{}/32,", ip);
            lines.retain(|l| !l.trim().starts_with(&prefix));
            let new_rule = format!("- SRC-IP-CIDR,{}/32,{}", ip, target_group);
            if is_direct {
                if let Some(end_idx) = lines.iter().position(|l| l.trim() == "# --- END CLIENTS BYPASS RULES ---") {
                    lines.insert(end_idx, new_rule);
                }
            } else if let Some(end_idx) = lines.iter().position(|l| l.trim() == "# --- END CLIENTS VPN RULES ---") {
                lines.insert(end_idx, new_rule);
            }
        }

        fs::write(&self.cfg.clients_rules_path, lines.join("\n")).map_err(|e| e.to_string())?;
        self.sync_clients_rules_to_config()?;
        match self.mihomo.reload_config().await {
            Ok(r) if r.status == 200 || r.status == 204 => {}
            Ok(r) => {
                let msg = format!("Mihomo reload returned HTTP {}: {}", r.status, r.body);
                log_error(&msg);
                return Err(msg);
            }
            Err(e) => {
                log_error(format!("Mihomo reload failed: {}", e));
            }
        }
        for ip in ips {
            self.close_connections_for_ip(ip).await;
        }
        Ok(())
    }

    pub async fn toggle_client_vpn(&self, ip: &str, vpn_enabled: bool) -> Result<(), String> {
        let list = self.get_clients_list().await;
        let found = list
            .iter()
            .find(|c| c.ip == ip || c.alt_ips.iter().any(|a| a == ip));
        let ips = if let Some(c) = found {
            let mut v = vec![c.ip.clone()];
            v.extend(c.alt_ips.clone());
            v
        } else {
            vec![ip.to_string()]
        };

        if !vpn_enabled {
            self.set_client_rules_in_config(&ips, "DIRECT").await
        } else {
            let preferred = found
                .map(|c| c.group.clone())
                .filter(|g| !g.is_empty() && g != "default")
                .unwrap_or_else(|| "🚀Auto-Best".to_string());
            self.set_client_rules_in_config(&ips, &preferred).await
        }
    }

    pub async fn rename_client(&self, ip: &str, name: &str) -> Result<(), String> {
        let list = self.get_clients_list().await;
        let mac = list
            .iter()
            .find(|c| c.ip == ip)
            .map(|c| c.mac.clone())
            .unwrap_or_default();

        let clean = name.trim().to_string();
        {
            let mut st = self.state.lock().unwrap();
            let rec_ip = st.clients_db.entry(ip.to_string()).or_default();
            rec_ip.name = clean.clone();
            if !mac.is_empty() {
                let rec_mac = st.clients_db.entry(mac).or_default();
                rec_mac.name = clean;
            }
            save_clients_db(&self.cfg.clients_db_path, &st.clients_db)?;
        }
        Ok(())
    }

    pub async fn set_client_group(&self, ip: &str, group: &str) -> Result<(), String> {
        let list = self.get_clients_list().await;
        let found = list
            .iter()
            .find(|c| c.ip == ip || c.alt_ips.iter().any(|a| a == ip));
        let ips = if let Some(c) = found {
            let mut v = vec![c.ip.clone()];
            v.extend(c.alt_ips.clone());
            v
        } else {
            vec![ip.to_string()]
        };
        let mac = found.map(|c| c.mac.clone()).unwrap_or_default();

        {
            let mut st = self.state.lock().unwrap();
            for item_ip in &ips {
                let rec = st.clients_db.entry(item_ip.clone()).or_default();
                rec.group = group.trim().to_string();
            }
            if !mac.is_empty() {
                let rec = st.clients_db.entry(mac).or_default();
                rec.group = group.trim().to_string();
            }
            save_clients_db(&self.cfg.clients_db_path, &st.clients_db)?;
        }
        self.set_client_rules_in_config(&ips, group.trim()).await
    }

    pub async fn set_client_zapret(&self, ip: &str, mode: &str) -> Result<(), String> {
        let target_mode = match mode {
            "nfqws1" | "byedpi1" => "nfqws1",
            "nfqws2" | "byedpi2" => "nfqws2",
            _ => "default",
        };
        let list = self.get_clients_list().await;
        let found = list
            .iter()
            .find(|c| c.ip == ip || c.alt_ips.iter().any(|a| a == ip));
        let ips = if let Some(c) = found {
            let mut v = vec![c.ip.clone()];
            v.extend(c.alt_ips.clone());
            v
        } else {
            vec![ip.to_string()]
        };
        let mac = found.map(|c| c.mac.clone()).unwrap_or_default();

        {
            let mut st = self.state.lock().unwrap();
            for item_ip in &ips {
                let rec = st.clients_db.entry(item_ip.clone()).or_default();
                rec.zapret_mode = target_mode.to_string();
            }
            if !mac.is_empty() {
                let rec = st.clients_db.entry(mac).or_default();
                rec.zapret_mode = target_mode.to_string();
            }
            save_clients_db(&self.cfg.clients_db_path, &st.clients_db)?;
        }

        let text = self.read_clients_rules_text();
        let mut lines: Vec<String> = text.lines().map(|l| l.to_string()).collect();
        if !lines.iter().any(|l| l.trim() == "# --- CLIENTS ZAPRET RULES ---") {
            lines.push("# --- CLIENTS ZAPRET RULES ---".to_string());
            lines.push("# --- END CLIENTS ZAPRET RULES ---".to_string());
        }
        for target_ip in &ips {
            if target_ip.contains(':') {
                continue;
            }
            let pat = format!("SRC-IP-CIDR,{}/32", target_ip);
            lines.retain(|l| !(l.contains(&pat) && l.contains("RULE-SET,youtube@domain")));
            if target_mode == "nfqws1" {
                if let Some(ez) = lines.iter().position(|l| l.trim() == "# --- END CLIENTS ZAPRET RULES ---") {
                    lines.insert(
                        ez,
                        format!("- AND,((SRC-IP-CIDR,{}/32),(RULE-SET,youtube@domain)),⚡ ByeDPI 1 (ТВ)", target_ip),
                    );
                }
            } else if target_mode == "nfqws2" {
                if let Some(ez) = lines.iter().position(|l| l.trim() == "# --- END CLIENTS ZAPRET RULES ---") {
                    lines.insert(
                        ez,
                        format!("- AND,((SRC-IP-CIDR,{}/32),(RULE-SET,youtube@domain)),⚡ ByeDPI 2 (Смартфон/ПК)", target_ip),
                    );
                }
            }
        }
        fs::write(&self.cfg.clients_rules_path, lines.join("\n")).map_err(|e| e.to_string())?;
        self.sync_clients_rules_to_config()?;
        let _ = self.mihomo.reload_config().await;
        for target_ip in &ips {
            self.close_connections_for_ip(target_ip).await;
        }
        log_info(format!("Для {} применён профиль ByeDPI: {}", ip, target_mode));
        Ok(())
    }

    async fn close_connections_for_ip(&self, target_ip: &str) {
        let Ok(resp) = self.mihomo.get_connections().await else {
            return;
        };
        if resp.status != 200 {
            return;
        }
        let ids_to_close: Vec<String> = {
            let Ok(snapshot) = serde_json::from_str::<ConnSnapshot>(&resp.body) else {
                return;
            };
            snapshot
                .connections
                .into_iter()
                .filter(|c| {
                    let src = c.metadata.source_ip.as_ref();
                    let normalized = src.strip_prefix("::ffff:").unwrap_or(src);
                    normalized == target_ip
                })
                .filter(|c| !c.id.is_empty())
                .map(|c| c.id.into_owned())
                .collect()
        };
        drop(resp);

        for id in ids_to_close {
            let _ = self
                .mihomo
                .request(Method::DELETE, &format!("/connections/{}", id), None, 2000)
                .await;
        }
    }
}

pub fn parse_rci_hotspot_json(json_str: &str) -> Vec<HotspotHost> {
    let Ok(val) = serde_json::from_str::<Value>(json_str) else {
        return Vec::new();
    };
    let arr = val
        .get("host")
        .and_then(|h| h.as_array())
        .or_else(|| val.as_array());
    let Some(items) = arr else {
        return Vec::new();
    };
    let mut hosts = Vec::with_capacity(items.len());
    for item in items {
        let mac = item
            .get("mac")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_uppercase();
        if mac.is_empty() {
            continue;
        }
        let ip = item
            .get("ip")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let hostname = item
            .get("hostname")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let name = item
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let active = match item.get("active") {
            Some(Value::Bool(b)) => *b,
            Some(Value::String(s)) => s == "yes" || s == "true" || s == "1",
            _ => false,
        };
        hosts.push(HotspotHost {
            mac,
            ip,
            hostname,
            name,
            active,
        });
    }
    hosts
}

#[allow(dead_code)]
pub fn parse_ndmq_hotspot_xml(xml: &str) -> Vec<HotspotHost> {
    let mut hosts = Vec::new();
    for chunk in xml.split("<host>").skip(1) {
        let body = chunk.split("</host>").next().unwrap_or("");
        let mac = extract_tag(body, "mac").to_uppercase();
        if mac.is_empty() {
            continue;
        }
        let ip = extract_tag(body, "ip");
        let hostname = extract_tag(body, "hostname");
        let name = extract_tag(body, "name");
        let active = extract_tag(body, "active") == "yes";
        hosts.push(HotspotHost {
            mac,
            ip,
            hostname,
            name,
            active,
        });
    }
    hosts
}

fn extract_tag(xml: &str, tag: &str) -> String {
    let open = format!("<{}>", tag);
    let close = format!("</{}>", tag);
    if let Some(s) = xml.find(&open) {
        let rest = &xml[s + open.len()..];
        if let Some(e) = rest.find(&close) {
            return rest[..e].trim().to_string();
        }
    }
    String::new()
}

pub fn parse_proc_net_arp(content: &str) -> Vec<ArpEntry> {
    let mut out = Vec::new();
    for line in content.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() >= 4 {
            let ip = cols[0].to_string();
            let flags = cols[2];
            let mac = cols[3].to_uppercase();
            if mac == "00:00:00:00:00:00" || ip.starts_with("127.") {
                continue;
            }
            let reachable = flags != "0x0";
            out.push(ArpEntry { ip, mac, reachable });
        }
    }
    out
}

#[allow(dead_code)]
fn parse_ip_neigh(content: &str) -> Vec<ArpEntry> {
    let mut out = Vec::new();
    for line in content.lines() {
        if !line.contains("REACHABLE") && !line.contains("STALE") && !line.contains("DELAY") {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 4 {
            let ip = parts[0].to_string();
            if ip.starts_with("127.") || ip == "::1" {
                continue;
            }
            let mac = parts
                .iter()
                .position(|&p| p == "lladdr")
                .and_then(|idx| parts.get(idx + 1))
                .map(|m| m.to_uppercase())
                .unwrap_or_default();
            out.push(ArpEntry {
                ip,
                mac,
                reachable: line.contains("REACHABLE") || line.contains("DELAY"),
            });
        }
    }
    out
}

fn collect_router_ips() -> HashSet<String> {
    let mut set = HashSet::from([
        "127.0.0.1".to_string(),
        "::1".to_string(),
        "0.0.0.0".to_string(),
        "localhost".to_string(),
        "192.168.1.1".to_string(),
    ]);
    if let Ok(fib) = fs::read_to_string("/proc/net/fib_trie") {
        // Lightweight scan for local host IPs on Linux
        for line in fib.lines() {
            let t = line.trim();
            if let Some(ip) = t.strip_prefix("|-- ") {
                if !ip.contains('/') && ip.parse::<std::net::Ipv4Addr>().is_ok() && !ip.ends_with(".0") && !ip.ends_with(".255") {
                    if let Some(next_idx) = fib.find(line) {
                        let snippet = &fib[next_idx..fib.len().min(next_idx + 120)];
                        if snippet.contains("32 host LOCAL") {
                            set.insert(ip.to_string());
                        }
                    }
                }
            }
        }
    }
    set
}

fn is_router_or_loopback(ip: &str, router_ips: &HashSet<String>) -> bool {
    ip.is_empty()
        || ip.starts_with("127.")
        || ip == "::1"
        || ip == "0.0.0.0"
        || ip == "localhost"
        || router_ips.contains(ip)
}

fn is_private_ipv4(ip: &str) -> bool {
    let Ok(std::net::Ipv4Addr { .. }) = ip.parse::<std::net::Ipv4Addr>() else {
        return false;
    };
    let v4: std::net::Ipv4Addr = ip.parse().unwrap();
    v4.is_private()
}

fn load_clients_db(path: &std::path::Path) -> HashMap<String, ClientDbRecord> {
    let Ok(text) = fs::read_to_string(path) else {
        return HashMap::new();
    };
    let Ok(val) = serde_json::from_str::<Value>(&text) else {
        return HashMap::new();
    };
    let mut map = HashMap::new();
    if let Some(obj) = val.as_object() {
        for (k, v) in obj {
            if let Some(s) = v.as_str() {
                map.insert(
                    k.clone(),
                    ClientDbRecord {
                        name: s.to_string(),
                        group: String::new(),
                        zapret_mode: "default".to_string(),
                    },
                );
            } else if let Ok(rec) = serde_json::from_value::<ClientDbRecord>(v.clone()) {
                map.insert(k.clone(), rec);
            }
        }
    }
    map
}

fn save_clients_db(path: &std::path::Path, db: &HashMap<String, ClientDbRecord>) -> Result<(), String> {
    let json = serde_json::to_string_pretty(db).map_err(|e| e.to_string())?;
    fs::write(path, json).map_err(|e| e.to_string())
}

fn load_traffic_db(path: &std::path::Path) -> TrafficDbFile {
    if let Ok(text) = fs::read_to_string(path) {
        if let Ok(db) = serde_json::from_str::<TrafficDbFile>(&text) {
            return db;
        }
    }
    TrafficDbFile {
        last_updated: Local::now().to_rfc3339(),
        clients: HashMap::new(),
    }
}

fn collect_available_targets(cfg_text: &str) -> HashSet<String> {
    let mut set = HashSet::from([
        "DIRECT".to_string(),
        "REJECT".to_string(),
        "GLOBAL".to_string(),
    ]);
    for line in cfg_text.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("- name:") {
            let nm = rest.trim().trim_matches(|c| c == '"' || c == '\'').trim();
            if !nm.is_empty() {
                set.insert(nm.to_string());
            }
        }
    }
    set
}

fn rule_target_is_available(rule_line: &str, available: &HashSet<String>) -> bool {
    let parts: Vec<&str> = rule_line.trim().split(',').collect();
    let target = parts
        .last()
        .map(|s| s.trim().trim_matches(|c| c == '"' || c == '\''))
        .unwrap_or("");
    target.is_empty() || available.contains(target)
}

fn ensure_client_markers(lines: &mut Vec<String>) {
    if !lines.iter().any(|l| l.trim() == "# --- CLIENTS BYPASS RULES ---") {
        lines.insert(0, String::new());
        lines.insert(0, "# --- END CLIENTS BYPASS RULES ---".to_string());
        lines.insert(0, "# --- CLIENTS BYPASS RULES ---".to_string());
    }
    if !lines.iter().any(|l| l.trim() == "# --- CLIENTS VPN RULES ---") {
        lines.push(String::new());
        lines.push("# --- CLIENTS VPN RULES ---".to_string());
        lines.push("# --- END CLIENTS VPN RULES ---".to_string());
    }
}

#[derive(Clone, Copy)]
enum BlockAnchor {
    AfterAdblockReject,
    BeforeKeyword(&'static str),
}

fn find_bypass_insert_index(lines: &[String]) -> usize {
    let Some(rules_idx) = lines.iter().position(|l| l.trim() == "rules:") else {
        return lines.len();
    };
    let mut last_ad_reject: Option<usize> = None;
    let mut last_early_reject: Option<usize> = None;
    let mut first_vpn_idx: Option<usize> = None;

    for idx in (rules_idx + 1)..lines.len() {
        let line = &lines[idx];
        let trimmed = line.trim();
        if !line.is_empty()
            && !line.starts_with(' ')
            && !line.starts_with('\t')
            && !trimmed.starts_with('#')
        {
            break;
        }
        if !trimmed.starts_with('-') {
            continue;
        }
        let rule_part = trimmed
            .split('#')
            .next()
            .unwrap_or(trimmed)
            .trim()
            .to_lowercase();
        let is_reject = rule_part.ends_with(",reject") || rule_part.contains(",reject,");
        let is_direct = rule_part.ends_with(",direct") || rule_part.contains(",direct,");

        if !is_direct && !is_reject && first_vpn_idx.is_none() {
            first_vpn_idx = Some(idx);
        }

        if is_reject {
            if rule_part.contains("adlist")
                || rule_part.contains("adblock")
                || rule_part.contains("adguard")
                || rule_part.contains("ads")
            {
                last_ad_reject = Some(idx);
            } else if first_vpn_idx.is_none() {
                last_early_reject = Some(idx);
            }
        }
    }

    last_ad_reject
        .or(last_early_reject)
        .map(|i| i + 1)
        .unwrap_or(rules_idx + 1)
}

fn update_config_rules_block(
    lines: &mut Vec<String>,
    start_marker: &str,
    end_marker: &str,
    new_rules: &[String],
    anchor: BlockAnchor,
    keep_empty: bool,
) {
    loop {
        let Some(si) = lines.iter().position(|l| l.trim() == start_marker) else {
            break;
        };
        if let Some(rel_ei) = lines[si + 1..].iter().position(|l| l.trim() == end_marker) {
            lines.drain(si..=si + 1 + rel_ei);
        } else {
            lines.remove(si);
        }
    }
    lines.retain(|l| {
        let t = l.trim();
        t != start_marker && t != end_marker
    });

    if new_rules.is_empty() && !keep_empty {
        return;
    }

    let insert_at = match anchor {
        BlockAnchor::AfterAdblockReject => find_bypass_insert_index(lines),
        BlockAnchor::BeforeKeyword(kw) => lines
            .iter()
            .position(|l| l.trim().contains(kw))
            .or_else(|| lines.iter().position(|l| l.trim() == "rules:").map(|i| i + 1))
            .unwrap_or(lines.len()),
    };
    let mut block = vec![format!("  {}", start_marker)];
    block.extend(new_rules.iter().cloned());
    block.push(format!("  {}", end_marker));
    lines.splice(insert_at..insert_at, block);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_keenetic_rci_hotspot_json() {
        let sample = r#"{
          "host": [
            { "mac": "aa:bb:cc:dd:ee:ff", "ip": "192.168.1.50", "hostname": "iPhone", "name": "My Phone", "active": true },
            { "mac": "11:22:33:44:55:66", "ip": "192.168.1.99", "hostname": "TV", "name": "", "active": false }
          ]
        }"#;
        let hosts = parse_rci_hotspot_json(sample);
        assert_eq!(hosts.len(), 2);
        assert_eq!(hosts[0].mac, "AA:BB:CC:DD:EE:FF");
        assert!(hosts[0].active);
        assert!(!hosts[1].active);
    }

    #[test]
    fn parses_proc_net_arp() {
        let arp = "\
IP address       HW type     Flags       HW address            Mask     Device
192.168.1.10     0x1         0x2         aa:bb:cc:11:22:33     *        br0
192.168.1.11     0x1         0x0         00:00:00:00:00:00     *        br0
";
        let entries = parse_proc_net_arp(arp);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].ip, "192.168.1.10");
        assert_eq!(entries[0].mac, "AA:BB:CC:11:22:33");
        assert!(entries[0].reachable);
    }

    #[test]
    fn deserializes_zero_copy_conn_snapshot_and_hashes_ids() {
        let raw = r#"{
          "connections": [
            {
              "id": "conn-1",
              "download": 1200,
              "upload": 340,
              "chains": ["🚀Auto\u002dBest", "DIRECT"],
              "metadata": { "sourceIP": "::ffff:192.168.1.50", "host": "example.com" }
            },
            {
              "id": "conn-2",
              "download": 500,
              "upload": 100,
              "chains": ["DIRECT"],
              "metadata": { "sourceIP": "192.168.1.51" }
            }
          ]
        }"#;
        let snap: ConnSnapshot = serde_json::from_str(raw).unwrap();
        assert_eq!(snap.connections.len(), 2);
        assert_eq!(snap.connections[0].id.as_ref(), "conn-1");
        assert_eq!(snap.connections[0].chains[0].as_ref(), "🚀Auto-Best");
        assert_eq!(snap.connections[0].metadata.source_ip.as_ref(), "::ffff:192.168.1.50");
        assert_ne!(hash_conn_id("conn-1"), hash_conn_id("conn-2"));
        assert_eq!(hash_conn_id("conn-1"), hash_conn_id("conn-1"));
    }

    #[test]
    fn places_bypass_rules_at_top_of_rules_and_heals_duplicate_markers() {
        let initial = "\
rules:
  - RULE-SET,adlist@domain,REJECT
  # --- END CLIENTS ZAPRET RULES ---
  - RULE-SET,youtube@domain,YouTube
  # --- CLIENTS ZAPRET RULES ---
  # --- END CLIENTS ZAPRET RULES ---
  # --- CLIENTS ZAPRET RULES ---
  # --- END CLIENTS ZAPRET RULES ---
  - IP-CIDR,149.154.167.0/20,Telegram,no-resolve
  # --- CLIENTS BYPASS RULES ---
  # --- END CLIENTS BYPASS RULES ---
  # --- DYNAMIC RULES ---
  # --- END DYNAMIC RULES ---
  - MATCH,DIRECT";

        let mut lines: Vec<String> = initial.lines().map(|l| l.to_string()).collect();
        let bypass = vec!["  - SRC-IP-CIDR,192.168.1.97/32,DIRECT".to_string()];
        update_config_rules_block(
            &mut lines,
            "# --- CLIENTS BYPASS RULES ---",
            "# --- END CLIENTS BYPASS RULES ---",
            &bypass,
            BlockAnchor::AfterAdblockReject,
            true,
        );
        update_config_rules_block(
            &mut lines,
            "# --- CLIENTS ZAPRET RULES ---",
            "# --- END CLIENTS ZAPRET RULES ---",
            &[],
            BlockAnchor::BeforeKeyword("RULE-SET,youtube@domain"),
            false,
        );

        let adlist_pos = lines
            .iter()
            .position(|l| l.contains("RULE-SET,adlist@domain,REJECT"))
            .unwrap();
        let bypass_pos = lines
            .iter()
            .position(|l| l.contains("- SRC-IP-CIDR,192.168.1.97/32,DIRECT"))
            .unwrap();
        let tg_pos = lines
            .iter()
            .position(|l| l.contains("149.154.167.0/20,Telegram"))
            .unwrap();
        let yt_pos = lines
            .iter()
            .position(|l| l.contains("RULE-SET,youtube@domain,YouTube"))
            .unwrap();

        assert!(adlist_pos < bypass_pos);
        assert!(bypass_pos < yt_pos);
        assert!(bypass_pos < tg_pos);
        assert!(!lines.iter().any(|l| l.contains("CLIENTS ZAPRET RULES")));
    }
}
