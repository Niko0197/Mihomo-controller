import { useEffect, useMemo, useRef, useState } from 'react';
import { Download, Trash2, RefreshCw } from 'lucide-react';
import { apiJson, readNdjsonStream } from '../api';

interface CoreLog {
  time?: string;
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
  const [coreSearch, setCoreSearch] = useState('');
  const [paused, setPaused] = useState(false);
  const [autoScroll, setAutoScroll] = useState(true);

  const [panelLogs, setPanelLogs] = useState<PanelLogLine[]>([]);
  const [panelSearch, setPanelSearch] = useState('');
  const [panelStats, setPanelStats] = useState<{ sizeFormatted?: string }>({});
  const consoleRef = useRef<HTMLDivElement | null>(null);

  const loadPanelLogs = async () => {
    try {
      const res = await apiJson<{
        lines?: PanelLogLine[];
        stats?: { sizeFormatted?: string };
      }>(`/api/system/panel-logs?tail=500&search=${encodeURIComponent(panelSearch)}`);
      setPanelLogs(res.lines || []);
      setPanelStats(res.stats || {});
    } catch {
      // ignore
    }
  };

  useEffect(() => {
    loadPanelLogs();
  }, []);

  useEffect(() => {
    if (subtab === 'panel') {
      loadPanelLogs();
    }
  }, [subtab, panelSearch]);

  useEffect(() => {
    let active = true;
    apiJson<{ lines?: CoreLog[] }>(`/api/xkeen/logs/history?level=${encodeURIComponent(coreLevel)}`)
      .then((res) => {
        if (!active) return;
        setCoreLogs(res.lines || []);
      })
      .catch(() => {});

    if (subtab !== 'core' || paused) {
      return () => {
        active = false;
      };
    }

    const stop = readNdjsonStream<CoreLog>(`/api/xkeen/logs?level=${encodeURIComponent(coreLevel)}`, (item) => {
      if (!active) return;
      const stamped: CoreLog = {
        time: item.time || new Date().toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' }),
        type: item.type,
        payload: item.payload,
      };
      setCoreLogs((prev) => [...prev.slice(-599), stamped]);
    });

    return () => {
      active = false;
      stop();
    };
  }, [subtab, coreLevel, paused]);

  const filteredCore = useMemo(() => {
    const q = coreSearch.trim().toLowerCase();
    if (!q) return coreLogs;
    return coreLogs.filter(
      (l) =>
        (l.payload || '').toLowerCase().includes(q) ||
        (l.type || '').toLowerCase().includes(q) ||
        (l.time || '').toLowerCase().includes(q)
    );
  }, [coreLogs, coreSearch]);

  useEffect(() => {
    if (autoScroll && consoleRef.current) {
      consoleRef.current.scrollTop = consoleRef.current.scrollHeight;
    }
  }, [filteredCore.length, panelLogs.length, subtab, autoScroll]);

  const levelColor = (lvl: string) => {
    const l = lvl.toLowerCase();
    if (l.includes('err')) return 'var(--red)';
    if (l.includes('warn')) return 'var(--yellow)';
    if (l.includes('debug')) return 'var(--text-muted)';
    return 'var(--green)';
  };

  const clearCore = async () => {
    await apiJson('/api/xkeen/logs/clear', { method: 'POST' });
    setCoreLogs([]);
    onToast('Буфер логов ядра очищен', 'success');
  };

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 14, flex: 1, minHeight: 0 }}>
      <div className="card">
        <div className="card-header" style={{ marginBottom: 0 }}>
          <div className="toolbar-row">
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
            {subtab === 'core' && (
              <span className="badge-pill">Буфер 3 мин · {filteredCore.length} зап.</span>
            )}
          </div>

          {subtab === 'core' ? (
            <div className="toolbar-row">
              <input
                className="input"
                style={{ width: 190 }}
                placeholder="Поиск по логам..."
                value={coreSearch}
                onChange={(e) => setCoreSearch(e.target.value)}
              />
              <select
                className="select"
                style={{ width: 115 }}
                value={coreLevel}
                onChange={(e) => setCoreLevel(e.target.value)}
              >
                <option value="debug">debug</option>
                <option value="info">info</option>
                <option value="warning">warning</option>
                <option value="error">error</option>
              </select>
              <label style={{ display: 'inline-flex', alignItems: 'center', gap: 6, fontSize: 12, color: 'var(--text-muted)' }}>
                <input
                  type="checkbox"
                  checked={autoScroll}
                  onChange={(e) => setAutoScroll(e.target.checked)}
                />
                Автопрокрутка
              </label>
              <button className="btn btn-sm" onClick={() => setPaused((p) => !p)}>
                {paused ? 'Продолжить' : 'Пауза'}
              </button>
              <a
                className="btn btn-sm"
                href={`/api/xkeen/logs/download?level=${encodeURIComponent(coreLevel)}`}
                download="mihomo-core-logs.txt"
              >
                <Download size={13} /> Скачать
              </a>
              <button className="btn btn-danger btn-sm" onClick={clearCore} title="Очистить буфер логов">
                <Trash2 size={13} />
              </button>
            </div>
          ) : (
            <div className="toolbar-row">
              <input
                className="input"
                style={{ width: 200 }}
                placeholder="Поиск по журналу..."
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

      <div className="card full-height-card">
        <div ref={consoleRef} className="log-console">
          {subtab === 'core' ? (
            filteredCore.length === 0 ? (
              <div className="empty-state">За последние 3 минуты записей нет (или не подходят под фильтр).</div>
            ) : (
              filteredCore.map((l, idx) => (
                <div key={idx} style={{ padding: '1px 0' }}>
                  {l.time && <span style={{ color: 'var(--text-muted)' }}>[{l.time}] </span>}
                  <span style={{ color: levelColor(l.type) }}>[{l.type?.toUpperCase()}]</span>{' '}
                  <span>{l.payload}</span>
                </div>
              ))
            )
          ) : panelLogs.length === 0 ? (
            <div className="empty-state">Записей в журнале панели не найдено.</div>
          ) : (
            panelLogs.map((l, idx) => (
              <div key={idx} style={{ padding: '1px 0' }}>
                <span style={{ color: 'var(--text-muted)' }}>[{l.time}]</span>{' '}
                <span style={{ color: levelColor(l.level) }}>[{l.level?.toUpperCase()}]</span>{' '}
                <span>{l.message}</span>
              </div>
            ))
          )}
        </div>
      </div>
    </div>
  );
}
