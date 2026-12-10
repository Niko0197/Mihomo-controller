import { formatSpeed } from '../api';

interface Point {
  down: number;
  up: number;
}

export function TrafficChart({
  data,
  mode,
  height = 220,
}: {
  data: Point[];
  mode: 'both' | 'down' | 'up';
  height?: number;
}) {
  const width = 700;
  const pad = 12;
  const innerW = width - pad * 2;
  const innerH = height - pad * 2;

  const maxVal = Math.max(
    1024,
    ...data.map((p) => {
      if (mode === 'down') return p.down;
      if (mode === 'up') return p.up;
      return Math.max(p.down, p.up);
    })
  );

  const buildPath = (vals: number[]) => {
    if (vals.length === 0) return '';
    const step = vals.length > 1 ? innerW / (vals.length - 1) : innerW;
    return vals
      .map((v, idx) => {
        const x = pad + idx * step;
        const y = pad + innerH - (v / maxVal) * innerH;
        return `${idx === 0 ? 'M' : 'L'}${x.toFixed(1)},${y.toFixed(1)}`;
      })
      .join(' ');
  };

  const downPath = buildPath(data.map((d) => d.down));
  const upPath = buildPath(data.map((d) => d.up));

  return (
    <div style={{ width: '100%' }}>
      <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: 11, color: 'var(--text-muted)', marginBottom: 4 }}>
        <span>Пик шкалы: {formatSpeed(maxVal)}</span>
        <span style={{ display: 'flex', gap: 12 }}>
          {(mode === 'both' || mode === 'down') && <span style={{ color: '#3ddc84' }}>● Входящий</span>}
          {(mode === 'both' || mode === 'up') && <span style={{ color: '#58a6ff' }}>● Исходящий</span>}
        </span>
      </div>
      <svg
        viewBox={`0 0 ${width} ${height}`}
        style={{ width: '100%', height, background: 'var(--bg-input)', borderRadius: 8, border: '1px solid var(--border-color)' }}
        preserveAspectRatio="none"
      >
        {[0.25, 0.5, 0.75].map((f) => {
          const y = pad + innerH * f;
          return (
            <line
              key={f}
              x1={pad}
              y1={y}
              x2={width - pad}
              y2={y}
              stroke="rgba(255,255,255,0.06)"
              strokeDasharray="4 4"
            />
          );
        })}
        {(mode === 'both' || mode === 'down') && downPath && (
          <path d={downPath} fill="none" stroke="#3ddc84" strokeWidth="2.2" />
        )}
        {(mode === 'both' || mode === 'up') && upPath && (
          <path d={upPath} fill="none" stroke="#58a6ff" strokeWidth="2.2" />
        )}
      </svg>
    </div>
  );
}
