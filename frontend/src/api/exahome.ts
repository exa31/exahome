import type {
  AccessLog,
  AcState,
  ApiSecret,
  AuthStatus,
  DetectedProtocol,
  Device,
  HomeStatePayload,
  IrComparison,
  IrInspection,
  LogStats,
  Remote,
  RemoteButton,
  RemoteState,
  ScanResult,
  SecretScope,
  ServerSettings,
  ServerSettingsPayload,
} from '@/types';

import type { ApiResult } from './client';
import { apiRequest, getApiBaseUrl } from './client';

export const authApi = {
  status: (): Promise<ApiResult<AuthStatus>> =>
    apiRequest<AuthStatus>('/api/v1/auth/status', { skipAuthRedirect: true }),
  setup: (payload: {
    pin?: string;
    desktop_lock_enabled?: boolean;
    create_secret_name?: string;
    skip?: boolean;
  }): Promise<
    ApiResult<{
      ok: boolean;
      has_pin: boolean;
      desktop_lock_enabled: boolean;
      plain_secret?: string | null;
      error?: string;
    }>
  > => apiRequest('/api/v1/auth/setup', { method: 'POST', body: payload, skipAuthRedirect: true }),
  login: (secret: string): Promise<ApiResult<{ ok: boolean; secret_name?: string; scope?: string; error?: string }>> =>
    apiRequest('/api/v1/auth/login', { method: 'POST', body: { secret }, skipAuthRedirect: true }),
  verifyPin: (pin: string): Promise<ApiResult<{ ok: boolean; error?: string }>> =>
    apiRequest('/api/v1/auth/verify-pin', { method: 'POST', body: { pin }, skipAuthRedirect: true }),
  logout: (): Promise<ApiResult<{ ok: boolean }>> =>
    apiRequest('/api/v1/auth/logout', { method: 'POST', skipAuthRedirect: true }),
};

export const homeApi = {
  getState: (): Promise<ApiResult<HomeStatePayload>> => apiRequest<HomeStatePayload>('/api/v1/state'),
  scanLan: (timeout = 6): Promise<ApiResult<{ scan: ScanResult; devices: Device[] }>> =>
    apiRequest('/api/v1/scan', { method: 'POST', body: { timeout } }),
  exportBackup: (): Promise<ApiResult<Record<string, unknown>>> => apiRequest('/api/v1/export'),
  importBackup: (payload: Record<string, unknown>): Promise<ApiResult<{ ok: boolean; remotes: Remote[] }>> =>
    apiRequest('/api/v1/import', { method: 'POST', body: payload }),

  createDevice: (payload: Partial<Device> & { local_key?: string }): Promise<ApiResult<{ ok: boolean; device: Device }>> =>
    apiRequest('/api/v1/devices', { method: 'POST', body: payload }),
  updateDevice: (
    id: string,
    payload: Partial<Device> & { local_key?: string },
  ): Promise<ApiResult<{ ok: boolean; device: Device }>> =>
    apiRequest(`/api/v1/devices/${id}`, { method: 'PUT', body: payload }),
  deleteDevice: (id: string): Promise<ApiResult<{ ok: boolean }>> =>
    apiRequest(`/api/v1/devices/${id}`, { method: 'DELETE' }),
  testDevice: (
    id: string,
  ): Promise<ApiResult<{ ok: boolean; dps?: Record<string, unknown>; latency_ms?: number; error?: string }>> =>
    apiRequest(`/api/v1/devices/${id}/test`, { method: 'POST' }),
  sendDp: (
    id: string,
    dpId: string,
    value: string,
  ): Promise<ApiResult<{ ok: boolean; latency_ms?: number; error?: string }>> =>
    apiRequest(`/api/v1/devices/${id}/dp`, { method: 'POST', body: { dp_id: dpId, value } }),
  learnIr: (
    id: string,
    timeout = 15,
  ): Promise<
    ApiResult<{
      ok: boolean;
      code?: string;
      pulse_count?: number;
      control_type?: number;
      detected_protocol?: DetectedProtocol | null;
      ir_info?: IrInspection | null;
      error?: string;
    }>
  > => apiRequest(`/api/v1/devices/${id}/learn`, { method: 'POST', body: { timeout } }),
  inspectIr: (code: string): Promise<ApiResult<{ ok: boolean; info?: IrInspection; error?: string }>> =>
    apiRequest('/api/v1/ir/inspect', { method: 'POST', body: { code } }),
  compareIr: (
    codeA: string,
    codeB: string,
  ): Promise<ApiResult<{ ok: boolean; comparison?: IrComparison; error?: string }>> =>
    apiRequest('/api/v1/ir/compare', { method: 'POST', body: { code_a: codeA, code_b: codeB } }),
  sendIr: (
    id: string,
    code: string,
    repeat = 1,
  ): Promise<ApiResult<{ ok: boolean; latency_ms?: number; error?: string }>> =>
    apiRequest(`/api/v1/devices/${id}/send-ir`, { method: 'POST', body: { code, repeat } }),
  learnRf: (
    id: string,
    opts: { timeout?: number; freq?: string; short?: boolean },
  ): Promise<ApiResult<{ ok: boolean; code?: string; freq?: string; control_type?: number; error?: string }>> =>
    apiRequest(`/api/v1/devices/${id}/learn-rf`, { method: 'POST', body: opts }),
  sendRf: (
    id: string,
    code: string,
    times = 6,
  ): Promise<ApiResult<{ ok: boolean; latency_ms?: number; error?: string }>> =>
    apiRequest(`/api/v1/devices/${id}/send-rf`, { method: 'POST', body: { code, times } }),
  fetchCloudKeys: (payload: {
    region: string;
    api_key: string;
    api_secret: string;
  }): Promise<ApiResult<{ ok: boolean; fetched_count?: number; devices?: Device[]; error?: string }>> =>
    apiRequest('/api/v1/cloud/fetch-keys', { method: 'POST', body: payload }),

  createRemote: (payload: Record<string, unknown>): Promise<ApiResult<{ ok: boolean; remote: Remote }>> =>
    apiRequest('/api/v1/remotes', { method: 'POST', body: payload }),
  updateRemote: (id: string, payload: Record<string, unknown>): Promise<ApiResult<{ ok: boolean; remote: Remote }>> =>
    apiRequest(`/api/v1/remotes/${id}`, { method: 'PUT', body: payload }),
  updateRemoteLayout: (
    id: string,
    payload: { layout?: string[]; button_order?: string[] },
  ): Promise<ApiResult<{ ok: boolean; remote: Remote }>> =>
    apiRequest(`/api/v1/remotes/${id}/layout`, { method: 'PUT', body: payload }),
  deleteRemote: (id: string): Promise<ApiResult<{ ok: boolean }>> =>
    apiRequest(`/api/v1/remotes/${id}`, { method: 'DELETE' }),
  syncRemoteState: (
    id: string,
    payload: {
      power?: string;
      mode?: string;
      button_id?: string;
      values?: Record<string, string>;
      ac?: AcState;
      reset_defaults?: boolean;
      clear?: boolean;
    },
  ): Promise<ApiResult<{ ok: boolean; state: RemoteState }>> =>
    apiRequest(`/api/v1/remotes/${id}/state`, { method: 'PUT', body: payload }),
  sendAcMidea: (
    id: string,
    payload: { power: boolean; temp: number; mode: string; fan: string },
  ): Promise<ApiResult<{ ok: boolean; latency_ms?: number; remote_state?: RemoteState; ac?: AcState; error?: string }>> =>
    apiRequest(`/api/v1/remotes/${id}/ac`, { method: 'POST', body: payload }),

  setStateCode: (
    remId: string,
    payload: { state_key: string; value_key: string; code: string },
  ): Promise<ApiResult<{ ok: boolean; remote: Remote; error?: string }>> =>
    apiRequest(`/api/v1/remotes/${remId}/state-codes`, { method: 'PUT', body: payload }),
  deleteStateCode: (
    remId: string,
    stateKey: string,
    valueKey: string,
  ): Promise<ApiResult<{ ok: boolean; remote: Remote; error?: string }>> =>
    apiRequest(
      `/api/v1/remotes/${remId}/state-codes/${encodeURIComponent(stateKey)}/${encodeURIComponent(valueKey)}`,
      { method: 'DELETE' },
    ),

  createButton: (remId: string, payload: Partial<RemoteButton>): Promise<ApiResult<{ ok: boolean; button: RemoteButton }>> =>
    apiRequest(`/api/v1/remotes/${remId}/buttons`, { method: 'POST', body: payload }),
  updateButton: (
    remId: string,
    btnId: string,
    payload: Partial<RemoteButton>,
  ): Promise<ApiResult<{ ok: boolean; button: RemoteButton }>> =>
    apiRequest(`/api/v1/remotes/${remId}/buttons/${btnId}`, { method: 'PUT', body: payload }),
  deleteButton: (remId: string, btnId: string): Promise<ApiResult<{ ok: boolean }>> =>
    apiRequest(`/api/v1/remotes/${remId}/buttons/${btnId}`, { method: 'DELETE' }),
  pressButton: (
    remId: string,
    btnId: string,
  ): Promise<
    ApiResult<{
      ok: boolean;
      latency_ms?: number;
      remote_state?: RemoteState;
      signal_mode?: string;
      protocol?: string;
      target_value?: string;
      frame_preview?: string | null;
      error?: string;
    }>
  > => apiRequest(`/api/v1/remotes/${remId}/buttons/${btnId}/press`, { method: 'POST' }),
};

export const securityApi = {
  getSettings: (): Promise<ApiResult<ServerSettingsPayload>> => apiRequest('/api/v1/server/settings'),
  updateSettings: (settings: ServerSettings): Promise<ApiResult<{ ok: boolean; settings: ServerSettings }>> =>
    apiRequest('/api/v1/server/settings', { method: 'PUT', body: settings }),
  listSecrets: (): Promise<ApiResult<{ ok: boolean; secrets: ApiSecret[] }>> => apiRequest('/api/v1/secrets'),
  createSecret: (
    name: string,
    scope: SecretScope,
  ): Promise<ApiResult<{ ok: boolean; secret: ApiSecret; plain_secret: string }>> =>
    apiRequest('/api/v1/secrets', { method: 'POST', body: { name, scope } }),
  revokeSecret: (id: string): Promise<ApiResult<{ ok: boolean }>> =>
    apiRequest(`/api/v1/secrets/${id}`, { method: 'DELETE' }),
  updatePin: (payload: {
    pin?: string;
    desktop_lock_enabled?: boolean;
    clear?: boolean;
  }): Promise<ApiResult<{ ok: boolean; has_pin: boolean; desktop_lock_enabled: boolean; error?: string }>> =>
    apiRequest('/api/v1/security/pin', { method: 'PUT', body: payload }),
};

export const logsApi = {
  list: (params: {
    limit?: number;
    status?: string;
    search?: string;
  }): Promise<ApiResult<{ ok: boolean; logs: AccessLog[]; stats: LogStats }>> => {
    const qs = new URLSearchParams();
    if (params.limit) {
      qs.set('limit', String(params.limit));
    }
    if (params.status && params.status !== 'ALL') {
      qs.set('status', params.status);
    }
    if (params.search?.trim()) {
      qs.set('search', params.search.trim());
    }
    return apiRequest(`/api/v1/logs?${qs.toString()}`);
  },
  clear: (): Promise<ApiResult<{ ok: boolean }>> => apiRequest('/api/v1/logs', { method: 'DELETE' }),
  streamUrl: (): string => `${getApiBaseUrl()}/api/v1/logs/stream`,
};
