import { describe, expect, it } from "vitest";
import { useTheme } from "./useTheme";

describe("useTheme", () => {
  it("can be imported outside a DOM", () => {
    const { mode, isDark } = useTheme();
    expect(["light", "dark"]).toContain(mode.value);
    expect(isDark.value).toBe(mode.value === "dark");
  });
});
