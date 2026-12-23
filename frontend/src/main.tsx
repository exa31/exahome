import './index.css';

import { PrimeReactProvider } from 'primereact/api';
import React from 'react';
import ReactDOM from 'react-dom/client';
import { createBrowserRouter, Navigate, RouterProvider } from 'react-router-dom';

import App from './App.tsx';
import DashboardLayout from './layouts/DashboardLayout.tsx';
import { Devices, Logs, Remotes, Security, Setup, Unlock } from './pages';

const router = createBrowserRouter([
  {
    path: '/',
    element: <App />,
    children: [
      {
        path: 'setup',
        element: <Setup />,
      },
      {
        path: 'unlock',
        element: <Unlock />,
      },
      {
        path: '/',
        element: <DashboardLayout />,
        children: [
          { index: true, element: <Remotes /> },
          { path: 'devices', element: <Devices /> },
          { path: 'security', element: <Security /> },
          { path: 'logs', element: <Logs /> },
        ],
      },
      {
        path: '*',
        element: <Navigate to="/" replace />,
      },
    ],
  },
]);

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    <PrimeReactProvider value={{ ripple: true }}>
      <RouterProvider router={router} />
    </PrimeReactProvider>
  </React.StrictMode>,
);

const isTauriEnv =
  '__TAURI_INTERNALS__' in window || window.location.protocol === 'tauri:';

if ('serviceWorker' in navigator && !isTauriEnv) {
  window.addEventListener('load', () => {
    void navigator.serviceWorker.register('/sw.js', { scope: '/' }).catch(() => {
      // Ignore SW registration failure on insecure HTTP LAN origins
    });
  });
}
