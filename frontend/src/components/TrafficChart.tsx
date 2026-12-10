import { useEffect, useId, useMemo, useRef, useState } from 'react';
import { formatSpeed } from '../api';

export interface TrafficPoint {
  ts?: number;
  down: number;
  up: number;
}

const NICE_STEPS = [
  1024,
  4 * 1024,
  10 * 1024,
  50 * 1024,
  100 * 1024,
  500 * 1024,
  1024 * 1024,
  5 * 1024 * 1024,
  10 * 1024 * 1024,
  50 * 1024 * 1024,
  100 * 1024 * 1024,
  500 * 1024 * 1024,
  1024 * 1024 * 1024,
];

function pickNiceMax(rawMax: number): number {
  const padded = Math.max(1024, rawMax * 1.15);
  for (const s of NICE_STEPS) {
    if (padded <= s) return s;
  }
  return Math.ceil(padded / (100 * 1024 * 1024)) * (100 * 1024 * 1024);
}

function formatClock(ts?: number): string {
  if (!ts) return '';
  const d = new Date(ts * 1000);
  return d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' });
}

export function TrafficChart({
  data,
  mode,
  height = 280,
}: {
  data: TrafficPoint[];
  mode: 'both' | 'down' | 'up';
  height?: number;
}) {
  const gradId = useId().replace(/:/g, '');
  const boxRef = useRef<HTMLDivElement | null>(null);
  const [width, setWidth] = useState(760);
  const [hoverIdx, setHoverIdx] = useState<number | null>(null);

  useEffect(() => {
    const el = boxRef.current;
    if (!el) return;
    const update = () => {
      const w = el.clientWidth;
      if (w > 120) setWidth(w);
    };
    update();
    const ro = new ResizeObserver(update);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const padLeft = 72;
  const padRight = 14;
  const padTop = 14;
  const padBottom = 26;
  const innerW = Math.max(80, width - padLeft - padRight);
  const innerH = Math.max(80, height - padTop - padBottom);

  const { maxVal, peakDown, peakUp, avgDown, avgUp } = useMemo(() => {
    let pDown = 0;
    let pUp = 0;
    let sDown = 0;
    let sUp = 0;
    let rawMax = 0;
    for (const p of data) {
      pDown = Math.max(pDown, p.down);
      pUp = Math.max(pUp, p.up);
      sDown += p.down;
      sUp += p.up;
      if (mode === 'down') rawMax = Math.max(rawMax, p.down);
      else if (mode === 'up') rawMax = Math.max(rawMax, p.up);
      else rawMax = Math.max(rawMax, p.down, p.up);
    }
    const count = Math.max(1, data.length);
    return {
      maxVal: pickNiceMax(rawMax),
      peakDown: pDown,
      peakUp: pUp,
      avgDown: sDown / count,
      avgUp: sUp / count,
    };
  }, [data, mode]);

  const xAt = (idx: number) => {
    if (data.length <= 1) return padLeft + innerW;
    return padLeft + (idx / (data.length - 1)) * innerW;
  };
  const yAt = (val: number) => padTop + innerH - Math.min(1, val / maxVal) * innerH;

  const buildLinePath = (vals: number[]) => {
    if (vals.length === 0) return '';
    if (vals.length === 1) {
      const y = yAt(vals[0]);
      return `M${padLeft.toFixed(1)},${y.toFixed(1)} L${(padLeft + innerW).toFixed(1)},${y.toFixed(1)}`;
    }
    return vals
      .map((v, idx) => `${idx === 0 ? 'M' : 'L'}${xAt(idx).toFixed(1)},${yAt(v).toFixed(1)}`)
      .join(' ');
  };

  const buildAreaPath = (vals: number[]) => {
    if (vals.length === 0) return '';
    const baseline = (padTop + innerH).toFixed(1);
    if (vals.length === 1) {
      const y = yAt(vals[0]).toFixed(1);
      return `M${padLeft.toFixed(1)},${baseline} L${padLeft.toFixed(1)},${y} L${(padLeft + innerW).toFixed(1)},${y} L${(padLeft + innerW).toFixed(1)},${baseline} Z`;
    }
    const line = buildLinePath(vals);
    return `${line} L${xAt(vals.length - 1).toFixed(1)},${baseline} L${xAt(0).toFixed(1)},${baseline} Z`;
  };

  const downVals = useMemo(() => data.map((d) => d.down), [data]);
  const upVals = useMemo(() => data.map((d) => d.up), [data]);
  const downLine = buildLinePath(downVals);
  const upLine = buildLinePath(upVals);
  const downArea = buildAreaPath(downVals);
  const upArea = buildAreaPath(upVals);

  const gridTicks = [0, 0.25, 0.5, 0.75, 1];
  const hovered = hoverIdx !== null && data[hoverIdx] ? data[hoverIdx] : null;
  const hoverX = hoverIdx !== null && data[hoverIdx] ? xAt(hoverIdx) : 0;

  return (
    <div ref={boxRef} style={{ width: '100%', position: 'relative' }}>
      <div
        style={{
          display: 'flex',
          justifyContent: 'space-between',
          flexWrap: 'wrap',
          gap: 8,
          fontSize: 11.5,
          color: 'var(--text-muted)',
          marginBottom: 8,
        }}
      >
        <span>
          Шкала: 0 — <strong>{formatSpeed(maxVal)}</strong> · точек: {data.length}/180
        </span>
        <span style={{ display: 'flex', gap: 14, flexWrap: 'wrap' }}>
          {(mode === 'both' || mode === 'down') && (
            <span style={{ color: '#3ddc84' }}>
              ● Входящий (пик {formatSpeed(peakDown)}, ср. {formatSpeed(avgDown)})
            </span>
          )}
          {(mode === 'both' || mode === 'up') && (
            <span style={{ color: '#58a6ff' }}>
              ● Исходящий (пик {formatSpeed(peakUp)}, ср. {formatSpeed(avgUp)})
            </span>
          )}
        </span>
      </div>

      <svg
        width={width}
        height={height}
        viewBox={`0 0 ${width} ${height}`}
        style={{
          display: 'block',
          width: '100%',
          height,
          background: 'var(--bg-input)',
          borderRadius: 8,
          border: '1px solid var(--border-color)',
        }}
        onMouseMove={(e) => {
          if (data.length === 0) return;
          const rect = e.currentTarget.getBoundingClientRect();
          const relX = e.clientX - rect.left - padLeft;
          const frac = Math.max(0, Math.min(1, relX / innerW));
          const idx = Math.round(frac * (data.length - 1));
          setHoverIdx(idx);
        }}
        onMouseLeave={() => setHoverIdx(null)}
      >
        <defs>
          <linearGradient id={`dn-${gradId}`} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor="#3ddc84" stopOpacity="0.30" />
            <stop offset="100%" stopColor="#3ddc84" stopOpacity="0.02" />
          </linearGradient>
          <linearGradient id={`up-${gradId}`} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor="#58a6ff" stopOpacity="0.28" />
            <stop offset="100%" stopColor="#58a6ff" stopOpacity="0.02" />
          </linearGradient>
        </defs>

        {gridTicks.map((f) => {
          const y = padTop + innerH * (1 - f);
          const val = maxVal * f;
          return (
            <g key={f}>
              <line
                x1={padLeft}
                y1={y}
                x2={width - padRight}
                y2={y}
                stroke={f === 0 ? 'rgba(255,255,255,0.10)' : 'rgba(255,255,255,0.06)'}
                strokeDasharray={f === 0 ? undefined : '4 4'}
              />
              <text
                x={padLeft - 8}
                y={y + 4}
                textAnchor="end"
                fill="#8b949e"
                fontSize="10.5"
                fontFamily="ui-monospace, SFMono-Regular, Menlo, Consolas, monospace"
              >
                {f === 0 ? '0' : formatSpeed(val)}
              </text>
            </g>
          );
        })}

        {[
          { frac: 0, label: data.length >= 160 ? '-3м' : data.length > 1 ? `-${data.length}с` : '' },
          { frac: 0.33, label: data.length >= 120 ? '-2м' : '' },
          { frac: 0.67, label: data.length >= 60 ? '-1м' : '' },
          { frac: 1, label: 'Сейчас' },
        ].map(
          (tick) =>
            tick.label && (
              <text
                key={tick.frac}
                x={padLeft + innerW * tick.frac}
                y={height - 8}
                textAnchor={tick.frac === 1 ? 'end' : tick.frac === 0 ? 'start' : 'middle'}
                fill="#8b949e"
                fontSize="10.5"
                fontFamily="ui-monospace, SFMono-Regular, Menlo, Consolas, monospace"
              >
                {tick.label}
              </text>
            )
        )}

        {(mode === 'both' || mode === 'down') && downArea && (
          <path d={downArea} fill={`url(#dn-${gradId})`} />
        )}
        {(mode === 'both' || mode === 'up') && upArea && (
          <path d={upArea} fill={`url(#up-${gradId})`} />
        )}

        {(mode === 'both' || mode === 'down') && downLine && (
          <path d={downLine} fill="none" stroke="#3ddc84" strokeWidth="2" strokeLinejoin="round" />
        )}
        {(mode === 'both' || mode === 'up') && upLine && (
          <path d={upLine} fill="none" stroke="#58a6ff" strokeWidth="2" strokeLinejoin="round" />
        )}

        {hovered && (
          <g>
            <line
              x1={hoverX}
              y1={padTop}
              x2={hoverX}
              y2={padTop + innerH}
              stroke="rgba(255,255,255,0.28)"
              strokeDasharray="3 3"
            />
            {(mode === 'both' || mode === 'down') && (
              <circle cx={hoverX} cy={yAt(hovered.down)} r="4" fill="#3ddc84" stroke="#0e121a" strokeWidth="1.5" />
            )}
            {(mode === 'both' || mode === 'up') && (
              <circle cx={hoverX} cy={yAt(hovered.up)} r="4" fill="#58a6ff" stroke="#0e121a" strokeWidth="1.5" />
            )}
          </g>
        )}
      </svg>

      {hovered && (
        <div
          style={{
            position: 'absolute',
            top: 34,
            left: Math.min(Math.max(padLeft + 8, hoverX + 10), Math.max(padLeft + 8, width - 190)),
            background: 'rgba(17, 21, 30, 0.94)',
            border: '1px solid var(--border-accent)',
            borderRadius: 8,
            padding: '6px 10px',
            fontSize: 11.5,
            pointerEvents: 'none',
            boxShadow: '0 6px 18px rgba(0,0,0,0.45)',
          }}
        >
          {hovered.ts && (
            <div style={{ color: 'var(--text-muted)', marginBottom: 2 }}>{formatClock(hovered.ts)}</div>
          )}
          {(mode === 'both' || mode === 'down') && (
            <div style={{ color: '#3ddc84', fontWeight: 600 }}>↓ {formatSpeed(hovered.down)}</div>
          )}
          {(mode === 'both' || mode === 'up') && (
            <div style={{ color: '#58a6ff', fontWeight: 600 }}>↑ {formatSpeed(hovered.up)}</div>
          )}
        </div>
      )}
    </div>
  );
}
