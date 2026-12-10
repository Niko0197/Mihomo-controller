import { useEffect, useState } from 'react';
import { RefreshCw, Trash2 } from 'lucide-react';
import { apiJson, formatBytes } from '../api';
import { ConnectionItem } from '../types';

export function ConnectionsTab({
  onToast,
}: {
  onToast: (t: string, k?: 'success' | 'error') => void;
}) {
  const [conns, setConns] = useState<ConnectionItem[]>([]);
  const [search, setSearch] = useState('');

  const load = async () => {
    try {
      const res = await apiJson<{ connections?: ConnectionItem[] }>('/api/xkeen/connections');
      setConns(res.connections || []);
    } catch {
      // ignore
    }
  };

  useEffect(() => {
    load();
    const t = setInterval(load, 2500);
    return () => clearInterval(t);
  }, []);

  const filtered = conns.filter((c) => {
    const q = search.trim().toLowerCase();
    if (!q) return true;
    const host = (c.metadata.host || c.metadata.destinationIP || '').toLowerCase();
    return (
      host.includes(q) ||
      c.metadata.sourceIP.includes(q) ||
      (c.chains || []).join(' ').toLowerCase().includes(q) ||
      (c.rule || '').toLowerCase().includes(q)
    );
  });

  const closeOne = async (id: string) => {
    await apiJson(`/api/xkeen/connections/${encodeURIComponent(id)}`, { method: 'DELETE' });
    load();
  };

  const closeAll = async () => {
    await apiJson('/api/xkeen/connections', { method: 'DELETE' });
    onToast('Все соединения закрыты', 'success');
    load();
  };

  return (
    <div className="card full-height-card">
      <div className="card-header">
        <h3 className="card-title">Активные соединения ({filtered.length})</h3>
        <div className="toolbar-row">
          <input
            className="input"
            style={{ width: 230, maxWidth: '100%' }}
            placeholder="Фильтр по хосту, IP, цепочке..."
            value={search}
            onChange={(e) => setSearch(e.target.value)}
          />
          <button className="btn btn-sm" onClick={load}>
            <RefreshCw size={14} />
          </button>
          <button className="btn btn-danger btn-sm" onClick={closeAll}>
            <Trash2 size={14} /> Закрыть все
          </button>
        </div>
      </div>

      <div className="table-wrap table-scroll">
        <table>
          <thead>
            <tr>
              <th>Хост / Назначение</th>
              <th>Клиент</th>
              <th>Сеть</th>
              <th>Правило</th>
              <th>Цепочка</th>
              <th>Трафик</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            {filtered.slice(0, 150).map((c) => (
              <tr key={c.id}>
                <td>
                  <strong>{c.metadata.host || c.metadata.destinationIP}</strong>
                  <div className="mono" style={{ fontSize: 11, color: 'var(--text-muted)' }}>
                    {c.metadata.destinationIP}:{c.metadata.destinationPort}
                  </div>
                </td>
                <td className="mono" style={{ fontSize: 12 }}>
                  {c.metadata.sourceIP}:{c.metadata.sourcePort}
                </td>
                <td>
                  <span className="badge-pill">{c.metadata.network?.toUpperCase()}</span>
                </td>
                <td style={{ fontSize: 12 }}>{c.rule}</td>
                <td style={{ fontSize: 12 }}>{(c.chains || []).join(' ← ')}</td>
                <td className="mono" style={{ fontSize: 12 }}>
                  ↓{formatBytes(c.download)} / ↑{formatBytes(c.upload)}
                </td>
                <td>
                  <button className="icon-btn" onClick={() => closeOne(c.id)} title="Разорвать">
                    <Trash2 size={13} />
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}
