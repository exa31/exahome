import { Button } from 'primereact/button';
import { Dialog } from 'primereact/dialog';
import { Message } from 'primereact/message';
import { Password } from 'primereact/password';
import type { FormEvent } from 'react';
import { useState } from 'react';
import { useNavigate } from 'react-router-dom';

import { authApi } from '@/api';
import { usePwaInstall } from '@/hooks';
import { useAuthStore } from '@/stores';

export default function Unlock() {
  const navigate = useNavigate();
  const { setAuthenticated } = useAuthStore();
  const { canShowInstall, showIosDialog, setShowIosDialog, triggerInstall } = usePwaInstall();
  const [secret, setSecret] = useState('');
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState('');

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    if (!secret.trim()) {
      setError('Masukkan Access Secret terlebih dahulu.');
      return;
    }
    setSubmitting(true);
    setError('');
    const res = await authApi.login(secret.trim());
    setSubmitting(false);
    if (!res.ok) {
      setError(res.error || 'Secret tidak valid.');
      return;
    }
    setAuthenticated(res.data.secret_name || 'Access Key', res.data.scope || 'control');
    navigate('/');
  };

  return (
    <div className="min-h-dvh flex items-center justify-center p-4 relative overflow-hidden">
      <div className="absolute inset-0 pointer-events-none opacity-30 dark:opacity-40 bg-[radial-gradient(circle_at_50%_15%,rgba(6,182,212,0.28),transparent_55%)]" />

      <div className="w-full max-w-md relative z-10 flex flex-col gap-3">
        <div className="exa-card w-full p-7 flex flex-col gap-6 exa-glow-cyan">
          <div className="flex flex-col items-center text-center gap-3">
            <img src="/logo.svg" alt="ExaHome" className="w-16 h-16 rounded-2xl shadow-lg" />
            <div>
              <h1 className="text-2xl font-extrabold tracking-tight">
                Exa<span className="text-cyan-500 dark:text-cyan-400">Home</span>
              </h1>
              <p className="text-sm text-slate-500 dark:text-slate-400 mt-1">
                Masukkan <strong>Access Secret</strong> (<code>exh_...</code>) atau <strong>Master PIN</strong> untuk mengakses ExaHome.
              </p>
            </div>
          </div>

          <form onSubmit={handleSubmit} className="flex flex-col gap-4">
            <div className="flex flex-col gap-1.5">
              <label htmlFor="unlockSecret" className="text-xs font-bold uppercase tracking-wider text-slate-500 dark:text-slate-400">
                Secret atau Master PIN
              </label>
              <Password
                inputId="unlockSecret"
                value={secret}
                onChange={(e) => setSecret(e.target.value)}
                feedback={false}
                toggleMask
                placeholder="exh_... atau PIN"
                className="w-full"
                inputClassName="w-full exa-mono"
                autoFocus
              />
            </div>

            {error && <Message severity="error" text={error} className="w-full justify-start" />}

            <Button
              type="submit"
              label="Unlock ExaHome"
              icon="pi pi-lock-open"
              loading={submitting}
              className="w-full"
            />
          </form>

          <p className="text-xs text-center text-slate-500 dark:text-slate-400">
            Dilindungi anti brute-force (maks 5x gagal / 5 menit). Setiap percobaan masuk dicatat ke <span className="exa-mono">Access Logs</span>.
          </p>
        </div>

        {canShowInstall && (
          <Button
            type="button"
            label="Pasang sebagai Aplikasi (PWA)"
            icon="pi pi-download"
            outlined
            size="small"
            onClick={() => void triggerInstall()}
            className="w-full"
          />
        )}
      </div>

      <Dialog
        header="Install ExaHome di iPhone / iPad"
        visible={showIosDialog}
        onHide={() => setShowIosDialog(false)}
        className="w-[min(92vw,24rem)]"
        draggable={false}
      >
        <div className="flex flex-col gap-3 text-sm leading-relaxed">
          <p className="text-slate-600 dark:text-slate-300">
            Agar ExaHome bisa dibuka langsung seperti aplikasi tanpa bar browser Safari:
          </p>
          <ol className="list-decimal pl-5 flex flex-col gap-2 text-slate-700 dark:text-slate-200">
            <li>
              Tap ikon <strong>Bagikan (Share)</strong> di toolbar bawah Safari.
            </li>
            <li>
              Pilih menu <strong>Tambah ke Layar Utama (Add to Home Screen)</strong>.
            </li>
            <li>
              Tap <strong>Tambah</strong>, lalu buka <strong>ExaHome</strong> langsung dari layar utama HP.
            </li>
          </ol>
          <Button label="Mengerti" onClick={() => setShowIosDialog(false)} className="w-full mt-1" />
        </div>
      </Dialog>
    </div>
  );
}
