import { useMemo, useRef, useState } from 'react';
import { Search } from 'lucide-react';

function escHtml(s: string): string {
  return s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
}

function splitInlineComment(line: string): [string, string] {
  let inSingle = false;
  let inDouble = false;
  for (let i = 0; i < line.length; i++) {
    const ch = line[i];
    if (ch === "'" && !inDouble) {
      if (inSingle && line[i + 1] === "'") {
        i++;
      } else {
        inSingle = !inSingle;
      }
    } else if (ch === '"' && !inSingle) {
      let backslashes = 0;
      for (let j = i - 1; j >= 0 && line[j] === '\\'; j--) backslashes++;
      if (backslashes % 2 === 0) {
        inDouble = !inDouble;
      }
    } else if (ch === '#' && !inSingle && !inDouble) {
      if (i === 0 || line[i - 1] === ' ' || line[i - 1] === '\t') {
        return [line.slice(0, i), line.slice(i)];
      }
    }
  }
  return [line, ''];
}

function wrapTok(cls: string, raw: string): string {
  return `<span class="${cls}">${escHtml(raw)}</span>`;
}

function highlightScalarToken(tok: string): string {
  if (/^(true|false|yes|no|on|off|null|~)$/i.test(tok)) {
    return wrapTok('yaml-tok-bool', tok);
  }
  if (/^-?(?:\d+(?:\.\d+)?|0x[0-9a-fA-F]+)$/.test(tok)) {
    return wrapTok('yaml-tok-num', tok);
  }
  if (/^[&*][A-Za-z0-9_-]+$/.test(tok)) {
    return wrapTok('yaml-tok-anchor', tok);
  }
  return wrapTok('yaml-tok-str', tok);
}

function highlightCodeSegment(seg: string): string {
  let out = '';
  let i = 0;
  const n = seg.length;

  while (i < n) {
    const ch = seg[i];

    // Whitespace
    if (ch === ' ' || ch === '\t') {
      let j = i + 1;
      while (j < n && (seg[j] === ' ' || seg[j] === '\t')) j++;
      out += seg.slice(i, j);
      i = j;
      continue;
    }

    // Quoted strings
    if (ch === '"' || ch === "'") {
      const quote = ch;
      let j = i + 1;
      while (j < n) {
        if (seg[j] === quote) {
          if (quote === "'" && seg[j + 1] === "'") {
            j += 2;
            continue;
          }
          if (quote === '"') {
            let bs = 0;
            for (let k = j - 1; k > i && seg[k] === '\\'; k--) bs++;
            if (bs % 2 === 1) {
              j++;
              continue;
            }
          }
          j++;
          break;
        }
        j++;
      }
      const rawStr = seg.slice(i, j);
      let k = j;
      while (k < n && seg[k] === ' ') k++;
      const isKey = seg[k] === ':' && (k + 1 >= n || seg[k + 1] === ' ' || seg[k + 1] === '\t');
      out += wrapTok(isKey ? 'yaml-tok-key' : 'yaml-tok-str', rawStr);
      i = j;
      continue;
    }

    // Flow punctuation
    if (ch === '{' || ch === '}' || ch === '[' || ch === ']' || ch === ',') {
      out += wrapTok('yaml-tok-punct', ch);
      i++;
      continue;
    }

    // List item marker `- `
    if (ch === '-' && (i + 1 >= n || seg[i + 1] === ' ' || seg[i + 1] === '\t')) {
      const beforeTrim = seg.slice(0, i).trim();
      if (beforeTrim === '' || beforeTrim.endsWith('[') || beforeTrim.endsWith(',')) {
        out += wrapTok('yaml-tok-punct', '-');
        i++;
        continue;
      }
    }

    // Bare key: check `[A-Za-z0-9_.\-@/*]+` followed by `:` + (EOL or whitespace)
    const rest = seg.slice(i);
    const keyMatch = rest.match(/^([A-Za-z0-9_.\-@/*]+)(\s*:(?=\s|$))/);
    if (keyMatch) {
      const keyName = keyMatch[1];
      const colonPart = keyMatch[2];
      // Do not treat `https:` or `http:` inside URLs as a YAML key
      if (!/^(https?|wss?|ftp|vless|vmess|trojan|ss|hy2|hysteria2|tuic|rule-set)$/i.test(keyName)) {
        out += wrapTok('yaml-tok-key', keyName);
        out += wrapTok('yaml-tok-punct', colonPart);
        i += keyName.length + colonPart.length;
        continue;
      }
    }

    // Standalone colon
    if (ch === ':' && (i + 1 >= n || seg[i + 1] === ' ' || seg[i + 1] === '\t')) {
      out += wrapTok('yaml-tok-punct', ':');
      i++;
      continue;
    }

    // Read contiguous non-space token until whitespace or flow punct or quotes
    let j = i;
    while (
      j < n &&
      seg[j] !== ' ' &&
      seg[j] !== '\t' &&
      seg[j] !== '{' &&
      seg[j] !== '}' &&
      seg[j] !== '[' &&
      seg[j] !== ']' &&
      seg[j] !== ',' &&
      seg[j] !== '"' &&
      seg[j] !== "'"
    ) {
      j++;
    }
    if (j === i) j = i + 1;
    out += highlightScalarToken(seg.slice(i, j));
    i = j;
  }

  return out;
}

function highlightYaml(value: string): string {
  return value
    .split('\n')
    .map((line) => {
      if (line.trimStart().startsWith('#')) {
        return wrapTok('yaml-tok-comment', line);
      }
      const [code, comment] = splitInlineComment(line);
      return highlightCodeSegment(code) + (comment ? wrapTok('yaml-tok-comment', comment) : '');
    })
    .join('\n');
}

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
  const preRef = useRef<HTMLPreElement | null>(null);
  const gutterRef = useRef<HTMLDivElement | null>(null);
  const [search, setSearch] = useState('');
  const [matchIdx, setMatchIdx] = useState(0);

  const lineCount = useMemo(() => value.split('\n').length, [value]);
  const highlightedHtml = useMemo(() => highlightYaml(value), [value]);

  const totalMatches = useMemo(() => {
    const q = search.trim().toLowerCase();
    if (!q) return 0;
    const lower = value.toLowerCase();
    let count = 0;
    let pos = 0;
    while (true) {
      const idx = lower.indexOf(q, pos);
      if (idx === -1) break;
      count++;
      pos = idx + q.length;
    }
    return count;
  }, [value, search]);

  const handleScroll = () => {
    const ta = taRef.current;
    if (!ta) return;
    if (gutterRef.current) gutterRef.current.scrollTop = ta.scrollTop;
    if (preRef.current) {
      preRef.current.scrollTop = ta.scrollTop;
      preRef.current.scrollLeft = ta.scrollLeft;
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
      const top = Math.max(0, (lineNum - 5) * 20);
      taRef.current.scrollTop = top;
      handleScroll();
      setMatchIdx(idx + search.length);
    }
  };

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 10, flex: 1, minHeight: 0 }}>
      <div className="toolbar-row" style={{ justifyContent: 'space-between' }}>
        <div className="toolbar-row" style={{ flex: 1 }}>
          <input
            className="input"
            style={{ width: 280, maxWidth: '100%' }}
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
          <button className="btn btn-sm" onClick={handleFindNext}>
            <Search size={14} /> Найти
          </button>
          {search.trim() && (
            <span className="badge-pill">{totalMatches} совп.</span>
          )}
        </div>
        <span style={{ fontSize: 12, color: 'var(--text-muted)' }}>
          Строк: {lineCount} · Ctrl+S — сохранить · Tab — 2 пробела
        </span>
      </div>

      <div className="yaml-editor-box">
        <div ref={gutterRef} className="yaml-gutter" aria-hidden="true">
          {Array.from({ length: lineCount }, (_, i) => (
            <div key={i}>{i + 1}</div>
          ))}
        </div>
        <div className="yaml-code-stage">
          <pre
            ref={preRef}
            className="yaml-highlight"
            aria-hidden="true"
            dangerouslySetInnerHTML={{ __html: highlightedHtml + '\n' }}
          />
          <textarea
            ref={taRef}
            className="yaml-textarea"
            spellCheck={false}
            autoCapitalize="off"
            autoComplete="off"
            autoCorrect="off"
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
    </div>
  );
}
