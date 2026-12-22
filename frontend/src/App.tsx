import { Button } from 'primereact/button';
import { Message } from 'primereact/message';
import { Password } from 'primereact/password';
import { Skeleton } from 'primereact/skeleton';
import type { FormEvent } from 'react';
import { useEffect, useState } from 'react';
import { Navigate, Outlet, useLocation } from 'react-router-dom';

import { authApi } from '@/api';
import { useAuthStore, useThemeStore } from '@/stores';

export default function App() {
  const location = useLocation();
  const initTheme = useThemeStore((s) => s.init);
  const { checked, authenticated, needsSetup, desktop, desktopLocked, init, unlockDesktop } = useAuthStore();

  const [pinInput, setPinInput] = useState('');
  const [pinError, setPinError] = useState('');
  const [verifying, setVerifying] = useState(false);

  useEffect(() => {
    initTheme();
    void init();
  }, [init, initTheme]);

  if (!checked) {
    return (
      <div className="min-h-dvh p-6 flex flex-col gap-4 max-w-5xl mx-auto justify-center">
        <Skeleton height="3rem" width="35%" />
        <Skeleton height="12rem" />
        <Skeleton height="8rem" />
      </div>
    );
  }

  const isLoopback = ['127.0.0.1', 'localhost', '::1'].includes(window.location.hostname);

  if (needsSetup && (desktop || isLoopback) && location.pathname !== '/setup') {
    return <Navigate to="/setup" replace />;
  }

  if (!needsSetup && location.pathname === '/setup') {
    return <Navigate to={authenticated ? '/' : '/unlock'} replace />;
  }

  if (desktop && desktopLocked) {
    const handleUnlockDesktop = async (e: FormEvent) => {
      e.preventDefault();
      if (!pinInput.trim()) {
        setPinError('Masukkan Master PIN.');
        return;
      }
      setVerifying(true);
      setPinError('');
      const res = await authApi.verifyPin(pinInput.trim());
      setVerifying(false);
      if (!res.ok) {
        setPinError(res.error || 'PIN salah.');
        return;
      }
      setPinInput('');
      unlockDesktop();
    };

    return (
      <div className="min-h-dvh flex items-center justify-center p-4">
        <div className="exa-card w-full max-w-sm p-7 flex flex-col gap-5 exa-glow-cyan">
          <div className="flex flex-col items-center text-center gap-2">
            <img src="/logo.svg" alt="ExaHome" className="w-14 h-14 rounded-2xl" />
            <h1 className="text-xl font-extrabold">ExaHome Terkunci</h1>
            <p className="text-xs text-slate-500 dark:text-slate-400">
              Server &amp; tunnel tetap aktif di background. Masukkan PIN untuk membuka layar.
            </p>
          </div>
          <form onSubmit={handleUnlockDesktop} className="flex flex-col gap-3">
            <Password
              value={pinInput}
              onChange={(e) => setPinInput(e.target.value)}
              feedback={false}
              toggleMask
              placeholder="Master PIN"
              className="w-full"
              inputClassName="w-full exa-mono"
              autoFocus
            />
            {pinError && <Message severity="error" text={pinError} className="w-full justify-start" />}
            <Button type="submit" label="Buka Kunci" icon="pi pi-lock-open" loading={verifying} className="w-full" />
          </form>
        </div>
      </div>
    );
  }

  if (!needsSetup && !authenticated && location.pathname !== '/unlock') {
    return <Navigate to="/unlock" replace />;
  }

  if (authenticated && location.pathname === '/unlock') {
    return <Navigate to="/" replace />;
  }

  return <Outlet />;
}
