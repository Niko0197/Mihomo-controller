import { useEffect, useState } from 'react';
import { Lock, Unlock, Play, Cpu, RefreshCw } from 'lucide-react';
import { apiJson } from '../api';
import { BenchmarkItem, DpiPreset, DpiSettings, DpiTestResult } from '../types';

export function DpiTab({
  onToast,
}: {
  onToast: (t: string, k?: 'success' | 'error') => void;
}) {
  const [settings, setSettings] = useState<DpiSettings | null>(null);
  const [presets, setPresets] = useState<DpiPreset[]>([]);
  const [customArgs, setCustomArgs] = useState('--split 1+s --disorder 1+s');
  const [customResult, setCustomResult] = useState<DpiTestResult | null>(null);
  const [busy, setBusy] = useState(false);

  const load = async () => {
    const res = await apiJson<{ settings: DpiSettings; presets: DpiPreset[] }>('/api/dpi/status');
    setSettings(res.settings);
    setPresets(res.presets || []);
  };

  useEffect(() => {
    load();
  }, []);

  if (!settings) return <div className="card">Загрузка ByeDPI...</div>;

  const toggleLock = async (slotId: string) => {
    await apiJson('/api/dpi/lock', {
      method: 'POST',
      body: JSON.stringify({ slotId }),
    });
    load();
  };

  const applyArgs = async (slotId: string, args: string) => {
    setBusy(true);
    try {
      await apiJson('/api/dpi/apply', {
        method: 'POST',
        body: JSON.stringify({ slotId, args }),
      });
      onToast(`Стратегия применена к ${slotId}`, 'success');
      load();
    } catch (e) {
      onToast((e as Error).message, 'error');
    } finally {
      setBusy(false);
    }
  };

  const runBenchmark = async () => {
    setBusy(true);
    try {
      await apiJson('/api/dpi/benchmark', { method: 'POST' });
      onToast('Бенчмарк завершён', 'success');
      load();
    } catch (e) {
      onToast((e as Error).message, 'error');
    } finally {
      setBusy(false);
    }
  };

  const testCustom = async () => {
    setBusy(true);
    try {
      const res = await apiJson<{ result: DpiTestResult }>('/api/dpi/test-custom', {
        method: 'POST',
        body: JSON.stringify({ args: customArgs }),
      });
      setCustomResult(res.result);
    } catch (e) {
      onToast((e as Error).message, 'error');
    } finally {
      setBusy(false);
    }
  };

  const slots = ['slot1', 'slot2'].map((k) => settings.slots[k]).filter(Boolean);
  const benchResults: BenchmarkItem[] = settings.lastBenchmark?.results || [];

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
      <div className="grid-2">
        {slots.map((s) => (
          <div key={s.id} className="card">
            <div className="card-header">
              <div>
                <h3 className="card-title">{s.name}</h3>
                <div style={{ fontSize: 12, color: 'var(--text-muted)' }}>
                  Служба: {s.service} · порт {s.port}
                </div>
              </div>
              <button className="btn btn-sm" onClick={() => toggleLock(s.id)}>
                {s.locked ? <Lock size={13} color="var(--yellow)" /> : <Unlock size={13} color="var(--green)" />}
                {s.locked ? 'Замок закрыт' : 'Авто-подбор'}
              </button>
            </div>
            <div className="mono" style={{ padding: 10, background: 'var(--bg-input)', borderRadius: 8, fontSize: 12.5 }}>
              {s.currentArgs}
            </div>
          </div>
        ))}
      </div>

      <div className="card">
        <div className="card-header">
          <h3 className="card-title">
            <Cpu size={16} /> Бенчмарк пресетов (порт 10809) & Auto-Heal
          </h3>
          <div style={{ display: 'flex', gap: 8 }}>
            <button
              className="btn btn-sm"
              disabled={busy}
              onClick={async () => {
                setBusy(true);
                await apiJson('/api/dpi/auto-heal/run', { method: 'POST', body: JSON.stringify({ force: true }) });
                onToast('Auto-Heal выполнен', 'success');
                setBusy(false);
                load();
              }}
            >
              <RefreshCw size={13} /> Запустить Auto-Heal
            </button>
            <button className="btn btn-primary btn-sm" disabled={busy} onClick={runBenchmark}>
              <Play size={13} /> {busy ? 'Тестирование...' : 'Тест всех пресетов'}
            </button>
          </div>
        </div>

        <div style={{ display: 'flex', gap: 8, marginBottom: 12 }}>
          <input
            className="input mono"
            value={customArgs}
            onChange={(e) => setCustomArgs(e.target.value)}
            placeholder="Аргументы ByeDPI..."
          />
          <button className="btn" disabled={busy} onClick={testCustom}>
            Тест
          </button>
          <button className="btn btn-sm" disabled={busy} onClick={() => applyArgs('slot1', customArgs)}>
            → ТВ (10805)
          </button>
          <button className="btn btn-sm" disabled={busy} onClick={() => applyArgs('slot2', customArgs)}>
            → ПК/Тел (10806)
          </button>
        </div>

        {customResult && (
          <div style={{ marginBottom: 12, padding: 10, background: 'var(--bg-input)', borderRadius: 8, fontSize: 12.5 }}>
            Результат: <strong>{customResult.status}</strong> · {customResult.speedMbps} Мбит/с · {customResult.pingMs} мс
            {customResult.error && <span style={{ color: 'var(--red)' }}> · {customResult.error}</span>}
          </div>
        )}

        <div className="table-wrap">
          <table>
            <thead>
              <tr>
                <th>Пресет</th>
                <th>Аргументы</th>
                <th>Скорость</th>
                <th>Пинг</th>
                <th>Применить</th>
              </tr>
            </thead>
            <tbody>
              {(benchResults.length > 0 ? benchResults : presets.map((p) => ({ ...p, speedMbps: 0, pingMs: 0, status: 'idle', success: false, youtubeOk: false, discordOk: false, testedAt: '' }))).map((item) => (
                <tr key={item.id}>
                  <td>
                    <strong>{item.name}</strong>
                    <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>{item.desc}</div>
                  </td>
                  <td className="mono" style={{ fontSize: 12 }}>{item.args}</td>
                  <td>{item.speedMbps > 0 ? `${item.speedMbps} Мбит/с` : '—'}</td>
                  <td>{item.pingMs > 0 ? `${item.pingMs} мс` : '—'}</td>
                  <td>
                    <div style={{ display: 'flex', gap: 6 }}>
                      <button className="btn btn-sm" disabled={busy} onClick={() => applyArgs('slot1', item.args)}>
                        Слот 1
                      </button>
                      <button className="btn btn-sm" disabled={busy} onClick={() => applyArgs('slot2', item.args)}>
                        Слот 2
                      </button>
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
