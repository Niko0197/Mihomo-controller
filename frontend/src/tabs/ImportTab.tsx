import { useEffect, useState } from 'react';
import { Plug, Unlock } from 'lucide-react';
import { apiJson } from '../api';

export function ImportTab({
  onToast,
}: {
  onToast: (t: string, k?: 'success' | 'error') => void;
}) {
  const [linksText, setLinksText] = useState('');
  const [cryptoLink, setCryptoLink] = useState('');
  const [groups, setGroups] = useState<string[]>([]);
  const [selectedGroups, setSelectedGroups] = useState<string[]>(['🚀Auto-Best']);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    apiJson<{ targets?: string[] }>('/api/config/routing-groups')
      .then((d) => setGroups((d.targets || []).filter((g) => g !== 'DIRECT' && g !== 'REJECT')))
      .catch(() => {});
  }, []);

  const decodeCrypto = async () => {
    if (!cryptoLink.trim()) return;
    setBusy(true);
    try {
      const res = await apiJson<{ success: boolean; links?: string[]; message?: string }>(
        '/api/decode-crypto-link',
        { method: 'POST', body: JSON.stringify({ url: cryptoLink.trim() }) }
      );
      if (res.success && res.links?.length) {
        setLinksText((prev) => (prev ? `${prev}\n` : '') + res.links!.join('\n'));
        onToast(`Расшифровано ссылок: ${res.links.length}`, 'success');
      } else {
        onToast(res.message || 'Не удалось расшифровать', 'error');
      }
    } catch (e) {
      onToast((e as Error).message, 'error');
    } finally {
      setBusy(false);
    }
  };

  const importNodes = async () => {
    const links = linksText
      .split(/\r?\n/)
      .map((l) => l.trim())
      .filter(Boolean);
    if (links.length === 0) return;
    setBusy(true);
    try {
      const res = await apiJson<{ imported?: number }>('/api/import-proxies', {
        method: 'POST',
        body: JSON.stringify({ links, groups: selectedGroups }),
      });
      onToast(`Импортировано узлов: ${res.imported ?? links.length}`, 'success');
      setLinksText('');
    } catch (e) {
      onToast(`Ошибка импорта: ${(e as Error).message}`, 'error');
    } finally {
      setBusy(false);
    }
  };

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
      <div className="card">
        <div className="card-header">
          <h3 className="card-title">
            <Unlock size={16} /> Расшифровка happ://, v2raytun://, incy://crypt1/
          </h3>
        </div>
        <div className="toolbar-row">
          <input
            className="input"
            style={{ flex: '1 1 260px' }}
            placeholder="Вставьте ссылку happ://... или incy://crypt1/..."
            value={cryptoLink}
            onChange={(e) => setCryptoLink(e.target.value)}
          />
          <button className="btn" disabled={busy} onClick={decodeCrypto}>
            Расшифровать
          </button>
        </div>
      </div>

      <div className="card">
        <div className="card-header">
          <h3 className="card-title">
            <Plug size={16} /> Импорт прокси в config.yaml (VLESS / VMess / Trojan / SS / Hy2 / JSON)
          </h3>
        </div>
        <textarea
          className="textarea mono"
          rows={8}
          placeholder="vless://...&#10;trojan://...&#10;ss://..."
          value={linksText}
          onChange={(e) => setLinksText(e.target.value)}
        />
        <div style={{ marginTop: 12 }}>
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
        <div style={{ marginTop: 12 }}>
          <button className="btn btn-primary" disabled={busy} onClick={importNodes}>
            Импортировать и перезагрузить Mihomo
          </button>
        </div>
      </div>
    </div>
  );
}
