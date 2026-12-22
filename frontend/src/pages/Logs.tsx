import { Button } from 'primereact/button';
import { Column } from 'primereact/column';
import { DataTable } from 'primereact/datatable';
import { Dropdown } from 'primereact/dropdown';
import { IconField } from 'primereact/iconfield';
import { InputIcon } from 'primereact/inputicon';
import { InputText } from 'primereact/inputtext';
import { Skeleton } from 'primereact/skeleton';
import { Tag } from 'primereact/tag';
import type { Toast } from 'primereact/toast';
import type { RefObject } from 'react';
import { useCallback, useEffect, useState } from 'react';
import { useOutletContext } from 'react-router-dom';

import { logsApi } from '@/api';
import type { AccessLog, LogStats } from '@/types';

interface OutletCtx {
  toastRef: RefObject<Toast | null>;
}

const STATUS_SEVERITY: Record<string, 'success' | 'info' | 'warning' | 'danger' | 'secondary'> = {
  OK: 'success',
  LOCAL_APP: 'info',
  OPEN: 'warning',
  UNAUTHORIZED: 'danger',
  FORBIDDEN: 'warning',
  RATE_LIMITED: 'danger',
};

export default function Logs() {
  const { toastRef } = useOutletContext<OutletCtx>();
  const [loading, setLoading] = useState(true);
  const [logs, setLogs] = useState<AccessLog[]>([]);
  const [stats, setStats] = useState<LogStats>({
    total: 0,
    ok_count: 0,
    denied_count: 0,
    rate_limited_count: 0,
  });
  const [filterStatus, setFilterStatus] = useState('ALL');
  const [search, setSearch] = useState('');
  const [live, setLive] = useState(false);

  const loadLogs = useCallback(async () => {
    const res = await logsApi.list({ limit: 150, status: filterStatus, search });
    if (res.ok) {
      setLogs(res.data.logs);
      setStats(res.data.stats);
    }
    setLoading(false);
  }, [filterStatus, search]);

  useEffect(() => {
    let active = true;
    void logsApi.list({ limit: 150, status: filterStatus, search }).then((res) => {
      if (!active) {
        return;
      }
      if (res.ok) {
        setLogs(res.data.logs);
        setStats(res.data.stats);
      }
      setLoading(false);
    });
    return () => {
      active = false;
    };
  }, [filterStatus, search]);

  // Real-time SSE stream for live tunnel access monitoring
  useEffect(() => {
    const es = new EventSource(logsApi.streamUrl(), { withCredentials: true });
    es.onopen = () => setLive(true);
    es.onerror = () => setLive(false);
    es.onmessage = (ev) => {
      try {
        const entry = JSON.parse(ev.data) as AccessLog;
        setLogs((prev) => [entry, ...prev].slice(0, 150));
        setStats((prev) => ({
          total: prev.total + 1,
          ok_count: prev.ok_count + (entry.status_code >= 200 && entry.status_code < 400 ? 1 : 0),
          denied_count:
            prev.denied_count + (entry.auth_status === 'UNAUTHORIZED' || entry.auth_status === 'FORBIDDEN' ? 1 : 0),
          rate_limited_count: prev.rate_limited_count + (entry.auth_status === 'RATE_LIMITED' ? 1 : 0),
        }));
      } catch {
        // ignore malformed event
      }
    };
    return () => es.close();
  }, []);

  const handleClear = async () => {
    const res = await logsApi.clear();
    if (res.ok) {
      toastRef.current?.show({ severity: 'info', summary: 'Log dibersihkan', life: 2200 });
      await loadLogs();
    }
  };

  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <div className="flex items-center gap-2.5">
            <h1 className="text-2xl font-extrabold tracking-tight">Access Logs</h1>
            <Tag
              value={live ? 'LIVE SSE' : 'POLLING'}
              severity={live ? 'success' : 'secondary'}
              icon={live ? 'pi pi-circle-fill' : 'pi pi-refresh'}
            />
          </div>
          <p className="text-sm text-slate-500 dark:text-slate-400">
            Pantau setiap request masuk lewat tunnel maupun lokal — termasuk percobaan secret salah.
          </p>
        </div>
        <div className="flex gap-2">
          <Button label="Refresh" icon="pi pi-refresh" size="small" outlined onClick={loadLogs} />
          <Button label="Clear" icon="pi pi-trash" size="small" severity="danger" text onClick={handleClear} />
        </div>
      </div>

      {/* Stats */}
      <div className="grid grid-cols-2 lg:grid-cols-4 gap-3">
        {[
          { label: 'Total Hit', value: stats.total, color: 'text-slate-900 dark:text-white' },
          { label: 'Sukses (2xx)', value: stats.ok_count, color: 'text-emerald-500' },
          { label: 'Ditolak (401/403)', value: stats.denied_count, color: 'text-rose-500' },
          { label: 'Rate Limit (429)', value: stats.rate_limited_count, color: 'text-amber-500' },
        ].map((card) => (
          <div key={card.label} className="exa-card p-4">
            <p className="text-xs font-semibold text-slate-500 dark:text-slate-400">{card.label}</p>
            <p className={`exa-mono text-2xl font-extrabold mt-1 ${card.color}`}>{card.value}</p>
          </div>
        ))}
      </div>

      {/* Filters */}
      <div className="exa-card p-4 flex flex-wrap items-center gap-3">
        <Dropdown
          value={filterStatus}
          options={[
            { label: 'Semua Status', value: 'ALL' },
            { label: 'OK (Secret Valid)', value: 'OK' },
            { label: 'LOCAL_APP (Desktop)', value: 'LOCAL_APP' },
            { label: 'UNAUTHORIZED (401)', value: 'UNAUTHORIZED' },
            { label: 'FORBIDDEN (403)', value: 'FORBIDDEN' },
            { label: 'RATE_LIMITED (429)', value: 'RATE_LIMITED' },
          ]}
          onChange={(e) => setFilterStatus(e.value)}
        />
        <IconField iconPosition="left" className="flex-1 min-w-[200px]">
          <InputIcon className="pi pi-search" />
          <InputText
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="Cari IP, path, secret, aksi..."
            className="w-full"
          />
        </IconField>
      </div>

      {/* Table */}
      <div className="exa-card p-4">
        {loading ? (
          <div className="flex flex-col gap-2">
            <Skeleton height="2.5rem" />
            <Skeleton height="2.5rem" />
            <Skeleton height="2.5rem" />
          </div>
        ) : (
          <DataTable value={logs} emptyMessage="Belum ada log akses." responsiveLayout="scroll" paginator rows={20}>
            <Column
              header="Waktu"
              body={(r: AccessLog) => (
                <span className="exa-mono text-xs whitespace-nowrap">
                  {new Date(r.ts).toLocaleString('id-ID', {
                    hour: '2-digit',
                    minute: '2-digit',
                    second: '2-digit',
                    day: '2-digit',
                    month: 'short',
                  })}
                </span>
              )}
            />
            <Column
              header="Client IP"
              body={(r: AccessLog) => (
                <span className="exa-mono text-xs whitespace-nowrap">
                  {r.client_ip}
                  {r.country && <span className="ml-1.5 text-cyan-500">[{r.country}]</span>}
                </span>
              )}
            />
            <Column
              header="Aksi"
              body={(r: AccessLog) => (
                <div className="flex flex-col">
                  <span className="text-xs font-semibold">{r.action}</span>
                  <span className="exa-mono text-[11px] text-slate-500">
                    {r.method} {r.path}
                  </span>
                </div>
              )}
            />
            <Column
              header="Secret"
              body={(r: AccessLog) => (
                <span className="text-xs text-slate-500 dark:text-slate-400">{r.secret_name || '—'}</span>
              )}
            />
            <Column
              header="Auth"
              body={(r: AccessLog) => (
                <Tag
                  value={`${r.status_code} ${r.auth_status}`}
                  severity={STATUS_SEVERITY[r.auth_status] || 'secondary'}
                />
              )}
            />
            <Column
              header="Latency"
              body={(r: AccessLog) => <span className="exa-mono text-xs">{r.latency_ms} ms</span>}
            />
          </DataTable>
        )}
      </div>
    </div>
  );
}
