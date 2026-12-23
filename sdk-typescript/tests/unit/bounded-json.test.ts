import { describe, expect, it, vi } from "vitest";
import { readBoundedText } from "../../src/http/bounded-json.js";

const maximumBytes = 1_048_576;

describe("bounded response bodies", () => {
  it("accepts the exact byte bound across chunks", async () => {
    const chunk = new TextEncoder().encode(`"${"a".repeat(maximumBytes - 2)}"`);
    const stream = new ReadableStream<Uint8Array>({
      start(controller) {
        controller.enqueue(chunk.subarray(0, 11));
        controller.enqueue(chunk.subarray(11));
        controller.close();
      },
    });
    const value = await readBoundedText(new Response(stream), undefined, "test", maximumBytes);
    expect(value.length).toBe(maximumBytes);
  });

  it("bounds a chunked body even with a false length and cancels upstream", async () => {
    let cancelled = 0;
    let calls = 0;
    const stream = new ReadableStream<Uint8Array>({
      pull(controller) {
        calls += 1;
        controller.enqueue(new Uint8Array(maximumBytes / 4));
      },
      cancel() {
        cancelled += 1;
      },
    });
    const response = new Response(stream, {
      headers: { ETag: '"test"', "Content-Type": "application/json", "Content-Length": "1" },
    });
    await expect(readBoundedText(response, undefined, "test", maximumBytes)).rejects.toMatchObject({
      code: "protocol_validation",
      validator: "test.size",
    });
    expect(cancelled).toBe(1);
    expect(calls).toBeLessThanOrEqual(6);
  });

  it("abort interrupts a stalled reader and preserves the caller reason", async () => {
    let cancelled = false;
    const response = new Response(
      new ReadableStream<Uint8Array>({
        cancel() {
          cancelled = true;
        },
      }),
    );
    const controller = new AbortController();
    const reason = new Error("caller cancelled");
    const pending = readBoundedText(response, controller.signal, "test", maximumBytes);
    controller.abort(reason);
    await expect(pending).rejects.toBe(reason);
    expect(cancelled).toBe(true);
  });
  it("keeps cancellation bookkeeping bounded for a heavily fragmented body", async () => {
    const controller = new AbortController();
    const add = vi.spyOn(controller.signal, "addEventListener");
    const remove = vi.spyOn(controller.signal, "removeEventListener");
    const race = vi.spyOn(Promise, "race");
    let offset = 0;
    const text = `"${"a".repeat(20_000)}"`;
    const bytes = new TextEncoder().encode(text);
    const response = new Response(
      new ReadableStream<Uint8Array>({
        pull(stream) {
          if (offset === bytes.length) stream.close();
          else stream.enqueue(bytes.subarray(offset, ++offset));
        },
      }),
    );
    try {
      const result = await readBoundedText(response, controller.signal, "test", maximumBytes);
      expect(result).toBe(text);
      expect(add).toHaveBeenCalledTimes(1);
      expect(remove).toHaveBeenCalledTimes(1);
      expect(remove.mock.calls[0]?.[1]).toBe(add.mock.calls[0]?.[1]);
      expect(race).not.toHaveBeenCalled();
      expect(response.body?.locked).toBe(false);
    } finally {
      race.mockRestore();
      add.mockRestore();
      remove.mockRestore();
    }
  });

  it("abort completes even when upstream cancellation never settles", async () => {
    const controller = new AbortController();
    const response = new Response(
      new ReadableStream<Uint8Array>({
        cancel() {
          return new Promise<void>(() => {});
        },
      }),
    );
    const reason = new Error("caller cancelled stalled upstream");
    const pending = readBoundedText(response, controller.signal, "test", maximumBytes);
    controller.abort(reason);
    await expect(pending).rejects.toBe(reason);
    expect(response.body?.locked).toBe(false);
  });
  it("cancels unread upstream for an already-aborted caller", async () => {
    let cancelled = false;
    const response = new Response(
      new ReadableStream<Uint8Array>({
        cancel() {
          cancelled = true;
        },
      }),
    );
    const controller = new AbortController();
    const reason = new Error("already cancelled");
    controller.abort(reason);
    await expect(readBoundedText(response, controller.signal, "test", maximumBytes)).rejects.toBe(
      reason,
    );
    expect(cancelled).toBe(true);
    expect(response.body?.locked).toBe(false);
  });
});
