import { useEffect, useState } from 'react';
import { Download, Trash2, RefreshCw } from 'lucide-react';
import { apiJson, readNdjsonStream } from '../api';

interface CoreLog {
  type: string;
  payload: string;
}

interface PanelLogLine {
  time: string;
  level: string;
  message: string;
}

export function LogsTab({
  onToast,
}: {
  onToast: (t: string, k?: 'success' | 'error') => void;
}) {
  const [subtab, setSubtab] = useState<'core' | 'panel'>('core');
  const [coreLogs, setCoreLogs] = useState<CoreLog[]>([]);
  const [coreLevel, setCoreLevel] = useState('info');
  const [paused, setPaused] = useState(false);

  const [panelLogs, setPanelLogs] = useState<PanelLogLine[]>([]);
  const [panelSearch, setPanelSearch] = useState('');
  const [panelStats, setPanelStats] = useState<{ sizeFormatted?: string }>({});

  useEffect(() => {
    if (subtab !== 'core' || paused) return;
    const stop = readNdjsonStream<CoreLog>(`/api/xkeen/logs?level=${coreLevel}`, (item) => {
      setCoreLogs((prev) => [...prev.slice(-249), item]);
    });
    return () => stop();
  }, [subtab, coreLevel, paused]);

  const loadPanelLogs = async () => {
    const res = await apiJson<{
      lines?: PanelLogLine[];
      stats?: { sizeFormatted?: string };
    }>(`/api/system/panel-logs?tail=500&search=${encodeURIComponent(panelSearch)}`);
    setPanelLogs(res.lines || []);
    setPanelStats(res.stats || {});
  };

  useEffect(() => {
    if (subtab === 'panel') {
      loadPanelLogs();
    }
  }, [subtab, panelSearch]);

  const levelColor = (lvl: string) => {
    const l = lvl.toLowerCase();
    if (l.includes('err')) return 'var(--red)';
    if (l.includes('warn')) return 'var(--yellow)';
    if (l.includes('debug')) return 'var(--text-muted)';
    return 'var(--green)';
  };

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
      <div className="card">
        <div className="card-header" style={{ marginBottom: 0 }}>
          <div className="subtabs">
            <button
              className={`subtab-btn ${subtab === 'core' ? 'active' : ''}`}
              onClick={() => setSubtab('core')}
            >
              Логи ядра Mihomo
            </button>
            <button
              className={`subtab-btn ${subtab === 'panel' ? 'active' : ''}`}
              onClick={() => setSubtab('panel')}
            >
              Журнал панели ({panelStats.sizeFormatted || '0 KB'})
            </button>
          </div>
          {subtab === 'core' ? (
            <div style={{ display: 'flex', gap: 8 }}>
              <select className="select" style={{ width: 120 }} value={coreLevel} onChange={(e) => setCoreLevel(e.target.value)}>
                <option value="debug">debug</option>
                <option value="info">info</option>
                <option value="warning">warning</option>
                <option value="error">error</option>
              </select>
              <button className="btn btn-sm" onClick={() => setPaused((p) => !p)}>
                {paused ? 'Продолжить' : 'Пауза'}
              </button>
              <button className="btn btn-sm" onClick={() => setCoreLogs([])}>
                Очистить
              </button>
            </div>
          ) : (
            <div style={{ display: 'flex', gap: 8 }}>
              <input
                className="input"
                style={{ width: 180 }}
                placeholder="Поиск..."
                value={panelSearch}
                onChange={(e) => setPanelSearch(e.target.value)}
              />
              <button className="btn btn-sm" onClick={loadPanelLogs}>
                <RefreshCw size={13} />
              </button>
              <a className="btn btn-sm" href="/api/system/panel-logs/download">
                <Download size={13} /> Скачать
              </a>
              <button
                className="btn btn-danger btn-sm"
                onClick={async () => {
                  await apiJson('/api/system/panel-logs/clear', { method: 'POST' });
                  onToast('Журнал очищен', 'success');
                  loadPanelLogs();
                }}
              >
                <Trash2 size={13} />
              </button>
            </div>
          )}
        </div>
      </div>

      <div className="card">
        <div className="log-console">
          {subtab === 'core'
            ? coreLogs.map((l, idx) => (
                <div key={idx}>
                  <span style={{ color: levelColor(l.type) }}>[{l.type?.toUpperCase()}]</span> {l.payload}
                </div>
              ))
            : panelLogs.map((l, idx) => (
                <div key={idx}>
                  <span style={{ color: 'var(--text-muted)' }}>[{l.time}]</span>{' '}
                  <span style={{ color: levelColor(l.level) }}>[{l.level?.toUpperCase()}]</span>{' '}
                  {l.message}
                </div>
              ))}
        </div>
      </div>
    </div>
  );
}
