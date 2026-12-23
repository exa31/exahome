import { Button } from 'primereact/button';
import { Toast } from 'primereact/toast';
import { useEffect, useRef } from 'react';
import { NavLink, Outlet, useNavigate } from 'react-router-dom';

import { useAuthStore, useHomeStore, useThemeStore } from '@/stores';

interface NavItem {
  to: string;
  label: string;
  icon: string;
  end?: boolean;
}

const NAV_ITEMS: NavItem[] = [
  { to: '/', label: 'Remotes', icon: 'pi pi-sliders-h', end: true },
  { to: '/devices', label: 'Devices', icon: 'pi pi-microchip' },
  { to: '/security', label: 'Tunnel & Security', icon: 'pi pi-shield' },
  { to: '/logs', label: 'Access Logs', icon: 'pi pi-history' },
];

export default function DashboardLayout() {
  const toastRef = useRef<Toast>(null);
  const navigate = useNavigate();
  const { isDark, toggle } = useThemeStore();
  const { desktop, hasPin, secretName, requireSecret, logout, lockDesktop } = useAuthStore();
  const { port, scanning, realtimeConnected, scanLan, fetchState, connectRealtime } = useHomeStore();

  useEffect(() => {
    void fetchState();
    const unsubscribe = connectRealtime();
    return () => unsubscribe();
  }, [fetchState, connectRealtime]);

  const handleScan = async () => {
    const res = await scanLan();
    if (res.error) {
      toastRef.current?.show({ severity: 'error', summary: 'Scan Gagal', detail: res.error, life: 4000 });
      return;
    }
    toastRef.current?.show({
      severity: res.found > 0 ? 'success' : 'info',
      summary: 'Scan LAN Selesai',
      detail: `${res.found} perangkat Tuya ditemukan${res.apps > 0 ? `, ${res.apps} HP terdeteksi` : ''}.`,
      life: 4000,
    });
  };

  const handleLogout = async () => {
    await logout();
    navigate('/unlock');
  };

  return (
    <div className="min-h-dvh lg:h-dvh lg:overflow-hidden flex flex-col lg:flex-row">
      <Toast ref={toastRef} position="bottom-right" />

      {/* Sidebar */}
      <aside className="exa-card lg:w-64 lg:h-dvh lg:sticky lg:top-0 lg:overflow-y-auto lg:rounded-none lg:border-y-0 lg:border-l-0 border-x-0 border-t-0 flex flex-col justify-between p-4 gap-4 shrink-0">
        <div className="flex flex-col gap-6">
          {/* Brand */}
          <div className="flex items-center justify-between gap-3">
            <div className="flex items-center gap-3">
              <img src="/logo.svg" alt="ExaHome" className="w-10 h-10 rounded-xl shrink-0" />
              <div>
                <div className="text-lg font-extrabold tracking-tight leading-tight flex items-center gap-1.5">
                  <span>Exa</span>
                  <span className="text-cyan-500 dark:text-cyan-400">Home</span>
                </div>
                <p className="text-[11px] font-medium text-slate-500 dark:text-slate-400 leading-tight">
                  Smart Home Server
                </p>
              </div>
            </div>
          </div>

          {/* Nav links */}
          <nav className="flex lg:flex-col gap-1.5 overflow-x-auto pb-1 lg:pb-0">
            {NAV_ITEMS.map((item) => (
              <NavLink
                key={item.to}
                to={item.to}
                end={item.end}
                className={({ isActive }) =>
                  `flex items-center gap-2.5 px-3.5 py-2.5 rounded-xl text-sm font-semibold transition-all whitespace-nowrap ${
                    isActive
                      ? 'bg-cyan-500/15 text-cyan-600 dark:text-cyan-300 border border-cyan-500/35'
                      : 'text-slate-600 dark:text-slate-400 hover:bg-slate-200/60 dark:hover:bg-slate-800/60 border border-transparent'
                  }`
                }
              >
                <i className={`${item.icon} text-sm`} />
                <span>{item.label}</span>
              </NavLink>
            ))}
          </nav>
        </div>

        {/* Bottom server pill & actions */}
        <div className="hidden lg:flex flex-col gap-2.5 pt-4 border-t border-slate-200 dark:border-slate-800">
          <div className="exa-card-soft px-3 py-2.5 flex items-center justify-between gap-2">
            <div className="flex items-center gap-2 min-w-0">
              <span className="w-2.5 h-2.5 rounded-full bg-emerald-500 shrink-0 animate-pulse" />
              <div className="min-w-0">
                <p className="text-xs font-bold leading-tight truncate">
                  {desktop ? 'Desktop Server' : 'Tunnel Web'}
                </p>
                <p className="exa-mono text-[11px] text-slate-500 dark:text-slate-400 leading-tight">
                  :{port} • {realtimeConnected ? 'Live Sync' : 'Syncing...'}
                </p>
              </div>
            </div>
            <i className={desktop ? 'pi pi-desktop text-cyan-500 text-xs' : 'pi pi-globe text-cyan-500 text-xs'} />
          </div>

          <Button
            label={scanning ? 'Scanning...' : 'Scan LAN'}
            icon="pi pi-wifi"
            size="small"
            outlined
            loading={scanning}
            onClick={handleScan}
            className="w-full"
          />

          <div className="flex items-center gap-2">
            <Button
              icon={isDark ? 'pi pi-sun' : 'pi pi-moon'}
              label={isDark ? 'Light' : 'Dark'}
              size="small"
              text
              onClick={toggle}
              className="flex-1"
            />
            {desktop && hasPin && (
              <Button
                icon="pi pi-lock"
                severity="secondary"
                size="small"
                text
                tooltip="Kunci Layar Desktop"
                onClick={lockDesktop}
              />
            )}
            {!desktop && requireSecret && (
              <Button
                icon="pi pi-lock"
                severity="secondary"
                size="small"
                text
                tooltip={`Kunci (${secretName || 'Session'})`}
                onClick={handleLogout}
              />
            )}
          </div>
        </div>
      </aside>

      {/* Main Content */}
      <div className="flex-1 min-w-0 flex flex-col lg:h-dvh lg:overflow-y-auto overflow-x-hidden">
        <header className="lg:hidden flex items-center justify-between gap-2 px-4 py-2.5 border-b border-slate-200 dark:border-slate-800">
          <span className="exa-mono text-xs text-emerald-500 font-semibold flex items-center gap-1.5">
            <span className="w-2 h-2 rounded-full bg-emerald-500" />
            Port {port}
          </span>
          <div className="flex items-center gap-1.5">
            <Button icon="pi pi-wifi" size="small" text loading={scanning} onClick={handleScan} />
            <Button icon={isDark ? 'pi pi-sun' : 'pi pi-moon'} size="small" text onClick={toggle} />
            {desktop && hasPin && (
              <Button icon="pi pi-lock" size="small" text onClick={lockDesktop} />
            )}
            {!desktop && requireSecret && (
              <Button icon="pi pi-lock" size="small" text onClick={handleLogout} />
            )}
          </div>
        </header>

        <main className="flex-1 p-4 md:p-6 max-w-7xl w-full mx-auto">
          <Outlet context={{ toastRef }} />
        </main>
      </div>
    </div>
  );
}
