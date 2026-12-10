import { useEffect, useState } from 'react';
import { apiJson, formatBytes, formatSpeed, readNdjsonStream } from '../api';
import { TrafficChart } from '../components/TrafficChart';

interface TrafficTick {
  up: number;
  down: number;
}

export function TrafficTab() {
  const [points, setPoints] = useState<TrafficTick[]>([]);
  const [split, setSplit] = useState(false);
  const [totals, setTotals] = useState({ up: 0, down: 0, conns: 0, mem: 0 });

  useEffect(() => {
    const stop = readNdjsonStream<TrafficTick>('/api/xkeen/traffic', (tick) => {
      setPoints((prev) => [...prev.slice(-59), { up: tick.up || 0, down: tick.down || 0 }]);
    });
    const poll = setInterval(async () => {
      try {
        const res = await apiJson<{
          uploadTotal?: number;
          downloadTotal?: number;
          memory?: number;
          connections?: unknown[];
        }>('/api/xkeen/connections');
        setTotals({
          up: res.uploadTotal || 0,
          down: res.downloadTotal || 0,
          conns: res.connections?.length || 0,
          mem: res.memory || 0,
        });
      } catch {
        // ignore
      }
    }, 3000);
    return () => {
      stop();
      clearInterval(poll);
    };
  }, []);

  const latest = points[points.length - 1] || { down: 0, up: 0 };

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
          <div className="stat-tile-value" style={{ fontSize: 16 }}>
            {formatBytes(totals.down)} / {formatBytes(totals.up)}
          </div>
        </div>
        <div className="stat-tile">
          <div className="stat-tile-label">Соединения · Память Mihomo</div>
          <div className="stat-tile-value" style={{ fontSize: 16 }}>
            {totals.conns} · {formatBytes(totals.mem)}
          </div>
        </div>
      </div>

      <div className="card">
        <div className="card-header">
          <h3 className="card-title">График трафика (реальное время)</h3>
          <button className="btn btn-sm" onClick={() => setSplit((s) => !s)}>
            {split ? 'Объединённый вид' : 'Раздельный вид'}
          </button>
        </div>
        {split ? (
          <div className="grid-2">
            <TrafficChart data={points} mode="down" />
            <TrafficChart data={points} mode="up" />
          </div>
        ) : (
          <TrafficChart data={points} mode="both" height={260} />
        )}
      </div>
    </div>
  );
}
