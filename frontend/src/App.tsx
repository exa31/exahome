import { Skeleton } from 'primereact/skeleton';
import { useEffect } from 'react';
import { Navigate, Outlet, useLocation } from 'react-router-dom';

import { useAuthStore, useThemeStore } from '@/stores';

export default function App() {
  const location = useLocation();
  const initTheme = useThemeStore((s) => s.init);
  const { checked, authenticated, init } = useAuthStore();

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

  if (!authenticated && location.pathname !== '/unlock') {
    return <Navigate to="/unlock" replace />;
  }

  if (authenticated && location.pathname === '/unlock') {
    return <Navigate to="/" replace />;
  }

  return <Outlet />;
}
