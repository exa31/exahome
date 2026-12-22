import { create } from 'zustand';

import { authApi, getInternalToken, initTauriBootstrap, setUnauthorizedHandler } from '@/api';
import type { DesktopBootstrap } from '@/types';

interface AuthState {
  checked: boolean;
  authenticated: boolean;
  secretName: string;
  scope: string;
  requireSecret: boolean;
  desktop: DesktopBootstrap | null;
  init: () => Promise<void>;
  setAuthenticated: (secretName: string, scope: string) => void;
  setDesktop: (boot: DesktopBootstrap) => void;
  logout: () => Promise<void>;
}

export const useAuthStore = create<AuthState>((set) => ({
  checked: false,
  authenticated: false,
  secretName: '',
  scope: '',
  requireSecret: true,
  desktop: null,

  init: async () => {
    setUnauthorizedHandler(() => {
      if (!getInternalToken()) {
        set({ authenticated: false, checked: true });
      }
    });
    const boot = await initTauriBootstrap();
    const res = await authApi.status();
    if (res.ok) {
      set({
        checked: true,
        authenticated: res.data.authenticated,
        secretName: res.data.secret_name,
        scope: res.data.scope,
        requireSecret: res.data.require_secret,
        desktop: boot,
      });
    } else {
      set({ checked: true, authenticated: false, desktop: boot });
    }
  },

  setAuthenticated: (secretName, scope) => set({ authenticated: true, secretName, scope, checked: true }),
  setDesktop: (desktop) => set({ desktop }),

  logout: async () => {
    await authApi.logout();
    set({ authenticated: false, secretName: '', scope: '' });
  },
}));
