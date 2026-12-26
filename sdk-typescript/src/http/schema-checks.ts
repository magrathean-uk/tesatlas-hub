// What the generated validators need at run time. The schema compiler, Ajv, is a
// development tool, so the client has no runtime dependencies.
// tests/unit/schema-checks.test.ts compares each check with Ajv's own.

/** Deep equality of two JSON values. */
export function isSameJson(left: unknown, right: unknown): boolean {
  if (left === right) return true;
  if (typeof left !== "object" || typeof right !== "object") return false;
  if (left === null || right === null) return false;
  if (Array.isArray(left) || Array.isArray(right)) {
    return (
      Array.isArray(left) &&
      Array.isArray(right) &&
      left.length === right.length &&
      left.every((item, index) => isSameJson(item, right[index]))
    );
  }
  const names = Object.keys(left);
  return (
    names.length === Object.keys(right).length &&
    names.every(
      (name) =>
        Object.hasOwn(right, name) &&
        isSameJson(
          (left as Record<string, unknown>)[name],
          (right as Record<string, unknown>)[name],
        ),
    )
  );
}

/** The length of a string in code points, as JSON Schema counts it. */
export function codePointLength(text: string): number {
  let length = 0;
  for (const _ of text) length += 1;
  return length;
}

// RFC 3986, section 3 and appendix A.
const uriPattern = (() => {
  const unreserved = "a-z0-9\\-._~";
  const subDelims = "!$&'()*+,;=";
  const encoded = "%[0-9a-f]{2}";
  const pchar = `(?:[${unreserved}${subDelims}:@]|${encoded})`;
  const h16 = "[0-9a-f]{1,4}";
  const octet = "(?:25[0-5]|2[0-4]\\d|[01]?\\d\\d?)";
  const ls32 = `(?:${h16}:${h16}|(?:${octet}\\.){3}${octet})`;
  const before = (most: number) => `(?:(?:${h16}:){0,${most}}${h16})?::`;
  const ipv6 = [
    `(?:${h16}:){6}${ls32}`,
    `::(?:${h16}:){5}${ls32}`,
    `(?:${h16})?::(?:${h16}:){4}${ls32}`,
    `${before(1)}(?:${h16}:){3}${ls32}`,
    `${before(2)}(?:${h16}:){2}${ls32}`,
    `${before(3)}${h16}:${ls32}`,
    `${before(4)}${ls32}`,
    `${before(5)}${h16}`,
    before(6),
  ].join("|");
  const ipFuture = `v[0-9a-f]+\\.[${unreserved}${subDelims}:]+`;
  const userInfo = `(?:(?:[${unreserved}${subDelims}:]|${encoded})*@)?`;
  const registeredName = `(?:[${unreserved}${subDelims}]|${encoded})*`;
  const authority = `${userInfo}(?:\\[(?:${ipv6}|${ipFuture})\\]|${registeredName})(?::\\d*)?`;
  const path = `(?:/${pchar}*)*`;
  // Four differences from the RFC, all taken over from Ajv so that the client keeps
  // accepting what it accepted: something must follow the scheme, an octet may start
  // with a zero, an authority may follow a single slash, and what follows slashes may
  // also be read as a path when it is no valid authority.
  const hierarchy = `(?://?${authority}${path}|(?:/${pchar}*)+|${pchar}+${path})`;
  const tail = `(?:${pchar}|[/?])*`;
  return new RegExp(`^[a-z][a-z0-9+\\-.]*:${hierarchy}(?:\\?${tail})?(?:#${tail})?$`, "i");
})();

/** The JSON Schema format `uri`: an absolute URI. */
export function isUri(text: string): boolean {
  return uriPattern.test(text);
}

/** The OpenAPI format `int64`. The schema's own limits bound the value. */
export const int64Format = { validate: (value: number): boolean => Number.isInteger(value) };
