import { describe, expect, it } from "vitest";
import { asEntityTag } from "../../src/core/opaque-values.js";
import { applyIfNoneMatch } from "../../src/http/conditional.js";

describe("conditional HTTP helpers", () => {
  it("applies If-None-Match without mutating caller headers", () => {
    const original = new Headers({ Accept: "application/json" });
    const result = applyIfNoneMatch(original, asEntityTag('W/"revision-7"'));

    expect(original.has("if-none-match")).toBe(false);
    expect(result.get("if-none-match")).toBe('W/"revision-7"');
  });
});
