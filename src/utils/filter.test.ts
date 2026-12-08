import { describe, expect, it } from "vitest";
import { filterByName } from "./filter";

const items = [{ name: "Product Plan.docx" }, { name: "产品原型.png" }, { name: "readme.md" }];

describe("filterByName", () => {
  it("matches case-insensitively and trims the query", () => {
    expect(filterByName(items, "  PRODUCT ")).toEqual([items[0]]);
  });

  it("matches Chinese names", () => {
    expect(filterByName(items, "原型")).toEqual([items[1]]);
  });

  it("returns the original list for an empty query", () => {
    expect(filterByName(items, "   ")).toBe(items);
  });

  it("returns no matches for an unknown query", () => {
    expect(filterByName(items, "missing")).toEqual([]);
  });
});
