export interface Device {
  id: string;
  name: string;
  ip: string;
  local_key?: string;
  has_key: boolean;
  version: string;
  product_key: string;
  control_type: number;
  category: string;
  last_seen: string;
}

export interface MacroStep {
  button_id: string;
  delay_ms: number;
}

export type ButtonKind = 'ir' | 'rf' | 'dp' | 'macro';
export type SignalMode = '' | 'pure' | 'per_state' | 'protocol';
export type ButtonColor = 'default' | 'red' | 'green' | 'blue' | 'amber' | 'purple';
export type PowerRule = '' | 'ON' | 'OFF' | 'TOGGLE';
export type ButtonStateType = 'none' | 'toggle' | 'cycle' | 'value' | 'step';
export type LayoutSection = 'status' | 'ac' | 'buttons' | 'history';

export interface AcProtocolMeta {
  id: string;
  name: string;
  temp_min: number;
  temp_max: number;
}

export interface DetectedProtocol {
  protocol: string;
  name: string;
  power: boolean;
  temp: number;
  mode: string;
  fan: string;
  summary: string;
}

export interface IrInspection {
  pulse_count: number;
  header_us: [number, number] | null;
  frames_hex: string[];
  preview: string;
  detected_protocol: DetectedProtocol | null;
}

export interface IrComparison {
  identical: boolean;
  verdict: 'pure' | 'stateful';
  reason: string;
  first_preview: string;
  second_preview: string;
  diff_summary: string;
}

export interface RemoteButton {
  id: string;
  label: string;
  icon: string;
  color: ButtonColor;
  kind: ButtonKind;
  signal_mode?: SignalMode;
  code: string;
  repeat: number;
  rf_freq: string;
  rf_times: number;
  dp_id: string;
  dp_value: string;
  steps: MacroStep[];
  state_power: PowerRule;
  state_mode: string;
  state_type?: ButtonStateType;
  state_key?: string;
  state_label?: string;
  state_value?: string;
  state_default?: string;
  state_options?: string[];
  state_min?: number;
  state_max?: number;
  state_step?: number;
  state_unit?: string;
  span?: number;
  require_state_key?: string;
  require_state_value?: string;
  require_state_always?: boolean;
  reset_on_power_off?: boolean;
  notes: string;
}

export interface AcState {
  temp: number;
  mode: 'cool' | 'auto' | 'dry' | 'fan' | 'heat';
  fan: 'auto' | 'low' | 'med' | 'high';
}

export interface HistoryEntry {
  label: string;
  icon: string;
  power: string;
  mode: string;
  source: string;
  at: string;
}

export interface RemoteState {
  last_button_id: string;
  last_label: string;
  last_icon: string;
  power: '' | 'ON' | 'OFF';
  mode: string;
  ac?: AcState;
  values?: Record<string, string>;
  updated_at: string;
  source: '' | 'press' | 'sync';
  history: HistoryEntry[];
}

export interface Remote {
  id: string;
  name: string;
  icon: string;
  device_id: string;
  columns: number;
  ac_protocol: string;
  notes: string;
  buttons: RemoteButton[];
  state_codes?: Record<string, Record<string, string>>;
  layout?: LayoutSection[];
  state: RemoteState;
  created_at: string;
}

export interface StateEventPayload {
  event: 'snapshot' | 'remote_state' | 'remotes_changed' | 'devices_changed';
  remote_id?: string | null;
  ts: string;
  state: HomeStatePayload;
}

export interface TemplateSummary {
  key: string;
  label: string;
  description: string;
  icon: string;
  columns: number;
  button_count: number;
}

export interface HomeStatePayload {
  devices: Device[];
  remotes: Remote[];
  templates: TemplateSummary[];
  ac_protocols?: AcProtocolMeta[];
  lan_ip: string;
  lan_url: string;
  port: number;
  bind_host: string;
}

export interface ScanDevice {
  id: string;
  ip: string;
  version: string;
  product_key: string;
  udp_port: number;
}

export interface ScanResult {
  devices: ScanDevice[];
  apps: Array<{ ip: string; udp_port: number }>;
  errors: string[];
  duration_s: number;
}

export interface AuthStatus {
  authenticated: boolean;
  auth_status: string;
  secret_name: string;
  scope: string;
  require_secret: boolean;
  needs_setup: boolean;
  has_pin: boolean;
  desktop_lock_enabled: boolean;
}

export interface DesktopBootstrap {
  apiBaseUrl: string;
  internalToken: string;
  isDesktop: boolean;
  dataDir: string;
  lanUrl: string;
  serverRunning: boolean;
  port: number;
  bindHost: string;
  autostartEnabled?: boolean;
}

export interface ServerSettings {
  bind_host: string;
  port: number;
  require_secret: boolean;
  trust_proxy_headers: boolean;
  auto_start_server: boolean;
  log_retention: number;
}

export interface ServerSettingsPayload {
  ok: boolean;
  settings: ServerSettings;
  active_port: number;
  active_host: string;
  lan_url: string;
  local_url: string;
  data_dir: string;
}

export type SecretScope = 'admin' | 'control' | 'readonly';

export interface ApiSecret {
  id: string;
  name: string;
  prefix: string;
  scope: SecretScope;
  created_at: string;
  last_used_at: string | null;
  revoked_at: string | null;
}

export interface AccessLog {
  id: number;
  ts: string;
  client_ip: string;
  country: string;
  method: string;
  path: string;
  action: string;
  auth_status: string;
  secret_name: string;
  status_code: number;
  latency_ms: number;
  user_agent: string;
}

export interface LogStats {
  total: number;
  ok_count: number;
  denied_count: number;
  rate_limited_count: number;
}
