import { useEffect, useState } from 'react';
import { RefreshCw, Zap, Activity } from 'lucide-react';
import { apiJson } from '../api';
import { ProxyItem } from '../types';

export function ProxiesTab({
  onToast,
}: {
  onToast: (t: string, k?: 'success' | 'error') => void;
}) {
  const [subtab, setSubtab] = useState<'groups' | 'providers'>('groups');
  const [proxies, setProxies] = useState<Record<string, ProxyItem>>({});
  const [providers, setProviders] = useState<Record<string, { name: string; proxies: ProxyItem[]; updatedAt?: string }>>({});
  const [matchTarget, setMatchTarget] = useState('');
  const [matchOptions, setMatchOptions] = useState<string[]>([]);
  const [pinging, setPinging] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);

  const loadAll = async () => {
    setLoading(true);
    try {
      const [pRes, provRes, mRes] = await Promise.all([
        apiJson<{ proxies?: Record<string, ProxyItem> }>('/api/xkeen/proxies').catch(() => ({ proxies: {} })),
        apiJson<{ providers?: Record<string, { name: string; proxies: ProxyItem[]; updatedAt?: string }> }>('/api/xkeen/providers').catch(() => ({ providers: {} })),
        apiJson<{ target?: string; options?: string[] }>('/api/config/match-target').catch(() => ({ target: '', options: [] })),
      ]);
      setProxies(pRes.proxies || {});
      setProviders(provRes.providers || {});
      setMatchTarget(mRes.target || '');
      setMatchOptions(mRes.options || []);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    loadAll();
  }, []);

  const lastDelay = (item?: ProxyItem) => {
    if (!item?.history?.length) return 0;
    return item.history[item.history.length - 1]?.delay || 0;
  };

  const selectProxy = async (group: string, node: string) => {
    try {
      await apiJson(`/api/xkeen/proxies/${encodeURIComponent(group)}`, {
        method: 'PUT',
        body: JSON.stringify({ name: node }),
      });
      onToast(`${group} → ${node}`, 'success');
      loadAll();
    } catch (e) {
      onToast(`Ошибка переключения: ${(e as Error).message}`, 'error');
    }
  };

  const pingNode = async (name: string) => {
    setPinging(name);
    try {
      const res = await apiJson<{ delay?: number }>('/api/proxies/ping', {
        method: 'POST',
        body: JSON.stringify({ name }),
      });
      onToast(`${name}: ${res.delay ? `${res.delay} мс` : 'таймаут'}`, res.delay ? 'success' : 'error');
      loadAll();
    } catch (e) {
      onToast(`Ошибка пинга: ${(e as Error).message}`, 'error');
    } finally {
      setPinging(null);
    }
  };

  const changeMatch = async (target: string) => {
    try {
      await apiJson('/api/config/match-target', {
        method: 'POST',
        body: JSON.stringify({ target }),
      });
      setMatchTarget(target);
      onToast(`Финальный маршрут MATCH → ${target}`, 'success');
    } catch (e) {
      onToast(`Ошибка: ${(e as Error).message}`, 'error');
    }
  };

  const groupItems = Object.values(proxies).filter(
    (p) => ['Selector', 'URLTest', 'Fallback', 'LoadBalance'].includes(p.type) && p.all && p.all.length > 0
  );

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
      <div className="card">
        <div className="card-header" style={{ marginBottom: 0 }}>
          <div className="subtabs">
            <button
              className={`subtab-btn ${subtab === 'groups' ? 'active' : ''}`}
              onClick={() => setSubtab('groups')}
            >
              Группы прокси ({groupItems.length})
            </button>
            <button
              className={`subtab-btn ${subtab === 'providers' ? 'active' : ''}`}
              onClick={() => setSubtab('providers')}
            >
              Провайдеры ({Object.keys(providers).length})
            </button>
          </div>
          <button className="btn btn-sm" onClick={loadAll} disabled={loading}>
            <RefreshCw size={14} /> Обновить
          </button>
        </div>
      </div>

      {subtab === 'groups' && (
        <>
          <div className="card">
            <div className="card-header">
              <h3 className="card-title">
                <Zap size={16} color="var(--yellow)" /> Финальный маршрут MATCH (весь остальной трафик)
              </h3>
              <span className="badge-pill">{matchTarget || '—'}</span>
            </div>
            <div className="nodes-grid">
              {matchOptions.map((opt) => (
                <button
                  key={opt}
                  className={`node-chip ${matchTarget === opt ? 'active' : ''}`}
                  onClick={() => changeMatch(opt)}
                >
                  <span style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                    {opt}
                  </span>
                </button>
              ))}
            </div>
          </div>

          {groupItems.map((grp) => {
            const d = lastDelay(grp);
            return (
              <div key={grp.name} className="card">
                <div className="card-header">
                  <div>
                    <h3 className="card-title">{grp.name}</h3>
                    <div style={{ fontSize: 12, color: 'var(--text-muted)' }}>
                      {grp.type} · выбрано: <strong>{grp.now || '—'}</strong>
                    </div>
                  </div>
                  <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                    <span className={`badge-pill ${d > 0 && d < 250 ? 'green' : d > 0 ? 'yellow' : ''}`}>
                      {d > 0 ? `${d} ms` : '—'}
                    </span>
                    <button
                      className="btn btn-sm"
                      disabled={pinging === grp.name}
                      onClick={() => pingNode(grp.name)}
                    >
                      <Activity size={13} /> Пинг
                    </button>
                  </div>
                </div>
                <div className="nodes-grid">
                  {(grp.all || []).map((nodeName) => {
                    const nodeDelay = lastDelay(proxies[nodeName]);
                    return (
                      <button
                        key={nodeName}
                        className={`node-chip ${grp.now === nodeName ? 'active' : ''}`}
                        onClick={() => selectProxy(grp.name, nodeName)}
                        onContextMenu={(e) => {
                          e.preventDefault();
                          pingNode(nodeName);
                        }}
                        title="ЛКМ — выбрать, ПКМ — замер пинга"
                      >
                        <span style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                          {nodeName}
                        </span>
                        {nodeDelay > 0 && (
                          <span style={{ fontSize: 11, color: nodeDelay < 250 ? 'var(--green)' : 'var(--yellow)' }}>
                            {nodeDelay}ms
                          </span>
                        )}
                      </button>
                    );
                  })}
                </div>
              </div>
            );
          })}
        </>
      )}

      {subtab === 'providers' &&
        Object.entries(providers).map(([pName, pObj]) => (
          <div key={pName} className="card">
            <div className="card-header">
              <div>
                <h3 className="card-title">{pName}</h3>
                <div style={{ fontSize: 12, color: 'var(--text-muted)' }}>
                  Узлов: {pObj.proxies?.length || 0}
                </div>
              </div>
              <div style={{ display: 'flex', gap: 8 }}>
                <button
                  className="btn btn-sm"
                  onClick={async () => {
                    await apiJson(`/api/xkeen/providers/${encodeURIComponent(pName)}/healthcheck`);
                    onToast(`Healthcheck ${pName} выполнен`, 'success');
                    loadAll();
                  }}
                >
                  Пинг всех
                </button>
                <button
                  className="btn btn-primary btn-sm"
                  onClick={async () => {
                    await apiJson('/api/providers/update', {
                      method: 'POST',
                      body: JSON.stringify({ name: pName }),
                    });
                    onToast(`Подписка ${pName} обновлена`, 'success');
                    loadAll();
                  }}
                >
                  Обновить
                </button>
              </div>
            </div>
            <div className="nodes-grid">
              {(pObj.proxies || []).map((px) => {
                const d = lastDelay(px);
                return (
                  <div
                    key={px.name}
                    className="node-chip"
                    onClick={() => pingNode(px.name)}
                    title="Нажмите для замера пинга"
                  >
                    <span style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                      {px.name}
                    </span>
                    <span style={{ fontSize: 11, color: d > 0 ? 'var(--green)' : 'var(--text-muted)' }}>
                      {d > 0 ? `${d}ms` : '—'}
                    </span>
                  </div>
                );
              })}
            </div>
          </div>
        ))}
    </div>
  );
}
