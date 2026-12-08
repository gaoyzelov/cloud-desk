/** Host (with port) of an endpoint URL; falls back to the raw value. */
export function endpointHost(endpoint: string | null | undefined): string {
  if (!endpoint) {
    return "";
  }
  try {
    return new URL(endpoint).host;
  } catch {
    return endpoint;
  }
}
