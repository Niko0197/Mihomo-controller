import { useState } from 'react';
import { Radar } from 'lucide-react';
import { apiJson } from '../api';

interface TraceResponse {
  domain: string;
  ips: string[];
  matchedRule: string | null;
  matchedPolicy: string | null;
  chain: string[];
  finalProxy: string;
  finalProxyType: string;
  finalProxyDelay: number | null;
  steps: { rule: string; matched: boolean; reason: string }[];
}

export function TraceTab({
  onToast,
}: {
  onToast: (t: string, k?: 'success' | 'error') => void;
}) {
  const [domain, setDomain] = useState('');
  const [res, setRes] = useState<TraceResponse | null>(null);
  const [busy, setBusy] = useState(false);

  const runTrace = async (targetDomain?: string) => {
    const q = (targetDomain ?? domain).trim();
    if (!q) return;
    if (targetDomain) setDomain(targetDomain);
    setBusy(true);
    try {
      const data = await apiJson<TraceResponse>(
        `/api/xkeen/trace?domain=${encodeURIComponent(q)}`
      );
      setRes(data);
    } catch (e) {
      onToast(`Ошибка трассировки: ${(e as Error).message}`, 'error');
    } finally {
      setBusy(false);
    }
  };

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 14, flex: 1, minHeight: 0 }}>
      <div className="card">
        <div className="card-header">
          <h3 className="card-title">
            <Radar size={16} /> Трассировка маршрута домена
          </h3>
        </div>
        <div className="toolbar-row">
          <input
            className="input"
            style={{ flex: '1 1 240px' }}
            placeholder="Например: youtube.com или captive.apple.com"
            value={domain}
            onChange={(e) => setDomain(e.target.value)}
            onKeyDown={(e) => e.key === 'Enter' && runTrace()}
          />
          <button className="btn btn-primary" disabled={busy} onClick={() => runTrace()}>
            Проверить
          </button>
        </div>
        <div className="preset-chips" style={{ marginTop: 10 }}>
          {['youtube.com', 'google.com', 'captive.apple.com', 'ya.ru', 'discord.com'].map((d) => (
            <button key={d} className="preset-chip" onClick={() => runTrace(d)}>
              {d}
            </button>
          ))}
        </div>
      </div>

      {res && (
        <div className="card full-height-card">
          <div className="grid-4" style={{ marginBottom: 14 }}>
            <div className="stat-tile">
              <div className="stat-tile-label">Домен</div>
              <div className="stat-tile-value" style={{ fontSize: 15 }}>{res.domain}</div>
            </div>
            <div className="stat-tile">
              <div className="stat-tile-label">IP адреса (DNS)</div>
              <div className="stat-tile-value mono" style={{ fontSize: 13 }}>
                {res.ips.join(', ') || '—'}
              </div>
            </div>
            <div className="stat-tile">
              <div className="stat-tile-label">Сработавшее правило</div>
              <div className="stat-tile-value" style={{ fontSize: 13, color: 'var(--accent)' }}>
                {res.matchedRule || '—'}
              </div>
            </div>
            <div className="stat-tile">
              <div className="stat-tile-label">Итоговый выход</div>
              <div className="stat-tile-value" style={{ fontSize: 14, color: 'var(--green)' }}>
                {res.chain.join(' → ')}
              </div>
            </div>
          </div>

          <div style={{ fontSize: 12, color: 'var(--text-muted)', marginBottom: 6 }}>
            Проверено правил до совпадения: {res.steps.length}
          </div>
          <div className="log-console">
            {res.steps.map((s, i) => (
              <div key={i} style={{ color: s.matched ? 'var(--green)' : 'var(--text-muted)' }}>
                {s.matched ? '✓ ' : '· '}
                {s.rule} — {s.reason}
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
