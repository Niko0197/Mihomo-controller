import { useEffect, useMemo, useState } from 'react';
import { apiJson, formatBytes, formatSpeed, readNdjsonStream } from '../api';
import { TrafficChart, TrafficPoint } from '../components/TrafficChart';
import { ClientInfo, ConnectionItem } from '../types';

export function TrafficTab() {
  const [points, setPoints] = useState<TrafficPoint[]>([]);
  const [split, setSplit] = useState(false);
  const [totals, setTotals] = useState({ up: 0, down: 0, conns: 0, mem: 0 });
  const [clients, setClients] = useState<ClientInfo[]>([]);
  const [connections, setConnections] = useState<ConnectionItem[]>([]);

  useEffect(() => {
    let active = true;

    apiJson<{ points?: TrafficPoint[]; mihomoRamBytes?: number }>('/api/xkeen/traffic/history')
      .then((res) => {
        if (!active) return;
        if (res.points?.length) {
          setPoints(res.points.slice(-180));
        }
        if ((res.mihomoRamBytes || 0) > 0) {
          setTotals((prev) => ({ ...prev, mem: res.mihomoRamBytes || prev.mem }));
        }
      })
      .catch(() => {});

    const stop = readNdjsonStream<TrafficPoint>('/api/xkeen/traffic', (tick) => {
      if (!active) return;
      setPoints((prev) => [
        ...prev.slice(-179),
        { ts: tick.ts || Math.floor(Date.now() / 1000), up: tick.up || 0, down: tick.down || 0 },
      ]);
    });

    const pollMeta = async () => {
      try {
        const [connRes, cliRes, statsRes] = await Promise.all([
          apiJson<{
            uploadTotal?: number;
            downloadTotal?: number;
            memory?: number;
            connections?: ConnectionItem[];
          }>('/api/xkeen/connections'),
          apiJson<{ clients?: ClientInfo[] }>('/api/clients').catch(() => ({ clients: [] })),
          apiJson<{ mihomoRamBytes?: number }>('/api/system/stats').catch(() => ({ mihomoRamBytes: 0 })),
        ]);
        if (!active) return;
        const mihomoMem =
          (statsRes.mihomoRamBytes || 0) > 0
            ? statsRes.mihomoRamBytes!
            : connRes.memory || 0;
        setTotals({
          up: connRes.uploadTotal || 0,
          down: connRes.downloadTotal || 0,
          conns: connRes.connections?.length || 0,
          mem: mihomoMem,
        });
        setConnections(connRes.connections || []);
        setClients(cliRes.clients || []);
      } catch {
        // ignore poll errors
      }
    };

    pollMeta();
    const poll = setInterval(pollMeta, 4000);
    return () => {
      active = false;
      stop();
      clearInterval(poll);
    };
  }, []);

  const latest = points[points.length - 1] || { down: 0, up: 0 };

  const topClients = useMemo(() => {
    return [...clients]
      .sort((a, b) => {
        const spdDiff = b.downSpeed + b.upSpeed - (a.downSpeed + a.upSpeed);
        if (spdDiff !== 0) return spdDiff;
        const totA = a.vpnDownload + a.vpnUpload + a.directDownload + a.directUpload;
        const totB = b.vpnDownload + b.vpnUpload + b.directDownload + b.directUpload;
        return totB - totA;
      })
      .slice(0, 8);
  }, [clients]);

  const groupDist = useMemo(() => {
    const map = new Map<string, { conns: number; bytes: number }>();
    let grandTotal = 0;
    for (const c of connections) {
      const chainTop = c.chains?.[0] || 'DIRECT';
      const total = (c.download || 0) + (c.upload || 0);
      grandTotal += total;
      const cur = map.get(chainTop) || { conns: 0, bytes: 0 };
      cur.conns += 1;
      cur.bytes += total;
      map.set(chainTop, cur);
    }
    return {
      totalBytes: grandTotal,
      items: Array.from(map.entries())
        .map(([name, v]) => ({ name, conns: v.conns, bytes: v.bytes }))
        .sort((a, b) => b.bytes - a.bytes || b.conns - a.conns)
        .slice(0, 8),
    };
  }, [connections]);

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
      <div className="grid-4">
        <div className="stat-tile">
          <div className="stat-tile-label">Входящая скорость</div>
          <div className="stat-tile-value" style={{ color: 'var(--green)' }}>
            {formatSpeed(latest.down)}
          </div>
        </div>
        <div className="stat-tile">
          <div className="stat-tile-label">Исходящая скорость</div>
          <div className="stat-tile-value" style={{ color: 'var(--accent)' }}>
            {formatSpeed(latest.up)}
          </div>
        </div>
        <div className="stat-tile">
          <div className="stat-tile-label">Всего скачано / отдано</div>
          <div className="stat-tile-value" style={{ fontSize: 17 }}>
            {formatBytes(totals.down)} / {formatBytes(totals.up)}
          </div>
        </div>
        <div className="stat-tile">
          <div className="stat-tile-label">Соединения · Память Mihomo</div>
          <div className="stat-tile-value" style={{ fontSize: 17 }}>
            {totals.conns} · {totals.mem > 0 ? formatBytes(totals.mem) : '—'}
          </div>
        </div>
      </div>

      <div className="card">
        <div className="card-header">
          <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
            <h3 className="card-title">График трафика (реальное время)</h3>
            <span className="badge-pill">Буфер 3 мин</span>
          </div>
          <button className="btn btn-sm" onClick={() => setSplit((s) => !s)}>
            {split ? 'Объединённый вид' : 'Раздельный вид'}
          </button>
        </div>
        {split ? (
          <div className="grid-2">
            <TrafficChart data={points} mode="down" height={240} />
            <TrafficChart data={points} mode="up" height={240} />
          </div>
        ) : (
          <TrafficChart data={points} mode="both" height={280} />
        )}
      </div>

      <div className="grid-2">
        <div className="card">
          <div className="card-header">
            <h3 className="card-title">Активные устройства</h3>
            <span className="badge-pill">{clients.filter((c) => c.active).length} онлайн</span>
          </div>
          {topClients.length === 0 ? (
            <div className="empty-state">Устройства пока не обнаружены.</div>
          ) : (
            <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
              {topClients.map((c) => {
                const vpn = c.vpnDownload + c.vpnUpload;
                const dir = c.directDownload + c.directUpload;
                const sum = Math.max(1, vpn + dir);
                const vpnPct = Math.round((vpn / sum) * 100);
                return (
                  <div key={c.ip} style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
                    <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: 12.5, gap: 8 }}>
                      <span style={{ fontWeight: 600, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                        {c.name || c.ip}{' '}
                        <span className="mono" style={{ color: 'var(--text-muted)', fontWeight: 400 }}>
                          ({c.ip})
                        </span>
                      </span>
                      <span className="mono" style={{ flexShrink: 0, fontSize: 12 }}>
                        <span style={{ color: 'var(--green)' }}>↓{formatSpeed(c.downSpeed)}</span>{' '}
                        <span style={{ color: 'var(--accent)' }}>↑{formatSpeed(c.upSpeed)}</span>
                      </span>
                    </div>
                    <div className="dist-bar-track">
                      <div
                        className="dist-bar-fill"
                        style={{ width: `${vpnPct}%`, background: 'linear-gradient(90deg, #58a6ff, #3ddc84)' }}
                      />
                    </div>
                    <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: 11, color: 'var(--text-muted)' }}>
                      <span>VPN: {formatBytes(vpn)} ({vpnPct}%)</span>
                      <span>Direct: {formatBytes(dir)}</span>
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>

        <div className="card">
          <div className="card-header">
            <h3 className="card-title">Распределение по выходам (активные сессии)</h3>
            <span className="badge-pill">{connections.length} потоков</span>
          </div>
          {groupDist.items.length === 0 ? (
            <div className="empty-state">Нет активных соединений.</div>
          ) : (
            <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
              {groupDist.items.map((g) => {
                const pct = groupDist.totalBytes > 0
                  ? Math.max(2, Math.round((g.bytes / groupDist.totalBytes) * 100))
                  : Math.round((g.conns / Math.max(1, connections.length)) * 100);
                const isDirect = g.name === 'DIRECT';
                const isReject = g.name === 'REJECT';
                return (
                  <div key={g.name} style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
                    <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: 12.5 }}>
                      <strong style={{ color: isDirect ? 'var(--green)' : isReject ? 'var(--red)' : 'var(--text)' }}>
                        {g.name}
                      </strong>
                      <span className="mono" style={{ color: 'var(--text-muted)', fontSize: 12 }}>
                        {g.conns} сес. · {formatBytes(g.bytes)} ({pct}%)
                      </span>
                    </div>
                    <div className="dist-bar-track">
                      <div
                        className="dist-bar-fill"
                        style={{
                          width: `${pct}%`,
                          background: isDirect ? 'var(--green)' : isReject ? 'var(--red)' : 'var(--accent)',
                        }}
                      />
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
