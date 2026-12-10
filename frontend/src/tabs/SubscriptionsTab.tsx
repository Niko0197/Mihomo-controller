import { useEffect, useState } from 'react';
import { Plus, RefreshCw, Trash2, Edit2, Activity, ArrowUp, ArrowDown } from 'lucide-react';
import { apiJson } from '../api';
import { ProviderConfig } from '../types';

export function SubscriptionsTab({
  onToast,
}: {
  onToast: (t: string, k?: 'success' | 'error') => void;
}) {
  const [list, setList] = useState<ProviderConfig[]>([]);
  const [groups, setGroups] = useState<string[]>([]);
  const [modalOpen, setModalOpen] = useState(false);
  const [editing, setEditing] = useState<ProviderConfig | null>(null);
  const [name, setName] = useState('');
  const [url, setUrl] = useState('');
  const [interval, setIntervalVal] = useState(3600);
  const [hwid, setHwid] = useState('');
  const [userAgent, setUserAgent] = useState('');
  const [selectedGroups, setSelectedGroups] = useState<string[]>([]);
  const [probeInfo, setProbeInfo] = useState<string>('');

  const load = async () => {
    try {
      const res = await apiJson<{ list: ProviderConfig[]; groups: string[] }>('/api/providers');
      setList(res.list || []);
      setGroups(res.groups || []);
    } catch (e) {
      onToast(`Ошибка: ${(e as Error).message}`, 'error');
    }
  };

  useEffect(() => {
    load();
  }, []);

  const openAdd = () => {
    setEditing(null);
    setName('');
    setUrl('');
    setIntervalVal(3600);
    setHwid('');
    setUserAgent('');
    setSelectedGroups([]);
    setProbeInfo('');
    setModalOpen(true);
  };

  const openEdit = (p: ProviderConfig) => {
    setEditing(p);
    setName(p.name);
    setUrl(p.url);
    setIntervalVal(p.interval || 3600);
    setHwid(p.hwid || '');
    setUserAgent(p.userAgent || '');
    setSelectedGroups([]);
    setProbeInfo('');
    setModalOpen(true);
  };

  const save = async () => {
    try {
      const ep = editing ? '/api/providers/edit' : '/api/providers/add';
      await apiJson(ep, {
        method: 'POST',
        body: JSON.stringify({
          name,
          oldName: editing?.name,
          url,
          interval,
          hwid,
          userAgent,
          groups: selectedGroups,
        }),
      });
      onToast(editing ? 'Подписка обновлена' : 'Подписка добавлена', 'success');
      setModalOpen(false);
      load();
    } catch (e) {
      onToast(`Ошибка: ${(e as Error).message}`, 'error');
    }
  };

  const probe = async () => {
    setProbeInfo('Проверка...');
    try {
      const res = await apiJson<{
        success: boolean;
        statusCode?: number;
        profileTitle?: string;
        message?: string;
      }>('/api/providers/probe', {
        method: 'POST',
        body: JSON.stringify({ url, hwid, userAgent }),
      });
      if (res.success) {
        setProbeInfo(`HTTP ${res.statusCode} · ${res.profileTitle || 'OK'}`);
      } else {
        setProbeInfo(`Ошибка: ${res.message}`);
      }
    } catch (e) {
      setProbeInfo(`Ошибка: ${(e as Error).message}`);
    }
  };

  const move = async (idx: number, dir: -1 | 1) => {
    const next = [...list];
    const swap = idx + dir;
    if (swap < 0 || swap >= next.length) return;
    [next[idx], next[swap]] = [next[swap], next[idx]];
    await apiJson('/api/providers/reorder', {
      method: 'POST',
      body: JSON.stringify({ order: next.map((x) => x.name) }),
    });
    load();
  };

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
      <div className="card">
        <div className="card-header" style={{ marginBottom: 0 }}>
          <h3 className="card-title">Подписки (proxy-providers)</h3>
          <div style={{ display: 'flex', gap: 8 }}>
            <button className="btn btn-sm" onClick={load}>
              <RefreshCw size={14} /> Обновить
            </button>
            <button className="btn btn-primary btn-sm" onClick={openAdd}>
              <Plus size={14} /> Добавить подписку
            </button>
          </div>
        </div>
      </div>

      <div className="grid-cards">
        {list.map((p, idx) => (
          <div key={p.name} className="card">
            <div className="card-header">
              <div>
                <strong>{p.name}</strong>
                <div style={{ fontSize: 12, color: 'var(--text-muted)' }}>
                  Узлов: {p.count ?? '—'} · интервал: {p.interval}с
                </div>
              </div>
              <div style={{ display: 'flex', gap: 4 }}>
                <button className="icon-btn" onClick={() => move(idx, -1)} title="Выше">
                  <ArrowUp size={13} />
                </button>
                <button className="icon-btn" onClick={() => move(idx, 1)} title="Ниже">
                  <ArrowDown size={13} />
                </button>
              </div>
            </div>
            <div style={{ fontSize: 12, color: 'var(--text-muted)', wordBreak: 'break-all', marginBottom: 12 }}>
              {p.url}
            </div>
            <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
              <button
                className="btn btn-sm"
                onClick={async () => {
                  await apiJson('/api/providers/update', {
                    method: 'POST',
                    body: JSON.stringify({ name: p.name }),
                  });
                  onToast(`Обновлено: ${p.name}`, 'success');
                  load();
                }}
              >
                <RefreshCw size={13} /> Обновить
              </button>
              <button className="btn btn-sm" onClick={() => openEdit(p)}>
                <Edit2 size={13} /> Изменить
              </button>
              <button
                className="btn btn-danger btn-sm"
                onClick={async () => {
                  if (!confirm(`Удалить подписку ${p.name}?`)) return;
                  await apiJson('/api/providers/delete', {
                    method: 'POST',
                    body: JSON.stringify({ name: p.name }),
                  });
                  onToast(`Удалено: ${p.name}`, 'success');
                  load();
                }}
              >
                <Trash2 size={13} />
              </button>
            </div>
          </div>
        ))}
      </div>

      {modalOpen && (
        <div className="modal-overlay" onClick={() => setModalOpen(false)}>
          <div className="modal-window" onClick={(e) => e.stopPropagation()}>
            <div className="modal-header">
              <strong>{editing ? `Редактировать ${editing.name}` : 'Новая подписка'}</strong>
              <button className="btn btn-sm" onClick={() => setModalOpen(false)}>
                Закрыть
              </button>
            </div>
            <div className="modal-body">
              <div>
                <div style={{ fontSize: 12, color: 'var(--text-muted)', marginBottom: 4 }}>Название (латиница)</div>
                <input className="input" value={name} disabled={!!editing} onChange={(e) => setName(e.target.value)} />
              </div>
              <div>
                <div style={{ fontSize: 12, color: 'var(--text-muted)', marginBottom: 4 }}>URL (https://, happ://, incy://)</div>
                <input className="input" value={url} onChange={(e) => setUrl(e.target.value)} />
              </div>
              <div className="grid-2">
                <div>
                  <div style={{ fontSize: 12, color: 'var(--text-muted)', marginBottom: 4 }}>Интервал (сек)</div>
                  <input
                    className="input"
                    type="number"
                    value={interval}
                    onChange={(e) => setIntervalVal(Number(e.target.value) || 3600)}
                  />
                </div>
                <div>
                  <div style={{ fontSize: 12, color: 'var(--text-muted)', marginBottom: 4 }}>HWID (опционально)</div>
                  <input className="input" value={hwid} onChange={(e) => setHwid(e.target.value)} />
                </div>
              </div>
              <div>
                <div style={{ fontSize: 12, color: 'var(--text-muted)', marginBottom: 4 }}>User-Agent (опционально)</div>
                <input className="input" value={userAgent} onChange={(e) => setUserAgent(e.target.value)} />
              </div>
              {!editing && groups.length > 0 && (
                <div>
                  <div style={{ fontSize: 12, color: 'var(--text-muted)', marginBottom: 6 }}>Добавить в группы:</div>
                  <div className="preset-chips">
                    {groups.map((g) => (
                      <label key={g} className="preset-chip">
                        <input
                          type="checkbox"
                          checked={selectedGroups.includes(g)}
                          onChange={(e) =>
                            setSelectedGroups((prev) =>
                              e.target.checked ? [...prev, g] : prev.filter((x) => x !== g)
                            )
                          }
                        />
                        {g}
                      </label>
                    ))}
                  </div>
                </div>
              )}
              {probeInfo && <div style={{ fontSize: 12.5, color: 'var(--accent)' }}>{probeInfo}</div>}
              <div style={{ display: 'flex', gap: 8, justifyContent: 'flex-end' }}>
                <button className="btn" onClick={probe}>
                  <Activity size={14} /> Проверить URL
                </button>
                <button className="btn btn-primary" onClick={save}>
                  Сохранить
                </button>
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
