import {
  Activity,
  Cpu,
  FileCode2,
  Globe,
  Laptop,
  Network,
  Package,
  Play,
  Plug,
  Power,
  Radar,
  RefreshCw,
  RotateCw,
  ScrollText,
  Shield,
  Sliders,
  Square,
  Zap,
  AlertTriangle,
} from 'lucide-react';
import { formatDuration } from '../api';
import { SystemStats, TabId } from '../types';

interface SidebarProps {
  activeTab: TabId;
  onSelectTab: (tab: TabId) => void;
  open: boolean;
  onClose: () => void;
  stats: SystemStats | null;
  xkeenRunning: boolean;
  xkeenBusy: boolean;
  onToggleXkeen: () => void;
  onRestartXkeen: () => void;
  onRestartController: () => void;
  panelVersion: string;
  coreVersion: string;
  mode: string;
  onChangeMode: (m: string) => void;
  onOpenCoreModal: () => void;
}

const NAV_MAIN: { id: TabId; label: string; icon: typeof Zap }[] = [
  { id: 'proxies-dashboard', label: 'Прокси-панель', icon: Zap },
  { id: 'subs', label: 'Подписки', icon: Globe },
  { id: 'import', label: 'Импорт прокси', icon: Plug },
  { id: 'clients', label: 'Устройства', icon: Laptop },
];

const NAV_MON: { id: TabId; label: string; icon: typeof Activity }[] = [
  { id: 'traffic', label: 'Трафик', icon: Activity },
  { id: 'connections', label: 'Соединения', icon: Network },
  { id: 'packet-monitor', label: 'Пакеты', icon: Package },
  { id: 'logs', label: 'Журнал и логи', icon: ScrollText },
  { id: 'trace', label: 'Трассировка', icon: Radar },
];

const NAV_CFG: { id: TabId; label: string; icon: typeof Shield }[] = [
  { id: 'dns', label: 'Настройка DNS', icon: Shield },
  { id: 'dpi', label: 'Тюнер DPI (ByeDPI)', icon: Cpu },
  { id: 'rules', label: 'Быстрые правила', icon: Sliders },
  { id: 'editor', label: 'Редактор YAML', icon: FileCode2 },
  { id: 'leak', label: 'Утекшие домены', icon: AlertTriangle },
  { id: 'updates', label: 'Диагностика и ОС', icon: RefreshCw },
];

export function Sidebar(props: SidebarProps) {
  const {
    activeTab,
    onSelectTab,
    open,
    onClose,
    stats,
    xkeenRunning,
    xkeenBusy,
    onToggleXkeen,
    onRestartXkeen,
    onRestartController,
    panelVersion,
    coreVersion,
    mode,
    onChangeMode,
    onOpenCoreModal,
  } = props;

  const renderGroup = (items: typeof NAV_MAIN) =>
    items.map((item) => {
      const Icon = item.icon;
      return (
        <button
          key={item.id}
          className={`tab-btn ${activeTab === item.id ? 'active' : ''}`}
          onClick={() => {
            onSelectTab(item.id);
            onClose();
          }}
        >
          <Icon size={16} />
          <span>{item.label}</span>
        </button>
      );
    });

  return (
    <aside className={`sidebar ${open ? 'open' : ''}`}>
      <div className="sidebar-header">
        <div className="logo-section">
          <div className="logo-icon">MC</div>
          <div>
            <div className="logo-title">Mihomo Controller</div>
            <div className="logo-sub">Rust + React · Keenetic</div>
          </div>
        </div>
      </div>

      <div className="sidebar-system-card">
        <div className="sys-version-row" onClick={() => onSelectTab('updates')}>
          <span>
            Панель: <strong>{panelVersion}</strong>
          </span>
          <span className="badge-pill green">Rust</span>
        </div>
        <div className="sys-version-row" onClick={onOpenCoreModal} title="Обновить ядро Mihomo">
          <span>
            Ядро: <strong>{coreVersion}</strong>
          </span>
          <span className="badge-pill">Обновить</span>
        </div>

        <div className="xkeen-row">
          <div style={{ display: 'flex', alignItems: 'center', gap: 8, fontSize: 12.5 }}>
            <div className={`status-dot ${xkeenRunning ? 'running' : 'stopped'}`} />
            <span>{xkeenRunning ? 'XKeen активен' : 'XKeen остановлен'}</span>
          </div>
          <div style={{ display: 'flex', gap: 5 }}>
            <button
              className="icon-btn"
              disabled={xkeenBusy}
              onClick={onToggleXkeen}
              title={xkeenRunning ? 'Остановить XKeen' : 'Запустить XKeen'}
            >
              {xkeenRunning ? <Square size={13} /> : <Play size={13} />}
            </button>
            <button
              className="icon-btn"
              disabled={xkeenBusy}
              onClick={onRestartXkeen}
              title="Перезапустить XKeen"
            >
              <RotateCw size={13} />
            </button>
          </div>
        </div>

        <div className="mode-switcher" title="Режим маршрутизации роутера">
          {[
            { id: 'rule', label: 'Rule' },
            { id: 'zapret', label: 'ByeDPI' },
            { id: 'direct', label: 'Direct' },
          ].map((m) => (
            <button
              key={m.id}
              className={`mode-btn ${mode === m.id ? 'active' : ''}`}
              onClick={() => onChangeMode(m.id)}
            >
              {m.label}
            </button>
          ))}
        </div>

        <div className="sys-meters">
          <div className="meter-row">
            <div className="meter-head">
              <span>CPU · {stats ? `${stats.temp}°C` : '—'}</span>
              <strong>{stats ? `${stats.cpu}%` : '—'}</strong>
            </div>
            <div className="meter-track">
              <div className="meter-fill" style={{ width: `${stats?.cpu ?? 0}%` }} />
            </div>
          </div>
          <div className="meter-row">
            <div className="meter-head">
              <span>ОЗУ роутера</span>
              <strong>
                {stats ? `${stats.ramUsedMb}/${stats.ramTotalMb} МБ (${stats.ramUsedPercent}%)` : '—'}
              </strong>
            </div>
            <div className="meter-track">
              <div className="meter-fill" style={{ width: `${stats?.ramUsedPercent ?? 0}%` }} />
            </div>
          </div>
          <div style={{ display: 'flex', justifyContent: 'space-between', color: 'var(--text-muted)' }}>
            <span>
              Панель: {stats ? `${stats.controllerRamMb} МБ` : '—'}
              {(stats?.mihomoRamMb ?? 0) > 0 ? ` · Ядро: ${stats!.mihomoRamMb} МБ` : ''}
            </span>
            <span>Up: {stats ? formatDuration(stats.uptimeSec) : '—'}</span>
          </div>
        </div>

        <button className="btn btn-sm" onClick={onRestartController}>
          <Power size={13} /> Перезапуск контроллера
        </button>
      </div>

      <nav className="nav-list">
        <div className="nav-section-label">Управление</div>
        {renderGroup(NAV_MAIN)}
        <div className="nav-section-label">Мониторинг</div>
        {renderGroup(NAV_MON)}
        <div className="nav-section-label">Конфигурация и Wi-Fi</div>
        {renderGroup(NAV_CFG)}
      </nav>
    </aside>
  );
}
