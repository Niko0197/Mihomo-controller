import { useEffect, useState } from 'react';
import { Shield, RefreshCw, Save } from 'lucide-react';
import { apiJson } from '../api';
import { DnsConfig } from '../types';

const PRESETS: Record<string, { label: string; primary: string[]; fallback: string[] }> = {
  adguard: {
    label: '🛡️ AdGuard (DoH + AdBlock)',
    primary: ['https://dns.adguard-dns.com/dns-query', '94.140.14.14', '94.140.15.15'],
    fallback: ['94.140.14.14', '94.140.15.15'],
  },
  cloudflare: {
    label: '⚡ Cloudflare (1.1.1.1 DoH)',
    primary: ['https://1.1.1.1/dns-query', '1.1.1.1', '1.0.0.1'],
    fallback: ['1.0.0.1', '1.1.1.1'],
  },
  quad9: {
    label: '🔒 Quad9 (DoH)',
    primary: ['https://dns.quad9.net/dns-query', '9.9.9.9'],
    fallback: ['149.112.112.112'],
  },
  google: {
    label: '🌐 Google (8.8.8.8 DoH)',
    primary: ['https://dns.google/dns-query', '8.8.8.8', '8.8.4.4'],
    fallback: ['8.8.4.4'],
  },
  yandex: {
    label: '🇷🇺 Yandex DNS (RU)',
    primary: ['77.88.8.8', '77.88.8.1'],
    fallback: ['77.88.8.8', '77.88.8.1'],
  },
};

export function DnsTab({
  onToast,
}: {
  onToast: (t: string, k?: 'success' | 'error') => void;
}) {
  const [dns, setDns] = useState<DnsConfig | null>(null);
  const [saving, setSaving] = useState(false);

  const load = async () => {
    try {
      const res = await apiJson<{ dns: DnsConfig }>('/api/dns');
      setDns(res.dns);
    } catch (e) {
      onToast(`Ошибка загрузки DNS: ${(e as Error).message}`, 'error');
    }
  };

  useEffect(() => {
    load();
  }, []);

  if (!dns) return <div className="card">Загрузка настроек DNS...</div>;

  const save = async () => {
    setSaving(true);
    try {
      const res = await apiJson<{ message?: string }>('/api/dns', {
        method: 'POST',
        body: JSON.stringify(dns),
      });
      onToast(res.message || 'DNS настройки применены', 'success');
    } catch (e) {
      onToast((e as Error).message, 'error');
    } finally {
      setSaving(false);
    }
  };

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
      <div className="card">
        <div className="card-header">
          <h3 className="card-title">
            <Shield size={16} /> Настройка DNS и Резолвера Mihomo
          </h3>
          <div style={{ display: 'flex', gap: 8 }}>
            <span className="badge-pill green">Режим: {dns.enhanced_mode}</span>
            <button className="btn btn-sm" onClick={load}>
              <RefreshCw size={13} /> Обновить
            </button>
          </div>
        </div>

        <div className="preset-chips" style={{ marginBottom: 14 }}>
          {Object.entries(PRESETS).map(([k, p]) => (
            <button
              key={k}
              className="preset-chip"
              onClick={() => setDns({ ...dns, nameserver: p.primary })}
            >
              {p.label}
            </button>
          ))}
        </div>

        <div className="grid-2">
          <div>
            <div style={{ fontSize: 12, color: 'var(--text-muted)', marginBottom: 4 }}>
              Основные DNS-серверы (nameserver)
            </div>
            <textarea
              className="textarea mono"
              rows={4}
              value={dns.nameserver.join('\n')}
              onChange={(e) =>
                setDns({
                  ...dns,
                  nameserver: e.target.value.split('\n').map((s) => s.trim()).filter(Boolean),
                })
              }
            />
          </div>

          <div>
            <div style={{ fontSize: 12, color: 'var(--text-muted)', marginBottom: 4 }}>
              Bootstrap DNS (default-nameserver — нужен для старта DoH и Wi-Fi!)
            </div>
            <textarea
              className="textarea mono"
              rows={4}
              value={dns.default_nameserver.join('\n')}
              onChange={(e) =>
                setDns({
                  ...dns,
                  default_nameserver: e.target.value.split('\n').map((s) => s.trim()).filter(Boolean),
                })
              }
            />
          </div>
        </div>

        <div className="grid-2" style={{ marginTop: 12 }}>
          <div>
            <label style={{ display: 'flex', alignItems: 'center', gap: 8, marginBottom: 6 }}>
              <input
                type="checkbox"
                checked={dns.fallback_enabled}
                onChange={(e) => setDns({ ...dns, fallback_enabled: e.target.checked })}
              />
              <span>Резервный DNS (Fallback)</span>
            </label>
            <textarea
              className="textarea mono"
              rows={3}
              disabled={!dns.fallback_enabled}
              value={dns.fallback.join('\n')}
              onChange={(e) =>
                setDns({
                  ...dns,
                  fallback: e.target.value.split('\n').map((s) => s.trim()).filter(Boolean),
                })
              }
            />
          </div>

          <div>
            <div style={{ fontSize: 12, color: 'var(--text-muted)', marginBottom: 4 }}>
              Wi-Fi Safe fake-ip-filter (исключения Captive Portal / LAN / NTP)
            </div>
            <textarea
              className="textarea mono"
              rows={3}
              value={dns.fake_ip_filter.join('\n')}
              onChange={(e) =>
                setDns({
                  ...dns,
                  fake_ip_filter: e.target.value.split('\n').map((s) => s.trim()).filter(Boolean),
                })
              }
            />
          </div>
        </div>

        <div className="grid-4" style={{ marginTop: 12 }}>
          <div>
            <div style={{ fontSize: 12, color: 'var(--text-muted)', marginBottom: 4 }}>enhanced-mode</div>
            <select
              className="select"
              value={dns.enhanced_mode}
              onChange={(e) => setDns({ ...dns, enhanced_mode: e.target.value })}
            >
              <option value="redir-host">redir-host (Рекомендуется для роутера)</option>
              <option value="fake-ip">fake-ip (Виртуальный пул с Wi-Fi фильтром)</option>
            </select>
          </div>
          <div>
            <div style={{ fontSize: 12, color: 'var(--text-muted)', marginBottom: 4 }}>listen</div>
            <input
              className="input mono"
              value={dns.listen}
              onChange={(e) => setDns({ ...dns, listen: e.target.value })}
            />
          </div>
          <label style={{ display: 'flex', alignItems: 'center', gap: 8, paddingTop: 18 }}>
            <input
              type="checkbox"
              checked={dns.ipv6}
              onChange={(e) => setDns({ ...dns, ipv6: e.target.checked })}
            />
            IPv6 DNS
          </label>
          <label style={{ display: 'flex', alignItems: 'center', gap: 8, paddingTop: 18 }}>
            <input
              type="checkbox"
              checked={dns.fallback_filter_geoip}
              onChange={(e) => setDns({ ...dns, fallback_filter_geoip: e.target.checked })}
            />
            Fallback GeoIP ({dns.fallback_filter_geoip_code})
          </label>
        </div>

        <div style={{ marginTop: 14 }}>
          <button className="btn btn-primary" disabled={saving} onClick={save}>
            <Save size={14} /> {saving ? 'Сохранение...' : 'Применить настройки DNS'}
          </button>
        </div>
      </div>
    </div>
  );
}
