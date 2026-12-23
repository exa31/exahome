import { Button } from 'primereact/button';
import { Dialog } from 'primereact/dialog';
import { Toast } from 'primereact/toast';
import { useEffect, useRef } from 'react';
import { NavLink, Outlet, useLocation, useNavigate } from 'react-router-dom';

import { usePwaInstall } from '@/hooks';
import { useAuthStore, useHomeStore, useThemeStore } from '@/stores';

interface NavItem {
  to: string;
  label: string;
  shortLabel: string;
  icon: string;
  end?: boolean;
}

const NAV_ITEMS: NavItem[] = [
  { to: '/', label: 'Remotes', shortLabel: 'Remotes', icon: 'pi pi-sliders-h', end: true },
  { to: '/devices', label: 'Devices', shortLabel: 'Devices', icon: 'pi pi-microchip' },
  { to: '/security', label: 'Tunnel & Security', shortLabel: 'Security', icon: 'pi pi-shield' },
  { to: '/logs', label: 'Access Logs', shortLabel: 'Logs', icon: 'pi pi-history' },
];

export default function DashboardLayout() {
  const toastRef = useRef<Toast>(null);
  const navigate = useNavigate();
  const location = useLocation();
  const { isDark, toggle } = useThemeStore();
  const { desktop, hasPin, secretName, requireSecret, logout, lockDesktop } = useAuthStore();
  const { port, scanning, realtimeConnected, focusMode, setFocusMode, scanLan, fetchState, connectRealtime } =
    useHomeStore();
  const { canShowInstall, showIosDialog, setShowIosDialog, triggerInstall } = usePwaInstall();

  useEffect(() => {
    void fetchState();
    const unsubscribe = connectRealtime();
    return () => unsubscribe();
  }, [fetchState, connectRealtime]);

  useEffect(() => {
    if (focusMode && location.pathname !== '/') {
      navigate('/', { replace: true });
    }
  }, [focusMode, location.pathname, navigate]);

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

  if (focusMode) {
    return (
      <div className="min-h-dvh flex flex-col">
        <Toast ref={toastRef} position="bottom-center" />

        <header className="sticky top-0 z-30 exa-mobile-topbar flex items-center justify-between gap-2 px-3.5 pb-2.5 border-b border-slate-200/80 dark:border-slate-800/80">
          <div className="flex items-center gap-2.5 min-w-0">
            <img src="/logo.svg" alt="ExaHome" className="w-8 h-8 rounded-lg shrink-0" />
            <div className="min-w-0">
              <div className="text-sm font-extrabold tracking-tight leading-tight">
                Exa<span className="text-cyan-500 dark:text-cyan-400">Home</span>
              </div>
              <div className="flex items-center gap-1.5 text-[11px] leading-tight text-slate-500 dark:text-slate-400">
                <span
                  className={`w-1.5 h-1.5 rounded-full shrink-0 ${
                    realtimeConnected ? 'bg-emerald-500' : 'bg-amber-400'
                  }`}
                />
                <span className="exa-mono truncate">
                  {realtimeConnected ? 'Live' : 'Sync'} • Focus
                </span>
              </div>
            </div>
          </div>

          <div className="flex items-center gap-1 shrink-0">
            {canShowInstall && (
              <Button
                icon="pi pi-download"
                size="small"
                text
                aria-label="Install Aplikasi"
                tooltip="Install App"
                onClick={() => void triggerInstall()}
                className="exa-touch-target text-cyan-500 dark:text-cyan-400"
              />
            )}
            <Button
              icon={isDark ? 'pi pi-sun' : 'pi pi-moon'}
              size="small"
              text
              aria-label={isDark ? 'Aktifkan mode terang' : 'Aktifkan mode gelap'}
              onClick={toggle}
              className="exa-touch-target"
            />
            <Button
              icon="pi pi-th-large"
              label="Menu"
              size="small"
              outlined
              aria-label="Keluar dari Mode Fokus"
              onClick={() => setFocusMode(false)}
              className="px-2.5 py-1.5 text-xs"
            />
          </div>
        </header>

        <main className="flex-1 p-3 sm:p-5 pb-8 max-w-xl w-full mx-auto">
          <Outlet context={{ toastRef }} />
        </main>

        <Dialog
          header="Install ExaHome di iPhone / iPad"
          visible={showIosDialog}
          onHide={() => setShowIosDialog(false)}
          className="w-[min(92vw,24rem)]"
          draggable={false}
        >
          <div className="flex flex-col gap-3 text-sm leading-relaxed">
            <p className="text-slate-600 dark:text-slate-300">
              Agar ExaHome bisa dibuka langsung seperti aplikasi tanpa bar browser Safari:
            </p>
            <ol className="list-decimal pl-5 flex flex-col gap-2 text-slate-700 dark:text-slate-200">
              <li>
                Tap ikon <strong>Bagikan (Share)</strong> di toolbar bawah Safari.
              </li>
              <li>
                Pilih menu <strong>Tambah ke Layar Utama (Add to Home Screen)</strong>.
              </li>
              <li>
                Tap <strong>Tambah</strong>, lalu buka <strong>ExaHome</strong> langsung dari layar utama HP.
              </li>
            </ol>
            <Button label="Mengerti" onClick={() => setShowIosDialog(false)} className="w-full mt-1" />
          </div>
        </Dialog>
      </div>
    );
  }

  return (
    <div className="min-h-dvh lg:h-dvh lg:overflow-hidden flex flex-col lg:flex-row">
      <Toast ref={toastRef} position="bottom-right" />

      {/* Desktop Sidebar */}
      <aside className="hidden lg:flex exa-card lg:w-64 lg:h-dvh lg:sticky lg:top-0 lg:overflow-y-auto lg:rounded-none lg:border-y-0 lg:border-l-0 flex-col justify-between p-4 gap-4 shrink-0">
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
          <nav className="flex flex-col gap-1.5" aria-label="Navigasi utama">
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
                <i className={`${item.icon} text-sm`} aria-hidden="true" />
                <span>{item.label}</span>
              </NavLink>
            ))}
          </nav>
        </div>

        {/* Bottom server pill & actions */}
        <div className="flex flex-col gap-2.5 pt-4 border-t border-slate-200 dark:border-slate-800">
          <div className="exa-card-soft px-3 py-2.5 flex items-center justify-between gap-2">
            <div className="flex items-center gap-2 min-w-0">
              <span
                className={`w-2.5 h-2.5 rounded-full shrink-0 ${
                  realtimeConnected ? 'bg-emerald-500 animate-pulse' : 'bg-amber-400'
                }`}
              />
              <div className="min-w-0">
                <p className="text-xs font-bold leading-tight truncate">
                  {desktop ? 'Desktop Server' : 'Tunnel Web'}
                </p>
                <p className="exa-mono text-[11px] text-slate-500 dark:text-slate-400 leading-tight">
                  :{port} • {realtimeConnected ? 'Live Sync' : 'Syncing...'}
                </p>
              </div>
            </div>
            <i
              className={desktop ? 'pi pi-desktop text-cyan-500 text-xs' : 'pi pi-globe text-cyan-500 text-xs'}
              aria-hidden="true"
            />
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

          <Button
            label="Mode Fokus"
            icon="pi pi-mobile"
            size="small"
            outlined
            onClick={() => {
              setFocusMode(true);
              navigate('/');
            }}
            className="w-full"
          />

          {!desktop && canShowInstall && (
            <Button
              label="Install App"
              icon="pi pi-download"
              size="small"
              outlined
              onClick={() => void triggerInstall()}
              className="w-full"
            />
          )}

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
                aria-label="Kunci Layar Desktop"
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
                aria-label={`Kunci (${secretName || 'Session'})`}
                tooltip={`Kunci (${secretName || 'Session'})`}
                onClick={handleLogout}
              />
            )}
          </div>
        </div>
      </aside>

      {/* Main Content */}
      <div className="flex-1 min-w-0 flex flex-col lg:h-dvh lg:overflow-y-auto overflow-x-hidden">
        {/* Mobile Sticky Top Bar */}
        <header className="lg:hidden sticky top-0 z-30 exa-mobile-topbar flex items-center justify-between gap-2 px-3.5 pb-2.5 border-b border-slate-200/80 dark:border-slate-800/80">
          <div className="flex items-center gap-2.5 min-w-0">
            <img src="/logo.svg" alt="ExaHome" className="w-8 h-8 rounded-lg shrink-0" />
            <div className="min-w-0">
              <div className="text-sm font-extrabold tracking-tight leading-tight">
                Exa<span className="text-cyan-500 dark:text-cyan-400">Home</span>
              </div>
              <div className="flex items-center gap-1.5 text-[11px] leading-tight text-slate-500 dark:text-slate-400">
                <span
                  className={`w-1.5 h-1.5 rounded-full shrink-0 ${
                    realtimeConnected ? 'bg-emerald-500' : 'bg-amber-400'
                  }`}
                />
                <span className="exa-mono truncate">
                  {realtimeConnected ? 'Live' : 'Sync'} • :{port}
                </span>
              </div>
            </div>
          </div>

          <div className="flex items-center gap-1 shrink-0">
            <Button
              icon="pi pi-mobile"
              size="small"
              text
              aria-label="Mode Fokus Remote Only"
              tooltip="Mode Fokus"
              onClick={() => {
                setFocusMode(true);
                navigate('/');
              }}
              className="exa-touch-target text-cyan-500 dark:text-cyan-400"
            />
            {canShowInstall && (
              <Button
                icon="pi pi-download"
                size="small"
                text
                aria-label="Install Aplikasi"
                tooltip="Install App"
                onClick={() => void triggerInstall()}
                className="exa-touch-target text-cyan-500 dark:text-cyan-400"
              />
            )}
            <Button
              icon="pi pi-wifi"
              size="small"
              text
              loading={scanning}
              aria-label="Scan LAN"
              onClick={handleScan}
              className="exa-touch-target"
            />
            <Button
              icon={isDark ? 'pi pi-sun' : 'pi pi-moon'}
              size="small"
              text
              aria-label={isDark ? 'Aktifkan mode terang' : 'Aktifkan mode gelap'}
              onClick={toggle}
              className="exa-touch-target"
            />
            {desktop && hasPin && (
              <Button
                icon="pi pi-lock"
                size="small"
                text
                aria-label="Kunci Layar Desktop"
                onClick={lockDesktop}
                className="exa-touch-target"
              />
            )}
            {!desktop && requireSecret && (
              <Button
                icon="pi pi-lock"
                size="small"
                text
                aria-label={`Kunci (${secretName || 'Session'})`}
                onClick={handleLogout}
                className="exa-touch-target"
              />
            )}
          </div>
        </header>

        <main className="flex-1 p-4 md:p-6 pb-24 lg:pb-6 max-w-7xl w-full mx-auto">
          <Outlet context={{ toastRef }} />
        </main>
      </div>

      {/* Mobile Bottom Tab Bar */}
      <nav
        className="lg:hidden fixed inset-x-0 bottom-0 z-30 exa-mobile-bottombar border-t border-slate-200/80 dark:border-slate-800/80"
        aria-label="Navigasi bawah"
      >
        <div className="grid grid-cols-4 gap-1">
          {NAV_ITEMS.map((item) => (
            <NavLink
              key={item.to}
              to={item.to}
              end={item.end}
              className={({ isActive }) =>
                `flex flex-col items-center justify-center gap-0.5 min-h-[48px] px-1.5 py-1.5 rounded-xl text-[11px] font-semibold transition-colors ${
                  isActive
                    ? 'bg-cyan-500/15 text-cyan-600 dark:text-cyan-300'
                    : 'text-slate-500 dark:text-slate-400 active:bg-slate-200/60 dark:active:bg-slate-800/60'
                }`
              }
            >
              <i className={`${item.icon} text-base`} aria-hidden="true" />
              <span className="leading-tight truncate max-w-full">{item.shortLabel}</span>
            </NavLink>
          ))}
        </div>
      </nav>

      {/* iOS Safari Install Guide */}
      <Dialog
        header="Install ExaHome di iPhone / iPad"
        visible={showIosDialog}
        onHide={() => setShowIosDialog(false)}
        className="w-[min(92vw,24rem)]"
        draggable={false}
      >
        <div className="flex flex-col gap-3 text-sm leading-relaxed">
          <p className="text-slate-600 dark:text-slate-300">
            Agar ExaHome bisa dibuka langsung seperti aplikasi tanpa bar browser Safari:
          </p>
          <ol className="list-decimal pl-5 flex flex-col gap-2 text-slate-700 dark:text-slate-200">
            <li>
              Tap ikon <strong>Bagikan (Share)</strong> di toolbar bawah Safari.
            </li>
            <li>
              Pilih menu <strong>Tambah ke Layar Utama (Add to Home Screen)</strong>.
            </li>
            <li>
              Tap <strong>Tambah</strong>, lalu buka <strong>ExaHome</strong> langsung dari layar utama HP.
            </li>
          </ol>
          <Button label="Mengerti" onClick={() => setShowIosDialog(false)} className="w-full mt-1" />
        </div>
      </Dialog>
    </div>
  );
}
