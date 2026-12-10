import { useEffect, useState } from 'react';
import { Save, RefreshCw } from 'lucide-react';
import { apiJson, apiText } from '../api';
import { YamlEditor } from '../components/YamlEditor';

export function EditorTab({
  onToast,
}: {
  onToast: (t: string, k?: 'success' | 'error') => void;
}) {
  const [files, setFiles] = useState<{ id: string; name: string }[]>([]);
  const [fileId, setFileId] = useState('config');
  const [content, setContent] = useState('');
  const [saving, setSaving] = useState(false);

  const loadFiles = async () => {
    const res = await apiJson<{ files: { id: string; name: string }[] }>('/api/config/files');
    setFiles(res.files || []);
  };

  const loadContent = async (fid: string) => {
    const text = await apiText(`/api/config?file=${encodeURIComponent(fid)}`);
    setContent(text);
  };

  useEffect(() => {
    loadFiles();
    loadContent('config');
  }, []);

  const save = async () => {
    setSaving(true);
    try {
      await apiJson(`/api/config?file=${encodeURIComponent(fileId)}`, {
        method: 'POST',
        body: content,
        headers: { 'Content-Type': 'text/plain; charset=utf-8' },
      });
      onToast('Файл сохранён и применён в Mihomo', 'success');
    } catch (e) {
      onToast(`Ошибка сохранения: ${(e as Error).message}`, 'error');
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="card">
      <div className="card-header">
        <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
          <h3 className="card-title">Редактор YAML</h3>
          <select
            className="select"
            style={{ width: 260 }}
            value={fileId}
            onChange={(e) => {
              setFileId(e.target.value);
              loadContent(e.target.value);
            }}
          >
            {files.map((f) => (
              <option key={f.id} value={f.id}>{f.name}</option>
            ))}
          </select>
        </div>
        <div style={{ display: 'flex', gap: 8 }}>
          <button className="btn btn-sm" onClick={() => loadContent(fileId)}>
            <RefreshCw size={13} /> Перечитать
          </button>
          <button className="btn btn-primary btn-sm" disabled={saving} onClick={save}>
            <Save size={13} /> {saving ? 'Сохранение...' : 'Сохранить (Ctrl+S)'}
          </button>
        </div>
      </div>
      <YamlEditor value={content} onChange={setContent} onSave={save} />
    </div>
  );
}
