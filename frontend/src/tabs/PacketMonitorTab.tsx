import { useEffect, useState } from 'react';
import { Pause, Play } from 'lucide-react';
import { apiJson, formatBytes } from '../api';
import { ConnectionItem } from '../types';

export function PacketMonitorTab() {
  const [items, setItems] = useState<ConnectionItem[]>([]);
  const [paused, setPaused] = useState(false);
  const [filter, setFilter] = useState('');

  useEffect(() => {
    if (paused) return;
    const poll = () => {
      apiJson<{ connections?: ConnectionItem[] }>('/api/xkeen/connections')
        .then((d) => setItems(d.connections || []))
        .catch(() => {});
    };
    poll();
    const t = setInterval(poll, 2000);
    return () => clearInterval(t);
  }, [paused]);

  const tcpCount = items.filter((c) => c.metadata.network?.toLowerCase() === 'tcp').length;
  const udpCount = items.filter((c) => c.metadata.network?.toLowerCase() === 'udp').length;
  const filtered = items.filter((c) => {
    const q = filter.trim().toLowerCase();
    if (!q) return true;
    return (
      (c.metadata.host || '').toLowerCase().includes(q) ||
      c.metadata.sourceIP.includes(q) ||
      c.metadata.destinationIP.includes(q)
    );
  });

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 14, flex: 1, minHeight: 0 }}>
      <div className="grid-4">
        <div className="stat-tile">
          <div className="stat-tile-label">Всего потоков</div>
          <div className="stat-tile-value">{items.length}</div>
        </div>
        <div className="stat-tile">
          <div className="stat-tile-label">TCP</div>
          <div className="stat-tile-value" style={{ color: 'var(--green)' }}>{tcpCount}</div>
        </div>
        <div className="stat-tile">
          <div className="stat-tile-label">UDP</div>
          <div className="stat-tile-value" style={{ color: 'var(--accent)' }}>{udpCount}</div>
        </div>
        <div className="stat-tile">
          <div className="stat-tile-label">Управление</div>
          <button className="btn btn-sm" onClick={() => setPaused((p) => !p)}>
            {paused ? <Play size={13} /> : <Pause size={13} />}
            {paused ? 'Возобновить' : 'Пауза'}
          </button>
        </div>
      </div>

      <div className="card full-height-card">
        <div className="card-header">
          <h3 className="card-title">Поток пакетов и соединений</h3>
          <input
            className="input"
            style={{ width: 250, maxWidth: '100%' }}
            placeholder="Фильтр..."
            value={filter}
            onChange={(e) => setFilter(e.target.value)}
          />
        </div>
        <div className="log-console">
          {filtered.slice(0, 120).map((c) => (
            <div key={c.id} style={{ padding: '2px 0', borderBottom: '1px solid rgba(255,255,255,0.03)' }}>
              <span style={{ color: 'var(--accent)' }}>[{c.metadata.network?.toUpperCase()}]</span>{' '}
              <span>{c.metadata.sourceIP}:{c.metadata.sourcePort}</span> →{' '}
              <strong>{c.metadata.host || c.metadata.destinationIP}:{c.metadata.destinationPort}</strong>{' '}
              <span style={{ color: 'var(--green)' }}>[{(c.chains || []).join(' → ')}]</span>{' '}
              <span style={{ color: 'var(--text-muted)' }}>
                ({c.rule}) ↓{formatBytes(c.download)} ↑{formatBytes(c.upload)}
              </span>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
