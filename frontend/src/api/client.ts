import type { DesktopBootstrap } from '@/types';
import { logger } from '@/utils';

interface TauriInternals {
  invoke: <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>;
}

declare global {
  interface Window {
     
    __TAURI_INTERNALS__?: TauriInternals;
  }
}

let apiBaseUrl = '';
let internalToken = '';
let desktopBootstrap: DesktopBootstrap | null = null;
let bootstrapPromise: Promise<DesktopBootstrap | null> | null = null;
let onUnauthorizedHandler: (() => void) | null = null;

export function setUnauthorizedHandler(fn: (() => void) | null): void {
  onUnauthorizedHandler = fn;
}

export function isTauriDesktop(): boolean {
  return typeof window !== 'undefined' && Boolean(window.__TAURI_INTERNALS__);
}

export function getApiBaseUrl(): string {
  return apiBaseUrl;
}

export function getInternalToken(): string {
  return internalToken;
}

export function getCachedBootstrap(): DesktopBootstrap | null {
  return desktopBootstrap;
}

export async function initTauriBootstrap(): Promise<DesktopBootstrap | null> {
  if (!isTauriDesktop()) {
    return null;
  }
  if (!bootstrapPromise) {
    bootstrapPromise = window.__TAURI_INTERNALS__!.invoke<DesktopBootstrap>('get_desktop_bootstrap')
      .then((res) => {
        desktopBootstrap = res;
        ({ apiBaseUrl, internalToken } = res);
        return res;
      })
      .catch((err) => {
        logger.error('Failed to bootstrap Tauri desktop:', err);
        return null;
      });
  }
  return bootstrapPromise;
}

export async function invokeDesktop<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!window.__TAURI_INTERNALS__) {
    throw new Error('Not running inside Tauri desktop.');
  }
  const res = await window.__TAURI_INTERNALS__.invoke<T>(cmd, args);
  if (cmd.includes('server') && res && typeof res === 'object' && 'apiBaseUrl' in (res as Record<string, unknown>)) {
    const boot = res as unknown as DesktopBootstrap;
    desktopBootstrap = boot;
    ({ apiBaseUrl, internalToken } = boot);
  }
  return res;
}

export interface ApiResult<T> {
  ok: boolean;
  status: number;
  data: T;
  error?: string;
}

export async function apiRequest<T = Record<string, unknown>>(
  path: string,
  options: Omit<RequestInit, 'body'> & { body?: unknown; skipAuthRedirect?: boolean } = {},
): Promise<ApiResult<T>> {
  const { body, skipAuthRedirect, headers: customHeaders, ...rest } = options;
  const headers: Record<string, string> = {
    'Content-Type': 'application/json',
    ...((customHeaders as Record<string, string>) || {}),
  };
  if (internalToken) {
    headers['X-ExaHome-Internal'] = internalToken;
  }

  const url = `${apiBaseUrl}${path}`;
  try {
    const resp = await fetch(url, {
      ...rest,
      headers,
      credentials: internalToken ? 'omit' : 'include',
      body: body !== undefined ? (typeof body === 'string' ? body : JSON.stringify(body)) : undefined,
    });
    const parsed = (await resp.json().catch(() => ({}))) as T & { error?: string };
    if (resp.status === 401 && !skipAuthRedirect && onUnauthorizedHandler) {
      onUnauthorizedHandler();
    }
    return {
      ok: resp.ok,
      status: resp.status,
      data: parsed,
      error: !resp.ok ? parsed.error || `HTTP ${resp.status}` : undefined,
    };
  } catch (err) {
    logger.error('API request failed:', url, err);
    return {
      ok: false,
      status: 0,
      data: {} as T,
      error: err instanceof Error ? err.message : 'Gagal menghubungi server ExaHome.',
    };
  }
}

export interface SseSubscriptionOptions<T> {
  onMessage: (data: T) => void;
  onStatus?: (connected: boolean) => void;
}

export function subscribeSse<T>(path: string, options: SseSubscriptionOptions<T>): () => void {
  let closed = false;
  let backoffMs = 1000;
  let controller: AbortController | null = null;
  let reconnectTimer: ReturnType<typeof setTimeout> | null = null;

  const scheduleReconnect = () => {
    if (closed) {
      return;
    }
    options.onStatus?.(false);
    const delay = backoffMs;
    backoffMs = Math.min(10000, backoffMs * 2);
    reconnectTimer = setTimeout(() => {
      void connect();
    }, delay);
  };

  const connect = async () => {
    if (closed) {
      return;
    }
    controller = new AbortController();
    const headers: Record<string, string> = {
      Accept: 'text/event-stream',
    };
    if (internalToken) {
      headers['X-ExaHome-Internal'] = internalToken;
    }

    try {
      const resp = await fetch(`${apiBaseUrl}${path}`, {
        method: 'GET',
        headers,
        credentials: internalToken ? 'omit' : 'include',
        signal: controller.signal,
      });
      if (!resp.ok || !resp.body) {
        scheduleReconnect();
        return;
      }
      backoffMs = 1000;
      options.onStatus?.(true);

      const reader = resp.body.getReader();
      const decoder = new TextDecoder();
      let buffer = '';

      while (!closed) {
        const { done, value } = await reader.read();
        if (done) {
          break;
        }
        buffer += decoder.decode(value, { stream: true });
        const blocks = buffer.split('\n\n');
        buffer = blocks.pop() || '';
        for (const block of blocks) {
          const dataLines = block
            .split('\n')
            .filter((line) => line.startsWith('data:'))
            .map((line) => line.slice(5).trimStart());
          if (dataLines.length === 0) {
            continue;
          }
          try {
            const parsed = JSON.parse(dataLines.join('\n')) as T;
            options.onMessage(parsed);
          } catch {
            // ignore malformed SSE event or keep-alive
          }
        }
      }
      if (!closed) {
        scheduleReconnect();
      }
    } catch {
      if (!closed) {
        scheduleReconnect();
      }
    }
  };

  void connect();

  return () => {
    closed = true;
    if (reconnectTimer) {
      clearTimeout(reconnectTimer);
    }
    controller?.abort();
    options.onStatus?.(false);
  };
}
