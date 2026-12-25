import { Button } from 'primereact/button';
import { Checkbox } from 'primereact/checkbox';
import { Dialog } from 'primereact/dialog';
import { Dropdown } from 'primereact/dropdown';
import { InputNumber } from 'primereact/inputnumber';
import { InputSwitch } from 'primereact/inputswitch';
import { InputText } from 'primereact/inputtext';
import { InputTextarea } from 'primereact/inputtextarea';
import { Skeleton } from 'primereact/skeleton';
import { Tag } from 'primereact/tag';
import type { Toast } from 'primereact/toast';
import type { FormEvent, RefObject } from 'react';
import { useEffect, useRef, useState } from 'react';
import { useNavigate, useOutletContext } from 'react-router-dom';

import { homeApi } from '@/api';
import { useHomeStore } from '@/stores';
import type {
  AcState,
  ButtonColor,
  ButtonKind,
  ButtonStateType,
  DetectedProtocol,
  IrComparison,
  IrInspection,
  LayoutSection,
  PowerRule,
  Remote,
  RemoteButton,
  SignalMode,
} from '@/types';
import {
  BUTTON_STATE_PRESETS,
  colorDotHex,
  getButtonBadgeValue,
  getButtonDisabledReason,
  getButtonSlotKey,
  getEffectiveSignalMode,
  getPerStateCandidates,
  getRecordedSlotsForButton,
  getRemoteLayout,
  getRemoteStateKeys,
  getSignalModeDescription,
  getTrackedIndicators,
  hasAcProtocol,
  isPowerButton,
  matchButtonPresetKey,
  reorderArray,
} from '@/utils';

interface OutletCtx {
  toastRef: RefObject<Toast | null>;
}

const COLOR_STYLES: Record<ButtonColor, string> = {
  default: 'border-slate-300 dark:border-slate-700 bg-slate-100/70 dark:bg-slate-800/70 hover:border-cyan-500/60',
  red: 'border-rose-500/40 bg-rose-500/12 text-rose-700 dark:text-rose-200 hover:border-rose-400',
  green: 'border-emerald-500/40 bg-emerald-500/12 text-emerald-700 dark:text-emerald-200 hover:border-emerald-400',
  blue: 'border-cyan-500/40 bg-cyan-500/12 text-cyan-800 dark:text-cyan-200 hover:border-cyan-400',
  amber: 'border-amber-500/40 bg-amber-500/12 text-amber-800 dark:text-amber-200 hover:border-amber-400',
  purple: 'border-violet-500/40 bg-violet-500/12 text-violet-800 dark:text-violet-200 hover:border-violet-400',
};

const VOLATILE_RESET_KEYS = new Set(['ai', 'sleep', 'turbo', 'eco', 'timer']);
const isVolatileKey = (key: string): boolean => VOLATILE_RESET_KEYS.has(key.trim().toLowerCase());

function formatTime(iso: string): string {
  if (!iso) {
    return '';
  }
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) {
    return '';
  }
  return d.toLocaleTimeString('id-ID', { hour: '2-digit', minute: '2-digit' });
}

function getAcState(rem: Remote): AcState {
  const raw = rem.state?.ac;
  return {
    temp: raw?.temp ? Math.min(30, Math.max(16, raw.temp)) : 25,
    mode: raw?.mode || 'cool',
    fan: raw?.fan || 'auto',
  };
}

export default function Remotes() {
  const navigate = useNavigate();
  const { toastRef } = useOutletContext<OutletCtx>();
  const {
    loading,
    scanning,
    devices,
    remotes,
    templates,
    acProtocols,
    selectedRemoteId,
    editMode,
    focusMode,
    autoScanned,
    setSelectedRemoteId,
    setEditMode,
    setFocusMode,
    markAutoScanned,
    scanLan,
    fetchState,
    patchRemoteState,
  } = useHomeStore();

  const [firingBtnId, setFiringBtnId] = useState<string | null>(null);
  const [acBusy, setAcBusy] = useState(false);

  // Dialog states
  const [showRemoteDlg, setShowRemoteDlg] = useState(false);
  const [editingRemote, setEditingRemote] = useState<Remote | null>(null);
  const [remName, setRemName] = useState('');
  const [remIcon, setRemIcon] = useState('🎛️');
  const [remCols, setRemCols] = useState(3);
  const [remDevId, setRemDevId] = useState('');
  const [remAcProto, setRemAcProto] = useState('');
  const [remTemplate, setRemTemplate] = useState('ac');
  const [remNotes, setRemNotes] = useState('');

  const [showBtnDlg, setShowBtnDlg] = useState(false);
  const [editingBtn, setEditingBtn] = useState<RemoteButton | null>(null);
  const [btnLabel, setBtnLabel] = useState('');
  const [btnIcon, setBtnIcon] = useState('');
  const [btnColor, setBtnColor] = useState<ButtonColor>('default');
  const [btnKind, setBtnKind] = useState<ButtonKind>('ir');
  const [btnSignalMode, setBtnSignalMode] = useState<SignalMode>('');
  const [btnCode, setBtnCode] = useState('');
  const [btnRepeat, setBtnRepeat] = useState(1);
  const [btnRfFreq, setBtnRfFreq] = useState('0');
  const [btnRfTimes, setBtnRfTimes] = useState(6);
  const [btnDpId, setBtnDpId] = useState('');
  const [btnDpVal, setBtnDpVal] = useState('');
  const [btnStatePower, setBtnStatePower] = useState<PowerRule>('');
  const [btnStateMode, setBtnStateMode] = useState('');
  const [btnStateType, setBtnStateType] = useState<ButtonStateType>('none');
  const [btnStateKey, setBtnStateKey] = useState('');
  const [btnStateLabel, setBtnStateLabel] = useState('');
  const [btnStateValue, setBtnStateValue] = useState('');
  const [btnStateDefault, setBtnStateDefault] = useState('');
  const [btnStateOptions, setBtnStateOptions] = useState('');
  const [btnStateMin, setBtnStateMin] = useState(0);
  const [btnStateMax, setBtnStateMax] = useState(100);
  const [btnStateStep, setBtnStateStep] = useState(1);
  const [btnStateUnit, setBtnStateUnit] = useState('');
  const [btnSpan, setBtnSpan] = useState(1);
  const [btnPresetKey, setBtnPresetKey] = useState('');
  const [btnGuardMode, setBtnGuardMode] = useState<'auto' | 'always' | 'custom'>('auto');
  const [btnReqKey, setBtnReqKey] = useState('power');
  const [btnReqVal, setBtnReqVal] = useState('ON');
  const [btnResetOnPowerOff, setBtnResetOnPowerOff] = useState(false);
  const [btnResetTouched, setBtnResetTouched] = useState(false);

  const [showSyncDlg, setShowSyncDlg] = useState(false);
  const [syncPower, setSyncPower] = useState('');
  const [syncMode, setSyncMode] = useState('');
  const [syncBtnId, setSyncBtnId] = useState('');
  const [syncValues, setSyncValues] = useState<Record<string, string>>({});
  const [syncAc, setSyncAc] = useState<AcState>({ temp: 25, mode: 'cool', fan: 'auto' });

  const [dragSection, setDragSection] = useState<LayoutSection | null>(null);
  const [dragBtnId, setDragBtnId] = useState<string | null>(null);

  const [showLearnDlg, setShowLearnDlg] = useState(false);
  const [learnBtnId, setLearnBtnId] = useState<string | null>(null);
  const [learnKind, setLearnKind] = useState<'ir' | 'rf'>('ir');
  const [learnRfFreq, setLearnRfFreq] = useState('0');
  const [learnRfShort, setLearnRfShort] = useState(false);
  const [learning, setLearning] = useState(false);
  const [comparingTap, setComparingTap] = useState(false);
  const [learnCountdown, setLearnCountdown] = useState(0);
  const [learnCode, setLearnCode] = useState('');
  const [learnMessage, setLearnMessage] = useState('');
  const [learnTargetMode, setLearnTargetMode] = useState<'pure' | 'per_state'>('pure');
  const [learnSlotKey, setLearnSlotKey] = useState('');
  const [learnDetectedProto, setLearnDetectedProto] = useState<DetectedProtocol | null>(null);
  const [learnIrInfo, setLearnIrInfo] = useState<IrInspection | null>(null);
  const [learnComparison, setLearnComparison] = useState<IrComparison | null>(null);
  const timerRef = useRef<ReturnType<typeof setInterval> | null>(null);

  const importRef = useRef<HTMLInputElement>(null);

  const activeRemote = remotes.find((r) => r.id === selectedRemoteId) || null;
  const learnBtn = activeRemote?.buttons.find((b) => b.id === learnBtnId) || null;
  const targetDevice =
    devices.find((d) => d.id === activeRemote?.device_id) || devices[0] || null;
  const activeProtoMeta = activeRemote
    ? acProtocols.find((p) => p.id === activeRemote.ac_protocol) || null
    : null;
  const protoTempMin = activeProtoMeta?.temp_min ?? 16;
  const protoTempMax = activeProtoMeta?.temp_max ?? 30;
  const remoteHasPowerBtn = Boolean(activeRemote?.buttons.some(isPowerButton));
  const btnIsNonPowerKey = Boolean(
    btnStateKey.trim() && btnStateKey.trim().toLowerCase() !== 'power',
  );
  const learnSlotKeyName = learnBtn ? getButtonSlotKey(learnBtn) : '';
  const learnCandidates =
    activeRemote && learnBtn ? getPerStateCandidates(activeRemote, learnBtn) : [];
  const learnRecorded =
    activeRemote && learnBtn
      ? getRecordedSlotsForButton(activeRemote, learnBtn).map((s) => s.toLowerCase())
      : [];
  const isSelectedSlotRecorded = Boolean(
    learnSlotKey && learnRecorded.includes(learnSlotKey.trim().toLowerCase()),
  );
  const remoteDeviceOptions = (() => {
    const opts = devices.map((d) => ({ label: `${d.name} (${d.ip})`, value: d.id }));
    if (remDevId && !devices.some((d) => d.id === remDevId)) {
      opts.unshift({ label: `Perangkat tidak ditemukan (ID: ${remDevId})`, value: remDevId });
    }
    return opts;
  })();
  const resolvedBtnModePreview = activeRemote
    ? getEffectiveSignalMode(activeRemote, {
        kind: btnKind,
        signal_mode: '',
        state_key: btnStateKey,
        state_power: btnStatePower,
        state_type: btnStateType,
        state_options: btnStateOptions.split(',').map((s) => s.trim()).filter(Boolean),
        state_value: btnStateValue,
        state_min: btnStateMin,
        state_max: btnStateMax,
        state_step: btnStateStep,
      } as RemoteButton)
    : 'pure';
  const resolvedBtnModeLabel =
    resolvedBtnModePreview === 'protocol'
      ? `Protokol ${(activeRemote?.ac_protocol || '').toUpperCase()}`
      : resolvedBtnModePreview === 'per_state'
        ? 'Per-State'
        : 'Pure';

  useEffect(
    () => () => {
      if (timerRef.current) {
        clearInterval(timerRef.current);
      }
    },
    [],
  );

  // Auto-scan LAN once on fresh install when no devices exist yet
  useEffect(() => {
    if (loading || autoScanned || devices.length > 0 || scanning) {
      return;
    }
    markAutoScanned();
    toastRef.current?.show({
      severity: 'info',
      summary: 'Mencari Perangkat Tuya...',
      detail: 'Belum ada perangkat tersimpan — memindai jaringan LAN otomatis (6 dtk).',
      life: 4000,
    });
    void scanLan().then((res) => {
      if (res.error) {
        toastRef.current?.show({ severity: 'error', summary: 'Auto-Scan Gagal', detail: res.error, life: 4000 });
        return;
      }
      toastRef.current?.show({
        severity: res.found > 0 ? 'success' : 'info',
        summary: 'Auto-Scan Selesai',
        detail:
          res.found > 0
            ? `${res.found} perangkat Tuya ditemukan! Isi Local Key untuk mulai kontrol lokal.`
            : 'Belum ada perangkat Tuya terdeteksi. Pastikan satu Wi-Fi atau tambah manual di Devices.',
        life: 5000,
      });
    });
  }, [loading, autoScanned, devices.length, scanning, markAutoScanned, scanLan, toastRef]);

  const notify = (severity: 'success' | 'info' | 'warn' | 'error', summary: string, detail?: string) => {
    toastRef.current?.show({ severity, summary, detail, life: severity === 'error' ? 4500 : 2500 });
  };

  const handlePress = async (btn: RemoteButton) => {
    if (!activeRemote) {
      return;
    }
    const sigMode = getEffectiveSignalMode(activeRemote, btn);
    const slotCount = getRecordedSlotsForButton(activeRemote, btn).length;
    if (
      editMode &&
      (btn.kind === 'ir' || btn.kind === 'rf') &&
      sigMode !== 'protocol' &&
      ((sigMode === 'per_state' && slotCount === 0) || (sigMode === 'pure' && !btn.code))
    ) {
      openLearn(btn);
      return;
    }
    if (!editMode) {
      const guard = getButtonDisabledReason(activeRemote, btn);
      if (guard.disabled) {
        notify('warn', `${btn.label} dinonaktifkan`, guard.reason);
        return;
      }
    }
    setFiringBtnId(btn.id);
    const res = await homeApi.pressButton(activeRemote.id, btn.id);
    setTimeout(() => setFiringBtnId(null), 180);
    if (res.ok) {
      if (res.data.remote_state) {
        patchRemoteState(activeRemote.id, res.data.remote_state);
      }
      const modeTag = res.data.signal_mode
        ? res.data.signal_mode === 'protocol'
          ? `Protokol ${(res.data.protocol || activeRemote.ac_protocol || '').toUpperCase()}`
          : res.data.signal_mode === 'per_state'
            ? `Per-State${res.data.target_value ? ` (${res.data.target_value})` : ''}`
            : 'Pure'
        : '';
      const parts = [
        `${res.data.latency_ms ?? '?'} ms`,
        modeTag,
        res.data.frame_preview || '',
      ].filter(Boolean);
      notify('success', `${btn.label} terkirim`, parts.join(' • '));
    } else {
      notify('error', `Gagal: ${btn.label}`, res.error);
    }
  };

  const handleSendAc = async (patch: Partial<AcState> & { power?: boolean }) => {
    if (!activeRemote) {
      return;
    }
    const cur = getAcState(activeRemote);
    const next = {
      power: patch.power !== undefined ? patch.power : true,
      temp:
        patch.temp !== undefined
          ? Math.min(protoTempMax, Math.max(protoTempMin, patch.temp))
          : cur.temp,
      mode: patch.mode || cur.mode,
      fan: patch.fan || cur.fan,
    };
    setAcBusy(true);
    const res = await homeApi.sendAcMidea(activeRemote.id, next);
    setAcBusy(false);
    if (res.ok) {
      if (res.data.remote_state) {
        patchRemoteState(activeRemote.id, res.data.remote_state);
      }
      const desc = next.power
        ? next.mode === 'fan'
          ? `Fan • ${next.fan}`
          : `${next.mode.toUpperCase()} ${next.temp}°C • ${next.fan}`
        : 'AC OFF';
      notify('success', `AC ${desc}`, `${res.data.latency_ms ?? '?'} ms`);
    } else {
      notify('error', 'Gagal kirim perintah AC', res.error);
    }
  };

  const openRemoteModal = (rem: Remote | null) => {
    setEditingRemote(rem);
    setRemName(rem?.name || '');
    setRemIcon(rem?.icon || '🎛️');
    setRemCols(rem?.columns || 3);
    setRemDevId(rem?.device_id || devices[0]?.id || '');
    setRemAcProto(rem ? rem.ac_protocol || '' : 'midea');
    setRemTemplate('ac');
    setRemNotes(rem?.notes || '');
    setShowRemoteDlg(true);
  };

  const saveRemote = async (e: FormEvent) => {
    e.preventDefault();
    const payload: Record<string, unknown> = {
      name: remName.trim(),
      icon: remIcon.trim() || '🎛️',
      columns: remCols,
      device_id: remDevId,
      ac_protocol: remAcProto,
      notes: remNotes.trim(),
    };
    if (!editingRemote) {
      payload.template = remTemplate;
    }
    const res = editingRemote
      ? await homeApi.updateRemote(editingRemote.id, payload)
      : await homeApi.createRemote(payload);
    if (!res.ok) {
      notify('error', 'Gagal simpan remote', res.error);
      return;
    }
    setShowRemoteDlg(false);
    setSelectedRemoteId(res.data.remote.id);
    if (!editingRemote) {
      setEditMode(true);
    }
    notify('success', 'Remote tersimpan', res.data.remote.name);
    await fetchState();
  };

  const deleteRemote = async () => {
    if (!activeRemote) {
      return;
    }
    const res = await homeApi.deleteRemote(activeRemote.id);
    if (res.ok) {
      notify('info', 'Remote dihapus', activeRemote.name);
      await fetchState(false);
    }
  };

  const openBtnModal = (btn: RemoteButton | null) => {
    setEditingBtn(btn);
    setBtnLabel(btn?.label || '');
    setBtnIcon(btn?.icon || '');
    setBtnColor(btn?.color || 'default');
    setBtnKind(btn?.kind || 'ir');
    setBtnSignalMode((btn?.signal_mode as SignalMode) || '');
    setBtnCode(btn?.code || '');
    setBtnRepeat(btn?.repeat || 1);
    setBtnRfFreq(btn?.rf_freq || '0');
    setBtnRfTimes(btn?.rf_times || 6);
    setBtnDpId(btn?.dp_id || '');
    setBtnDpVal(btn?.dp_value || '');
    const rawKey = (btn?.state_key || '').trim().toLowerCase();
    const cleanedPower: PowerRule =
      rawKey && rawKey !== 'power' && btn?.state_power === 'TOGGLE'
        ? ''
        : btn?.state_power || '';
    setBtnStatePower(cleanedPower);
    setBtnStateMode(btn?.state_mode || '');
    setBtnStateType(btn?.state_type || 'none');
    setBtnStateKey(btn?.state_key || '');
    setBtnStateLabel(btn?.state_label || '');
    setBtnStateValue(btn?.state_value || '');
    setBtnStateDefault(btn?.state_default || '');
    setBtnStateOptions((btn?.state_options || []).join(', '));
    setBtnStateMin(btn?.state_min ?? 0);
    setBtnStateMax(btn?.state_max ?? 100);
    setBtnStateStep(btn?.state_step || 1);
    setBtnStateUnit(btn?.state_unit || '');
    setBtnSpan(btn?.span === 2 ? 2 : 1);
    setBtnPresetKey(btn ? matchButtonPresetKey(btn) : '');
    if (btn?.require_state_always) {
      setBtnGuardMode('always');
      setBtnReqKey('power');
      setBtnReqVal('ON');
    } else if (btn?.require_state_key) {
      if (btn.require_state_key === 'power' && (btn.require_state_value || 'ON').toUpperCase() === 'ON' && !isPowerButton(btn)) {
        setBtnGuardMode('auto');
      } else {
        setBtnGuardMode('custom');
      }
      setBtnReqKey(btn.require_state_key);
      setBtnReqVal(btn.require_state_value || 'ON');
    } else {
      setBtnGuardMode(btn && isPowerButton(btn) ? 'always' : 'auto');
      setBtnReqKey('power');
      setBtnReqVal('ON');
    }
    setBtnResetOnPowerOff(Boolean(btn?.reset_on_power_off));
    setBtnResetTouched(Boolean(btn));
    setShowBtnDlg(true);
  };

  const applyPreset = (presetKey: string) => {
    setBtnPresetKey(presetKey);
    const preset = BUTTON_STATE_PRESETS.find((p) => p.key === presetKey);
    if (!preset) {
      return;
    }
    setBtnStateType(preset.state_type);
    setBtnStateKey(preset.state_key);
    setBtnStateLabel(preset.state_label);
    setBtnStateValue(preset.state_value);
    setBtnStateDefault(preset.state_default);
    setBtnStateOptions(preset.state_options.join(', '));
    setBtnStateMin(preset.state_min);
    setBtnStateMax(preset.state_max);
    setBtnStateStep(preset.state_step || 1);
    setBtnStateUnit(preset.state_unit);
    if (preset.state_power !== undefined) {
      setBtnStatePower(preset.state_power);
    }
    if (!editingBtn && !btnResetTouched) {
      setBtnResetOnPowerOff(isVolatileKey(preset.state_key));
    }
  };

  const saveBtn = async (e: FormEvent) => {
    e.preventDefault();
    if (!activeRemote) {
      return;
    }
    const payload: Partial<RemoteButton> = {
      label: btnLabel.trim(),
      icon: btnIcon.trim(),
      color: btnColor,
      kind: btnKind,
      signal_mode: btnSignalMode,
      code: btnCode.trim(),
      repeat: btnRepeat,
      rf_freq: btnRfFreq,
      rf_times: btnRfTimes,
      dp_id: btnDpId.trim(),
      dp_value: btnDpVal,
      state_power: btnIsNonPowerKey && btnStatePower === 'TOGGLE' ? '' : btnStatePower,
      state_mode: btnStateMode.trim(),
      state_type: btnStateType,
      state_key: btnStateKey.trim(),
      state_label: btnStateLabel.trim(),
      state_value: btnStateValue.trim(),
      state_default: btnStateDefault.trim(),
      state_options: btnStateOptions
        .split(',')
        .map((s) => s.trim())
        .filter(Boolean),
      state_min: btnStateMin,
      state_max: btnStateMax,
      state_step: btnStateStep,
      state_unit: btnStateUnit.trim(),
      span: btnSpan,
      require_state_always: btnGuardMode === 'always',
      require_state_key: btnGuardMode === 'custom' ? btnReqKey.trim() : btnGuardMode === 'auto' ? '' : '',
      require_state_value: btnGuardMode === 'custom' ? btnReqVal.trim() || 'ON' : '',
      ...(Boolean(editingBtn) || btnResetTouched
        ? { reset_on_power_off: btnResetOnPowerOff }
        : {}),
    };
    const res = editingBtn
      ? await homeApi.updateButton(activeRemote.id, editingBtn.id, payload)
      : await homeApi.createButton(activeRemote.id, payload);
    if (!res.ok) {
      notify('error', 'Gagal simpan tombol', res.error);
      return;
    }
    setShowBtnDlg(false);
    notify('success', 'Tombol tersimpan', res.data.button.label);
    await fetchState();
  };

  const removeBtn = async (btn: RemoteButton) => {
    if (!activeRemote) {
      return;
    }
    const res = await homeApi.deleteButton(activeRemote.id, btn.id);
    if (res.ok) {
      notify('info', 'Tombol dihapus', btn.label);
      await fetchState();
    }
  };

  const openSync = () => {
    if (!activeRemote) {
      return;
    }
    const initialVals: Record<string, string> = { ...(activeRemote.state?.values || {}) };
    delete initialVals.power;
    if (hasAcProtocol(activeRemote)) {
      delete initialVals.temp;
      delete initialVals.mode;
      delete initialVals.fan;
    }
    for (const ind of getTrackedIndicators(activeRemote)) {
      if (initialVals[ind.key] === undefined) {
        initialVals[ind.key] = ind.value || ind.defaultValue || '';
      }
    }
    setSyncPower(activeRemote.state?.power || activeRemote.state?.values?.power || '');
    setSyncMode(activeRemote.state?.mode || '');
    setSyncBtnId(activeRemote.state?.last_button_id || '');
    setSyncValues(initialVals);
    setSyncAc(getAcState(activeRemote));
    setShowSyncDlg(true);
  };

  const saveSync = async (e: FormEvent) => {
    e.preventDefault();
    if (!activeRemote) {
      return;
    }
    const cleanValues: Record<string, string> = { ...syncValues };
    delete cleanValues.power;
    if (hasAcProtocol(activeRemote)) {
      delete cleanValues.temp;
      delete cleanValues.mode;
      delete cleanValues.fan;
    }
    const res = await homeApi.syncRemoteState(activeRemote.id, {
      power: syncPower,
      mode: syncMode.trim(),
      button_id: syncBtnId,
      values: cleanValues,
      ac: hasAcProtocol(activeRemote) ? syncAc : undefined,
    });
    if (res.ok) {
      patchRemoteState(activeRemote.id, res.data.state);
      setShowSyncDlg(false);
      notify('success', 'Status real disinkronkan', 'Langsung tersinkron ke semua perangkat.');
    } else {
      notify('error', 'Gagal sinkron status', res.error);
    }
  };

  const resetSyncDefaults = async () => {
    if (!activeRemote) {
      return;
    }
    const res = await homeApi.syncRemoteState(activeRemote.id, { reset_defaults: true });
    if (res.ok) {
      patchRemoteState(activeRemote.id, res.data.state);
      setShowSyncDlg(false);
      notify('info', 'Semua status dikembalikan ke Default');
    } else {
      notify('error', 'Gagal reset status', res.error);
    }
  };

  const resetSync = async () => {
    if (!activeRemote) {
      return;
    }
    const res = await homeApi.syncRemoteState(activeRemote.id, { clear: true });
    if (res.ok) {
      patchRemoteState(activeRemote.id, res.data.state);
      setShowSyncDlg(false);
      notify('info', 'Status direset kosong');
    } else {
      notify('error', 'Gagal kosongkan status', res.error);
    }
  };

  const persistLayout = async (nextLayout: LayoutSection[], nextButtons?: string[]) => {
    if (!activeRemote) {
      return;
    }
    const res = await homeApi.updateRemoteLayout(activeRemote.id, {
      layout: nextLayout,
      button_order: nextButtons,
    });
    if (res.ok) {
      await fetchState();
      notify('success', 'Layout disimpan & tersinkron');
    } else {
      notify('error', 'Gagal simpan layout', res.error);
    }
  };

  const moveSection = async (sec: LayoutSection, delta: -1 | 1) => {
    if (!activeRemote) {
      return;
    }
    const cur = getRemoteLayout(activeRemote);
    const idx = cur.indexOf(sec);
    const next = reorderArray(cur, idx, idx + delta);
    await persistLayout(next);
  };

  const handleDropSection = async (targetSec: LayoutSection) => {
    if (!activeRemote || !dragSection || dragSection === targetSec) {
      setDragSection(null);
      return;
    }
    const cur = getRemoteLayout(activeRemote);
    const next = reorderArray(cur, cur.indexOf(dragSection), cur.indexOf(targetSec));
    setDragSection(null);
    await persistLayout(next);
  };

  const handleDropButton = async (targetBtnId: string) => {
    if (!activeRemote || !dragBtnId || dragBtnId === targetBtnId) {
      setDragBtnId(null);
      return;
    }
    const ids = activeRemote.buttons.map((b) => b.id);
    const next = reorderArray(ids, ids.indexOf(dragBtnId), ids.indexOf(targetBtnId));
    setDragBtnId(null);
    await persistLayout(getRemoteLayout(activeRemote), next);
  };

  const getSavedSlotCode = (rem: Remote, btn: RemoteButton, valKey: string): string => {
    const sk = getButtonSlotKey(btn);
    if (!sk || !valKey || !rem.state_codes) {
      return '';
    }
    const entry = Object.entries(rem.state_codes).find(([k]) => k.toLowerCase() === sk.toLowerCase());
    if (!entry) {
      return '';
    }
    const match = Object.entries(entry[1]).find(([vk]) => vk.toLowerCase() === valKey.trim().toLowerCase());
    return match?.[1] || '';
  };

  const inspectCodeIntoState = async (code: string) => {
    if (!code.trim()) {
      setLearnIrInfo(null);
      setLearnDetectedProto(null);
      return;
    }
    const res = await homeApi.inspectIr(code);
    if (res.ok && res.data.info) {
      setLearnIrInfo(res.data.info);
      setLearnDetectedProto(res.data.info.detected_protocol || null);
    } else {
      setLearnIrInfo(null);
      setLearnDetectedProto(null);
    }
  };

  const openLearn = (btn: RemoteButton) => {
    setLearnBtnId(btn.id);
    setLearnKind(btn.kind === 'rf' ? 'rf' : 'ir');
    setLearnRfFreq(btn.rf_freq || '0');
    setLearnRfShort(false);
    setLearnDetectedProto(null);
    setLearnIrInfo(null);
    setLearnComparison(null);
    const rem = activeRemote;
    const slotKey = getButtonSlotKey(btn);
    const canPerState = Boolean(
      slotKey &&
        (btn.state_type === 'toggle' ||
          btn.state_type === 'step' ||
          btn.state_type === 'cycle' ||
          btn.state_type === 'value'),
    );
    const preferPerState =
      rem && (btn.signal_mode === 'per_state' || (canPerState && getRecordedSlotsForButton(rem, btn).length > 0));
    setLearnTargetMode(preferPerState ? 'per_state' : 'pure');
    let initialCode = btn.code || '';
    if (rem && canPerState) {
      const cands = getPerStateCandidates(rem, btn);
      const firstSlot = cands[0] || '';
      setLearnSlotKey(firstSlot);
      if (preferPerState && firstSlot) {
        initialCode = getSavedSlotCode(rem, btn, firstSlot);
      }
    } else {
      setLearnSlotKey('');
    }
    setLearnCode(initialCode);
    if (btn.kind !== 'rf' && initialCode) {
      void inspectCodeIntoState(initialCode);
    }
    setLearnMessage(
      btn.kind === 'rf'
        ? 'Dekatkan remote RF 433/315MHz ke Tuya Blaster lalu klik Mulai Rekam.'
        : 'Arahkan remote asli ke Tuya Blaster (10-50 cm) lalu klik Mulai Rekam.',
    );
    setLearnCountdown(0);
    setShowLearnDlg(true);
  };

  const startLearn = async () => {
    if (!targetDevice) {
      notify('error', 'Tidak ada device Tuya');
      return;
    }
    const timeout = 15;
    setLearning(true);
    setComparingTap(false);
    setLearnComparison(null);
    setLearnCountdown(timeout);
    setLearnMessage(
      learnKind === 'rf'
        ? 'Tekan & tahan 1 tombol di remote RF SEKARANG...'
        : 'Tekan 1 tombol di remote IR asli SEKARANG...',
    );
    if (timerRef.current) {
      clearInterval(timerRef.current);
    }
    timerRef.current = setInterval(() => {
      setLearnCountdown((prev) => {
        if (prev <= 1 && timerRef.current) {
          clearInterval(timerRef.current);
        }
        return Math.max(0, prev - 1);
      });
    }, 1000);

    const res =
      learnKind === 'rf'
        ? await homeApi.learnRf(targetDevice.id, { timeout, freq: learnRfFreq, short: learnRfShort })
        : await homeApi.learnIr(targetDevice.id, timeout);

    if (timerRef.current) {
      clearInterval(timerRef.current);
    }
    setLearning(false);
    setLearnCountdown(0);

    if (res.ok && res.data.code) {
      setLearnCode(res.data.code);
      const info = 'ir_info' in res.data ? res.data.ir_info || null : null;
      const det = 'detected_protocol' in res.data ? res.data.detected_protocol || null : null;
      setLearnIrInfo(info);
      setLearnDetectedProto(det);
      setLearnMessage(
        det
          ? `Tertangkap! Terdeteksi: ${det.summary}`
          : info?.preview
            ? `Tertangkap (${info.pulse_count} pulse): ${info.preview}`
            : `Berhasil menangkap sinyal ${learnKind.toUpperCase()}!`,
      );
      notify('success', det ? `Terdeteksi AC ${det.protocol.toUpperCase()}!` : `Sinyal ${learnKind.toUpperCase()} tertangkap!`);
    } else {
      setLearnDetectedProto(null);
      setLearnIrInfo(null);
      setLearnMessage(res.error || 'Gagal menangkap sinyal.');
      notify('error', 'Gagal merekam', res.error);
    }
  };

  const startCompareSecondTap = async () => {
    if (!targetDevice || !learnCode || learnKind !== 'ir') {
      return;
    }
    const timeout = 15;
    setLearning(true);
    setComparingTap(true);
    setLearnComparison(null);
    setLearnCountdown(timeout);
    setLearnMessage('Tekan tombol fisik YANG SAMA 1x lagi sekarang untuk membuktikan Pure vs Stateful...');
    if (timerRef.current) {
      clearInterval(timerRef.current);
    }
    timerRef.current = setInterval(() => {
      setLearnCountdown((prev) => {
        if (prev <= 1 && timerRef.current) {
          clearInterval(timerRef.current);
        }
        return Math.max(0, prev - 1);
      });
    }, 1000);

    const res = await homeApi.learnIr(targetDevice.id, timeout);
    if (timerRef.current) {
      clearInterval(timerRef.current);
    }
    setLearning(false);
    setComparingTap(false);
    setLearnCountdown(0);

    if (!res.ok || !res.data.code) {
      setLearnMessage(res.error || 'Gagal menangkap tekan ke-2.');
      notify('error', 'Cek 2x tekan gagal', res.error);
      return;
    }

    const cmpRes = await homeApi.compareIr(learnCode, res.data.code);
    if (cmpRes.ok && cmpRes.data.comparison) {
      setLearnComparison(cmpRes.data.comparison);
      setLearnMessage(cmpRes.data.comparison.reason);
      notify(
        cmpRes.data.comparison.identical ? 'success' : 'info',
        cmpRes.data.comparison.identical ? 'Terbukti Pure (Identik)' : 'Terbukti Stateful (Berubah)',
        cmpRes.data.comparison.diff_summary,
      );
    } else {
      notify('error', 'Gagal membandingkan sinyal', cmpRes.error);
    }
  };

  const testLearned = async () => {
    if (!targetDevice || !learnCode) {
      return;
    }
    const res =
      learnKind === 'rf'
        ? await homeApi.sendRf(targetDevice.id, learnCode, 6)
        : await homeApi.sendIr(targetDevice.id, learnCode, 1);
    if (res.ok) {
      notify('success', `Tes ${learnKind.toUpperCase()} terkirim`, `${res.data.latency_ms ?? '?'} ms`);
    } else {
      notify('error', 'Gagal tes kirim', res.error);
    }
  };

  const saveLearned = async () => {
    if (!activeRemote || !learnBtn || !learnCode) {
      return;
    }
    if (learnTargetMode === 'per_state') {
      const stateKey = getButtonSlotKey(learnBtn);
      const valKey = learnSlotKey.trim();
      if (!stateKey || !valKey) {
        notify('warn', 'Pilih slot nilai dulu', 'Misalnya ON, OFF, 24, 25, dll.');
        return;
      }
      const res = await homeApi.setStateCode(activeRemote.id, {
        state_key: stateKey,
        value_key: valKey,
        code: learnCode,
      });
      if (!res.ok) {
        notify('error', 'Gagal simpan slot', res.error);
        return;
      }
      if (learnBtn.signal_mode !== 'per_state') {
        await homeApi.updateButton(activeRemote.id, learnBtn.id, {
          kind: learnKind,
          signal_mode: 'per_state',
          rf_freq: learnKind === 'rf' ? learnRfFreq : '0',
        });
      }
      notify('success', `Slot ${stateKey}=${valKey} tersimpan!`, 'Lanjut pilih slot berikutnya bila perlu.');
      setLearnCode('');
      setLearnMessage(`Slot "${valKey}" tersimpan. Pilih slot lain lalu klik Mulai Rekam, atau tutup dialog.`);
      await fetchState();
      return;
    }
    const res = await homeApi.updateButton(activeRemote.id, learnBtn.id, {
      kind: learnKind,
      code: learnCode,
      signal_mode: 'pure',
      rf_freq: learnKind === 'rf' ? learnRfFreq : '0',
    });
    if (res.ok) {
      setShowLearnDlg(false);
      notify('success', 'Kode Pure tersimpan ke tombol', learnBtn.label);
      await fetchState();
    }
  };

  const deleteLearnSlot = async (valKey: string) => {
    if (!activeRemote || !learnBtn) {
      return;
    }
    const stateKey = getButtonSlotKey(learnBtn);
    if (!stateKey) {
      return;
    }
    const res = await homeApi.deleteStateCode(activeRemote.id, stateKey, valKey);
    if (res.ok) {
      setLearnCode('');
      setLearnIrInfo(null);
      setLearnDetectedProto(null);
      setLearnComparison(null);
      notify('info', `Slot ${stateKey}=${valKey} dihapus`);
      await fetchState();
    }
  };

  const applyDetectedProtocol = async (proto: DetectedProtocol) => {
    if (!activeRemote) {
      return;
    }
    const res = await homeApi.updateRemote(activeRemote.id, { ac_protocol: proto.protocol });
    if (res.ok) {
      notify('success', `Protokol ${proto.protocol.toUpperCase()} aktif!`, 'Sekarang tombol Power / Suhu / Mode / Fan otomatis dinamis.');
      await fetchState();
    } else {
      notify('error', 'Gagal aktifkan protokol', res.error);
    }
  };

  const handleExport = async () => {
    const res = await homeApi.exportBackup();
    if (!res.ok) {
      return;
    }
    const blob = new Blob([JSON.stringify(res.data, null, 2)], { type: 'application/json' });
    const a = document.createElement('a');
    a.href = URL.createObjectURL(blob);
    a.download = 'exahome-remotes-backup.json';
    a.click();
    URL.revokeObjectURL(a.href);
    notify('success', 'Backup JSON diunduh');
  };

  const handleImport = async (file?: File) => {
    if (!file) {
      return;
    }
    try {
      const parsed = JSON.parse(await file.text()) as Record<string, unknown>;
      const res = await homeApi.importBackup(parsed);
      if (res.ok) {
        notify('success', 'Backup berhasil diimpor');
        await fetchState();
      } else {
        notify('error', 'Gagal impor', res.error);
      }
    } catch {
      notify('error', 'File JSON tidak valid');
    }
  };

  if (loading) {
    return (
      <div className="grid grid-cols-1 xl:grid-cols-[290px_1fr] gap-5">
        <div className="exa-card p-4 flex flex-col gap-3">
          <Skeleton height="2rem" />
          <Skeleton height="3.5rem" />
          <Skeleton height="3.5rem" />
          <Skeleton height="3.5rem" />
        </div>
        <div className="exa-card p-6 flex flex-col gap-4">
          <Skeleton height="3rem" width="45%" />
          <Skeleton height="10rem" />
          <div className="grid grid-cols-3 gap-3">
            <Skeleton height="5.5rem" />
            <Skeleton height="5.5rem" />
            <Skeleton height="5.5rem" />
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className={focusMode ? 'flex flex-col gap-4' : 'grid grid-cols-1 xl:grid-cols-[290px_1fr] gap-5 items-start'}>
      {/* Focus Mode Remote Switcher Pills */}
      {focusMode && remotes.length > 0 && (
        <div className="flex gap-2 overflow-x-auto pb-1 -mx-1 px-1">
          {remotes.map((rem) => {
            const active = rem.id === selectedRemoteId;
            return (
              <button
                key={rem.id}
                type="button"
                onClick={() => setSelectedRemoteId(rem.id)}
                className={`inline-flex items-center gap-2 px-3.5 py-2 rounded-full border text-xs font-bold whitespace-nowrap shrink-0 cursor-pointer transition-all ${
                  active
                    ? 'border-cyan-500/70 bg-cyan-500/15 text-cyan-600 dark:text-cyan-300 exa-glow-cyan'
                    : 'exa-card text-slate-600 dark:text-slate-300 hover:border-cyan-500/40'
                }`}
              >
                <span className="text-base leading-none">{rem.icon || '🎛️'}</span>
                <span>{rem.name}</span>
                {rem.state?.power && (
                  <span
                    className={`px-1.5 py-0.5 rounded-full text-[9px] font-mono font-bold ${
                      rem.state.power === 'ON'
                        ? 'bg-emerald-500 text-slate-950'
                        : 'bg-slate-400/25 text-slate-500 dark:text-slate-400'
                    }`}
                  >
                    {rem.state.power}
                  </span>
                )}
              </button>
            );
          })}
        </div>
      )}

      {/* Remote list column (hidden in Focus Mode) */}
      {!focusMode && (
      <section className="exa-card p-4 flex flex-col gap-3">
        <div className="flex items-center justify-between">
          <h2 className="text-sm font-bold uppercase tracking-wider text-slate-500 dark:text-slate-400">
            Remotes
          </h2>
          <Button label="Baru" icon="pi pi-plus" size="small" onClick={() => openRemoteModal(null)} />
        </div>

        <div className="flex flex-col gap-2">
          {remotes.map((rem) => {
            const active = rem.id === selectedRemoteId;
            const total = rem.buttons.length;
            const ready = rem.buttons.filter((b) => {
              const mode = getEffectiveSignalMode(rem, b);
              if (mode === 'protocol') {
                return true;
              }
              if (mode === 'per_state') {
                return getRecordedSlotsForButton(rem, b).length > 0;
              }
              return b.kind === 'ir' || b.kind === 'rf' ? Boolean(b.code) : b.kind === 'dp' ? Boolean(b.dp_id) : b.steps.length > 0;
            }).length;
            return (
              <button
                key={rem.id}
                type="button"
                onClick={() => setSelectedRemoteId(rem.id)}
                className={`text-left w-full p-3 rounded-xl border transition-all flex items-center justify-between gap-2 cursor-pointer ${
                  active
                    ? 'border-cyan-500/60 bg-cyan-500/10 exa-glow-cyan'
                    : 'border-slate-200 dark:border-slate-800 hover:border-cyan-500/35'
                }`}
              >
                <div className="flex items-center gap-2.5 min-w-0">
                  <span className="text-xl shrink-0">{rem.icon || '🎛️'}</span>
                  <div className="min-w-0">
                    <p className="font-bold text-sm truncate">{rem.name}</p>
                    <p className="text-[11px] text-slate-500 dark:text-slate-400 truncate">
                      {rem.state?.power ? `${rem.state.power} · ` : ''}
                      {rem.state?.mode || rem.state?.last_label || `${ready}/${total} tombol siap`}
                    </p>
                  </div>
                </div>
                <span className="exa-mono text-[11px] px-2 py-0.5 rounded-full bg-slate-200/70 dark:bg-slate-800 text-slate-600 dark:text-slate-300 shrink-0">
                  {ready}/{total}
                </span>
              </button>
            );
          })}
        </div>

        <div className="flex gap-2 pt-3 border-t border-slate-200 dark:border-slate-800">
          <Button label="Ekspor" icon="pi pi-download" size="small" text onClick={handleExport} className="flex-1" />
          <Button
            label="Impor"
            icon="pi pi-upload"
            size="small"
            text
            onClick={() => importRef.current?.click()}
            className="flex-1"
          />
          <input
            ref={importRef}
            type="file"
            accept="application/json"
            hidden
            onChange={(e) => {
              void handleImport(e.target.files?.[0]);
              e.target.value = '';
            }}
          />
        </div>
      </section>
      )}

      {/* Main remote canvas */}
      <section className="flex flex-col gap-5 min-w-0">
        {(!targetDevice || !targetDevice.has_key) && (
          <div className="exa-card p-4 border-amber-500/45 bg-amber-500/10 flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-start gap-3">
              <i className="pi pi-exclamation-triangle text-amber-500 text-lg mt-0.5 shrink-0" />
              <div>
                <p className="text-sm font-bold">
                  {targetDevice ? `Local Key belum diisi untuk ${targetDevice.name}` : 'Belum ada perangkat Tuya terdaftar'}
                </p>
                <p className="text-xs text-slate-600 dark:text-slate-300 mt-0.5">
                  Isi 16 karakter <code>local_key</code> manual atau tarik 1x dari Tuya Cloud agar bisa kontrol &amp; rekam IR/RF secara lokal.
                </p>
              </div>
            </div>
            <Button
              label="Isi / Tarik Local Key"
              icon="pi pi-key"
              size="small"
              severity="warning"
              onClick={() => {
                setFocusMode(false);
                navigate('/devices?setup=key');
              }}
            />
          </div>
        )}

        {!activeRemote ? (
          <div className="exa-card p-12 text-center flex flex-col items-center gap-3">
            <span className="text-5xl">🎛️</span>
            <h2 className="text-xl font-bold">Belum ada remote custom</h2>
            <p className="text-sm text-slate-500 dark:text-slate-400 max-w-sm">
              Buat remote baru untuk kipas, lampu, TV, saklar RF 433/315MHz, atau Smart AC Midea.
            </p>
            <Button label="Buat Remote Pertama" icon="pi pi-plus" onClick={() => openRemoteModal(null)} />
          </div>
        ) : (
          <div className={`exa-card flex flex-col ${focusMode ? 'p-4 gap-4' : 'p-5 md:p-6 gap-5'}`}>
            {/* Remote Header */}
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="flex items-center gap-3">
                <div className={`${focusMode ? 'w-10 h-10 text-xl' : 'w-12 h-12 text-2xl'} rounded-2xl exa-card-soft flex items-center justify-center shrink-0`}>
                  {activeRemote.icon || '🎛️'}
                </div>
                <div className="min-w-0">
                  <h1 className={`${focusMode ? 'text-lg' : 'text-xl'} font-extrabold tracking-tight truncate`}>{activeRemote.name}</h1>
                  {!focusMode && (
                    <p className="text-xs text-slate-500 dark:text-slate-400">
                      {targetDevice
                        ? `${targetDevice.name} (${targetDevice.ip})`
                        : 'Belum terhubung ke perangkat Tuya'}
                    </p>
                  )}
                </div>
              </div>

              {!focusMode && (
                <div className="flex flex-wrap items-center gap-2">
                  <div className="inline-flex p-1 rounded-xl exa-card-soft">
                    <button
                      type="button"
                      onClick={() => setEditMode(false)}
                      className={`px-3 py-1.5 rounded-lg text-xs font-bold cursor-pointer transition-all ${
                        !editMode ? 'bg-cyan-500 text-slate-950' : 'text-slate-500 dark:text-slate-400'
                      }`}
                    >
                      Mode Pakai
                    </button>
                    <button
                      type="button"
                      onClick={() => setEditMode(true)}
                      className={`px-3 py-1.5 rounded-lg text-xs font-bold cursor-pointer transition-all ${
                        editMode ? 'bg-cyan-500 text-slate-950' : 'text-slate-500 dark:text-slate-400'
                      }`}
                    >
                      Atur &amp; Rekam
                    </button>
                  </div>
                  <Button
                    label="Fokus"
                    icon="pi pi-mobile"
                    size="small"
                    outlined
                    tooltip="Mode Fokus Remote Only"
                    onClick={() => setFocusMode(true)}
                  />
                  <Button icon="pi pi-cog" size="small" outlined tooltip="Atur Remote" onClick={() => openRemoteModal(activeRemote)} />
                  <Button icon="pi pi-trash" size="small" severity="danger" text tooltip="Hapus Remote" onClick={deleteRemote} />
                </div>
              )}
            </div>

            {/* Modular Drag & Drop Layout Containers */}
            {(() => {
              const layoutOrder = getRemoteLayout(activeRemote);
              const indicators = getTrackedIndicators(activeRemote);
              const sectionMeta: Record<LayoutSection, string> = {
                status: 'Status Real & Indikator',
                ac: 'Smart AC Thermostat',
                buttons: 'Grid Tombol Remote',
                history: 'Riwayat Terakhir',
              };

              return layoutOrder.map((sec, secIdx) => {
                if (sec === 'ac' && !hasAcProtocol(activeRemote)) {
                  return null;
                }
                if (sec === 'history' && (focusMode || !(activeRemote.state?.history || []).length)) {
                  return null;
                }

                const wrapHeader = editMode ? (
                  <div className="flex items-center justify-between gap-2 pb-1 text-[11px] font-bold uppercase tracking-wider text-slate-400">
                    <span className="flex items-center gap-1.5 cursor-grab">
                      <i className="pi pi-bars text-cyan-500" />
                      {sectionMeta[sec]}
                    </span>
                    <div className="flex items-center gap-1">
                      <Button
                        icon="pi pi-arrow-up"
                        size="small"
                        text
                        disabled={secIdx === 0}
                        onClick={() => void moveSection(sec, -1)}
                      />
                      <Button
                        icon="pi pi-arrow-down"
                        size="small"
                        text
                        disabled={secIdx === layoutOrder.length - 1}
                        onClick={() => void moveSection(sec, 1)}
                      />
                    </div>
                  </div>
                ) : null;

                let content = null;
                if (sec === 'status') {
                  const ac = getAcState(activeRemote);
                  content = (
                    <div className="exa-card-soft px-4 py-3 flex flex-col gap-2.5">
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <div className="flex flex-wrap items-center gap-2">
                          <Tag
                            value={`Power: ${activeRemote.state?.power || 'OFF'}`}
                            severity={activeRemote.state?.power === 'ON' ? 'success' : 'secondary'}
                          />
                          {hasAcProtocol(activeRemote) && (
                            <Tag
                              value={`${ac.temp}°C • ${ac.mode.toUpperCase()} • Fan ${ac.fan}`}
                              severity="info"
                            />
                          )}
                          <span className="text-xs text-slate-500 dark:text-slate-400">
                            {activeRemote.state?.last_label
                              ? `Terakhir: ${activeRemote.state.last_icon ? `${activeRemote.state.last_icon} ` : ''}${activeRemote.state.last_label} • ${formatTime(activeRemote.state.updated_at)}${activeRemote.state.source === 'sync' ? ' (Sync)' : ''}`
                              : 'Belum ada aksi'}
                          </span>
                        </div>
                        <Button label="Sync UI" icon="pi pi-sync" size="small" text onClick={openSync} />
                      </div>

                      {indicators.length > 0 && (
                        <div className="flex flex-wrap gap-2 pt-2 border-t border-slate-200/70 dark:border-slate-700/60">
                          {indicators.map((ind) => {
                            const dot = ind.key === 'color' ? colorDotHex(ind.value) : null;
                            const isActive =
                              ind.type === 'toggle'
                                ? ind.value.toUpperCase() === 'ON' || ind.value.toLowerCase() === 'play'
                                : Boolean(ind.value && ind.value.toUpperCase() !== 'OFF');
                            return (
                              <button
                                key={ind.key}
                                type="button"
                                onClick={openSync}
                                className={`inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full text-xs font-semibold border cursor-pointer transition ${
                                  isActive
                                    ? 'bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border-emerald-500/40'
                                    : 'exa-card text-slate-500 dark:text-slate-400 border-slate-300 dark:border-slate-700'
                                }`}
                              >
                                {dot && (
                                  <span
                                    className="w-2.5 h-2.5 rounded-full border border-white/40"
                                    style={{ backgroundColor: dot }}
                                  />
                                )}
                                {!dot && ind.icon && <span>{ind.icon}</span>}
                                <span>{ind.label}:</span>
                                <span className="exa-mono font-bold">
                                  {ind.value || ind.defaultValue || '-'}
                                  {ind.value && ind.unit ? ind.unit : ''}
                                </span>
                              </button>
                            );
                          })}
                        </div>
                      )}
                    </div>
                  );
                } else if (sec === 'ac') {
                  const ac = getAcState(activeRemote);
                  const isOn = activeRemote.state?.power === 'ON';
                  content = (
                    <div
                      className={`rounded-2xl p-5 border flex flex-col gap-4 transition-all ${
                        isOn
                          ? 'border-emerald-500/45 bg-gradient-to-br from-emerald-500/10 via-cyan-500/5 to-transparent exa-glow-emerald'
                          : 'border-slate-200 dark:border-slate-800 exa-card-soft'
                      }`}
                    >
                      <div className="flex flex-wrap items-center justify-between gap-4">
                        <div className="flex items-center gap-4">
                          <button
                            type="button"
                            disabled={acBusy}
                            onClick={() => handleSendAc({ power: true, mode: ac.mode === 'fan' ? 'cool' : ac.mode, temp: Math.max(protoTempMin, ac.temp - 1) })}
                            className="w-12 h-12 rounded-xl exa-card font-extrabold text-2xl hover:border-cyan-500 cursor-pointer transition active:scale-95"
                            aria-label="Turunkan suhu"
                          >
                            −
                          </button>
                          <div className="text-center min-w-[110px]">
                            <div className="exa-mono text-4xl font-extrabold tracking-tight leading-none">
                              {ac.mode === 'fan' ? 'FAN' : `${ac.temp}°C`}
                            </div>
                            <p className="text-xs font-semibold text-slate-500 dark:text-slate-400 mt-1 capitalize">
                              {ac.mode} • {ac.fan} fan
                            </p>
                          </div>
                          <button
                            type="button"
                            disabled={acBusy}
                            onClick={() => handleSendAc({ power: true, mode: ac.mode === 'fan' ? 'cool' : ac.mode, temp: Math.min(protoTempMax, ac.temp + 1) })}
                            className="w-12 h-12 rounded-xl exa-card font-extrabold text-2xl hover:border-cyan-500 cursor-pointer transition active:scale-95"
                            aria-label="Naikkan suhu"
                          >
                            +
                          </button>
                        </div>

                        <div className="flex flex-wrap gap-2">
                          <Button
                            label="ON"
                            icon="pi pi-power-off"
                            severity="success"
                            loading={acBusy}
                            onClick={() => handleSendAc({ power: true })}
                          />
                          <Button
                            label="OFF"
                            icon="pi pi-power-off"
                            severity="danger"
                            outlined
                            loading={acBusy}
                            onClick={() => handleSendAc({ power: false })}
                          />
                        </div>
                      </div>

                      <div className="flex flex-wrap items-center gap-x-6 gap-y-2.5 pt-2 border-t border-slate-200/70 dark:border-slate-800/80">
                        <div className="flex items-center gap-2 flex-wrap">
                          <span className="text-[11px] font-bold uppercase tracking-wider text-slate-500 dark:text-slate-400">
                            Mode
                          </span>
                          {(['cool', 'auto', 'dry', 'fan'] as const).map((m) => (
                            <button
                              key={m}
                              type="button"
                              onClick={() => handleSendAc({ power: true, mode: m })}
                              className={`px-3 py-1 rounded-full text-xs font-bold border capitalize cursor-pointer transition ${
                                ac.mode === m
                                  ? 'bg-cyan-500 text-slate-950 border-cyan-400'
                                  : 'border-slate-300 dark:border-slate-700 hover:border-cyan-500/60'
                              }`}
                            >
                              {m}
                            </button>
                          ))}
                        </div>

                        <div className="flex items-center gap-2 flex-wrap">
                          <span className="text-[11px] font-bold uppercase tracking-wider text-slate-500 dark:text-slate-400">
                            Fan
                          </span>
                          {(['auto', 'low', 'med', 'high'] as const).map((f) => (
                            <button
                              key={f}
                              type="button"
                              onClick={() => handleSendAc({ power: true, fan: f })}
                              className={`px-3 py-1 rounded-full text-xs font-bold border capitalize cursor-pointer transition ${
                                ac.fan === f
                                  ? 'bg-emerald-500 text-slate-950 border-emerald-400'
                                  : 'border-slate-300 dark:border-slate-700 hover:border-emerald-500/60'
                              }`}
                            >
                              {f}
                            </button>
                          ))}
                        </div>
                      </div>
                    </div>
                  );
                } else if (sec === 'buttons') {
                  content = (
                    <div
                      className="grid gap-3"
                      style={{ gridTemplateColumns: `repeat(${activeRemote.columns || 3}, minmax(0, 1fr))` }}
                    >
                      {activeRemote.buttons.map((b) => {
                        const isSignal = b.kind === 'ir' || b.kind === 'rf';
                        const sigMode = getEffectiveSignalMode(activeRemote, b);
                        const slotCount = getRecordedSlotsForButton(activeRemote, b).length;
                        const isReady =
                          sigMode === 'protocol' ||
                          (sigMode === 'per_state'
                            ? slotCount > 0
                            : isSignal
                              ? Boolean(b.code)
                              : b.kind === 'dp'
                                ? Boolean(b.dp_id)
                                : b.steps.length > 0);
                        const isLast = Boolean(activeRemote.state?.last_button_id && b.id === activeRemote.state.last_button_id);
                        const badge = getButtonBadgeValue(activeRemote, b);
                        const guard = getButtonDisabledReason(activeRemote, b);
                        const isBlocked = !editMode && guard.disabled;
                        const spanClass = b.span === 2 ? 'col-span-2' : '';
                        return (
                          <div
                            key={b.id}
                            draggable={editMode}
                            onDragStart={() => setDragBtnId(b.id)}
                            onDragOver={(e) => {
                              if (editMode) {
                                e.preventDefault();
                              }
                            }}
                            onDrop={(e) => {
                              e.preventDefault();
                              e.stopPropagation();
                              void handleDropButton(b.id);
                            }}
                            className={`flex flex-col gap-1.5 ${spanClass} ${dragBtnId === b.id ? 'opacity-50' : ''}`}
                          >
                            <button
                              type="button"
                              disabled={isBlocked}
                              title={isBlocked ? guard.reason : undefined}
                              onClick={() => handlePress(b)}
                              className={`relative rounded-2xl border p-3.5 ${badge ? 'pt-6' : ''} ${focusMode ? 'min-h-[96px]' : 'min-h-[92px]'} flex flex-col items-center justify-center gap-1 transition-all ${COLOR_STYLES[b.color || 'default']} ${
                                !isReady ? 'border-dashed opacity-75' : ''
                              } ${isBlocked ? 'opacity-45 grayscale-[30%] cursor-not-allowed' : 'cursor-pointer active:scale-95'} ${!isBlocked && isLast ? 'ring-2 ring-cyan-400' : ''} ${firingBtnId === b.id ? 'scale-95 ring-2 ring-emerald-400' : ''} ${!isBlocked && badge?.active ? 'shadow-[0_0_0_1px_rgba(16,185,129,0.55)]' : ''}`}
                            >
                              {badge && (
                                <span
                                  className={`absolute top-2 right-2 px-1.5 py-0.5 rounded-full text-[9px] font-mono font-bold uppercase ${
                                    badge.active
                                      ? 'bg-emerald-500 text-slate-950'
                                      : 'bg-slate-900/20 dark:bg-white/10 text-slate-600 dark:text-slate-300'
                                  }`}
                                >
                                  {badge.text}
                                </span>
                              )}
                              {b.icon && <span className="text-xl leading-none">{b.icon}</span>}
                              <span className="text-sm font-bold leading-tight text-center">{b.label}</span>
                              {isBlocked ? (
                                <span className="exa-mono text-[9px] font-bold text-amber-600 dark:text-amber-300 text-center leading-tight">
                                  {guard.badgeText}
                                </span>
                              ) : editMode && !b.require_state_always && b.require_state_key ? (
                                <span className="exa-mono text-[9px] font-bold text-amber-600 dark:text-amber-300 text-center leading-tight">
                                  if {b.require_state_key}={b.require_state_value || 'ON'}
                                </span>
                              ) : (!focusMode || !isReady) ? (
                                <span className="exa-mono text-[10px] opacity-70">
                                  {sigMode === 'protocol'
                                    ? `Protokol ${activeRemote.ac_protocol.toUpperCase()}`
                                    : sigMode === 'per_state'
                                    ? slotCount > 0
                                      ? b.state_type === 'cycle' && (b.state_options || []).length > 0
                                        ? `Per-State (${slotCount}/${(b.state_options || []).length} slot)`
                                        : `Per-State (${slotCount} slot)`
                                      : 'Slot belum'
                                    : b.kind === 'rf'
                                    ? b.code
                                      ? `RF${b.rf_freq !== '0' ? ` ${b.rf_freq}` : ''}`
                                      : 'RF belum'
                                    : b.kind === 'ir'
                                    ? b.code
                                      ? b.repeat > 1
                                        ? `IR ×${b.repeat}`
                                        : 'IR siap'
                                      : 'IR belum'
                                    : b.kind === 'dp'
                                    ? `DP ${b.dp_id}`
                                    : `Macro (${b.steps.length})`}
                                </span>
                              ) : null}
                            </button>

                            {editMode && (
                              <div className="flex gap-1">
                                {isSignal && (
                                  <Button
                                    label={b.kind === 'rf' ? 'RF' : 'IR'}
                                    icon="pi pi-circle-fill"
                                    size="small"
                                    className="flex-1 text-xs py-1"
                                    onClick={() => openLearn(b)}
                                  />
                                )}
                                <Button icon="pi pi-pencil" size="small" outlined className="py-1" onClick={() => openBtnModal(b)} />
                                <Button icon="pi pi-times" size="small" severity="danger" text className="py-1" onClick={() => removeBtn(b)} />
                              </div>
                            )}
                          </div>
                        );
                      })}
                    </div>
                  );
                } else if (sec === 'history') {
                  content = (
                    <div className="exa-card-soft p-3.5 flex flex-col gap-2">
                      <p className="text-xs font-bold uppercase tracking-wider text-slate-500">Riwayat Terakhir</p>
                      <div className="flex flex-wrap gap-2">
                        {(activeRemote.state?.history || []).slice(0, 8).map((h) => (
                          <span
                            key={`${h.at}-${h.label}-${h.source}`}
                            className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg exa-card text-[11px] exa-mono"
                          >
                            {h.icon && <span>{h.icon}</span>}
                            <span>{h.label}</span>
                            {h.source === 'sync' && <span className="text-amber-500">[sync]</span>}
                            <span className="text-slate-400">{formatTime(h.at)}</span>
                          </span>
                        ))}
                      </div>
                    </div>
                  );
                }

                return (
                  <div
                    key={sec}
                    draggable={editMode}
                    onDragStart={() => setDragSection(sec)}
                    onDragOver={(e) => {
                      if (editMode) {
                        e.preventDefault();
                      }
                    }}
                    onDrop={(e) => {
                      e.preventDefault();
                      void handleDropSection(sec);
                    }}
                    className={`flex flex-col gap-1.5 rounded-2xl transition-all ${
                      editMode ? 'p-2 border border-dashed border-cyan-500/35 bg-cyan-500/[0.03]' : ''
                    } ${dragSection === sec ? 'opacity-50' : ''}`}
                  >
                    {wrapHeader}
                    {content}
                  </div>
                );
              });
            })()}

            {editMode && (
              <div className="pt-4 border-t border-slate-200 dark:border-slate-800 flex flex-wrap items-center justify-between gap-2">
                <Button label="Tambah Tombol" icon="pi pi-plus" size="small" onClick={() => openBtnModal(null)} />
                <div className="flex items-center gap-2 text-xs text-slate-500">
                  <span>Kolom:</span>
                  <Dropdown
                    value={activeRemote.columns}
                    options={[1, 2, 3, 4, 5, 6].map((n) => ({ label: `${n}`, value: n }))}
                    onChange={async (e) => {
                      await homeApi.updateRemote(activeRemote.id, { columns: e.value });
                      await fetchState();
                    }}
                  />
                </div>
              </div>
            )}
          </div>
        )}
      </section>

      {/* Dialog: Remote Create / Edit */}
      <Dialog
        header={editingRemote ? 'Edit Remote' : 'Remote Baru'}
        visible={showRemoteDlg}
        onHide={() => setShowRemoteDlg(false)}
        className="w-full max-w-lg"
      >
        <form onSubmit={saveRemote} className="flex flex-col gap-3">
          <div className="flex flex-col gap-1">
            <label className="text-xs font-bold">Nama Remote</label>
            <InputText value={remName} onChange={(e) => setRemName(e.target.value)} required placeholder="Misal: AC Kamar / Saklar RF" />
          </div>
          <div className="grid grid-cols-2 gap-3">
            <div className="flex flex-col gap-1">
              <label className="text-xs font-bold">Ikon (Emoji)</label>
              <InputText value={remIcon} onChange={(e) => setRemIcon(e.target.value)} />
            </div>
            <div className="flex flex-col gap-1">
              <label className="text-xs font-bold">Kolom</label>
              <Dropdown value={remCols} options={[1, 2, 3, 4, 5, 6].map((n) => ({ label: `${n} kolom`, value: n }))} onChange={(e) => setRemCols(e.value)} />
            </div>
          </div>
          <div className="flex flex-col gap-1">
            <label className="text-xs font-bold">Perangkat Tuya Pengirim</label>
            <Dropdown
              value={remDevId}
              options={remoteDeviceOptions}
              onChange={(e) => setRemDevId(e.value)}
              placeholder="Pilih perangkat Tuya..."
            />
            {remDevId && !devices.some((d) => d.id === remDevId) && (
              <p className="text-[11px] text-amber-600 dark:text-amber-300">
                ID perangkat dari backup tidak ada di daftar lokal. Pilih perangkat Tuya aktif supaya remote bisa mengirim sinyal.
              </p>
            )}
          </div>
          <div className="flex flex-col gap-1">
            <label className="text-xs font-bold">Protokol AC (Opsional — Auto-Generate)</label>
            <Dropdown
              value={remAcProto}
              options={[
                { label: 'Universal (Pure / Per-State Slot)', value: '' },
                ...acProtocols.map((p) => ({
                  label: `${p.name} (${p.temp_min}°C–${p.temp_max}°C)`,
                  value: p.id,
                })),
              ]}
              onChange={(e) => setRemAcProto(e.value)}
            />
            <p className="text-[11px] text-slate-500 dark:text-slate-400">
              {remAcProto
                ? `Mode Protokol ${remAcProto.toUpperCase()}: tombol Power / Suhu / Mode / Fan otomatis men-generate sinyal AC sesuai state terakhir. Tombol Swing / LED / AI tetap memakai kode IR rekaman (Pure).`
                : 'Mode Universal: semua tombol memakai kode rekaman Pure atau Slot Per-State tanpa generator protokol otomatis.'}
            </p>
          </div>
          {!editingRemote && (
            <div className="flex flex-col gap-1">
              <label className="text-xs font-bold">Template Awal</label>
              <Dropdown
                value={remTemplate}
                options={templates.map((t) => ({ label: `${t.icon} ${t.label} (${t.button_count} tombol)`, value: t.key }))}
                onChange={(e) => {
                  const nextTpl = String(e.value || '');
                  setRemTemplate(nextTpl);
                  setRemAcProto(nextTpl === 'ac' ? 'midea' : '');
                }}
              />
            </div>
          )}
          <div className="flex flex-col gap-1">
            <label className="text-xs font-bold">Catatan</label>
            <InputText value={remNotes} onChange={(e) => setRemNotes(e.target.value)} placeholder="Opsional" />
          </div>
          <div className="flex justify-end gap-2 pt-2">
            <Button type="button" label="Batal" text onClick={() => setShowRemoteDlg(false)} />
            <Button type="submit" label="Simpan" icon="pi pi-check" />
          </div>
        </form>
      </Dialog>

      {/* Dialog: Button Create / Edit */}
      <Dialog
        header={editingBtn ? `Edit Tombol: ${editingBtn.label}` : 'Tambah Tombol'}
        visible={showBtnDlg}
        onHide={() => setShowBtnDlg(false)}
        className="w-full max-w-lg"
      >
        <form onSubmit={saveBtn} className="flex flex-col gap-3">
          <div className="grid grid-cols-2 gap-3">
            <div className="flex flex-col gap-1">
              <label className="text-xs font-bold">Label</label>
              <InputText value={btnLabel} onChange={(e) => setBtnLabel(e.target.value)} required />
            </div>
            <div className="flex flex-col gap-1">
              <label className="text-xs font-bold">Ikon / Simbol</label>
              <InputText value={btnIcon} onChange={(e) => setBtnIcon(e.target.value)} />
            </div>
          </div>
          <div className="grid grid-cols-2 gap-3">
            <div className="flex flex-col gap-1">
              <label className="text-xs font-bold">Warna</label>
              <Dropdown
                value={btnColor}
                options={['default', 'red', 'green', 'blue', 'amber', 'purple'].map((c) => ({ label: c, value: c }))}
                onChange={(e) => setBtnColor(e.value)}
              />
            </div>
            <div className="flex flex-col gap-1">
              <label className="text-xs font-bold">Tipe</label>
              <Dropdown
                value={btnKind}
                options={[
                  { label: 'IR (Infrared)', value: 'ir' },
                  { label: 'RF (433/315MHz)', value: 'rf' },
                  { label: 'Tuya DP', value: 'dp' },
                  ...(btnKind === 'macro' ? [{ label: 'Macro (Urutan Langkah)', value: 'macro' }] : []),
                ]}
                onChange={(e) => setBtnKind(e.value)}
              />
            </div>
          </div>
          {(btnKind === 'ir' || btnKind === 'rf') && (
            <>
              <div className="flex flex-col gap-1">
                <label className="text-xs font-bold">Mode Sinyal Tombol</label>
                <Dropdown
                  value={btnSignalMode}
                  options={[
                    { label: `Otomatis (saat ini: ${resolvedBtnModeLabel})`, value: '' },
                    { label: 'Pure — 1 Kode Tetap', value: 'pure' },
                    { label: 'Per-State — Kode per Nilai', value: 'per_state' },
                    {
                      label: activeRemote && hasAcProtocol(activeRemote)
                        ? `Protocol Engine (${activeRemote.ac_protocol.toUpperCase()})`
                        : 'Protocol Engine (aktifkan Protokol AC dulu)',
                      value: 'protocol',
                      disabled: !(activeRemote && hasAcProtocol(activeRemote)),
                    },
                  ]}
                  onChange={(e) => setBtnSignalMode(e.value)}
                />
                {activeRemote && (
                  <p className="text-[11px] text-slate-500 dark:text-slate-400">
                    {getSignalModeDescription(btnSignalMode, activeRemote, {
                      kind: btnKind,
                      state_key: btnStateKey,
                      state_power: btnStatePower,
                      state_type: btnStateType,
                    })}
                  </p>
                )}
              </div>
              {btnSignalMode === 'pure' || (btnSignalMode === '' && resolvedBtnModePreview === 'pure') ? (
                <div className="flex flex-col gap-1">
                  <label className="text-xs font-bold">Kode Base64 (Mode Pure)</label>
                  <InputTextarea rows={3} value={btnCode} onChange={(e) => setBtnCode(e.target.value)} className="exa-mono text-xs" />
                </div>
              ) : (
                <p className="text-[11px] text-slate-500 dark:text-slate-400">
                  Kode Base64 tunggal tidak dipakai di mode {btnSignalMode === 'per_state' || resolvedBtnModePreview === 'per_state' ? 'Per-State (kelola via tombol Rekam → Slot Per-State)' : `Protokol ${(activeRemote?.ac_protocol || '').toUpperCase()} (digenerate otomatis)`}.
                </p>
              )}
              {btnKind === 'ir' ? (
                <div className="flex flex-col gap-1">
                  <label className="text-xs font-bold">Repeat</label>
                  <InputNumber value={btnRepeat} onValueChange={(e) => setBtnRepeat(e.value || 1)} min={1} max={10} />
                </div>
              ) : (
                <div className="grid grid-cols-2 gap-3">
                  <div className="flex flex-col gap-1">
                    <label className="text-xs font-bold">Frekuensi RF</label>
                    <Dropdown
                      value={btnRfFreq}
                      options={[
                        { label: 'Auto Detect', value: '0' },
                        { label: '433 MHz', value: '433' },
                        { label: '433.92 MHz', value: '433.92' },
                        { label: '315 MHz', value: '315' },
                      ]}
                      onChange={(e) => setBtnRfFreq(e.value)}
                    />
                  </div>
                  <div className="flex flex-col gap-1">
                    <label className="text-xs font-bold">Times</label>
                    <InputNumber value={btnRfTimes} onValueChange={(e) => setBtnRfTimes(e.value || 6)} min={1} max={20} />
                  </div>
                </div>
              )}
            </>
          )}
          {btnKind === 'dp' && (
            <div className="grid grid-cols-2 gap-3">
              <div className="flex flex-col gap-1">
                <label className="text-xs font-bold">DP ID</label>
                <InputText value={btnDpId} onChange={(e) => setBtnDpId(e.target.value)} />
              </div>
              <div className="flex flex-col gap-1">
                <label className="text-xs font-bold">DP Value</label>
                <InputText value={btnDpVal} onChange={(e) => setBtnDpVal(e.target.value)} />
              </div>
            </div>
          )}
          <div className="grid grid-cols-2 gap-3">
            <div className="flex flex-col gap-1">
              <label className="text-xs font-bold">Lebar Tombol</label>
              <Dropdown
                value={btnSpan}
                options={[
                  { label: 'Normal (1 kolom)', value: 1 },
                  { label: 'Lebar (2 kolom)', value: 2 },
                ]}
                onChange={(e) => setBtnSpan(e.value)}
              />
            </div>
            <div className="flex flex-col gap-1">
              <label className="text-xs font-bold">Template Status Cepat</label>
              <Dropdown
                value={btnPresetKey}
                placeholder="Kustom (sesuai di bawah)"
                options={BUTTON_STATE_PRESETS.map((p) => ({ label: p.label, value: p.key }))}
                onChange={(e) => applyPreset(e.value)}
              />
              <p className="text-[11px] text-slate-500 dark:text-slate-400">
                Opsional — memilih preset mengisi otomatis Tipe Status &amp; State Key di bawah.
              </p>
            </div>
          </div>

          <div className="exa-card-soft p-3 flex flex-col gap-3">
            <p className="text-xs font-bold uppercase tracking-wider text-cyan-600 dark:text-cyan-400">
              Tracking Status Real Tombol
            </p>
            <div className="grid grid-cols-2 gap-3">
              <div className="flex flex-col gap-1">
                <label className="text-xs font-bold">Tipe Status</label>
                <Dropdown
                  value={btnStateType}
                  options={[
                    { label: 'Tanpa status (none)', value: 'none' },
                    { label: 'Toggle ON / OFF', value: 'toggle' },
                    { label: 'Set Nilai Tetap (value)', value: 'value' },
                    { label: 'Putar Pilihan (cycle)', value: 'cycle' },
                    { label: 'Angka ± Step (step)', value: 'step' },
                  ]}
                  onChange={(e) => setBtnStateType(e.value)}
                />
                <p className="text-[11px] text-slate-500 dark:text-slate-400">
                  Menentukan bagaimana nilai badge tombol berubah tiap ditekan.
                </p>
              </div>
              <div className="flex flex-col gap-1">
                <label className="text-xs font-bold">State Key (grup)</label>
                <InputText
                  value={btnStateKey}
                  onChange={(e) => {
                    const nextKey = e.target.value;
                    setBtnStateKey(nextKey);
                    const norm = nextKey.trim().toLowerCase();
                    if (norm && norm !== 'power' && btnStatePower === 'TOGGLE') {
                      setBtnStatePower('');
                    }
                    if (!editingBtn && !btnResetTouched) {
                      setBtnResetOnPowerOff(isVolatileKey(nextKey));
                    }
                  }}
                  placeholder="ai / led / color / temp"
                  className="exa-mono text-xs"
                />
              </div>
            </div>

            {btnStateType !== 'none' && (
              <div className="grid grid-cols-2 gap-3">
                <div className="flex flex-col gap-1">
                  <label className="text-xs font-bold">Label Indikator</label>
                  <InputText value={btnStateLabel} onChange={(e) => setBtnStateLabel(e.target.value)} placeholder="AI / LED / Warna" />
                </div>
                <div className="flex flex-col gap-1">
                  <label className="text-xs font-bold">Nilai Default</label>
                  <InputText value={btnStateDefault} onChange={(e) => setBtnStateDefault(e.target.value)} placeholder="OFF / ON / Warm / 25" />
                </div>
              </div>
            )}

            {btnStateType === 'value' && (
              <div className="flex flex-col gap-1">
                <label className="text-xs font-bold">Nilai Saat Ditekan</label>
                <InputText value={btnStateValue} onChange={(e) => setBtnStateValue(e.target.value)} placeholder="Merah / Cool / Terbuka" />
              </div>
            )}

            {btnStateType === 'cycle' && (
              <div className="flex flex-col gap-1">
                <label className="text-xs font-bold">Daftar Pilihan (pisahkan koma)</label>
                <InputText value={btnStateOptions} onChange={(e) => setBtnStateOptions(e.target.value)} placeholder="Auto, Low, Med, High" />
              </div>
            )}

            {btnStateType === 'step' && (
              <div className="grid grid-cols-4 gap-2">
                <div className="flex flex-col gap-1">
                  <label className="text-[11px] font-bold">Min</label>
                  <InputNumber value={btnStateMin} onValueChange={(e) => setBtnStateMin(e.value ?? 0)} />
                </div>
                <div className="flex flex-col gap-1">
                  <label className="text-[11px] font-bold">Max</label>
                  <InputNumber value={btnStateMax} onValueChange={(e) => setBtnStateMax(e.value ?? 100)} />
                </div>
                <div className="flex flex-col gap-1">
                  <label className="text-[11px] font-bold">Step</label>
                  <InputNumber value={btnStateStep} onValueChange={(e) => setBtnStateStep(e.value ?? 1)} />
                </div>
                <div className="flex flex-col gap-1">
                  <label className="text-[11px] font-bold">Unit</label>
                  <InputText value={btnStateUnit} onChange={(e) => setBtnStateUnit(e.target.value)} placeholder="°C / %" />
                </div>
              </div>
            )}

            <div className="grid grid-cols-2 gap-3 pt-1 border-t border-slate-200/60 dark:border-slate-700/60">
              <div className="flex flex-col gap-1">
                <label className="text-xs font-bold">Update Power</label>
                <Dropdown
                  value={btnIsNonPowerKey && btnStatePower === 'TOGGLE' ? '' : btnStatePower}
                  options={[
                    { label: 'Jangan ubah', value: '' },
                    { label: 'Set ON', value: 'ON' },
                    { label: 'Set OFF', value: 'OFF' },
                    ...(!btnIsNonPowerKey ? [{ label: 'Toggle', value: 'TOGGLE' }] : []),
                  ]}
                  onChange={(e) => setBtnStatePower(e.value)}
                />
                <p className="text-[11px] text-slate-500 dark:text-slate-400">
                  {btnIsNonPowerKey
                    ? 'Hanya tombol Power utama yang boleh Toggle Power (mencegah tombol seperti AI mematikan AC).'
                    : 'Opsional — ikut mengubah status Power utama saat tombol ditekan.'}
                </p>
              </div>
              <div className="flex flex-col gap-1">
                <label className="text-xs font-bold">Label Mode</label>
                <InputText value={btnStateMode} onChange={(e) => setBtnStateMode(e.target.value)} placeholder="Speed 2 / 24°C" />
              </div>
            </div>

            {btnStateType !== 'none' && btnStateKey.trim().toLowerCase() !== 'power' && (
              <div className="flex items-center justify-between gap-3 pt-2 border-t border-slate-200/60 dark:border-slate-700/60">
                <div className="min-w-0">
                  <p className="text-xs font-bold">Reset ke Default saat Power OFF</p>
                  <p className="text-[11px] text-slate-500 dark:text-slate-400">
                    Cocok untuk fitur seperti AI, Sleep, Turbo, Eco, atau Timer yang mati otomatis saat perangkat dimatikan.
                  </p>
                </div>
                <InputSwitch
                  checked={btnResetOnPowerOff}
                  onChange={(e) => {
                    setBtnResetTouched(true);
                    setBtnResetOnPowerOff(Boolean(e.value));
                  }}
                />
              </div>
            )}

            <div className="pt-2 border-t border-slate-200/60 dark:border-slate-700/60 flex flex-col gap-2.5">
              <p className="text-xs font-bold uppercase tracking-wider text-amber-600 dark:text-amber-400">
                Kondisi Aktif Tombol (Disable jika tidak cocok)
              </p>
              <div className="flex flex-col gap-1">
                <label className="text-xs font-bold">Mode Guard</label>
                <Dropdown
                  value={btnGuardMode}
                  options={[
                    {
                      label: remoteHasPowerBtn
                        ? 'Otomatis: Ikut Power = ON'
                        : 'Otomatis (tanpa syarat — belum ada tombol Power)',
                      value: 'auto',
                    },
                    { label: 'Selalu Aktif (Tanpa Syarat)', value: 'always' },
                    { label: 'Kondisi Khusus (If State == Nilai)', value: 'custom' },
                  ]}
                  onChange={(e) => setBtnGuardMode(e.value)}
                />
                <p className="text-[11px] text-slate-500 dark:text-slate-400">
                  Mencegah tombol ditekan saat perangkat belum dalam kondisi yang sesuai (otomatis disabled).
                </p>
              </div>
              {btnGuardMode === 'custom' && activeRemote && (
                <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
                  <div className="flex flex-col gap-1">
                    <label className="text-xs font-bold">State Key Syarat</label>
                    <Dropdown
                      value={btnReqKey}
                      editable
                      options={getRemoteStateKeys(activeRemote).map((k) => ({
                        label: `${k.label} (${k.key})`,
                        value: k.key,
                      }))}
                      onChange={(e) => setBtnReqKey(String(e.value || ''))}
                      placeholder="power / ai / led"
                    />
                  </div>
                  <div className="flex flex-col gap-1">
                    <label className="text-xs font-bold">Harus Bernilai</label>
                    <div className="flex gap-1.5">
                      <button
                        type="button"
                        onClick={() => setBtnReqVal('ON')}
                        className={`px-2.5 py-1.5 rounded-lg text-xs font-mono font-bold border cursor-pointer ${
                          btnReqVal.toUpperCase() === 'ON'
                            ? 'bg-emerald-500 text-slate-950 border-emerald-400'
                            : 'border-slate-300 dark:border-slate-700'
                        }`}
                      >
                        ON
                      </button>
                      <button
                        type="button"
                        onClick={() => setBtnReqVal('OFF')}
                        className={`px-2.5 py-1.5 rounded-lg text-xs font-mono font-bold border cursor-pointer ${
                          btnReqVal.toUpperCase() === 'OFF'
                            ? 'bg-rose-500 text-white border-rose-400'
                            : 'border-slate-300 dark:border-slate-700'
                        }`}
                      >
                        OFF
                      </button>
                      <InputText
                        value={btnReqVal}
                        onChange={(e) => setBtnReqVal(e.target.value)}
                        placeholder="ON / OFF / Cool"
                        className="flex-1 min-w-0 exa-mono text-xs"
                      />
                    </div>
                  </div>
                </div>
              )}
            </div>
          </div>
          <div className="flex justify-end gap-2 pt-2">
            <Button type="button" label="Batal" text onClick={() => setShowBtnDlg(false)} />
            <Button type="submit" label="Simpan" icon="pi pi-check" />
          </div>
        </form>
      </Dialog>

      {/* Dialog: Manual Sync UI */}
      <Dialog
        header="Sync Status Real (Tanpa Kirim IR)"
        visible={showSyncDlg}
        onHide={() => setShowSyncDlg(false)}
        className="w-full max-w-lg"
      >
        <form onSubmit={saveSync} className="flex flex-col gap-3">
          <div className="grid grid-cols-2 gap-3">
            <div className="flex flex-col gap-1">
              <label className="text-xs font-bold">Power</label>
              <Dropdown
                value={syncPower}
                options={[
                  { label: 'Tidak diset', value: '' },
                  { label: 'ON', value: 'ON' },
                  { label: 'OFF', value: 'OFF' },
                ]}
                onChange={(e) => {
                  const nextPower = e.value;
                  setSyncPower(nextPower);
                  if (nextPower === 'OFF' && activeRemote) {
                    const nextVals = { ...syncValues };
                    for (const ind of getTrackedIndicators(activeRemote)) {
                      if (ind.resetOnPowerOff) {
                        nextVals[ind.key] = ind.defaultValue || 'OFF';
                      }
                    }
                    setSyncValues(nextVals);
                  }
                }}
              />
            </div>
            <div className="flex flex-col gap-1">
              <label className="text-xs font-bold">Mode / Posisi</label>
              <InputText value={syncMode} onChange={(e) => setSyncMode(e.target.value)} placeholder="Cool 25°C / Speed 2" />
              <p className="text-[11px] text-slate-500 dark:text-slate-400">
                Teks ringkas yang tampil di riwayat/status utama remote.
              </p>
            </div>
          </div>

          {activeRemote && hasAcProtocol(activeRemote) && (
            <div className="exa-card-soft p-3 flex flex-col gap-2">
              <p className="text-xs font-bold text-cyan-600 dark:text-cyan-400">
                Koreksi Suhu &amp; Mode AC ({activeRemote.ac_protocol.toUpperCase()})
              </p>
              <div className="grid grid-cols-3 gap-2">
                <div className="flex flex-col gap-1">
                  <label className="text-[11px] font-bold">Suhu (°C)</label>
                  <InputNumber
                    value={syncAc.temp}
                    min={protoTempMin}
                    max={protoTempMax}
                    onValueChange={(e) =>
                      setSyncAc({
                        ...syncAc,
                        temp: Math.min(protoTempMax, Math.max(protoTempMin, e.value || 25)),
                      })
                    }
                  />
                </div>
                <div className="flex flex-col gap-1">
                  <label className="text-[11px] font-bold">Mode</label>
                  <Dropdown
                    value={syncAc.mode}
                    options={['cool', 'auto', 'dry', 'fan', 'heat'].map((m) => ({ label: m.toUpperCase(), value: m }))}
                    onChange={(e) => setSyncAc({ ...syncAc, mode: e.value })}
                  />
                </div>
                <div className="flex flex-col gap-1">
                  <label className="text-[11px] font-bold">Fan</label>
                  <Dropdown
                    value={syncAc.fan}
                    options={['auto', 'low', 'med', 'high'].map((f) => ({ label: f.toUpperCase(), value: f }))}
                    onChange={(e) => setSyncAc({ ...syncAc, fan: e.value })}
                  />
                </div>
              </div>
            </div>
          )}

          {activeRemote && getTrackedIndicators(activeRemote).length > 0 && (
            <div className="exa-card-soft p-3 flex flex-col gap-2.5">
              <p className="text-xs font-bold text-slate-500">Status Real Tiap Tombol</p>
              {getTrackedIndicators(activeRemote).map((ind) => {
                const cur = syncValues[ind.key] ?? ind.defaultValue ?? '';
                if (ind.type === 'toggle') {
                  const checked = cur.toUpperCase() === 'ON' || cur.toLowerCase() === 'play';
                  return (
                    <div key={ind.key} className="flex items-center justify-between gap-2">
                      <span className="text-sm font-semibold">
                        {ind.icon ? `${ind.icon} ` : ''}
                        {ind.label}
                      </span>
                      <div className="flex items-center gap-2">
                        <span className="exa-mono text-xs text-slate-500">{checked ? 'ON' : 'OFF'}</span>
                        <InputSwitch
                          checked={checked}
                          onChange={(e) =>
                            setSyncValues({ ...syncValues, [ind.key]: e.value ? 'ON' : 'OFF' })
                          }
                        />
                      </div>
                    </div>
                  );
                }
                if (ind.type === 'step') {
                  const num = Number.parseInt(cur || ind.defaultValue || String(ind.min), 10);
                  const safeNum = Number.isNaN(num) ? ind.min : num;
                  const stepSize = Math.abs(ind.step || 1);
                  const dec = () =>
                    setSyncValues({
                      ...syncValues,
                      [ind.key]: String(Math.max(ind.min, safeNum - stepSize)),
                    });
                  const inc = () =>
                    setSyncValues({
                      ...syncValues,
                      [ind.key]: String(Math.min(ind.max, safeNum + stepSize)),
                    });
                  return (
                    <div key={ind.key} className="flex items-center justify-between gap-2">
                      <span className="text-sm font-semibold">
                        {ind.icon ? `${ind.icon} ` : ''}
                        {ind.label}
                      </span>
                      <div className="flex items-center gap-1.5">
                        <Button
                          type="button"
                          icon="pi pi-minus"
                          size="small"
                          outlined
                          onClick={dec}
                          aria-label={`Kurangi ${ind.label}`}
                        />
                        <span className="exa-mono text-xs font-bold min-w-[3.5rem] text-center">
                          {safeNum}
                          {ind.unit || ''}
                        </span>
                        <Button
                          type="button"
                          icon="pi pi-plus"
                          size="small"
                          outlined
                          onClick={inc}
                          aria-label={`Tambah ${ind.label}`}
                        />
                      </div>
                    </div>
                  );
                }
                if (ind.options.length > 0) {
                  return (
                    <div key={ind.key} className="flex flex-col gap-1">
                      <span className="text-xs font-bold">
                        {ind.icon ? `${ind.icon} ` : ''}
                        {ind.label}
                      </span>
                      <div className="flex flex-wrap gap-1.5">
                        {ind.options.map((opt) => (
                          <button
                            key={opt}
                            type="button"
                            onClick={() => setSyncValues({ ...syncValues, [ind.key]: opt })}
                            className={`px-2.5 py-1 rounded-full text-xs font-semibold border cursor-pointer ${
                              cur.toLowerCase() === opt.toLowerCase()
                                ? 'bg-cyan-500 text-slate-950 border-cyan-400'
                                : 'border-slate-300 dark:border-slate-700'
                            }`}
                          >
                            {opt}
                          </button>
                        ))}
                      </div>
                    </div>
                  );
                }
                return (
                  <div key={ind.key} className="flex items-center justify-between gap-2">
                    <span className="text-sm font-semibold">
                      {ind.icon ? `${ind.icon} ` : ''}
                      {ind.label} {ind.unit ? `(${ind.unit})` : ''}
                    </span>
                    <InputText
                      value={cur}
                      onChange={(e) => setSyncValues({ ...syncValues, [ind.key]: e.target.value })}
                      className="w-28 exa-mono text-xs"
                    />
                  </div>
                );
              })}
            </div>
          )}

          <div className="flex justify-between gap-2 pt-2">
            <div className="flex gap-1">
              <Button type="button" label="Reset Default" severity="warning" text onClick={resetSyncDefaults} />
              <Button type="button" label="Kosongkan" severity="danger" text onClick={resetSync} />
            </div>
            <div className="flex gap-2">
              <Button type="button" label="Batal" text onClick={() => setShowSyncDlg(false)} />
              <Button type="submit" label="Simpan" icon="pi pi-check" />
            </div>
          </div>
        </form>
      </Dialog>

      {/* Dialog: Learn IR / RF */}
      <Dialog
        header={`Rekam Sinyal — ${learnBtn?.label || ''}`}
        visible={showLearnDlg}
        onHide={() => setShowLearnDlg(false)}
        className="w-full max-w-md"
      >
        <div className="flex flex-col gap-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="inline-flex p-1 rounded-xl exa-card-soft self-start">
              <button
                type="button"
                onClick={() => setLearnKind('ir')}
                className={`px-3 py-1.5 rounded-lg text-xs font-bold cursor-pointer ${
                  learnKind === 'ir' ? 'bg-cyan-500 text-slate-950' : 'text-slate-500'
                }`}
              >
                IR (Infrared)
              </button>
              <button
                type="button"
                onClick={() => setLearnKind('rf')}
                className={`px-3 py-1.5 rounded-lg text-xs font-bold cursor-pointer ${
                  learnKind === 'rf' ? 'bg-amber-500 text-slate-950' : 'text-slate-500'
                }`}
              >
                RF (433/315 MHz)
              </button>
            </div>

            {learnBtn && getButtonSlotKey(learnBtn) && (
              <div className="inline-flex p-1 rounded-xl exa-card-soft self-start">
                <button
                  type="button"
                  onClick={() => {
                    setLearnTargetMode('pure');
                    setLearnComparison(null);
                    const pureCode = learnBtn.code || '';
                    setLearnCode(pureCode);
                    if (learnKind === 'ir' && pureCode) {
                      void inspectCodeIntoState(pureCode);
                    } else {
                      setLearnIrInfo(null);
                      setLearnDetectedProto(null);
                    }
                  }}
                  className={`px-2.5 py-1.5 rounded-lg text-xs font-bold cursor-pointer ${
                    learnTargetMode === 'pure' ? 'bg-slate-700 text-white' : 'text-slate-500'
                  }`}
                >
                  Pure (1 Kode)
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setLearnTargetMode('per_state');
                    setLearnComparison(null);
                    if (activeRemote) {
                      const slot = learnSlotKey || getPerStateCandidates(activeRemote, learnBtn)[0] || '';
                      setLearnSlotKey(slot);
                      const saved = slot ? getSavedSlotCode(activeRemote, learnBtn, slot) : '';
                      setLearnCode(saved);
                      if (learnKind === 'ir' && saved) {
                        void inspectCodeIntoState(saved);
                      } else {
                        setLearnIrInfo(null);
                        setLearnDetectedProto(null);
                      }
                    }
                  }}
                  className={`px-2.5 py-1.5 rounded-lg text-xs font-bold cursor-pointer ${
                    learnTargetMode === 'per_state' ? 'bg-emerald-500 text-slate-950' : 'text-slate-500'
                  }`}
                >
                  Slot Per-State
                </button>
              </div>
            )}
          </div>

          {learnTargetMode === 'per_state' && activeRemote && learnBtn && (
            <div className="exa-card-soft p-3 flex flex-col gap-2">
              <div className="flex items-center justify-between gap-2">
                <span className="text-xs font-bold">
                  Pilih Slot <code className="exa-mono text-cyan-500">{learnSlotKeyName}</code>
                </span>
                {isSelectedSlotRecorded && (
                  <Button
                    type="button"
                    label="Hapus Slot"
                    icon="pi pi-trash"
                    size="small"
                    severity="danger"
                    text
                    className="py-0.5 text-xs"
                    onClick={() => void deleteLearnSlot(learnSlotKey)}
                  />
                )}
              </div>
              <div className="flex flex-wrap gap-1.5">
                {learnCandidates.map((opt) => {
                  const hasCode = learnRecorded.includes(opt.toLowerCase());
                  const selected = learnSlotKey.toLowerCase() === opt.toLowerCase();
                  return (
                    <button
                      key={opt}
                      type="button"
                      onClick={() => {
                        setLearnSlotKey(opt);
                        setLearnComparison(null);
                        const saved = getSavedSlotCode(activeRemote, learnBtn, opt);
                        setLearnCode(saved);
                        if (learnKind === 'ir' && saved) {
                          void inspectCodeIntoState(saved);
                        } else {
                          setLearnIrInfo(null);
                          setLearnDetectedProto(null);
                        }
                      }}
                      className={`px-2.5 py-1 rounded-full text-xs font-mono font-bold border cursor-pointer transition ${
                        selected
                          ? 'bg-cyan-500 text-slate-950 border-cyan-400'
                          : hasCode
                            ? 'bg-emerald-500/15 text-emerald-600 dark:text-emerald-300 border-emerald-500/40'
                            : 'border-slate-300 dark:border-slate-700 text-slate-500'
                      }`}
                    >
                      {hasCode ? '✓ ' : ''}
                      {opt}
                      {learnBtn.state_type === 'step' && learnBtn.state_unit ? learnBtn.state_unit : ''}
                    </button>
                  );
                })}
              </div>
              <p className="text-[11px] text-slate-500">
                Slot hijau sudah terekam. Rekam rentang yang sering dipakai saja (mis. 23–27°C) — UI otomatis mentok di batas slot terekam.
              </p>
            </div>
          )}

          {learnDetectedProto && activeRemote && (
            <div className="rounded-xl border border-cyan-500/40 bg-cyan-500/10 p-3 flex flex-col gap-2">
              <p className="text-xs font-bold text-cyan-700 dark:text-cyan-300">
                Terdeteksi: {learnDetectedProto.summary}
              </p>
              {activeRemote.ac_protocol !== learnDetectedProto.protocol && (
                <Button
                  type="button"
                  size="small"
                  severity="info"
                  icon="pi pi-bolt"
                  label={`Aktifkan Protokol ${learnDetectedProto.protocol.toUpperCase()} (Opsional)`}
                  onClick={() => void applyDetectedProtocol(learnDetectedProto)}
                />
              )}
            </div>
          )}

          {learnKind === 'rf' && (
            <div className="exa-card-soft p-3 flex flex-col gap-3">
              <Dropdown
                value={learnRfFreq}
                options={[
                  { label: 'Auto Detect', value: '0' },
                  { label: '433 MHz', value: '433' },
                  { label: '433.92 MHz', value: '433.92' },
                  { label: '315 MHz', value: '315' },
                ]}
                onChange={(e) => setLearnRfFreq(e.value)}
              />
              <label className="flex items-center gap-2 text-xs font-semibold cursor-pointer">
                <Checkbox checked={learnRfShort} onChange={(e) => setLearnRfShort(Boolean(e.checked))} />
                <span>Short Study (untuk remote tekan cepat)</span>
              </label>
            </div>
          )}

          <div className={`exa-card-soft p-6 text-center flex flex-col items-center gap-2 border-dashed ${learning ? 'border-cyan-500' : ''}`}>
            <i className={`pi pi-wifi text-3xl text-cyan-500 ${learning ? 'exa-pulse-ring' : ''}`} />
            <p className="text-sm">{learnMessage}</p>
            {learning && <span className="exa-mono text-2xl font-extrabold text-cyan-400">{learnCountdown}s</span>}
          </div>

          {learnIrInfo && learnKind === 'ir' && (
            <div className="exa-card-soft p-3 flex flex-col gap-1.5">
              <div className="flex items-center justify-between gap-2">
                <span className="text-[11px] font-bold uppercase tracking-wider text-slate-500">
                  Inspeksi Sinyal IR
                </span>
                <span className="exa-mono text-[11px] text-slate-500">
                  {learnIrInfo.pulse_count} pulse
                </span>
              </div>
              <p className="exa-mono text-xs font-bold text-cyan-600 dark:text-cyan-300 break-all">
                {learnIrInfo.preview}
              </p>
              {learnIrInfo.frames_hex.length > 1 && (
                <p className="text-[11px] text-slate-500">
                  {learnIrInfo.frames_hex.length} frame tertangkap
                </p>
              )}
            </div>
          )}

          {learnComparison && (
            <div
              className={`rounded-xl border p-3 flex flex-col gap-2 ${
                learnComparison.identical
                  ? 'border-emerald-500/40 bg-emerald-500/10'
                  : 'border-amber-500/40 bg-amber-500/10'
              }`}
            >
              <p
                className={`text-xs font-bold ${
                  learnComparison.identical
                    ? 'text-emerald-700 dark:text-emerald-300'
                    : 'text-amber-700 dark:text-amber-300'
                }`}
              >
                {learnComparison.identical
                  ? '✓ Terbukti Pure (Identik)'
                  : '⚠ Terbukti Stateful (Berubah tiap ditekan)'}
              </p>
              <p className="text-[11px] text-slate-600 dark:text-slate-300">{learnComparison.reason}</p>
              <p className="exa-mono text-[11px] opacity-80 break-all">{learnComparison.diff_summary}</p>
              <div className="flex gap-2">
                {learnComparison.identical ? (
                  <Button
                    type="button"
                    size="small"
                    severity="success"
                    label="Gunakan Mode Pure"
                    onClick={() => setLearnTargetMode('pure')}
                  />
                ) : (
                  learnBtn &&
                  getButtonSlotKey(learnBtn) && (
                    <Button
                      type="button"
                      size="small"
                      severity="warning"
                      label="Pindah ke Slot Per-State"
                      onClick={() => {
                        setLearnTargetMode('per_state');
                        if (activeRemote && !learnSlotKey) {
                          const cands = getPerStateCandidates(activeRemote, learnBtn);
                          setLearnSlotKey(cands[0] || '');
                        }
                      }}
                    />
                  )
                )}
              </div>
            </div>
          )}

          {learnCode && (
            <InputTextarea rows={3} value={learnCode} readOnly className="exa-mono text-xs" />
          )}

          <div className="flex flex-wrap justify-end gap-2">
            <Button
              label={learning && !comparingTap ? 'Merekam...' : 'Mulai Rekam (15s)'}
              icon="pi pi-circle-fill"
              loading={learning && !comparingTap}
              disabled={comparingTap}
              onClick={startLearn}
            />
            {learnCode && learnKind === 'ir' && (
              <Button
                label={comparingTap ? 'Cek tekan ke-2...' : 'Cek 2x Tekan'}
                icon="pi pi-verified"
                severity="info"
                outlined
                loading={comparingTap}
                disabled={learning && !comparingTap}
                tooltip="Tekan tombol fisik yang sama 1x lagi untuk memastikan Pure atau Stateful"
                onClick={startCompareSecondTap}
              />
            )}
            {learnCode && (
              <>
                <Button label="Tes Kirim" icon="pi pi-send" severity="secondary" outlined onClick={testLearned} />
                <Button label="Simpan" icon="pi pi-check" severity="success" onClick={saveLearned} />
              </>
            )}
          </div>
        </div>
      </Dialog>
    </div>
  );
}
