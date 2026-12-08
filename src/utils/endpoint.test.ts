import { describe, expect, it } from "vitest";
import { endpointHost } from "./endpoint";

describe("endpointHost", () => {
  it("returns the host of a valid URL", () => {
    expect(endpointHost("https://minio.example.com:9000/path")).toBe("minio.example.com:9000");
  });

  it("returns an empty string when no endpoint is configured", () => {
    expect(endpointHost(undefined)).toBe("");
    expect(endpointHost(null)).toBe("");
    expect(endpointHost("")).toBe("");
  });

  it("falls back to the raw value when the URL cannot be parsed", () => {
    expect(endpointHost("minio.example.com")).toBe("minio.example.com");
  });
});
