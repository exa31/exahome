import 'primeicons/primeicons.css';
import './index.css';

import Aura from '@primeuix/themes/aura';
import { PrimeReactProvider } from 'primereact/api';
import type { ComponentProps } from 'react';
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
    <PrimeReactProvider
      value={
        {
          theme: {
            preset: Aura,
            options: {
              darkModeSelector: '.dark',
              cssLayer: {
                name: 'primereact',
                order: 'tailwind-base, primereact, tailwind-utilities',
              },
            },
          },
        } as ComponentProps<typeof PrimeReactProvider>['value']
      }
    >
      <RouterProvider router={router} />
    </PrimeReactProvider>
  </React.StrictMode>,
);
