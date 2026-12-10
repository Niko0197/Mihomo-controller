import { useEffect, useState } from 'react';
import { RefreshCw, Edit3 } from 'lucide-react';
import { apiJson, formatBytes, formatSpeed } from '../api';
import { ClientInfo } from '../types';

export function ClientsTab({
  onToast,
}: {
  onToast: (t: string, k?: 'success' | 'error') => void;
}) {
  const [clients, setClients] = useState<ClientInfo[]>([]);
  const [groups, setGroups] = useState<string[]>([]);
  const [search, setSearch] = useState('');
  const [trafficView, setTrafficView] = useState<'month' | 'total'>('month');

  const load = async () => {
    try {
      const res = await apiJson<{ clients: ClientInfo[]; groups: string[] }>('/api/clients');
      setClients(res.clients || []);
      setGroups(res.groups || []);
    } catch {
      // ignore poll error
    }
  };

  useEffect(() => {
    load();
    const t = setInterval(load, 4000);
    return () => clearInterval(t);
  }, []);

  const filtered = clients.filter((c) => {
    const q = search.trim().toLowerCase();
    if (!q) return true;
    return (
      c.ip.toLowerCase().includes(q) ||
      c.mac.toLowerCase().includes(q) ||
      c.name.toLowerCase().includes(q)
    );
  });

  const rename = async (c: ClientInfo) => {
    const next = prompt(`Имя устройства (${c.ip}):`, c.name || '');
    if (next === null) return;
    await apiJson('/api/clients/rename', {
      method: 'POST',
      body: JSON.stringify({ ip: c.ip, name: next }),
    });
    onToast(`Имя для ${c.ip} обновлено`, 'success');
    load();
  };

  return (
    <div className="card full-height-card">
      <div className="card-header">
        <div className="toolbar-row">
          <h3 className="card-title">Устройства сети ({filtered.length})</h3>
          <div className="subtabs">
            <button
              className={`subtab-btn ${trafficView === 'month' ? 'active' : ''}`}
              onClick={() => setTrafficView('month')}
            >
              За месяц
            </button>
            <button
              className={`subtab-btn ${trafficView === 'total' ? 'active' : ''}`}
              onClick={() => setTrafficView('total')}
            >
              За всё время
            </button>
          </div>
        </div>
        <div className="toolbar-row">
          <input
            className="input"
            style={{ width: 220, maxWidth: '100%' }}
            placeholder="Поиск по имени, IP, MAC..."
            value={search}
            onChange={(e) => setSearch(e.target.value)}
          />
          <button className="btn btn-sm" onClick={load}>
            <RefreshCw size={14} /> Обновить
          </button>
        </div>
      </div>

      <div className="table-wrap table-scroll">
        <table>
          <thead>
            <tr>
              <th>Устройство</th>
              <th>Статус</th>
              <th>Скорость</th>
              <th>VPN трафик</th>
              <th>Direct трафик</th>
              <th>VPN</th>
              <th>Группа / ByeDPI</th>
            </tr>
          </thead>
          <tbody>
            {filtered.map((c) => {
              const vpnDn = trafficView === 'month' ? c.vpnDownload : c.vpnDownloadTotal;
              const vpnUp = trafficView === 'month' ? c.vpnUpload : c.vpnUploadTotal;
              const dirDn = trafficView === 'month' ? c.directDownload : c.directDownloadTotal;
              const dirUp = trafficView === 'month' ? c.directUpload : c.directUploadTotal;
              return (
                <tr key={c.ip}>
                  <td>
                    <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
                      <strong>{c.name || c.ip}</strong>
                      <button className="icon-btn" style={{ width: 24, height: 24 }} onClick={() => rename(c)}>
                        <Edit3 size={12} />
                      </button>
                    </div>
                    <div className="mono" style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                      {c.ip} · {c.mac || '—'}
                    </div>
                  </td>
                  <td>
                    <span className={`badge-pill ${c.active ? 'green' : ''}`}>
                      {c.active ? 'Онлайн' : 'Офлайн'}
                    </span>
                  </td>
                  <td className="mono" style={{ fontSize: 12 }}>
                    <div>↓ {formatSpeed(c.downSpeed)}</div>
                    <div style={{ color: 'var(--text-muted)' }}>↑ {formatSpeed(c.upSpeed)}</div>
                  </td>
                  <td className="mono" style={{ fontSize: 12 }}>
                    <div>↓ {formatBytes(vpnDn)}</div>
                    <div style={{ color: 'var(--text-muted)' }}>↑ {formatBytes(vpnUp)}</div>
                  </td>
                  <td className="mono" style={{ fontSize: 12 }}>
                    <div>↓ {formatBytes(dirDn)}</div>
                    <div style={{ color: 'var(--text-muted)' }}>↑ {formatBytes(dirUp)}</div>
                  </td>
                  <td>
                    <label className="switch">
                      <input
                        type="checkbox"
                        checked={c.vpnEnabled}
                        onChange={async (e) => {
                          await apiJson('/api/clients/toggle', {
                            method: 'POST',
                            body: JSON.stringify({ ip: c.ip, vpnEnabled: e.target.checked }),
                          });
                          onToast(`Правила для ${c.ip} обновлены`, 'success');
                          load();
                        }}
                      />
                      <span className="slider" />
                    </label>
                  </td>
                  <td>
                    <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                      <select
                        className="select"
                        style={{ width: 145 }}
                        disabled={!c.vpnEnabled}
                        value={c.group}
                        onChange={async (e) => {
                          await apiJson('/api/clients/group', {
                            method: 'POST',
                            body: JSON.stringify({ ip: c.ip, group: e.target.value }),
                          });
                          onToast(`${c.ip} → ${e.target.value}`, 'success');
                          load();
                        }}
                      >
                        {groups.map((g) => (
                          <option key={g} value={g}>
                            {g}
                          </option>
                        ))}
                      </select>
                      <select
                        className="select"
                        style={{ width: 145 }}
                        value={c.zapretMode || 'default'}
                        onChange={async (e) => {
                          await apiJson('/api/clients/zapret', {
                            method: 'POST',
                            body: JSON.stringify({ ip: c.ip, mode: e.target.value }),
                          });
                          onToast(`ByeDPI профиль для ${c.ip} обновлён`, 'success');
                          load();
                        }}
                      >
                        <option value="default">⚡ По умолчанию</option>
                        <option value="nfqws1">⚡ ByeDPI 1 (ТВ)</option>
                        <option value="nfqws2">⚡ ByeDPI 2 (ПК/Тел)</option>
                      </select>
                    </div>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </div>
  );
}
