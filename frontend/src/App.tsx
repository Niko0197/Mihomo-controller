import { useCallback, useEffect, useRef, useState } from 'react';
import { Menu } from 'lucide-react';
import { apiJson } from './api';
import { MihomoUpdateModal } from './components/MihomoUpdateModal';
import { Sidebar } from './components/Sidebar';
import { ToastMessage, ToastStack } from './components/Toast';
import { ClientsTab } from './tabs/ClientsTab';
import { ConnectionsTab } from './tabs/ConnectionsTab';
import { DnsTab } from './tabs/DnsTab';
import { DpiTab } from './tabs/DpiTab';
import { EditorTab } from './tabs/EditorTab';
import { ImportTab } from './tabs/ImportTab';
import { LeakTab } from './tabs/LeakTab';
import { LogsTab } from './tabs/LogsTab';
import { PacketMonitorTab } from './tabs/PacketMonitorTab';
import { ProxiesTab } from './tabs/ProxiesTab';
import { RulesTab } from './tabs/RulesTab';
import { SubscriptionsTab } from './tabs/SubscriptionsTab';
import { TraceTab } from './tabs/TraceTab';
import { TrafficTab } from './tabs/TrafficTab';
import { UpdatesTab } from './tabs/UpdatesTab';
import { SystemStats, TabId } from './types';

const TAB_TITLES: Record<TabId, string> = {
  'proxies-dashboard': '⚡ Прокси-панель и группы',
  subs: '🌐 Управление подписками',
  import: '🔌 Импорт прокси и ссылок',
  clients: '💻 Устройства сети (Keenetic)',
  traffic: '📊 Мониторинг трафика',
  connections: '🔌 Активные соединения',
  'packet-monitor': '📦 Монитор пакетов',
  logs: '📋 Журнал и логи',
  trace: '🛰️ Трассировка маршрута',
  dns: '🛡️ Настройка DNS и Резолвера',
  dpi: '⚡ Тюнер DPI (ByeDPI)',
  rules: '🛠️ Быстрые правила',
  editor: '📝 Редактор YAML',
  leak: '🔍 Утекшие домены',
  updates: '🩺 Диагностика Wi-Fi и ОС',
};

export function App() {
  const [activeTab, setActiveTab] = useState<TabId>('proxies-dashboard');
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [stats, setStats] = useState<SystemStats | null>(null);
  const [xkeenRunning, setXkeenRunning] = useState(false);
  const [xkeenBusy, setXkeenBusy] = useState(false);
  const [coreVersion, setCoreVersion] = useState('...');
  const [mode, setMode] = useState('rule');
  const [coreModalOpen, setCoreModalOpen] = useState(false);
  const [toasts, setToasts] = useState<ToastMessage[]>([]);
  const toastSeq = useRef(1);

  const pushToast = useCallback((text: string, kind: 'success' | 'error' | 'info' = 'info') => {
    const id = toastSeq.current++;
    setToasts((prev) => [...prev, { id, text, kind }]);
    setTimeout(() => {
      setToasts((prev) => prev.filter((t) => t.id !== id));
    }, 3800);
  }, []);

  const refreshSidebarMeta = useCallback(() => {
    apiJson<{ running: boolean }>('/api/xkeen/status')
      .then((d) => setXkeenRunning(Boolean(d.running)))
      .catch(() => setXkeenRunning(false));
    apiJson<{ version?: string }>('/api/mihomo/version')
      .then((d) => setCoreVersion(d.version || '—'))
      .catch(() => {});
    apiJson<{ mode?: string }>('/api/mihomo/mode')
      .then((d) => setMode(d.mode || 'rule'))
      .catch(() => {});
  }, []);

  useEffect(() => {
    const pollStats = () => {
      apiJson<SystemStats>('/api/system/stats')
        .then((d) => setStats(d))
        .catch(() => {});
    };
    pollStats();
    refreshSidebarMeta();
    const tStats = setInterval(pollStats, 3000);
    const tStatus = setInterval(refreshSidebarMeta, 15000);
    return () => {
      clearInterval(tStats);
      clearInterval(tStatus);
    };
  }, [refreshSidebarMeta]);

  const handleToggleXkeen = async () => {
    setXkeenBusy(true);
    try {
      const res = await apiJson<{ running: boolean }>('/api/xkeen/toggle', { method: 'POST' });
      setXkeenRunning(res.running);
      pushToast(res.running ? 'Служба XKeen запущена' : 'Служба XKeen остановлена', 'success');
    } catch (e) {
      pushToast((e as Error).message, 'error');
    } finally {
      setXkeenBusy(false);
    }
  };

  const handleRestartXkeen = async () => {
    setXkeenBusy(true);
    try {
      await apiJson('/api/xkeen/restart', { method: 'POST' });
      pushToast('Служба XKeen перезапускается...', 'success');
      setTimeout(refreshSidebarMeta, 2500);
    } catch (e) {
      pushToast((e as Error).message, 'error');
    } finally {
      setXkeenBusy(false);
    }
  };

  const handleRestartController = async () => {
    try {
      await apiJson('/api/server/restart', { method: 'POST' });
      pushToast('Контроллер перезапускается...', 'info');
    } catch (e) {
      pushToast((e as Error).message, 'error');
    }
  };

  const handleChangeMode = async (m: string) => {
    try {
      await apiJson('/api/mihomo/mode', {
        method: 'POST',
        body: JSON.stringify({ mode: m }),
      });
      setMode(m);
      pushToast(`Режим роутера: ${m}`, 'success');
    } catch (e) {
      pushToast((e as Error).message, 'error');
    }
  };

  return (
    <div className="app-layout">
      {drawerOpen && <div className="sidebar-backdrop" onClick={() => setDrawerOpen(false)} />}
      <Sidebar
        activeTab={activeTab}
        onSelectTab={setActiveTab}
        open={drawerOpen}
        onClose={() => setDrawerOpen(false)}
        stats={stats}
        xkeenRunning={xkeenRunning}
        xkeenBusy={xkeenBusy}
        onToggleXkeen={handleToggleXkeen}
        onRestartXkeen={handleRestartXkeen}
        onRestartController={handleRestartController}
        panelVersion="v2.0.0"
        coreVersion={coreVersion}
        mode={mode}
        onChangeMode={handleChangeMode}
        onOpenCoreModal={() => setCoreModalOpen(true)}
      />

      <main className="main-area">
        <header className="topbar">
          <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
            <button
              className="icon-btn mobile-menu-btn"
              onClick={() => setDrawerOpen((o) => !o)}
              aria-label="Меню"
            >
              <Menu size={18} />
            </button>
            <h1 className="topbar-title">{TAB_TITLES[activeTab]}</h1>
          </div>
          {stats && (
            <div className="topbar-meta">
              <span className="badge-pill">CPU {stats.cpu}% · {stats.temp}°C</span>
              <span className="badge-pill">
                ОЗУ {stats.ramUsedMb}/{stats.ramTotalMb} МБ ({stats.ramUsedPercent}%)
              </span>
              <span className="badge-pill green">Панель {stats.controllerRamMb} МБ</span>
              {(stats.mihomoRamMb ?? 0) > 0 && (
                <span className="badge-pill">Mihomo {stats.mihomoRamMb} МБ</span>
              )}
            </div>
          )}
        </header>

        <div className="page-content">
          {activeTab === 'proxies-dashboard' && <ProxiesTab onToast={pushToast} />}
          {activeTab === 'subs' && <SubscriptionsTab onToast={pushToast} />}
          {activeTab === 'import' && <ImportTab onToast={pushToast} />}
          {activeTab === 'clients' && <ClientsTab onToast={pushToast} />}
          {activeTab === 'traffic' && <TrafficTab />}
          {activeTab === 'connections' && <ConnectionsTab onToast={pushToast} />}
          {activeTab === 'packet-monitor' && <PacketMonitorTab />}
          {activeTab === 'logs' && <LogsTab onToast={pushToast} />}
          {activeTab === 'trace' && <TraceTab onToast={pushToast} />}
          {activeTab === 'dns' && <DnsTab onToast={pushToast} />}
          {activeTab === 'dpi' && <DpiTab />}
          {activeTab === 'rules' && <RulesTab onToast={pushToast} />}
          {activeTab === 'editor' && <EditorTab onToast={pushToast} />}
          {activeTab === 'leak' && <LeakTab onToast={pushToast} />}
          {activeTab === 'updates' && (
            <UpdatesTab onToast={pushToast} onOpenCoreModal={() => setCoreModalOpen(true)} />
          )}
        </div>
      </main>

      <MihomoUpdateModal
        open={coreModalOpen}
        onClose={() => setCoreModalOpen(false)}
        currentVersion={coreVersion}
        onToast={pushToast}
        onUpdated={refreshSidebarMeta}
      />

      <ToastStack items={toasts} />
    </div>
  );
}
