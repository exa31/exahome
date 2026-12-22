import { create } from 'zustand';

import { authApi, getInternalToken, initTauriBootstrap, setUnauthorizedHandler } from '@/api';
import type { DesktopBootstrap } from '@/types';

interface AuthState {
  checked: boolean;
  authenticated: boolean;
  secretName: string;
  scope: string;
  requireSecret: boolean;
  needsSetup: boolean;
  hasPin: boolean;
  desktopLockEnabled: boolean;
  desktopLocked: boolean;
  desktop: DesktopBootstrap | null;
  init: () => Promise<void>;
  setAuthenticated: (secretName: string, scope: string) => void;
  setSetupDone: (hasPin: boolean, desktopLockEnabled: boolean) => void;
  setPinState: (hasPin: boolean, desktopLockEnabled: boolean) => void;
  unlockDesktop: () => void;
  lockDesktop: () => void;
  setDesktop: (boot: DesktopBootstrap) => void;
  logout: () => Promise<void>;
}

export const useAuthStore = create<AuthState>((set) => ({
  checked: false,
  authenticated: false,
  secretName: '',
  scope: '',
  requireSecret: true,
  needsSetup: false,
  hasPin: false,
  desktopLockEnabled: false,
  desktopLocked: false,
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
      const {
        authenticated,
        secret_name,
        scope,
        require_secret,
        needs_setup,
        has_pin,
        desktop_lock_enabled,
      } = res.data;
      set({
        checked: true,
        authenticated,
        secretName: secret_name,
        scope,
        requireSecret: require_secret,
        needsSetup: Boolean(needs_setup),
        hasPin: Boolean(has_pin),
        desktopLockEnabled: Boolean(desktop_lock_enabled),
        desktopLocked: Boolean(boot && desktop_lock_enabled && has_pin && !needs_setup),
        desktop: boot,
      });
    } else {
      set({ checked: true, authenticated: false, desktop: boot });
    }
  },

  setAuthenticated: (secretName, scope) => set({ authenticated: true, secretName, scope, checked: true }),
  setSetupDone: (hasPin, desktopLockEnabled) =>
    set({
      needsSetup: false,
      authenticated: true,
      hasPin,
      desktopLockEnabled,
      desktopLocked: false,
      secretName: hasPin ? 'Master PIN' : 'Setup',
      scope: 'admin',
    }),
  setPinState: (hasPin, desktopLockEnabled) => set({ hasPin, desktopLockEnabled }),
  unlockDesktop: () => set({ desktopLocked: false }),
  lockDesktop: () => set({ desktopLocked: true }),
  setDesktop: (desktop) => set({ desktop }),

  logout: async () => {
    await authApi.logout();
    set({ authenticated: false, secretName: '', scope: '' });
  },
}));
