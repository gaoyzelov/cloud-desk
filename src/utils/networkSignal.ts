export type NetworkSignal = { kind: "ok" } | { kind: "unreachable"; code: string };

const NETWORK_CODES = new Set(["NETWORK_UNREACHABLE", "TLS_ERROR"]);

export function isNetworkCode(code: string | null | undefined): boolean {
  return code != null && NETWORK_CODES.has(code);
}

type NetworkSignalListener = (signal: NetworkSignal) => void;

const listeners = new Set<NetworkSignalListener>();

export function subscribeNetworkSignals(listener: NetworkSignalListener): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

function emit(signal: NetworkSignal) {
  for (const listener of [...listeners]) {
    listener(signal);
  }
}

export function reportCallSucceeded() {
  emit({ kind: "ok" });
}

export function reportCallFailed(code: string) {
  if (isNetworkCode(code)) {
    emit({ kind: "unreachable", code });
  }
}
