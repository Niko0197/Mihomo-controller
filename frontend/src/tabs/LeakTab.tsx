import { useEffect, useState } from 'react';
import { RefreshCw, Check } from 'lucide-react';
import { apiJson } from '../api';
import { LeakedDomain } from '../types';

export function LeakTab({
  onToast,
}: {
  onToast: (t: string, k?: 'success' | 'error') => void;
}) {
  const [domains, setDomains] = useState<LeakedDomain[]>([]);
  const [groups, setGroups] = useState<string[]>([]);
  const [selected, setSelected] = useState<Record<string, string>>({});

  const load = async () => {
    const res = await apiJson<{ domains: LeakedDomain[]; groups: string[] }>('/api/data');
    setDomains(res.domains || []);
    setGroups(res.groups || []);
  };

  useEffect(() => {
    load();
  }, []);

  const applySelected = async () => {
    const assignments = Object.entries(selected).map(([domain, group]) => ({ domain, group }));
    if (assignments.length === 0) return;
    await apiJson('/api/apply', {
      method: 'POST',
      body: JSON.stringify({ assignments }),
    });
    onToast('Правила для утекших доменов применены', 'success');
    setSelected({});
    load();
  };

  return (
    <div className="card">
      <div className="card-header">
        <h3 className="card-title">Утекшие российские домены ({domains.length})</h3>
        <div style={{ display: 'flex', gap: 8 }}>
          <button className="btn btn-sm" onClick={load}>
            <RefreshCw size={13} /> Обновить
          </button>
          <button
            className="btn btn-primary btn-sm"
            disabled={Object.keys(selected).length === 0}
            onClick={applySelected}
          >
            <Check size={13} /> Применить ({Object.keys(selected).length})
          </button>
        </div>
      </div>

      {domains.length === 0 ? (
        <div style={{ color: 'var(--text-muted)' }}>
          Утечек российских доменов через VPN не обнаружено.
        </div>
      ) : (
        <div className="table-wrap">
          <table>
            <thead>
              <tr>
                <th>Время</th>
                <th>Домен</th>
                <th>Цепочка</th>
                <th>Направить в</th>
              </tr>
            </thead>
            <tbody>
              {domains.map((d) => (
                <tr key={`${d.timestamp}-${d.domain}`}>
                  <td style={{ fontSize: 12, color: 'var(--text-muted)' }}>{d.timestamp}</td>
                  <td className="mono">{d.domain}</td>
                  <td style={{ fontSize: 12 }}>{d.chain}</td>
                  <td>
                    <select
                      className="select"
                      style={{ width: 170 }}
                      value={selected[d.domain] || ''}
                      onChange={(e) => {
                        const val = e.target.value;
                        setSelected((prev) => {
                          const next = { ...prev };
                          if (!val) delete next[d.domain];
                          else next[d.domain] = val;
                          return next;
                        });
                      }}
                    >
                      <option value="">— Пропустить —</option>
                      {groups.map((g) => (
                        <option key={g} value={g}>{g}</option>
                      ))}
                    </select>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}
