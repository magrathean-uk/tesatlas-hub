const safeRequestIdBrand: unique symbol = Symbol("SafeRequestId");
const maximumSafeRequestIdLength = 256;

export type SafeRequestId = string & {
  readonly [safeRequestIdBrand]: true;
};

interface TesatlasErrorOptions<TCode extends string> {
  readonly code: TCode;
  readonly status?: number;
  readonly requestId?: SafeRequestId;
}

export class TesatlasError<TCode extends string = string> extends Error {
  readonly code: TCode;
  readonly status?: number;
  readonly requestId?: SafeRequestId;

  protected constructor(message: string, options: TesatlasErrorOptions<TCode>) {
    super(message);
    this.name = new.target.name;
    this.code = options.code;
    if (options.status !== undefined) {
      this.status = options.status;
    }
    if (options.requestId !== undefined) {
      this.requestId = options.requestId;
    }
  }
}

export class InvalidSafeRequestIdError extends TesatlasError<"invalid_safe_request_id"> {
  constructor() {
    super("Request ID must be 1 to 256 characters and contain no control characters", {
      code: "invalid_safe_request_id",
    });
  }
}

export function asSafeRequestId(value: string): SafeRequestId {
  if (
    value.length === 0 ||
    value.length > maximumSafeRequestIdLength ||
    containsControlCharacters(value)
  ) {
    throw new InvalidSafeRequestIdError();
  }
  return value as SafeRequestId;
}

export class ProtocolValidationError extends TesatlasError<"protocol_validation"> {
  readonly validator: string;

  constructor(validator: string) {
    super("Tesatlas protocol response is invalid", { code: "protocol_validation" });
    this.validator = validator;
  }
}

export class TransportError extends TesatlasError<"transport_error"> {
  constructor() {
    super("Tesatlas transport request failed", { code: "transport_error" });
  }
}

/** @internal */
export function containsControlCharacters(value: string): boolean {
  for (const character of value) {
    const codePoint = character.codePointAt(0);
    if (codePoint !== undefined && (codePoint <= 31 || codePoint === 127)) {
      return true;
    }
  }
  return false;
}
