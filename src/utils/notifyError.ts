import { isNetworkCode } from "./networkSignal";

interface ToastSink {
  error(content: string): void;
}

export const ERROR_TOAST_QUIET_MS = 30_000;

const lastShownAt = new Map<string, number>();

/**
 * Shows an error toast unless the same reachability failure was already shown
 * within the quiet window. The persistent network banner already carries that
 * ongoing state, so repeated offline clicks must not stack toasts. Other error
 * codes have no banner fallback and are always shown.
 */
export function notifyError(
  toast: ToastSink,
  code: string | null | undefined,
  text: string,
  now: number = Date.now(),
): boolean {
  if (!isNetworkCode(code)) {
    toast.error(text);
    return true;
  }

  const key = code ?? "NETWORK_UNREACHABLE";
  const previous = lastShownAt.get(key);
  if (previous !== undefined && now - previous < ERROR_TOAST_QUIET_MS) {
    return false;
  }
  lastShownAt.set(key, now);
  toast.error(text);
  return true;
}

export function resetErrorToastThrottle() {
  lastShownAt.clear();
}
