import { Button } from 'primereact/button';
import { Dialog } from 'primereact/dialog';
import { Dropdown } from 'primereact/dropdown';
import { InputText } from 'primereact/inputtext';
import { InputTextarea } from 'primereact/inputtextarea';
import { Skeleton } from 'primereact/skeleton';
import { TabPanel, TabView } from 'primereact/tabview';
import { Tag } from 'primereact/tag';
import type { Toast } from 'primereact/toast';
import type { FormEvent, RefObject } from 'react';
import { useEffect, useRef, useState } from 'react';
import { useOutletContext, useSearchParams } from 'react-router-dom';

import { homeApi } from '@/api';
import { useHomeStore } from '@/stores';
import type { Device } from '@/types';

interface OutletCtx {
  toastRef: RefObject<Toast | null>;
}

export default function Devices() {
  const { toastRef } = useOutletContext<OutletCtx>();
  const [searchParams, setSearchParams] = useSearchParams();
  const { loading, scanning, devices, scanLan, fetchState } = useHomeStore();
  const autoOpenedRef = useRef(false);

  const [showDlg, setShowDlg] = useState(false);
  const [devId, setDevId] = useState('');
  const [devName, setDevName] = useState('');
  const [devIp, setDevIp] = useState('');
  const [devKey, setDevKey] = useState('');
  const [devVer, setDevVer] = useState('3.3');
  const [devCt, setDevCt] = useState(0);
  const [editingExisting, setEditingExisting] = useState(false);
  const [testingId, setTestingId] = useState<string | null>(null);

  const [cloudRegion, setCloudRegion] = useState('sg');
  const [cloudKey, setCloudKey] = useState('');
  const [cloudSecret, setCloudSecret] = useState('');
  const [cloudBusy, setCloudBusy] = useState(false);

  const [inspDevId, setInspDevId] = useState('');
  const [inspOut, setInspOut] = useState('Belum ada output.');
  const [rawDpId, setRawDpId] = useState('201');
  const [rawDpVal, setRawDpVal] = useState('');
  const [rawIr, setRawIr] = useState('');
  const [rawRf, setRawRf] = useState('');

  const notify = (severity: 'success' | 'info' | 'error', summary: string, detail?: string) => {
    toastRef.current?.show({ severity, summary, detail, life: 3500 });
  };

  const openModal = (dev: Device | null) => {
    setEditingExisting(Boolean(dev));
    setDevId(dev?.id || '');
    setDevName(dev?.name || '');
    setDevIp(dev?.ip || '');
    setDevKey(dev?.local_key || '');
    setDevVer(dev?.version || '3.3');
    setDevCt(dev?.control_type || 0);
    setShowDlg(true);
  };

  const saveDevice = async (e: FormEvent) => {
    e.preventDefault();
    const payload = {
      id: devId.trim(),
      name: devName.trim(),
      ip: devIp.trim(),
      local_key: devKey.trim(),
      version: devVer,
      control_type: devCt,
    };
    const res = editingExisting
      ? await homeApi.updateDevice(payload.id, payload)
      : await homeApi.createDevice(payload);
    if (!res.ok) {
      notify('error', 'Gagal simpan device', res.error);
      return;
    }
    setShowDlg(false);
    notify('success', 'Device tersimpan', res.data.device.name);
    await fetchState();
  };

  const testDev = async (dev: Device) => {
    setTestingId(dev.id);
    const res = await homeApi.testDevice(dev.id);
    setTestingId(null);
    setInspOut(JSON.stringify(res.data, null, 2));
    if (res.ok) {
      notify('success', `Terhubung: ${dev.name}`, `${res.data.latency_ms ?? '?'} ms`);
      await fetchState();
    } else {
      notify('error', `Gagal konek: ${dev.name}`, res.error);
    }
  };

  const handleCloudPull = async (e: FormEvent) => {
    e.preventDefault();
    setCloudBusy(true);
    const res = await homeApi.fetchCloudKeys({
      region: cloudRegion,
      api_key: cloudKey.trim(),
      api_secret: cloudSecret.trim(),
    });
    setCloudBusy(false);
    if (!res.ok) {
      notify('error', 'Tarik Cloud Gagal', res.error);
      return;
    }
    notify('success', 'Local Key Berhasil Ditarik', `${res.data.fetched_count ?? 0} device diperbarui.`);
    setShowDlg(false);
    await fetchState();
  };

  const activeInspId = inspDevId || devices[0]?.id || '';

  useEffect(() => {
    if (loading || autoOpenedRef.current || searchParams.get('setup') !== 'key') {
      return;
    }
    autoOpenedRef.current = true;
    const missing = devices.find((d) => !d.has_key) || devices[0] || null;
    setEditingExisting(Boolean(missing));
    setDevId(missing?.id || '');
    setDevName(missing?.name || '');
    setDevIp(missing?.ip || '');
    setDevKey(missing?.local_key || '');
    setDevVer(missing?.version || '3.3');
    setDevCt(missing?.control_type || 0);
    setShowDlg(true);
    setSearchParams({}, { replace: true });
  }, [loading, devices, searchParams, setSearchParams]);

  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-2xl font-extrabold tracking-tight">Devices &amp; LAN</h1>
          <p className="text-sm text-slate-500 dark:text-slate-400">
            Kelola perangkat Tuya lokal, Local Key, dan inspeksi raw DP / IR / RF.
          </p>
        </div>
        <div className="flex gap-2">
          <Button
            label={scanning ? 'Scanning...' : 'Scan LAN'}
            icon="pi pi-wifi"
            outlined
            loading={scanning}
            onClick={async () => {
              const r = await scanLan();
              if (r.error) {
                notify('error', 'Scan Gagal', r.error);
              } else {
                notify('success', 'Scan Selesai', `${r.found} device ditemukan.`);
              }
            }}
          />
          <Button label="Tambah / Key" icon="pi pi-plus" onClick={() => openModal(null)} />
        </div>
      </div>

      {loading ? (
        <div className="grid md:grid-cols-2 gap-4">
          <Skeleton height="9rem" />
          <Skeleton height="9rem" />
        </div>
      ) : (
        <div className="grid md:grid-cols-2 gap-4">
          {devices.map((dev) => (
            <div key={dev.id} className="exa-card p-5 flex flex-col gap-4">
              <div className="flex items-start justify-between gap-3">
                <div className="min-w-0">
                  <h2 className="font-bold text-base truncate">{dev.name}</h2>
                  <p className="exa-mono text-xs text-slate-500 dark:text-slate-400 mt-0.5">
                    {dev.ip || '-'} • v{dev.version} • ct={dev.control_type}
                  </p>
                  <p className="exa-mono text-[11px] text-slate-500 truncate mt-0.5">ID: {dev.id}</p>
                </div>
                <Tag
                  value={dev.has_key ? 'Siap Lokal' : 'Butuh Key'}
                  severity={dev.has_key ? 'success' : 'warning'}
                />
              </div>
              <div className="flex flex-wrap gap-2">
                <Button
                  label="Tes Koneksi"
                  icon="pi pi-bolt"
                  size="small"
                  loading={testingId === dev.id}
                  onClick={() => testDev(dev)}
                />
                <Button label="Edit / Key" icon="pi pi-key" size="small" outlined onClick={() => openModal(dev)} />
                <Button
                  icon="pi pi-trash"
                  size="small"
                  severity="danger"
                  text
                  onClick={async () => {
                    await homeApi.deleteDevice(dev.id);
                    notify('info', 'Device dihapus', dev.name);
                    await fetchState();
                  }}
                />
              </div>
            </div>
          ))}
        </div>
      )}

      {/* DP / IR / RF Inspector */}
      <div className="exa-card p-5 flex flex-col gap-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h2 className="font-bold text-base">DP Inspector &amp; Raw Tester</h2>
          <Dropdown
            value={activeInspId}
            options={devices.map((d) => ({ label: d.name, value: d.id }))}
            onChange={(e) => setInspDevId(e.value)}
            placeholder="Pilih device"
          />
        </div>

        <pre className="exa-card-soft exa-mono text-xs p-3 max-h-44 overflow-auto whitespace-pre-wrap break-all m-0">
          {inspOut}
        </pre>

        <div className="grid lg:grid-cols-3 gap-4">
          <form
            className="flex flex-col gap-2"
            onSubmit={async (e) => {
              e.preventDefault();
              if (!activeInspId) {
                return;
              }
              const r = await homeApi.sendDp(activeInspId, rawDpId, rawDpVal);
              setInspOut(JSON.stringify(r.data, null, 2));
              notify(r.ok ? 'success' : 'error', r.ok ? 'DP Terkirim' : 'Gagal DP', r.error);
            }}
          >
            <span className="text-xs font-bold">Kirim Raw DP</span>
            <div className="flex gap-2">
              <InputText value={rawDpId} onChange={(e) => setRawDpId(e.target.value)} placeholder="DP" className="w-20" />
              <InputText value={rawDpVal} onChange={(e) => setRawDpVal(e.target.value)} placeholder="value" className="flex-1" />
            </div>
            <Button type="submit" label="Kirim DP" size="small" outlined />
          </form>

          <form
            className="flex flex-col gap-2"
            onSubmit={async (e) => {
              e.preventDefault();
              if (!activeInspId) {
                return;
              }
              const r = await homeApi.sendIr(activeInspId, rawIr, 1);
              setInspOut(JSON.stringify(r.data, null, 2));
              notify(r.ok ? 'success' : 'error', r.ok ? 'Raw IR Terkirim' : 'Gagal IR', r.error);
            }}
          >
            <span className="text-xs font-bold">Kirim Raw IR Base64</span>
            <InputTextarea rows={2} value={rawIr} onChange={(e) => setRawIr(e.target.value)} className="exa-mono text-xs" />
            <Button type="submit" label="Kirim IR" size="small" outlined />
          </form>

          <form
            className="flex flex-col gap-2"
            onSubmit={async (e) => {
              e.preventDefault();
              if (!activeInspId) {
                return;
              }
              const r = await homeApi.sendRf(activeInspId, rawRf, 6);
              setInspOut(JSON.stringify(r.data, null, 2));
              notify(r.ok ? 'success' : 'error', r.ok ? 'Raw RF Terkirim' : 'Gagal RF', r.error);
            }}
          >
            <span className="text-xs font-bold">Kirim Raw RF Base64</span>
            <InputTextarea rows={2} value={rawRf} onChange={(e) => setRawRf(e.target.value)} className="exa-mono text-xs" />
            <Button type="submit" label="Kirim RF" size="small" outlined />
          </form>
        </div>
      </div>

      {/* Add/Edit Device Modal */}
      <Dialog header="Device Tuya & Local Key" visible={showDlg} onHide={() => setShowDlg(false)} className="w-full max-w-lg">
        <TabView>
          <TabPanel header="Manual">
            <form onSubmit={saveDevice} className="flex flex-col gap-3">
              <div className="grid grid-cols-2 gap-3">
                <InputText value={devName} onChange={(e) => setDevName(e.target.value)} placeholder="Nama Device" />
                <InputText value={devIp} onChange={(e) => setDevIp(e.target.value)} placeholder="IP (192.168.1.11)" required />
              </div>
              <div className="grid grid-cols-2 gap-3">
                <InputText value={devId} onChange={(e) => setDevId(e.target.value)} placeholder="Device ID" readOnly={editingExisting} required />
                <Dropdown value={devVer} options={['3.3', '3.4', '3.5', '3.1'].map((v) => ({ label: `v${v}`, value: v }))} onChange={(e) => setDevVer(e.value)} />
              </div>
              <InputText value={devKey} onChange={(e) => setDevKey(e.target.value)} placeholder="Local Key (16 karakter)" className="exa-mono" />
              <Dropdown
                value={devCt}
                options={[
                  { label: 'Otomatis', value: 0 },
                  { label: 'Tipe 1 (DPS 201/202)', value: 1 },
                  { label: 'Tipe 2 (DPS 1-13)', value: 2 },
                ]}
                onChange={(e) => setDevCt(e.value)}
              />
              <Button type="submit" label="Simpan Device" icon="pi pi-check" />
            </form>
          </TabPanel>
          <TabPanel header="Tarik via Tuya Cloud">
            <form onSubmit={handleCloudPull} className="flex flex-col gap-3">
              <div className="exa-card-soft p-3 text-xs text-slate-600 dark:text-slate-300 flex flex-col gap-1">
                <p className="font-bold">Cara ambil 1x saja di iot.tuya.com:</p>
                <ol className="list-decimal pl-4 space-y-0.5 m-0">
                  <li>Buat Cloud Project gratis (Data Center: <strong>Singapore / sg</strong>).</li>
                  <li>Buka tab <em>Devices → Link App Account</em> &amp; scan QR pakai Smart Life / Tuya Smart.</li>
                  <li>Salin <strong>Access ID</strong> &amp; <strong>Access Secret</strong> dari tab Overview lalu tempel di bawah.</li>
                </ol>
              </div>
              <Dropdown
                value={cloudRegion}
                options={[
                  { label: 'sg — Singapore', value: 'sg' },
                  { label: 'us — US West', value: 'us' },
                  { label: 'eu — Europe', value: 'eu' },
                  { label: 'in — India', value: 'in' },
                  { label: 'cn — China', value: 'cn' },
                ]}
                onChange={(e) => setCloudRegion(e.value)}
              />
              <InputText value={cloudKey} onChange={(e) => setCloudKey(e.target.value)} placeholder="Access ID / Client ID" required />
              <InputText type="password" value={cloudSecret} onChange={(e) => setCloudSecret(e.target.value)} placeholder="Access Secret" required />
              <Button type="submit" label="Tarik Local Key" icon="pi pi-cloud-download" loading={cloudBusy} />
            </form>
          </TabPanel>
        </TabView>
      </Dialog>
    </div>
  );
}
