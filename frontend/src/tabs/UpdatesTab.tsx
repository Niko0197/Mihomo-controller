import { useEffect, useState } from 'react';
import { RefreshCw, CheckCircle2, AlertTriangle, XCircle, Wifi } from 'lucide-react';
import { apiJson } from '../api';
import { SystemDiagnostics } from '../types';

export function UpdatesTab({
  onToast,
  onOpenCoreModal,
}: {
  onToast: (t: string, k?: 'success' | 'error') => void;
  onOpenCoreModal: () => void;
}) {
  const [diag, setDiag] = useState<SystemDiagnostics | null>(null);
  const [wifi, setWifi] = useState<{ ssid: string; key: string; encryption: string } | null>(null);
  const [updateInfo, setUpdateInfo] = useState<{
    panel?: { currentVersion: string; latestVersion: string };
    core?: { currentVersion: string; latestVersion: string; updateAvailable: boolean };
  } | null>(null);

  const load = async () => {
    try {
      const [dRes, wRes, uRes] = await Promise.all([
        apiJson<SystemDiagnostics>('/api/system/diagnostics'),
        apiJson<{ ssid: string; key: string; encryption: string }>('/api/wifi/info'),
        apiJson<{
          panel?: { currentVersion: string; latestVersion: string };
          core?: { currentVersion: string; latestVersion: string; updateAvailable: boolean };
        }>('/api/system/check-updates?mode=main'),
      ]);
      setDiag(dRes);
      setWifi(wRes);
      setUpdateInfo(uRes);
    } catch (e) {
      onToast((e as Error).message, 'error');
    }
  };

  useEffect(() => {
    load();
  }, []);

  const iconFor = (status: string) => {
    if (status === 'ok') return <CheckCircle2 size={16} color="var(--green)" />;
    if (status === 'warn') return <AlertTriangle size={16} color="var(--yellow)" />;
    return <XCircle size={16} color="var(--red)" />;
  };

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
      <div className="card">
        <div className="card-header">
          <h3 className="card-title">
            <Wifi size={16} /> Диагностика Keenetic KN-1812 и Wi-Fi совместимости
          </h3>
          <button className="btn btn-sm" onClick={load}>
            <RefreshCw size={13} /> Проверить снова
          </button>
        </div>

        {diag && (
          <>
            <div className="grid-4" style={{ marginBottom: 14 }}>
              <div className="stat-tile">
                <div className="stat-tile-label">Архитектура / RCI</div>
                <div className="stat-tile-value" style={{ fontSize: 14 }}>
                  {diag.arch} · {diag.rciAvailable ? 'RCI OK' : 'RCI Offline'}
                </div>
              </div>
              <div className="stat-tile">
                <div className="stat-tile-label">Служба XKeen</div>
                <div className="stat-tile-value mono" style={{ fontSize: 12 }}>
                  {diag.xkeenInitScript || 'Не найден'}
                </div>
              </div>
              <div className="stat-tile">
                <div className="stat-tile-label">Mihomo API / Secret</div>
                <div className="stat-tile-value" style={{ fontSize: 14 }}>
                  HTTP {diag.mihomoApiStatus} · {diag.mihomoSecretConfigured ? 'Bearer OK' : 'Без secret'}
                </div>
              </div>
              <div className="stat-tile">
                <div className="stat-tile-label">Wi-Fi SSID (RCI)</div>
                <div className="stat-tile-value" style={{ fontSize: 14 }}>
                  {wifi?.ssid || '—'}
                </div>
              </div>
            </div>

            <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
              {diag.checks.map((c) => (
                <div
                  key={c.id}
                  style={{
                    display: 'flex',
                    alignItems: 'flex-start',
                    gap: 10,
                    padding: 10,
                    borderRadius: 8,
                    background: 'var(--bg-input)',
                    border: '1px solid var(--border-color)',
                  }}
                >
                  {iconFor(c.status)}
                  <div>
                    <div style={{ fontWeight: 600 }}>{c.title}</div>
                    <div style={{ fontSize: 12.5, color: 'var(--text-muted)' }}>{c.detail}</div>
                  </div>
                </div>
              ))}
            </div>
          </>
        )}
      </div>

      <div className="card">
        <div className="card-header">
          <h3 className="card-title">Версии и обновления</h3>
          <button className="btn btn-primary btn-sm" onClick={onOpenCoreModal}>
            Обновить ядро Mihomo
          </button>
        </div>
        <div className="grid-2">
          <div className="stat-tile">
            <div className="stat-tile-label">Панель (Rust + React)</div>
            <div className="stat-tile-value" style={{ fontSize: 16 }}>
              {updateInfo?.panel?.currentVersion || 'v2.0.0'}
            </div>
          </div>
          <div className="stat-tile">
            <div className="stat-tile-label">Ядро Mihomo</div>
            <div className="stat-tile-value" style={{ fontSize: 16 }}>
              {updateInfo?.core?.currentVersion || '—'}
              {updateInfo?.core?.updateAvailable && (
                <span className="badge-pill green" style={{ marginLeft: 8 }}>
                  Доступно: {updateInfo.core.latestVersion}
                </span>
              )}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
