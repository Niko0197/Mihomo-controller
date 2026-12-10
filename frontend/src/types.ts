export type TabId =
  | 'proxies-dashboard'
  | 'subs'
  | 'import'
  | 'clients'
  | 'traffic'
  | 'connections'
  | 'packet-monitor'
  | 'logs'
  | 'trace'
  | 'dns'
  | 'dpi'
  | 'rules'
  | 'editor'
  | 'leak'
  | 'updates';

export interface SystemStats {
  cpu: number;
  ramUsedPercent: number;
  ramUsedMb: number;
  ramTotalMb: number;
  temp: number;
  uptimeSec: number;
  controllerRamMb: number;
  controllerHeapUsedMb: number;
}

export interface DiagnosticCheck {
  id: string;
  title: string;
  status: 'ok' | 'warn' | 'error';
  detail: string;
}

export interface SystemDiagnostics {
  success: boolean;
  arch: string;
  activeConfigPath: string;
  xkeenInitScript: string | null;
  mihomoController: string;
  mihomoSecretConfigured: boolean;
  mihomoApiStatus: number;
  rciAvailable: boolean;
  ciadpiInstalled: boolean;
  checks: DiagnosticCheck[];
}

export interface ProxyItem {
  name: string;
  type: string;
  now?: string;
  all?: string[];
  history?: { time: string; delay: number }[];
}

export interface ProviderConfig {
  name: string;
  url: string;
  path: string;
  interval: number;
  deviceName?: string;
  hwid?: string;
  userAgent?: string;
  deviceOs?: string;
  verOs?: string;
  deviceModel?: string;
  clientPreset?: string;
  headers?: Record<string, string>;
  groupType?: string;
  groupUrl?: string;
  groupInterval?: number;
  groupTolerance?: number;
  groupStrategy?: string;
  groupLazy?: boolean;
  groupExpectedStatus?: string;
  count?: number;
  updatedAt?: string | null;
}

export interface ClientInfo {
  ip: string;
  mac: string;
  name: string;
  group: string;
  zapretMode: string;
  vpnEnabled: boolean;
  active: boolean;
  downSpeed: number;
  upSpeed: number;
  vpnDownload: number;
  vpnUpload: number;
  directDownload: number;
  directUpload: number;
  vpnDownloadTotal: number;
  vpnUploadTotal: number;
  directDownloadTotal: number;
  directUploadTotal: number;
  altIps?: string[];
}

export interface ConnectionItem {
  id: string;
  metadata: {
    network: string;
    type: string;
    sourceIP: string;
    destinationIP: string;
    sourcePort: string;
    destinationPort: string;
    host: string;
    dnsMode?: string;
    processPath?: string;
  };
  upload: number;
  download: number;
  start: string;
  chains: string[];
  rule: string;
  rulePayload?: string;
}

export interface DnsConfig {
  enable: boolean;
  ipv6: boolean;
  enhanced_mode: string;
  listen: string;
  default_nameserver: string[];
  nameserver: string[];
  fallback_enabled: boolean;
  fallback: string[];
  fallback_filter_geoip: boolean;
  fallback_filter_geoip_code: string;
  fallback_filter_ipcidr: string[];
  fake_ip_range: string;
  fake_ip_filter: string[];
  use_hosts: boolean;
}

export interface DpiPreset {
  id: string;
  name: string;
  desc: string;
  args: string;
}

export interface DpiTestResult {
  args: string;
  success: boolean;
  youtubeOk: boolean;
  discordOk: boolean;
  speedMbps: number;
  pingMs: number;
  status: string;
  testedAt: string;
  error?: string;
}

export interface BenchmarkItem extends DpiTestResult {
  id: string;
  name: string;
  desc: string;
}

export interface DpiSlot {
  id: string;
  name: string;
  service: string;
  binary: string;
  port: number;
  locked: boolean;
  currentArgs: string;
  lastTest: DpiTestResult | null;
  history: { appliedAt: string; args: string }[];
}

export interface DpiSettings {
  slots: Record<string, DpiSlot>;
  autoHeal: {
    enabled: boolean;
    intervalHours: number;
    minSpeedMbps: number;
    lastRun: string | null;
    lastLog: string;
  };
  lastBenchmark: {
    testedAt: string;
    results: BenchmarkItem[];
  } | null;
}

export interface RuleEntry {
  type: string;
  value: string;
  target: string;
  noResolve: boolean;
  dynamic: boolean;
  lineIndex: number;
  originalLine: string;
}

export interface MihomoRelease {
  tag_name: string;
  name: string;
  prerelease: boolean;
  published_at: string;
  body: string;
  changes: string[];
  download_url: string | null;
  asset_name: string | null;
}

export interface LeakedDomain {
  timestamp: string;
  domain: string;
  chain: string;
  rule: string;
}
