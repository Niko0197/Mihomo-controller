import { useEffect, useState } from 'react';
import { Plus, Trash2, ArrowUp, ArrowDown } from 'lucide-react';
import { apiJson } from '../api';
import { RuleEntry } from '../types';

export function RulesTab({
  onToast,
}: {
  onToast: (t: string, k?: 'success' | 'error') => void;
}) {
  const [rules, setRules] = useState<RuleEntry[]>([]);
  const [targets, setTargets] = useState<string[]>([]);
  const [ruleType, setRuleType] = useState('DOMAIN-SUFFIX');
  const [value, setValue] = useState('');
  const [target, setTarget] = useState('DIRECT');
  const [search, setSearch] = useState('');

  const load = async () => {
    const [rRes, tRes] = await Promise.all([
      apiJson<{ rules: RuleEntry[] }>('/api/config/dynamic-rules'),
      apiJson<{ targets: string[] }>('/api/config/routing-groups'),
    ]);
    setRules(rRes.rules || []);
    setTargets(tRes.targets || []);
  };

  useEffect(() => {
    load();
  }, []);

  const addRule = async () => {
    if (!value.trim()) return;
    try {
      await apiJson('/api/config/dynamic-rules', {
        method: 'POST',
        body: JSON.stringify({ type: ruleType, value: value.trim(), target }),
      });
      onToast('Правило добавлено', 'success');
      setValue('');
      load();
    } catch (e) {
      onToast((e as Error).message, 'error');
    }
  };

  const moveRule = async (from: RuleEntry, to: RuleEntry, position: 'before' | 'after') => {
    try {
      await apiJson('/api/config/dynamic-rules/reorder', {
        method: 'POST',
        body: JSON.stringify({
          fromLineIndex: from.lineIndex,
          toLineIndex: to.lineIndex,
          position,
          fromRule: from,
          toRule: to,
        }),
      });
      load();
    } catch (e) {
      onToast((e as Error).message, 'error');
    }
  };

  const filtered = rules.filter((r) => {
    const q = search.trim().toLowerCase();
    if (!q) return true;
    return (
      r.value.toLowerCase().includes(q) ||
      r.target.toLowerCase().includes(q) ||
      r.type.toLowerCase().includes(q)
    );
  });

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 14, flex: 1, minHeight: 0 }}>
      <div className="card">
        <div className="card-header">
          <h3 className="card-title">Добавить быстрое правило</h3>
        </div>
        <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
          <select className="select" style={{ width: 170 }} value={ruleType} onChange={(e) => setRuleType(e.target.value)}>
            <option value="DOMAIN-SUFFIX">DOMAIN-SUFFIX</option>
            <option value="DOMAIN">DOMAIN</option>
            <option value="DOMAIN-KEYWORD">DOMAIN-KEYWORD</option>
            <option value="IP-CIDR">IP-CIDR</option>
            <option value="IP-CIDR6">IP-CIDR6</option>
          </select>
          <input
            className="input"
            style={{ flex: 1, minWidth: 200 }}
            placeholder="example.com или 1.2.3.4/24"
            value={value}
            onChange={(e) => setValue(e.target.value)}
          />
          <select className="select" style={{ width: 170 }} value={target} onChange={(e) => setTarget(e.target.value)}>
            {targets.map((t) => (
              <option key={t} value={t}>{t}</option>
            ))}
          </select>
          <button className="btn btn-primary" onClick={addRule}>
            <Plus size={14} /> Добавить
          </button>
        </div>
      </div>

      <div className="card full-height-card">
        <div className="card-header">
          <h3 className="card-title">Все правила маршрутизации ({filtered.length})</h3>
          <input
            className="input"
            style={{ width: 230, maxWidth: '100%' }}
            placeholder="Поиск по правилам..."
            value={search}
            onChange={(e) => setSearch(e.target.value)}
          />
        </div>
        <div className="table-wrap table-scroll">
          <table>
            <thead>
              <tr>
                <th>#</th>
                <th>Тип</th>
                <th>Значение</th>
                <th>Направление</th>
                <th>Порядок / Действия</th>
              </tr>
            </thead>
            <tbody>
              {filtered.map((r, i) => (
                <tr key={`${r.lineIndex}-${r.value}`}>
                  <td style={{ color: 'var(--text-muted)' }}>{r.lineIndex + 1}</td>
                  <td>
                    <span className={`badge-pill ${r.dynamic ? 'green' : ''}`}>{r.type}</span>
                  </td>
                  <td className="mono" style={{ fontSize: 12 }}>{r.value || '—'}</td>
                  <td>
                    <select
                      className="select"
                      style={{ width: 170 }}
                      value={r.target}
                      onChange={async (e) => {
                        await apiJson('/api/config/dynamic-rules', {
                          method: 'PUT',
                          body: JSON.stringify({
                            lineIndex: r.lineIndex,
                            originalLine: r.originalLine,
                            newTarget: e.target.value,
                          }),
                        });
                        onToast('Направление правила обновлено', 'success');
                        load();
                      }}
                    >
                      {targets.map((t) => (
                        <option key={t} value={t}>{t}</option>
                      ))}
                    </select>
                  </td>
                  <td>
                    <div style={{ display: 'flex', gap: 4 }}>
                      {i > 0 && (
                        <button className="icon-btn" onClick={() => moveRule(r, filtered[i - 1], 'before')}>
                          <ArrowUp size={13} />
                        </button>
                      )}
                      {i + 1 < filtered.length && (
                        <button className="icon-btn" onClick={() => moveRule(r, filtered[i + 1], 'after')}>
                          <ArrowDown size={13} />
                        </button>
                      )}
                      {r.dynamic && (
                        <button
                          className="icon-btn"
                          onClick={async () => {
                            await apiJson('/api/config/dynamic-rules', {
                              method: 'DELETE',
                              body: JSON.stringify({ type: r.type, value: r.value, target: r.target }),
                            });
                            onToast('Правило удалено', 'success');
                            load();
                          }}
                        >
                          <Trash2 size={13} />
                        </button>
                      )}
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
}
