import ajvEqual from "ajv/dist/runtime/equal.js";
import ajvLength from "ajv/dist/runtime/ucs2length.js";
import { fullFormats } from "ajv-formats/dist/formats.js";
import { describe, expect, it } from "vitest";

import { codePointLength, int64Format, isSameJson, isUri } from "../../src/http/schema-checks.js";

const equal = ((ajvEqual as unknown as { default?: unknown }).default ?? ajvEqual) as (
  left: unknown,
  right: unknown,
) => boolean;
const length = ((ajvLength as unknown as { default?: unknown }).default ?? ajvLength) as (
  text: string,
) => number;
const uri = fullFormats.uri as (text: string) => boolean;
const int64 = fullFormats.int64 as { validate: (value: number) => boolean };

const uris = [
  "https://hub.example.test/",
  "https://hub.example.test:8443/api/v1?limit=5&cursor=a%20b#top",
  "https://user:secret@hub.example.test",
  "https://[2001:db8::1]:443/path",
  "https://[::]/",
  "https://[::ffff:192.0.2.1]/",
  "https://[1:2:3:4:5:6:7:8]/",
  "https://[v1.fe80::a]/",
  "https://192.0.2.1/",
  "HTTPS://HUB.EXAMPLE.TEST/A",
  "urn:uuid:00000000-0000-4000-8000-000000000000",
  "mailto:owner@example.test",
  "file:///data/file",
  "a:/",
  "a:b",
  "a://",
  "https://hub.example.test:port/",
];
const notUris = [
  "",
  "a:",
  "a:?query",
  "hub.example.test",
  "/path/only",
  "//hub.example.test/",
  "1https://hub.example.test/",
  "https://hub.example.test/a b",
  "https://hub.example.test/%zz",
  "https://hub.example.test/é",
  "https://hub.example.test/#a#b",
  "https://[2001:db8::1::2]/",
  "https://[1:2:3:4:5:6:7]/",
  "https://[1:2:3:4:5:6:7:8:9]/",
  "https://hub.example.test/\n",
  "https://hub.example.test/<x>",
];

describe("checks of the generated validators", () => {
  it("accepts and refuses the same URIs as Ajv", () => {
    for (const text of uris) expect([text, isUri(text), uri(text)]).toEqual([text, true, true]);
    for (const text of notUris) {
      expect([text, isUri(text), uri(text)]).toEqual([text, false, false]);
    }
  });

  it("agrees with Ajv on changed URIs", () => {
    const characters = [..."a0:/?#[]@!%. \\é-", "%41", "::", "//", ""];
    let compared = 0;
    for (const text of [...uris, ...notUris]) {
      for (let at = 0; at <= text.length; at += 1) {
        for (const piece of characters) {
          for (const removed of [0, 1]) {
            const changed = text.slice(0, at) + piece + text.slice(at + removed);
            expect([changed, isUri(changed)]).toEqual([changed, uri(changed)]);
            compared += 1;
          }
        }
      }
    }
    expect(compared).toBeGreaterThan(20_000);
  });

  it("counts code points as Ajv does", () => {
    for (const text of ["", "abc", "é", "🚗", "a🚗b", "\ud83d", "\ude97", "\ud83d\ud83d\ude97"]) {
      expect(codePointLength(text)).toBe(length(text));
    }
  });

  it("compares JSON values as Ajv does", () => {
    const values = [
      null,
      true,
      false,
      0,
      1,
      "",
      "1",
      [],
      [1],
      [1, 2],
      [2, 1],
      [[1]],
      {},
      { a: 1 },
      { a: 1, b: [2] },
      { b: [2], a: 1 },
      { a: null },
      { b: null },
      { 0: 1 },
    ];
    for (const left of values) {
      for (const right of structuredClone(values)) {
        expect([left, right, isSameJson(left, right)]).toEqual([left, right, equal(left, right)]);
      }
    }
  });

  it("takes whole numbers as int64 as Ajv does", () => {
    for (const value of [0, -1, 1.5, 2 ** 53, 1e300, Number.NaN, Number.POSITIVE_INFINITY]) {
      expect(int64Format.validate(value)).toBe(int64.validate(value));
    }
  });
});
