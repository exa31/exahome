import { create } from 'zustand';

interface ThemeState {
  isDark: boolean;
  init: () => void;
  toggle: () => void;
}

function applyTheme(dark: boolean): void {
  document.documentElement.classList.toggle('dark', dark);
}

export const useThemeStore = create<ThemeState>((set, get) => ({
  isDark: true,
  init: () => {
    const saved = localStorage.getItem('exahome-theme');
    const dark = saved ? saved === 'dark' : true;
    applyTheme(dark);
    set({ isDark: dark });
  },
  toggle: () => {
    const next = !get().isDark;
    localStorage.setItem('exahome-theme', next ? 'dark' : 'light');
    applyTheme(next);
    set({ isDark: next });
  },
}));
