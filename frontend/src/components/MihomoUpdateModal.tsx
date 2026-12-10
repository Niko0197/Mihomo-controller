import { useEffect, useState } from 'react';
import { X, Download } from 'lucide-react';
import { apiJson } from '../api';
import { MihomoRelease } from '../types';

export function MihomoUpdateModal({
  open,
  onClose,
  currentVersion,
  onToast,
  onUpdated,
}: {
  open: boolean;
  onClose: () => void;
  currentVersion: string;
  onToast: (t: string, k?: 'success' | 'error') => void;
  onUpdated: () => void;
}) {
  const [releases, setReleases] = useState<MihomoRelease[]>([]);
  const [loading, setLoading] = useState(false);
  const [installing, setInstalling] = useState<string | null>(null);
  const [showPre, setShowPre] = useState(false);

  useEffect(() => {
    if (!open) return;
    setLoading(true);
    apiJson<{ releases?: MihomoRelease[] }>('/api/mihomo/releases')
      .then((d) => setReleases(d.releases || []))
      .catch((e) => onToast(`Ошибка загрузки релизов: ${e.message}`, 'error'))
      .finally(() => setLoading(false));
  }, [open]);

  if (!open) return null;

  const filtered = releases.filter((r) => (showPre ? true : !r.prerelease));

  const install = async (rel: MihomoRelease) => {
    if (!rel.download_url) return;
    setInstalling(rel.tag_name);
    try {
      const res = await apiJson<{ message?: string }>('/api/mihomo/update', {
        method: 'POST',
        body: JSON.stringify({ tag: rel.tag_name, download_url: rel.download_url }),
      });
      onToast(res.message || `Ядро обновлено до ${rel.tag_name}`, 'success');
      onUpdated();
      onClose();
    } catch (e) {
      onToast(`Ошибка обновления: ${(e as Error).message}`, 'error');
    } finally {
      setInstalling(null);
    }
  };

  return (
    <div className="modal-overlay" onClick={onClose}>
      <div className="modal-window" onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <div>
            <strong>Обновление ядра Mihomo</strong>
            <div style={{ fontSize: 12, color: 'var(--text-muted)' }}>
              Текущая версия: {currentVersion}
            </div>
          </div>
          <button className="icon-btn" onClick={onClose}>
            <X size={16} />
          </button>
        </div>
        <div className="modal-body">
          <label style={{ display: 'flex', alignItems: 'center', gap: 8, fontSize: 13 }}>
            <input
              type="checkbox"
              checked={showPre}
              onChange={(e) => setShowPre(e.target.checked)}
            />
            Показывать Alpha / Pre-release сборки
          </label>
          {loading ? (
            <div style={{ color: 'var(--text-muted)' }}>Загрузка списка релизов GitHub...</div>
          ) : (
            filtered.slice(0, 15).map((rel) => (
              <div key={rel.tag_name} className="card" style={{ padding: 12 }}>
                <div className="card-header" style={{ marginBottom: 6 }}>
                  <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                    <strong>{rel.tag_name}</strong>
                    {rel.prerelease && <span className="badge-pill yellow">Alpha</span>}
                    {rel.tag_name === currentVersion && (
                      <span className="badge-pill green">Текущая</span>
                    )}
                  </div>
                  <button
                    className="btn btn-primary btn-sm"
                    disabled={!rel.download_url || installing !== null}
                    onClick={() => install(rel)}
                  >
                    <Download size={13} />
                    {installing === rel.tag_name ? 'Установка...' : 'Установить'}
                  </button>
                </div>
                {rel.asset_name && (
                  <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>{rel.asset_name}</div>
                )}
              </div>
            ))
          )}
        </div>
      </div>
    </div>
  );
}
