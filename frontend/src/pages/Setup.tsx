import { Button } from 'primereact/button';
import { InputSwitch } from 'primereact/inputswitch';
import { Message } from 'primereact/message';
import { Password } from 'primereact/password';
import type { FormEvent } from 'react';
import { useState } from 'react';
import { useNavigate } from 'react-router-dom';

import { authApi } from '@/api';
import { useAuthStore } from '@/stores';

export default function Setup() {
  const navigate = useNavigate();
  const { setSetupDone } = useAuthStore();

  const [pin, setPin] = useState('');
  const [confirmPin, setConfirmPin] = useState('');
  const [desktopLock, setDesktopLock] = useState(true);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState('');

  const handleSetup = async (e: FormEvent) => {
    e.preventDefault();
    const cleanPin = pin.trim();
    if (cleanPin) {
      if (cleanPin.length < 4) {
        setError('PIN minimal 4 karakter.');
        return;
      }
      if (cleanPin !== confirmPin.trim()) {
        setError('Konfirmasi PIN tidak cocok.');
        return;
      }
    }
    setSubmitting(true);
    setError('');
    const res = await authApi.setup({
      pin: cleanPin || undefined,
      desktop_lock_enabled: cleanPin ? desktopLock : false,
      skip: !cleanPin,
    });
    setSubmitting(false);
    if (!res.ok) {
      setError(res.error || 'Setup gagal. Pastikan dibuka dari 127.0.0.1 atau aplikasi desktop.');
      return;
    }
    setSetupDone(res.data.has_pin, res.data.desktop_lock_enabled);
    navigate('/');
  };

  const handleSkip = async () => {
    setSubmitting(true);
    setError('');
    const res = await authApi.setup({ skip: true });
    setSubmitting(false);
    if (!res.ok) {
      setError(res.error || 'Gagal melewati setup.');
      return;
    }
    setSetupDone(res.data.has_pin, res.data.desktop_lock_enabled);
    navigate('/');
  };

  return (
    <div className="min-h-dvh flex items-center justify-center p-4 relative overflow-hidden">
      <div className="absolute inset-0 pointer-events-none opacity-30 dark:opacity-40 bg-[radial-gradient(circle_at_50%_15%,rgba(16,185,129,0.25),transparent_55%)]" />

      <div className="exa-card w-full max-w-md p-7 relative z-10 flex flex-col gap-5 exa-glow-cyan">
        <div className="flex flex-col items-center text-center gap-3">
          <img src="/logo.svg" alt="ExaHome" className="w-16 h-16 rounded-2xl shadow-lg" />
          <div>
            <h1 className="text-2xl font-extrabold tracking-tight">
              Selamat Datang di Exa<span className="text-cyan-500 dark:text-cyan-400">Home</span>
            </h1>
            <p className="text-sm text-slate-500 dark:text-slate-400 mt-1">
              Opsional: atur <strong>Master PIN</strong> untuk mengunci layar aplikasi Desktop di PC (akses web/tunnel tetap wajib pakai <strong>Access Secret</strong> <code>exh_...</code>).
            </p>
          </div>
        </div>

        <form onSubmit={handleSetup} className="flex flex-col gap-4">
          <div className="flex flex-col gap-1.5">
            <label htmlFor="setupPin" className="text-xs font-bold uppercase tracking-wider text-slate-500 dark:text-slate-400">
              Master PIN (4–32 karakter, opsional)
            </label>
            <Password
              inputId="setupPin"
              value={pin}
              onChange={(e) => setPin(e.target.value)}
              feedback={false}
              toggleMask
              placeholder="Contoh: 258090"
              className="w-full"
              inputClassName="w-full exa-mono"
            />
          </div>

          {pin.trim().length > 0 && (
            <>
              <div className="flex flex-col gap-1.5">
                <label htmlFor="setupPinConfirm" className="text-xs font-bold uppercase tracking-wider text-slate-500 dark:text-slate-400">
                  Ulangi PIN
                </label>
                <Password
                  inputId="setupPinConfirm"
                  value={confirmPin}
                  onChange={(e) => setConfirmPin(e.target.value)}
                  feedback={false}
                  toggleMask
                  placeholder="Ketik ulang PIN"
                  className="w-full"
                  inputClassName="w-full exa-mono"
                />
              </div>

              <div className="exa-card-soft px-3.5 py-2.5 flex items-center justify-between gap-2">
                <div>
                  <p className="text-sm font-semibold">Kunci Aplikasi Desktop</p>
                  <p className="text-xs text-slate-500">Minta PIN saat membuka window ExaHome di PC (server tetap hidup).</p>
                </div>
                <InputSwitch checked={desktopLock} onChange={(e) => setDesktopLock(Boolean(e.value))} />
              </div>
            </>
          )}

          {error && <Message severity="error" text={error} className="w-full justify-start" />}

          <div className="flex flex-col gap-2 pt-1">
            <Button
              type="submit"
              label={pin.trim() ? 'Simpan PIN & Masuk' : 'Lanjut ke Dashboard'}
              icon="pi pi-shield"
              loading={submitting}
              className="w-full"
            />
            <Button
              type="button"
              label="Lewati dulu (bisa diatur nanti)"
              text
              size="small"
              disabled={submitting}
              onClick={handleSkip}
              className="w-full"
            />
          </div>
        </form>
      </div>
    </div>
  );
}
