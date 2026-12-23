import { Button } from 'primereact/button';
import { Column } from 'primereact/column';
import { DataTable } from 'primereact/datatable';
import { Dialog } from 'primereact/dialog';
import { Dropdown } from 'primereact/dropdown';
import { InputNumber } from 'primereact/inputnumber';
import { InputSwitch } from 'primereact/inputswitch';
import { InputText } from 'primereact/inputtext';
import { Message } from 'primereact/message';
import { Password } from 'primereact/password';
import { Skeleton } from 'primereact/skeleton';
import { Tag } from 'primereact/tag';
import type { Toast } from 'primereact/toast';
import type { FormEvent, RefObject } from 'react';
import { useCallback, useEffect, useState } from 'react';
import { useOutletContext } from 'react-router-dom';

import { invokeDesktop, securityApi } from '@/api';
import { useAuthStore } from '@/stores';
import type { ApiSecret, DesktopBootstrap, SecretScope, ServerSettings } from '@/types';

interface OutletCtx {
  toastRef: RefObject<Toast | null>;
}

export default function Security() {
  const { toastRef } = useOutletContext<OutletCtx>();
  const { desktop, hasPin, desktopLockEnabled, setDesktop, setPinState } = useAuthStore();

  const [pinInput, setPinInput] = useState('');
  const [pinLockToggle, setPinLockToggle] = useState(desktopLockEnabled);
  const [pinSaving, setPinSaving] = useState(false);

  const [autostartEnabled, setAutostartEnabled] = useState(false);
  const [autostartBusy, setAutostartBusy] = useState(false);

  const [loading, setLoading] = useState(true);
  const [settings, setSettings] = useState<ServerSettings | null>(null);
  const [lanUrl, setLanUrl] = useState('');
  const [localUrl, setLocalUrl] = useState('');
  const [dataDir, setDataDir] = useState('');
  const [secrets, setSecrets] = useState<ApiSecret[]>([]);
  const [saving, setSaving] = useState(false);

  const [showCreateDlg, setShowCreateDlg] = useState(false);
  const [newName, setNewName] = useState('');
  const [newScope, setNewScope] = useState<SecretScope>('control');
  const [createdPlain, setCreatedPlain] = useState('');

  const notify = (severity: 'success' | 'info' | 'error', summary: string, detail?: string) => {
    toastRef.current?.show({ severity, summary, detail, life: 3200 });
  };

  const loadAll = useCallback(async () => {
    const [stRes, secRes] = await Promise.all([securityApi.getSettings(), securityApi.listSecrets()]);
    if (stRes.ok) {
      setSettings(stRes.data.settings);
      setLanUrl(stRes.data.lan_url);
      setLocalUrl(stRes.data.local_url);
      setDataDir(stRes.data.data_dir);
    }
    if (secRes.ok) {
      setSecrets(secRes.data.secrets);
    }
    setLoading(false);
  }, []);

  useEffect(() => {
    let active = true;
    void Promise.all([securityApi.getSettings(), securityApi.listSecrets()]).then(([stRes, secRes]) => {
      if (!active) {
        return;
      }
      if (stRes.ok) {
        setSettings(stRes.data.settings);
        setLanUrl(stRes.data.lan_url);
        setLocalUrl(stRes.data.local_url);
        setDataDir(stRes.data.data_dir);
      }
      if (secRes.ok) {
        setSecrets(secRes.data.secrets);
      }
      setLoading(false);
    });
    if (desktop) {
      void invokeDesktop<boolean>('get_autostart_enabled')
        .then((enabled) => {
          if (active) {
            setAutostartEnabled(Boolean(enabled));
          }
        })
        .catch(() => {
          // ignore if unavailable
        });
    }
    return () => {
      active = false;
    };
  }, [desktop]);

  const handleToggleAutostart = async (next: boolean) => {
    setAutostartBusy(true);
    try {
      const saved = await invokeDesktop<boolean>('set_autostart_enabled', { enabled: next });
      setAutostartEnabled(Boolean(saved));
      notify(
        saved ? 'success' : 'info',
        saved ? 'Auto-Start Diaktifkan' : 'Auto-Start Dinonaktifkan',
        saved
          ? 'ExaHome akan otomatis berjalan di System Tray saat PC / Mac menyala.'
          : 'ExaHome tidak akan berjalan otomatis saat login.',
      );
    } catch (err) {
      notify('error', 'Gagal ubah Auto-Start', err instanceof Error ? err.message : String(err));
    } finally {
      setAutostartBusy(false);
    }
  };

  const copyText = async (txt: string, label: string) => {
    try {
      await navigator.clipboard.writeText(txt);
      notify('success', `${label} disalin`);
    } catch {
      notify('info', label, txt);
    }
  };

  const handleSaveSettings = async () => {
    if (!settings) {
      return;
    }
    setSaving(true);
    const res = await securityApi.updateSettings(settings);
    if (!res.ok) {
      setSaving(false);
      notify('error', 'Gagal simpan pengaturan', res.error);
      return;
    }
    if (desktop) {
      try {
        const boot = await invokeDesktop<DesktopBootstrap>('restart_http_server', {
          bindHost: settings.bind_host,
          port: settings.port,
        });
        setDesktop(boot);
        notify('success', 'Server di-restart', `Aktif di port ${boot.port}`);
      } catch (err) {
        notify('error', 'Restart gagal', err instanceof Error ? err.message : String(err));
      }
    } else {
      notify('success', 'Pengaturan tersimpan', 'Restart exahome-server bila mengubah port.');
    }
    setSaving(false);
    await loadAll();
  };

  const handleCreateSecret = async (e: FormEvent) => {
    e.preventDefault();
    const res = await securityApi.createSecret(newName.trim(), newScope);
    if (!res.ok) {
      notify('error', 'Gagal membuat secret', res.error);
      return;
    }
    setCreatedPlain(res.data.plain_secret);
    setNewName('');
    setShowCreateDlg(false);
    notify('success', 'Secret dibuat!', 'Salin sekarang — tidak ditampilkan lagi.');
    await loadAll();
  };

  const handleSavePin = async (e: FormEvent) => {
    e.preventDefault();
    const clean = pinInput.trim();
    if (!hasPin && clean.length < 4) {
      notify('error', 'PIN minimal 4 karakter');
      return;
    }
    setPinSaving(true);
    const res = await securityApi.updatePin({
      pin: clean || undefined,
      desktop_lock_enabled: pinLockToggle,
    });
    setPinSaving(false);
    if (!res.ok) {
      notify('error', 'Gagal simpan PIN', res.error);
      return;
    }
    setPinInput('');
    setPinState(res.data.has_pin, res.data.desktop_lock_enabled);
    notify('success', 'Master PIN diperbarui');
  };

  const handleClearPin = async () => {
    setPinSaving(true);
    const res = await securityApi.updatePin({ clear: true });
    setPinSaving(false);
    if (res.ok) {
      setPinInput('');
      setPinLockToggle(false);
      setPinState(false, false);
      notify('info', 'Master PIN dihapus');
    }
  };

  const handleRevoke = async (sec: ApiSecret) => {
    const res = await securityApi.revokeSecret(sec.id);
    if (res.ok) {
      notify('info', 'Secret dicabut', sec.name);
      await loadAll();
    }
  };

  if (loading || !settings) {
    return (
      <div className="flex flex-col gap-4">
        <Skeleton height="2.5rem" width="35%" />
        <Skeleton height="12rem" />
        <Skeleton height="14rem" />
      </div>
    );
  }

  const tunnelCmd = `cloudflared tunnel --url http://127.0.0.1:${settings.port}`;
  const curlCmd = `curl -H "Authorization: Bearer exh_SECRET_KAMU" ${localUrl || `http://127.0.0.1:${settings.port}`}/api/v1/state`;

  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-2xl font-extrabold tracking-tight">Tunnel &amp; Security</h1>
          <p className="text-sm text-slate-500 dark:text-slate-400">
            Atur port HTTP untuk di-tunnel, wajibkan verifikasi secret, dan kelola API key.
          </p>
        </div>
        <Button label="Buat Secret Baru" icon="pi pi-key" onClick={() => setShowCreateDlg(true)} />
      </div>

      {createdPlain && (
        <div className="exa-card p-4 border-emerald-500/50 bg-emerald-500/10 flex flex-col gap-2">
          <p className="text-sm font-bold text-emerald-600 dark:text-emerald-300">
            Secret Baru (Simpan sekarang — hanya tampil 1x!)
          </p>
          <div className="flex flex-wrap items-center gap-2">
            <code className="exa-mono text-sm px-3 py-2 rounded-lg exa-card flex-1 min-w-[200px] break-all">
              {createdPlain}
            </code>
            <Button label="Copy" icon="pi pi-copy" severity="success" onClick={() => copyText(createdPlain, 'Secret')} />
            <Button icon="pi pi-times" text onClick={() => setCreatedPlain('')} />
          </div>
        </div>
      )}

      {/* Server & Tunnel Settings */}
      <div className="grid lg:grid-cols-2 gap-4">
        <div className="exa-card p-5 flex flex-col gap-4 min-w-0">
          <h2 className="font-bold text-base">HTTP Server &amp; Port Binding</h2>
          <div className="grid grid-cols-2 gap-3 min-w-0">
            <div className="flex flex-col gap-1 min-w-0">
              <label className="text-xs font-bold">Bind Host</label>
              <InputText
                value={settings.bind_host}
                onChange={(e) => setSettings({ ...settings, bind_host: e.target.value })}
                className="exa-mono text-sm min-w-0"
              />
            </div>
            <div className="flex flex-col gap-1 min-w-0">
              <label className="text-xs font-bold">Port</label>
              <InputNumber
                value={settings.port}
                onValueChange={(e) => setSettings({ ...settings, port: e.value || 5050 })}
                useGrouping={false}
                min={1024}
                max={65535}
                className="w-full"
                inputClassName="w-full exa-mono text-sm"
              />
            </div>
          </div>

          <div className="flex items-center justify-between gap-2 exa-card-soft px-3.5 py-2.5">
            <div>
              <p className="text-sm font-semibold">Wajib Verifikasi Secret</p>
              <p className="text-xs text-slate-500">Wajib aktif saat port di-tunnel (Cloudflare/Tailscale).</p>
            </div>
            <InputSwitch
              checked={settings.require_secret}
              onChange={(e) => setSettings({ ...settings, require_secret: Boolean(e.value) })}
            />
          </div>

          <div className="flex items-center justify-between gap-2 exa-card-soft px-3.5 py-2.5">
            <div>
              <p className="text-sm font-semibold">Trust Proxy Headers</p>
              <p className="text-xs text-slate-500">Baca IP asli dari CF-Connecting-IP / X-Forwarded-For.</p>
            </div>
            <InputSwitch
              checked={settings.trust_proxy_headers}
              onChange={(e) => setSettings({ ...settings, trust_proxy_headers: Boolean(e.value) })}
            />
          </div>

          {desktop && (
            <div className="flex items-center justify-between gap-2 exa-card-soft px-3.5 py-2.5">
              <div>
                <p className="text-sm font-semibold">Auto-Start saat PC / Mac Nyala</p>
                <p className="text-xs text-slate-500">
                  Otomatis jalankan ExaHome di System Tray saat PC / Mac dinyalakan ulang.
                </p>
              </div>
              <InputSwitch
                checked={autostartEnabled}
                disabled={autostartBusy}
                onChange={(e) => void handleToggleAutostart(Boolean(e.value))}
              />
            </div>
          )}

          <Button
            label={desktop ? 'Simpan & Restart Server' : 'Simpan Pengaturan'}
            icon="pi pi-save"
            loading={saving}
            onClick={handleSaveSettings}
          />
        </div>

        {/* Tunnel guide */}
        <div className="exa-card p-5 flex flex-col gap-4 min-w-0">
          <h2 className="font-bold text-base">Panduan Tunnel &amp; Folder Data</h2>
          <div className="flex flex-col gap-2 text-xs min-w-0">
            <div className="exa-card-soft p-3 flex items-center justify-between gap-2 min-w-0">
              <div className="min-w-0">
                <p className="text-slate-500 font-semibold">URL LAN / HP</p>
                <p className="exa-mono font-bold text-sm break-all">{lanUrl}</p>
              </div>
              <Button icon="pi pi-copy" size="small" text onClick={() => copyText(lanUrl, 'URL LAN')} className="shrink-0" />
            </div>

            <div className="exa-card-soft p-3 flex flex-col gap-1.5 min-w-0">
              <div className="flex items-center justify-between gap-2">
                <p className="text-slate-500 font-semibold">Perintah Cloudflare Tunnel</p>
                <Button icon="pi pi-copy" size="small" text onClick={() => copyText(tunnelCmd, 'Perintah Tunnel')} className="shrink-0" />
              </div>
              <code className="exa-mono text-[11px] break-all">{tunnelCmd}</code>
            </div>

            <div className="exa-card-soft p-3 flex flex-col gap-1.5 min-w-0">
              <div className="flex items-center justify-between gap-2">
                <p className="text-slate-500 font-semibold">Contoh Hit API (Bearer)</p>
                <Button icon="pi pi-copy" size="small" text onClick={() => copyText(curlCmd, 'Contoh curl')} className="shrink-0" />
              </div>
              <code className="exa-mono text-[11px] break-all">{curlCmd}</code>
            </div>

            <div className="exa-card-soft p-3 flex flex-col gap-1.5 min-w-0">
              <div className="flex items-center justify-between gap-2">
                <p className="text-slate-500 font-semibold">Auto-Start Tunnel 24/7 (Opsional)</p>
                <Button
                  icon="pi pi-copy"
                  size="small"
                  text
                  onClick={() => copyText('cloudflared service install <TOKEN>', 'Perintah Service Tunnel')}
                  className="shrink-0"
                />
              </div>
              <code className="exa-mono text-[11px] break-all">cloudflared service install &lt;TOKEN&gt;</code>
              <p className="text-[11px] text-slate-500">
                Pasang sebagai service OS agar Cloudflare Tunnel ikut otomatis hidup setelah PC mati / restart.
              </p>
            </div>

            <Message
              severity="info"
              text={`Folder data portable: ${dataDir || './data'} (store.json + exahome.db)`}
              className="w-full justify-start"
            />
            <a
              href={`${localUrl || ''}/docs`}
              target="_blank"
              rel="noreferrer"
              className="exa-card-soft px-3 py-2 flex items-center justify-between text-xs font-bold text-cyan-600 dark:text-cyan-400 hover:border-cyan-500/60 no-underline"
            >
              <span className="flex items-center gap-2">
                <i className="pi pi-book" />
                Buka Interactive API Docs (/docs)
              </span>
              <i className="pi pi-external-link" />
            </a>
          </div>
        </div>
      </div>

      {/* Master PIN & Desktop App Lock */}
      <form onSubmit={handleSavePin} className="exa-card p-5 flex flex-col gap-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 className="font-bold text-base">Master PIN &amp; Kunci Aplikasi Desktop</h2>
            <p className="text-xs text-slate-500 dark:text-slate-400">
              Opsional: pakai Master PIN untuk unlock cepat dari web/PWA maupun mengunci window Desktop di PC (dilindungi anti brute-force maks 5x gagal / 5 menit). Integrasi API (<code>Authorization: Bearer</code>) tetap wajib pakai Access Secret (<code>exh_...</code>).
            </p>
          </div>
          <Tag value={hasPin ? 'PIN Aktif' : 'PIN Nonaktif'} severity={hasPin ? 'success' : 'secondary'} />
        </div>

        <div className="grid md:grid-cols-2 gap-4 items-center">
          <div className="flex flex-col gap-1">
            <label className="text-xs font-bold">{hasPin ? 'Ganti PIN Baru (kosongkan jika tidak ubah)' : 'Atur PIN Baru (4–32 karakter)'}</label>
            <Password
              value={pinInput}
              onChange={(e) => setPinInput(e.target.value)}
              feedback={false}
              toggleMask
              placeholder="Contoh: 258090"
              className="w-full"
              inputClassName="w-full exa-mono"
            />
          </div>

          <div className="flex items-center justify-between gap-2 exa-card-soft px-3.5 py-2.5">
            <div>
              <p className="text-sm font-semibold">Kunci Window Desktop</p>
              <p className="text-xs text-slate-500">Minta PIN tiap kali aplikasi Tauri dibuka.</p>
            </div>
            <InputSwitch checked={pinLockToggle} onChange={(e) => setPinLockToggle(Boolean(e.value))} />
          </div>
        </div>

        <div className="flex flex-wrap justify-end gap-2">
          {hasPin && (
            <Button type="button" label="Hapus PIN" severity="danger" text loading={pinSaving} onClick={handleClearPin} />
          )}
          <Button type="submit" label="Simpan Pengaturan PIN" icon="pi pi-shield" loading={pinSaving} />
        </div>
      </form>

      {/* Secrets table */}
      <div className="exa-card p-5 flex flex-col gap-3 min-w-0 overflow-hidden">
        <h2 className="font-bold text-base">Access Secrets / API Keys</h2>
        <DataTable value={secrets} emptyMessage="Belum ada secret." responsiveLayout="scroll">
          <Column field="name" header="Nama" />
          <Column
            field="prefix"
            header="Prefix"
            body={(r: ApiSecret) => <code className="exa-mono text-xs">{r.prefix}</code>}
          />
          <Column
            field="scope"
            header="Scope"
            body={(r: ApiSecret) => (
              <Tag
                value={r.scope}
                severity={r.scope === 'admin' ? 'danger' : r.scope === 'control' ? 'info' : 'secondary'}
              />
            )}
          />
          <Column
            field="last_used_at"
            header="Terakhir Dipakai"
            body={(r: ApiSecret) => (
              <span className="exa-mono text-xs text-slate-500">
                {r.last_used_at ? new Date(r.last_used_at).toLocaleString('id-ID') : 'Belum pernah'}
              </span>
            )}
          />
          <Column
            header="Status"
            body={(r: ApiSecret) =>
              r.revoked_at ? (
                <Tag value="Revoked" severity="secondary" />
              ) : (
                <Tag value="Active" severity="success" />
              )
            }
          />
          <Column
            header="Aksi"
            body={(r: ApiSecret) =>
              !r.revoked_at && (
                <Button label="Revoke" size="small" severity="danger" text onClick={() => handleRevoke(r)} />
              )
            }
          />
        </DataTable>
      </div>

      {/* Create Secret Modal */}
      <Dialog header="Buat Access Secret Baru" visible={showCreateDlg} onHide={() => setShowCreateDlg(false)} className="w-full max-w-md">
        <form onSubmit={handleCreateSecret} className="flex flex-col gap-3">
          <div className="flex flex-col gap-1">
            <label className="text-xs font-bold">Nama Perangkat / Pengguna</label>
            <InputText value={newName} onChange={(e) => setNewName(e.target.value)} placeholder="Misal: HP Utama / Shortcut" required />
          </div>
          <div className="flex flex-col gap-1">
            <label className="text-xs font-bold">Scope Izin</label>
            <Dropdown
              value={newScope}
              options={[
                { label: 'control — Boleh tekan tombol & AC (rekomendasi)', value: 'control' },
                { label: 'admin — Akses penuh (edit device/secret/logs)', value: 'admin' },
                { label: 'readonly — Hanya lihat status', value: 'readonly' },
              ]}
              onChange={(e) => setNewScope(e.value)}
            />
          </div>
          <Button type="submit" label="Generate Secret" icon="pi pi-key" />
        </form>
      </Dialog>
    </div>
  );
}
