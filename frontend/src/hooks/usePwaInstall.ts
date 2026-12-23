import { useCallback, useEffect, useState } from 'react';

interface BeforeInstallPromptEvent extends Event {
  prompt: () => Promise<void>;
  userChoice: Promise<{ outcome: 'accepted' | 'dismissed' }>;
}

function detectStandalone(): boolean {
  if (typeof window === 'undefined') return false;
  const mediaStandalone = window.matchMedia('(display-mode: standalone)').matches;
  const navStandalone = (window.navigator as Navigator & { standalone?: boolean }).standalone === true;
  return mediaStandalone || navStandalone;
}

function detectIos(): boolean {
  if (typeof window === 'undefined') return false;
  const ua = window.navigator.userAgent;
  const isAppleMobile = /iPad|iPhone|iPod/.test(ua);
  const isIpadOs = window.navigator.platform === 'MacIntel' && window.navigator.maxTouchPoints > 1;
  return isAppleMobile || isIpadOs;
}

function detectTauri(): boolean {
  if (typeof window === 'undefined') return false;
  return '__TAURI_INTERNALS__' in window || window.location.protocol === 'tauri:';
}

export function usePwaInstall() {
  const [deferredPrompt, setDeferredPrompt] = useState<BeforeInstallPromptEvent | null>(null);
  const [isStandalone, setIsStandalone] = useState<boolean>(detectStandalone);
  const [showIosDialog, setShowIosDialog] = useState(false);

  const isTauri = detectTauri();
  const isIos = detectIos();

  useEffect(() => {
    if (isTauri) return;

    const media = window.matchMedia('(display-mode: standalone)');
    const handleDisplayChange = () => setIsStandalone(detectStandalone());

    const handleBeforeInstallPrompt = (event: Event) => {
      event.preventDefault();
      setDeferredPrompt(event as BeforeInstallPromptEvent);
    };

    const handleAppInstalled = () => {
      setDeferredPrompt(null);
      setIsStandalone(true);
      setShowIosDialog(false);
    };

    media.addEventListener('change', handleDisplayChange);
    window.addEventListener('beforeinstallprompt', handleBeforeInstallPrompt);
    window.addEventListener('appinstalled', handleAppInstalled);

    return () => {
      media.removeEventListener('change', handleDisplayChange);
      window.removeEventListener('beforeinstallprompt', handleBeforeInstallPrompt);
      window.removeEventListener('appinstalled', handleAppInstalled);
    };
  }, [isTauri]);

  const canPromptInstall = !isTauri && !isStandalone && deferredPrompt !== null;
  const isIosInstallable = !isTauri && !isStandalone && isIos && deferredPrompt === null;
  const canShowInstall = !isTauri && !isStandalone && (canPromptInstall || isIosInstallable);

  const triggerInstall = useCallback(async () => {
    if (deferredPrompt) {
      await deferredPrompt.prompt();
      const { outcome } = await deferredPrompt.userChoice;
      setDeferredPrompt(null);
      if (outcome === 'accepted') {
        setIsStandalone(true);
      }
      return;
    }

    if (isIosInstallable) {
      setShowIosDialog(true);
    }
  }, [deferredPrompt, isIosInstallable]);

  return {
    canPromptInstall,
    isIosInstallable,
    canShowInstall,
    isStandalone,
    showIosDialog,
    setShowIosDialog,
    triggerInstall,
  };
}
