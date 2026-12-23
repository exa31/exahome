import { create } from 'zustand';

import { homeApi, subscribeSse } from '@/api';
import type { Device, HomeStatePayload, Remote, RemoteState, StateEventPayload, TemplateSummary } from '@/types';

interface HomeStoreState {
  loading: boolean;
  scanning: boolean;
  realtimeConnected: boolean;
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
  applyStatePayload: (payload: HomeStatePayload, preserveSelection?: boolean) => void;
  connectRealtime: () => () => void;
  setSelectedRemoteId: (id: string | null) => void;
  setEditMode: (editing: boolean) => void;
  markAutoScanned: () => void;
  patchRemoteState: (remId: string, st: RemoteState) => void;
  scanLan: () => Promise<{ found: number; apps: number; error?: string }>;
}

export const useHomeStore = create<HomeStoreState>((set, get) => ({
  loading: true,
  scanning: false,
  realtimeConnected: false,
  devices: [],
  remotes: [],
  templates: [],
  lanUrl: '',
  port: 5050,
  bindHost: '0.0.0.0',
  selectedRemoteId: null,
  editMode: false,
  autoScanned: false,

  applyStatePayload: (payload, preserveSelection = true) => {
    const { remotes, devices, templates, lan_url, port, bind_host } = payload;
    const prevId = get().selectedRemoteId;
    const list = remotes || [];
    const nextId =
      preserveSelection && prevId && list.some((r) => r.id === prevId)
        ? prevId
        : list[0]?.id || null;
    set({
      loading: false,
      devices: devices || [],
      remotes: list,
      templates: templates || [],
      lanUrl: lan_url || '',
      port: port || 5050,
      bindHost: bind_host || '0.0.0.0',
      selectedRemoteId: nextId,
    });
  },

  fetchState: async (preserveSelection = true) => {
    const res = await homeApi.getState();
    if (!res.ok) {
      set({ loading: false });
      return;
    }
    get().applyStatePayload(res.data, preserveSelection);
  },

  connectRealtime: () =>
    subscribeSse<StateEventPayload>('/api/v1/events', {
      onMessage: (ev) => {
        if (ev?.state) {
          get().applyStatePayload(ev.state, true);
        }
      },
      onStatus: (connected) => set({ realtimeConnected: connected }),
    }),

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
