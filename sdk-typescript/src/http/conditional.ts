import type { EntityTag } from "../core/opaque-values.js";

export function applyIfNoneMatch(headers: HeadersInit, entityTag: EntityTag): Headers {
  const result = new Headers(headers);
  result.set("If-None-Match", entityTag);
  return result;
}
