import { describe, expect, it } from "vitest";
import {
  InvalidSafeRequestIdError,
  ProtocolValidationError,
  asSafeRequestId,
} from "../../src/core/errors.js";

describe("stable SDK errors", () => {
  it("rejects empty, control-character, and oversized request IDs", () => {
    expect(() => asSafeRequestId("")).toThrow(InvalidSafeRequestIdError);
    expect(() => asSafeRequestId("request\r\nid")).toThrow(InvalidSafeRequestIdError);
    expect(() => asSafeRequestId("r".repeat(257))).toThrow(InvalidSafeRequestIdError);
  });

  it("exposes only the validator name of a refused response", () => {
    expect(new ProtocolValidationError("validateDiscovery")).toMatchObject({
      code: "protocol_validation",
      validator: "validateDiscovery",
      message: "Tesatlas protocol response is invalid",
    });
  });
});
