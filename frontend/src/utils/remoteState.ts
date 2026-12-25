import type { ButtonStateType, LayoutSection, Remote, RemoteButton, SignalMode } from '@/types';

export interface ButtonStatePreset {
  key: string;
  label: string;
  description: string;
  state_type: ButtonStateType;
  state_key: string;
  state_label: string;
  state_value: string;
  state_default: string;
  state_options: string[];
  state_min: number;
  state_max: number;
  state_step: number;
  state_unit: string;
  state_power: '' | 'ON' | 'OFF' | 'TOGGLE';
}

export const BUTTON_STATE_PRESETS: ButtonStatePreset[] = [
  {
    key: 'toggle_feature',
    label: 'Toggle ON/OFF (AI / LED / Swing / Mute)',
    description: 'Berubah ON ↔ OFF tiap ditekan',
    state_type: 'toggle',
    state_key: '',
    state_label: '',
    state_value: '',
    state_default: 'OFF',
    state_options: [],
    state_min: 0,
    state_max: 0,
    state_step: 0,
    state_unit: '',
    state_power: '',
  },
  {
    key: 'power_toggle',
    label: 'Power Toggle (ON / OFF)',
    description: 'Flip status Power utama perangkat',
    state_type: 'toggle',
    state_key: 'power',
    state_label: 'Power',
    state_value: '',
    state_default: 'OFF',
    state_options: [],
    state_min: 0,
    state_max: 0,
    state_step: 0,
    state_unit: '',
    state_power: 'TOGGLE',
  },
  {
    key: 'power_on',
    label: 'Set ON (Power Nyala)',
    description: 'Menyetel status Power ke ON',
    state_type: 'value',
    state_key: 'power',
    state_label: 'Power',
    state_value: 'ON',
    state_default: 'OFF',
    state_options: [],
    state_min: 0,
    state_max: 0,
    state_step: 0,
    state_unit: '',
    state_power: 'ON',
  },
  {
    key: 'power_off',
    label: 'Set OFF (Power Mati)',
    description: 'Menyetel status Power ke OFF',
    state_type: 'value',
    state_key: 'power',
    state_label: 'Power',
    state_value: 'OFF',
    state_default: 'OFF',
    state_options: [],
    state_min: 0,
    state_max: 0,
    state_step: 0,
    state_unit: '',
    state_power: 'OFF',
  },
  {
    key: 'lamp_color',
    label: 'Warna Lampu / RGB',
    description: 'Grup state_key "color" (Warm/Cool/Merah/Biru/...)',
    state_type: 'value',
    state_key: 'color',
    state_label: 'Warna',
    state_value: '',
    state_default: 'Warm',
    state_options: [],
    state_min: 0,
    state_max: 0,
    state_step: 0,
    state_unit: '',
    state_power: '',
  },
  {
    key: 'lamp_bright_up',
    label: 'Kecerahan Lampu (+20%)',
    description: 'Naikkan nilai kecerahan 0–100%',
    state_type: 'step',
    state_key: 'brightness',
    state_label: 'Kecerahan',
    state_value: '',
    state_default: '80',
    state_options: [],
    state_min: 0,
    state_max: 100,
    state_step: 20,
    state_unit: '%',
    state_power: '',
  },
  {
    key: 'lamp_bright_down',
    label: 'Kecerahan Lampu (−20%)',
    description: 'Turunkan nilai kecerahan 0–100%',
    state_type: 'step',
    state_key: 'brightness',
    state_label: 'Kecerahan',
    state_value: '',
    state_default: '80',
    state_options: [],
    state_min: 0,
    state_max: 100,
    state_step: -20,
    state_unit: '%',
    state_power: '',
  },
  {
    key: 'ac_temp_up',
    label: 'Suhu AC (+1°C)',
    description: 'Naikkan suhu 17–30°C',
    state_type: 'step',
    state_key: 'temp',
    state_label: 'Suhu',
    state_value: '',
    state_default: '25',
    state_options: [],
    state_min: 17,
    state_max: 30,
    state_step: 1,
    state_unit: '°C',
    state_power: '',
  },
  {
    key: 'ac_temp_down',
    label: 'Suhu AC (−1°C)',
    description: 'Turunkan suhu 17–30°C',
    state_type: 'step',
    state_key: 'temp',
    state_label: 'Suhu',
    state_value: '',
    state_default: '25',
    state_options: [],
    state_min: 17,
    state_max: 30,
    state_step: -1,
    state_unit: '°C',
    state_power: '',
  },
  {
    key: 'fan_speed_up',
    label: 'Speed Kipas (+1 Lvl)',
    description: 'Naikkan level kipas 1–5',
    state_type: 'step',
    state_key: 'speed',
    state_label: 'Speed',
    state_value: '',
    state_default: '1',
    state_options: [],
    state_min: 1,
    state_max: 5,
    state_step: 1,
    state_unit: 'Lvl',
    state_power: '',
  },
  {
    key: 'fan_speed_down',
    label: 'Speed Kipas (−1 Lvl)',
    description: 'Turunkan level kipas 1–5',
    state_type: 'step',
    state_key: 'speed',
    state_label: 'Speed',
    state_value: '',
    state_default: '1',
    state_options: [],
    state_min: 1,
    state_max: 5,
    state_step: -1,
    state_unit: 'Lvl',
    state_power: '',
  },
  {
    key: 'cycle_mode',
    label: 'Mode (Auto / Normal / Eco / Turbo)',
    description: 'Berputar melewati daftar mode',
    state_type: 'cycle',
    state_key: 'mode',
    state_label: 'Mode',
    state_value: '',
    state_default: 'Auto',
    state_options: ['Auto', 'Normal', 'Eco', 'Turbo'],
    state_min: 0,
    state_max: 0,
    state_step: 0,
    state_unit: '',
    state_power: '',
  },
  {
    key: 'cycle_fan',
    label: 'Fan AC (Auto / Low / Med / High)',
    description: 'Berputar kecepatan fan AC',
    state_type: 'cycle',
    state_key: 'fan',
    state_label: 'Fan',
    state_value: '',
    state_default: 'Auto',
    state_options: ['Auto', 'Low', 'Med', 'High'],
    state_min: 0,
    state_max: 0,
    state_step: 0,
    state_unit: '',
    state_power: '',
  },
  {
    key: 'volume_up',
    label: 'Volume (+5%)',
    description: 'Naikkan volume 0–100%',
    state_type: 'step',
    state_key: 'volume',
    state_label: 'Volume',
    state_value: '',
    state_default: '30',
    state_options: [],
    state_min: 0,
    state_max: 100,
    state_step: 5,
    state_unit: '%',
    state_power: '',
  },
  {
    key: 'volume_down',
    label: 'Volume (−5%)',
    description: 'Turunkan volume 0–100%',
    state_type: 'step',
    state_key: 'volume',
    state_label: 'Volume',
    state_value: '',
    state_default: '30',
    state_options: [],
    state_min: 0,
    state_max: 100,
    state_step: -5,
    state_unit: '%',
    state_power: '',
  },
  {
    key: 'source_cycle',
    label: 'Source / Input (HDMI / AV / BT)',
    description: 'Berputar antar sumber input TV / Audio',
    state_type: 'cycle',
    state_key: 'source',
    state_label: 'Source',
    state_value: '',
    state_default: 'HDMI 1',
    state_options: ['HDMI 1', 'HDMI 2', 'AV', 'BT'],
    state_min: 0,
    state_max: 0,
    state_step: 0,
    state_unit: '',
    state_power: '',
  },
  {
    key: 'timer_cycle',
    label: 'Timer (OFF / 1–8 Jam)',
    description: 'Berputar pilihan timer mati otomatis',
    state_type: 'cycle',
    state_key: 'timer',
    state_label: 'Timer',
    state_value: '',
    state_default: 'OFF',
    state_options: ['OFF', '1 Jam', '2 Jam', '4 Jam', '8 Jam'],
    state_min: 0,
    state_max: 0,
    state_step: 0,
    state_unit: '',
    state_power: '',
  },
  {
    key: 'curtain_pos',
    label: 'Posisi Gorden (Buka / Stop / Tutup)',
    description: 'Set posisi gorden/tirai motorized',
    state_type: 'value',
    state_key: 'curtain',
    state_label: 'Gorden',
    state_value: '',
    state_default: 'Tertutup',
    state_options: [],
    state_min: 0,
    state_max: 0,
    state_step: 0,
    state_unit: '',
    state_power: '',
  },
  {
    key: 'none',
    label: 'Tanpa Status (Aksi Saja)',
    description: 'Tidak melacak status (mis. OK, Back, Arrow)',
    state_type: 'none',
    state_key: '',
    state_label: '',
    state_value: '',
    state_default: '',
    state_options: [],
    state_min: 0,
    state_max: 0,
    state_step: 0,
    state_unit: '',
    state_power: '',
  },
];

export interface TrackedIndicator {
  key: string;
  label: string;
  icon: string;
  type: ButtonStateType;
  value: string;
  defaultValue: string;
  options: string[];
  min: number;
  max: number;
  step: number;
  unit: string;
  resetOnPowerOff: boolean;
}

export const DEFAULT_LAYOUT: LayoutSection[] = ['status', 'ac', 'buttons', 'history'];

export function getRemoteLayout(rem: Remote): LayoutSection[] {
  const valid: LayoutSection[] = [];
  for (const item of rem.layout || []) {
    if (DEFAULT_LAYOUT.includes(item) && !valid.includes(item)) {
      valid.push(item);
    }
  }
  for (const sec of DEFAULT_LAYOUT) {
    if (!valid.includes(sec)) {
      valid.push(sec);
    }
  }
  return valid;
}

export function getTrackedIndicators(rem: Remote): TrackedIndicator[] {
  const map = new Map<string, TrackedIndicator>();
  const vals = rem.state?.values || {};
  for (const b of rem.buttons) {
    const stype = b.state_type || 'none';
    if (stype === 'none' || !b.state_key) {
      continue;
    }
    const existing = map.get(b.state_key);
    if (!existing) {
      const val =
        b.state_key === 'power'
          ? rem.state?.power || vals.power || b.state_default || 'OFF'
          : b.state_key === 'temp' && hasAcProtocol(rem) && rem.state?.ac?.temp
            ? String(rem.state.ac.temp)
            : vals[b.state_key] ?? b.state_default ?? '';
      map.set(b.state_key, {
        key: b.state_key,
        label: b.state_label || b.label,
        icon: b.icon || '',
        type: stype,
        value: val,
        defaultValue: b.state_default || '',
        options:
          stype === 'value' && b.state_value
            ? [b.state_value]
            : [...(b.state_options || [])],
        min: b.state_min ?? 0,
        max: b.state_max ?? 100,
        step: Math.abs(b.state_step || 1),
        unit: b.state_unit || '',
        resetOnPowerOff: Boolean(b.reset_on_power_off),
      });
    } else if (stype === 'value' && b.state_value && !existing.options.includes(b.state_value)) {
      existing.options.push(b.state_value);
      if (b.reset_on_power_off) {
        existing.resetOnPowerOff = true;
      }
    } else if (stype === 'cycle' && b.state_options?.length) {
      for (const opt of b.state_options) {
        if (!existing.options.includes(opt)) {
          existing.options.push(opt);
        }
      }
      if (b.reset_on_power_off) {
        existing.resetOnPowerOff = true;
      }
    } else if (b.reset_on_power_off) {
      existing.resetOnPowerOff = true;
    }
  }
  return Array.from(map.values()).filter((ind) => ind.key !== 'power' && !(hasAcProtocol(rem) && ['temp', 'mode', 'fan'].includes(ind.key)));
}

export function hasAcProtocol(rem: Remote): boolean {
  return Boolean(rem.ac_protocol && rem.ac_protocol.trim() !== '');
}

export function getButtonSlotKey(b: RemoteButton): string {
  return isPowerButton(b) ? 'power' : (b.state_key || '').trim().toLowerCase();
}

export function getRecordedSlotsForButton(rem: Remote, b: RemoteButton): string[] {
  const key = getButtonSlotKey(b);
  if (!key || !rem.state_codes) {
    return [];
  }
  const entry = Object.entries(rem.state_codes).find(([k]) => k.toLowerCase() === key);
  if (!entry) {
    return [];
  }
  return Object.entries(entry[1])
    .filter(([, code]) => Boolean(code && code.trim()))
    .map(([vk]) => vk);
}

export function getRecordedNumericSlots(rem: Remote, stateKey: string): number[] {
  if (!stateKey || !rem.state_codes) {
    return [];
  }
  const entry = Object.entries(rem.state_codes).find(([k]) => k.toLowerCase() === stateKey.toLowerCase());
  if (!entry) {
    return [];
  }
  const nums = Object.entries(entry[1])
    .filter(([, code]) => Boolean(code && code.trim()))
    .map(([vk]) => Number.parseInt(vk.trim(), 10))
    .filter((n) => Number.isFinite(n));
  return Array.from(new Set(nums)).sort((a, b) => a - b);
}

export function getPerStateCandidates(rem: Remote, b: RemoteButton): string[] {
  const recorded = getRecordedSlotsForButton(rem, b);
  const stype = b.state_type || 'none';
  const out: string[] = [];
  const pushUnique = (v: string) => {
    const t = v.trim();
    if (t && !out.some((x) => x.toLowerCase() === t.toLowerCase())) {
      out.push(t);
    }
  };

  if (stype === 'toggle' || isPowerButton(b)) {
    pushUnique('ON');
    pushUnique('OFF');
  } else if (stype === 'value') {
    pushUnique(b.state_value || b.label);
  } else if (stype === 'cycle') {
    for (const opt of b.state_options || []) {
      pushUnique(opt);
    }
  } else if (stype === 'step') {
    const min = b.state_min ?? 16;
    const max = b.state_max && b.state_max > min ? b.state_max : min + 14;
    const step = Math.max(1, Math.abs(b.state_step || 1));
    let count = 0;
    for (let v = min; v <= max && count < 30; v += step) {
      pushUnique(String(v));
      count += 1;
    }
  }

  for (const r of recorded) {
    pushUnique(r);
  }
  return out;
}

export function isProtocolCapableButton(rem: Remote, b: RemoteButton): boolean {
  if (!hasAcProtocol(rem) || b.kind !== 'ir') {
    return false;
  }
  const key = (b.state_key || '').trim().toLowerCase();
  return isPowerButton(b) || key === 'temp' || key === 'mode' || key === 'fan';
}

export function getEffectiveSignalMode(rem: Remote, b: RemoteButton): 'pure' | 'per_state' | 'protocol' {
  if (b.kind !== 'ir' && b.kind !== 'rf') {
    return 'pure';
  }
  const explicit = (b.signal_mode || '').trim().toLowerCase();
  if (explicit === 'pure') {
    return 'pure';
  }
  if (explicit === 'per_state') {
    return 'per_state';
  }
  if (explicit === 'protocol') {
    return isProtocolCapableButton(rem, b) ? 'protocol' : 'pure';
  }
  if (getRecordedSlotsForButton(rem, b).length > 0) {
    return 'per_state';
  }
  if (isProtocolCapableButton(rem, b)) {
    return 'protocol';
  }
  return 'pure';
}

export function isMideaDynamicButton(rem: Remote, b: RemoteButton): boolean {
  return getEffectiveSignalMode(rem, b) === 'protocol';
}

export function matchButtonPresetKey(b: RemoteButton): string {
  const stype = b.state_type || 'none';
  if (stype === 'none') {
    return 'none';
  }
  const key = (b.state_key || '').trim().toLowerCase();
  const sp = b.state_power || '';
  const step = b.state_step || 0;
  for (const p of BUTTON_STATE_PRESETS) {
    if (p.key === 'none' || p.state_type !== stype) {
      continue;
    }
    if (p.key === 'toggle_feature') {
      continue;
    }
    if (p.state_key && p.state_key.toLowerCase() !== key) {
      continue;
    }
    if (p.state_power && p.state_power !== sp) {
      continue;
    }
    if (stype === 'step' && Math.sign(p.state_step) !== Math.sign(step || 1)) {
      continue;
    }
    if (stype === 'value' && p.state_value && p.state_value.toLowerCase() !== (b.state_value || '').toLowerCase()) {
      continue;
    }
    return p.key;
  }
  if (stype === 'toggle' && key !== 'power') {
    return 'toggle_feature';
  }
  return '';
}

export function getSignalModeDescription(
  mode: SignalMode,
  rem: Remote,
  b: Partial<RemoteButton>,
): string {
  const pseudoBtn = {
    kind: b.kind || 'ir',
    signal_mode: mode,
    state_key: b.state_key || '',
    state_power: b.state_power || '',
    state_type: b.state_type || 'none',
    state_options: b.state_options || [],
    state_value: b.state_value || '',
    state_min: b.state_min ?? 0,
    state_max: b.state_max ?? 100,
    state_step: b.state_step ?? 1,
  } as RemoteButton;
  const resolved = getEffectiveSignalMode(rem, pseudoBtn);
  const protoName = (rem.ac_protocol || '').toUpperCase();

  if (mode === 'pure') {
    return 'Selalu kirim 1 kode IR/RF rekaman apa adanya. Cocok untuk TV, Kipas, Lampu, Swing, LED, atau AI.';
  }
  if (mode === 'per_state') {
    return 'Kirim kode berbeda sesuai slot nilai (mis. ON/OFF atau 23–27°C). Cocok untuk semua merk AC & tombol stateful.';
  }
  if (mode === 'protocol') {
    if (!hasAcProtocol(rem)) {
      return 'Remote ini belum mengaktifkan Protokol AC. Pilih protokol di Atur Remote atau gunakan Pure / Per-State.';
    }
    if (!isProtocolCapableButton(rem, pseudoBtn)) {
      return `Tombol ini bukan Power/Suhu/Mode/Fan sehingga tidak digenerate oleh Protokol ${protoName} (otomatis memakai Pure).`;
    }
    return `Otomatis men-generate frame AC ${protoName} sesuai state terakhir tanpa perlu rekam ulang satu per satu.`;
  }
  if (resolved === 'protocol') {
    return `Otomatis → memakai Protokol ${protoName} (karena remote ini pakai Protokol AC ${protoName}). Ubah ke Pure jika ingin pakai kode IR rekaman apa adanya.`;
  }
  if (resolved === 'per_state') {
    return 'Otomatis → memakai Slot Per-State (karena sudah ada slot kode terekam untuk state_key ini).';
  }
  return 'Otomatis → memakai Pure (kirim 1 kode IR/RF rekaman apa adanya).';
}

export function getButtonBadgeValue(rem: Remote, b: RemoteButton): { text: string; active: boolean } | null {
  const stype = b.state_type || 'none';
  if (stype === 'none' || !b.state_key) {
    return null;
  }
  const vals = rem.state?.values || {};
  let raw =
    b.state_key === 'power'
      ? rem.state?.power || vals.power || b.state_default || 'OFF'
      : vals[b.state_key] ?? '';
  if (!raw && hasAcProtocol(rem) && rem.state?.ac) {
    if (b.state_key === 'temp') {
      raw = String(rem.state.ac.temp);
    } else if (b.state_key === 'mode') {
      raw = rem.state.ac.mode;
    } else if (b.state_key === 'fan') {
      raw = rem.state.ac.fan;
    }
  }
  if (!raw) {
    raw = b.state_default ?? '';
  }
  if (stype === 'value') {
    const match = Boolean(b.state_value && raw.toLowerCase() === b.state_value.toLowerCase());
    return match ? { text: 'AKTIF', active: true } : null;
  }
  if (stype === 'toggle') {
    const active = raw.toUpperCase() === 'ON' || raw.toLowerCase() === 'play';
    return { text: raw || 'OFF', active };
  }
  if (stype === 'step') {
    const text = raw ? `${raw}${b.state_unit || ''}` : `${b.state_default || b.state_min || 0}${b.state_unit || ''}`;
    return { text, active: false };
  }
  const matchedOpt = (b.state_options || []).find((o) => o.toLowerCase() === raw.toLowerCase());
  const display = matchedOpt || raw;
  return display ? { text: display, active: display.toUpperCase() !== 'OFF' } : null;
}

export function colorDotHex(value: string): string | null {
  const v = value.trim().toLowerCase();
  const map: Record<string, string> = {
    merah: '#ef4444',
    red: '#ef4444',
    hijau: '#22c55e',
    green: '#22c55e',
    biru: '#3b82f6',
    blue: '#3b82f6',
    ungu: '#a855f7',
    purple: '#a855f7',
    kuning: '#eab308',
    warm: '#f59e0b',
    cool: '#38bdf8',
    cyan: '#06b6d4',
    putih: '#f8fafc',
  };
  return map[v] || null;
}

export function resolveRemoteStateValue(rem: Remote, key: string): string {
  const norm = key.trim().toLowerCase();
  if (!norm) {
    return '';
  }
  const vals = rem.state?.values || {};
  if (norm === 'power') {
    if (rem.state?.power) {
      return rem.state.power.toUpperCase();
    }
    if (vals.power?.trim()) {
      return vals.power.trim().toUpperCase();
    }
    const pwrBtn = rem.buttons.find((b) => (b.state_key || '').toLowerCase() === 'power' && b.state_default);
    return (pwrBtn?.state_default || 'OFF').toUpperCase();
  }
  const entry = Object.entries(vals).find(([k, v]) => k.toLowerCase() === norm && v.trim() !== '');
  if (entry) {
    return entry[1].trim();
  }
  if (norm === 'temp' && hasAcProtocol(rem) && rem.state?.ac?.temp) {
    return String(rem.state.ac.temp);
  }
  const owner = rem.buttons.find((b) => (b.state_key || '').toLowerCase() === norm && b.state_default);
  return owner?.state_default?.trim() || 'OFF';
}

export function resolveRemoteStateLabel(rem: Remote, key: string): string {
  const norm = key.trim().toLowerCase();
  if (norm === 'power') {
    return 'Power';
  }
  const owner = rem.buttons.find((b) => (b.state_key || '').toLowerCase() === norm);
  return owner?.state_label?.trim() || owner?.label?.trim() || key;
}

export function isPowerButton(b: RemoteButton): boolean {
  const key = (b.state_key || '').trim().toLowerCase();
  return (
    key === 'power' ||
    (key === '' && (b.state_power === 'ON' || b.state_power === 'OFF' || b.state_power === 'TOGGLE'))
  );
}

export function getRemoteStateKeys(rem: Remote): Array<{ key: string; label: string; options: string[] }> {
  const map = new Map<string, { key: string; label: string; options: string[] }>();
  if (rem.buttons.some(isPowerButton)) {
    map.set('power', { key: 'power', label: 'Power', options: ['ON', 'OFF'] });
  }
  for (const b of rem.buttons) {
    const k = (b.state_key || '').trim();
    if (!k || (b.state_type || 'none') === 'none') {
      continue;
    }
    const existing = map.get(k);
    const baseOpts =
      b.state_type === 'toggle'
        ? ['ON', 'OFF']
        : b.state_type === 'cycle'
          ? [...(b.state_options || [])]
          : b.state_type === 'value' && b.state_value
            ? [b.state_value]
            : [];
    if (!existing) {
      map.set(k, {
        key: k,
        label: b.state_label || b.label || k,
        options: baseOpts,
      });
    } else {
      for (const opt of baseOpts) {
        if (!existing.options.includes(opt)) {
          existing.options.push(opt);
        }
      }
    }
  }
  return Array.from(map.values());
}

export interface ButtonDisabledInfo {
  disabled: boolean;
  reason: string;
  badgeText: string;
  keyLabel: string;
  expected: string;
  current: string;
}

export function getButtonDisabledReason(rem: Remote, b: RemoteButton): ButtonDisabledInfo {
  const reqKey = (b.require_state_key || '').trim();
  if (!b.require_state_always && reqKey) {
    const expected = (b.require_state_value || 'ON').trim();
    const current = resolveRemoteStateValue(rem, reqKey);
    const keyLabel = resolveRemoteStateLabel(rem, reqKey);
    const matched = current.toLowerCase() === expected.toLowerCase();
    if (!matched) {
      return {
        disabled: true,
        keyLabel,
        expected,
        current,
        badgeText: `🔒 ${keyLabel} ${expected}`,
        reason: `Butuh ${keyLabel} = ${expected} (saat ini: ${current})`,
      };
    }
  }

  if (getEffectiveSignalMode(rem, b) === 'per_state' && b.state_type === 'step' && b.state_key) {
    const slots = getRecordedNumericSlots(rem, b.state_key);
    if (slots.length > 0) {
      const minSlot = slots[0];
      const maxSlot = slots[slots.length - 1];
      const rawCur = Number.parseInt(resolveRemoteStateValue(rem, b.state_key), 10);
      const cur = Number.isFinite(rawCur) ? rawCur : minSlot;
      const step = b.state_step || 1;
      const unit = b.state_unit || '';
      const keyLabel = resolveRemoteStateLabel(rem, b.state_key);
      if (step > 0 && cur >= maxSlot) {
        return {
          disabled: true,
          keyLabel,
          expected: `<= ${maxSlot}${unit}`,
          current: `${cur}${unit}`,
          badgeText: `Mentok ${maxSlot}${unit}`,
          reason: `Sudah di batas maksimum slot terekam (${minSlot}–${maxSlot}${unit})`,
        };
      }
      if (step < 0 && cur <= minSlot) {
        return {
          disabled: true,
          keyLabel,
          expected: `>= ${minSlot}${unit}`,
          current: `${cur}${unit}`,
          badgeText: `Mentok ${minSlot}${unit}`,
          reason: `Sudah di batas minimum slot terekam (${minSlot}–${maxSlot}${unit})`,
        };
      }
    }
  }

  return { disabled: false, reason: '', badgeText: '', keyLabel: '', expected: '', current: '' };
}

export function reorderArray<T>(list: T[], fromIdx: number, toIdx: number): T[] {
  const copy = [...list];
  if (fromIdx < 0 || toIdx < 0 || fromIdx >= copy.length || toIdx >= copy.length || fromIdx === toIdx) {
    return copy;
  }
  const [moved] = copy.splice(fromIdx, 1);
  copy.splice(toIdx, 0, moved);
  return copy;
}
