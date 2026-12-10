import { useRef, useState } from 'react';
import { Search } from 'lucide-react';

export function YamlEditor({
  value,
  onChange,
  onSave,
}: {
  value: string;
  onChange: (v: string) => void;
  onSave?: () => void;
}) {
  const taRef = useRef<HTMLTextAreaElement | null>(null);
  const gutterRef = useRef<HTMLDivElement | null>(null);
  const [search, setSearch] = useState('');
  const [matchIdx, setMatchIdx] = useState(0);

  const lineCount = value.split('\n').length;

  const handleScroll = () => {
    if (taRef.current && gutterRef.current) {
      gutterRef.current.scrollTop = taRef.current.scrollTop;
    }
  };

  const handleFindNext = () => {
    if (!search || !taRef.current) return;
    const lower = value.toLowerCase();
    const q = search.toLowerCase();
    let idx = lower.indexOf(q, matchIdx);
    if (idx === -1) idx = lower.indexOf(q, 0);
    if (idx !== -1) {
      taRef.current.focus();
      taRef.current.setSelectionRange(idx, idx + search.length);
      const lineNum = value.slice(0, idx).split('\n').length;
      taRef.current.scrollTop = Math.max(0, (lineNum - 5) * 18.75);
      setMatchIdx(idx + search.length);
    }
  };

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
      <div style={{ display: 'flex', gap: 8, alignItems: 'center' }}>
        <div style={{ position: 'relative', flex: 1, maxWidth: 320 }}>
          <input
            className="input"
            placeholder="Поиск по YAML (Enter — далее)..."
            value={search}
            onChange={(e) => {
              setSearch(e.target.value);
              setMatchIdx(0);
            }}
            onKeyDown={(e) => {
              if (e.key === 'Enter') handleFindNext();
            }}
          />
        </div>
        <button className="btn btn-sm" onClick={handleFindNext}>
          <Search size={14} /> Найти
        </button>
        <span style={{ fontSize: 12, color: 'var(--text-muted)' }}>Строк: {lineCount}</span>
      </div>
      <div className="yaml-editor-box">
        <div ref={gutterRef} className="yaml-gutter">
          {Array.from({ length: lineCount }, (_, i) => (
            <div key={i}>{i + 1}</div>
          ))}
        </div>
        <textarea
          ref={taRef}
          className="yaml-textarea"
          spellCheck={false}
          value={value}
          onScroll={handleScroll}
          onChange={(e) => onChange(e.target.value)}
          onKeyDown={(e) => {
            if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's') {
              e.preventDefault();
              onSave?.();
            } else if (e.key === 'Tab') {
              e.preventDefault();
              const el = e.currentTarget;
              const start = el.selectionStart;
              const end = el.selectionEnd;
              const next = value.slice(0, start) + '  ' + value.slice(end);
              onChange(next);
              requestAnimationFrame(() => {
                el.selectionStart = el.selectionEnd = start + 2;
              });
            }
          }}
        />
      </div>
    </div>
  );
}
