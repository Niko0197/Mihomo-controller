import { useEffect, useState } from 'react';
import { Save, RefreshCw } from 'lucide-react';
import { apiJson, apiText } from '../api';
import { YamlEditor } from '../components/YamlEditor';

interface ConfigFileMeta {
  id: string;
  name: string;
}

export function EditorTab({
  onToast,
}: {
  onToast: (t: string, k?: 'success' | 'error') => void;
}) {
  const [files, setFiles] = useState<ConfigFileMeta[]>([]);
  const [fileId, setFileId] = useState('config');
  const [content, setContent] = useState('');
  const [savedContent, setSavedContent] = useState('');
  const [saving, setSaving] = useState(false);

  const dirty = content !== savedContent;

  const loadFiles = async () => {
    try {
      const res = await apiJson<{ files: ConfigFileMeta[] }>('/api/config/files');
      setFiles(res.files || []);
    } catch {
      // ignore
    }
  };

  const loadContent = async (fid: string) => {
    try {
      const text = await apiText(`/api/config?file=${encodeURIComponent(fid)}`);
      setContent(text);
      setSavedContent(text);
    } catch (e) {
      onToast(`Не удалось прочитать файл: ${(e as Error).message}`, 'error');
    }
  };

  useEffect(() => {
    loadFiles();
    loadContent('config');
  }, []);

  const switchFile = (fid: string) => {
    if (dirty && !confirm('Есть несохранённые изменения. Переключить файл без сохранения?')) {
      return;
    }
    setFileId(fid);
    loadContent(fid);
  };

  const save = async () => {
    setSaving(true);
    try {
      await apiJson(`/api/config?file=${encodeURIComponent(fileId)}`, {
        method: 'POST',
        body: content,
        headers: { 'Content-Type': 'text/plain; charset=utf-8' },
      });
      setSavedContent(content);
      onToast('Файл сохранён и применён в Mihomo', 'success');
    } catch (e) {
      onToast(`Ошибка сохранения: ${(e as Error).message}`, 'error');
    } finally {
      setSaving(false);
    }
  };

  const shortLabel = (f: ConfigFileMeta) => {
    if (f.id === 'config') return 'config.yaml';
    if (f.id === 'clients_rules') return 'clients_rules.yaml';
    return f.name;
  };

  return (
    <div className="card full-height-card">
      <div className="card-header">
        <div className="toolbar-row">
          <h3 className="card-title">
            Редактор YAML {dirty && <span className="badge-pill yellow">Изменён</span>}
          </h3>
          {files.length > 0 && (
            <div className="file-pills">
              {files.map((f) => (
                <button
                  key={f.id}
                  className={`file-pill ${fileId === f.id ? 'active' : ''}`}
                  onClick={() => switchFile(f.id)}
                  title={f.name}
                >
                  {shortLabel(f)}
                </button>
              ))}
            </div>
          )}
        </div>
        <div className="toolbar-row">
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
