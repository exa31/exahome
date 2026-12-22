import { create } from 'zustand';

import { homeApi } from '@/api';
import type { Device, Remote, RemoteState, TemplateSummary } from '@/types';

interface HomeStoreState {
  loading: boolean;
  scanning: boolean;
  devices: Device[];
  remotes: Remote[];
  templates: TemplateSummary[];
  lanUrl: string;
  port: number;
  bindHost: string;
  selectedRemoteId: string | null;
  editMode: boolean;
  autoScanned: boolean;
  fetchState: (preserveSelection?: boolean) => Promise<void>;
  setSelectedRemoteId: (id: string | null) => void;
  setEditMode: (editing: boolean) => void;
  markAutoScanned: () => void;
  patchRemoteState: (remId: string, st: RemoteState) => void;
  scanLan: () => Promise<{ found: number; apps: number; error?: string }>;
}

export const useHomeStore = create<HomeStoreState>((set, get) => ({
  loading: true,
  scanning: false,
  devices: [],
  remotes: [],
  templates: [],
  lanUrl: '',
  port: 5050,
  bindHost: '0.0.0.0',
  selectedRemoteId: null,
  editMode: false,
  autoScanned: false,

  fetchState: async (preserveSelection = true) => {
    const res = await homeApi.getState();
    if (!res.ok) {
      set({ loading: false });
      return;
    }
    const { remotes, devices, templates, lan_url, port, bind_host } = res.data;
    const prevId = get().selectedRemoteId;
    const nextId =
      preserveSelection && prevId && remotes.some((r) => r.id === prevId)
        ? prevId
        : remotes[0]?.id || null;
    set({
      loading: false,
      devices: devices || [],
      remotes: remotes || [],
      templates: templates || [],
      lanUrl: lan_url || '',
      port: port || 5050,
      bindHost: bind_host || '0.0.0.0',
      selectedRemoteId: nextId,
    });
  },

  setSelectedRemoteId: (selectedRemoteId) => set({ selectedRemoteId }),
  setEditMode: (editMode) => set({ editMode }),
  markAutoScanned: () => set({ autoScanned: true }),

  patchRemoteState: (remId, st) =>
    set((state) => ({
      remotes: state.remotes.map((r) => (r.id === remId ? { ...r, state: st } : r)),
    })),

  scanLan: async () => {
    set({ scanning: true });
    const res = await homeApi.scanLan(6);
    set({ scanning: false });
    if (!res.ok) {
      return { found: 0, apps: 0, error: res.error || 'Scan LAN gagal.' };
    }
    await get().fetchState();
    return {
      found: res.data.scan.devices.length,
      apps: res.data.scan.apps.length,
    };
  },
}));
