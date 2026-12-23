import { once } from "node:events";
import { type AddressInfo, createServer, type Socket } from "node:net";
import { afterEach, describe, expect, it, vi } from "vitest";
import { createNodeHubClaimTransport } from "../../src/hub/node-claim-transport.js";

describe("Node claim deadline", () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  it("ends a claim once when the Hub accepts the connection and stays silent", async () => {
    const accepted: Socket[] = [];
    const server = createServer((socket) => {
      socket.on("error", () => {});
      socket.resume();
      accepted.push(socket);
    });
    server.listen(0, "127.0.0.1");
    await once(server, "listening");
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    try {
      const connection = once(server, "connection");
      const outcomes: unknown[] = [];
      void createNodeHubClaimTransport()({
        url: new URL(`https://127.0.0.1:${(server.address() as AddressInfo).port}/v1/claim`),
        body: "{}",
        tlsPin: "0".repeat(64),
        signal: new AbortController().signal,
      }).then(
        (response) => outcomes.push(response),
        (error: unknown) => outcomes.push(error),
      );
      await connection;

      await vi.advanceTimersByTimeAsync(29_999);
      expect(outcomes).toEqual([]);

      await vi.advanceTimersByTimeAsync(1);
      expect(outcomes).toMatchObject([{ code: "transport_error" }]);
      const [socket] = accepted;
      if (socket !== undefined && !socket.destroyed) await once(socket, "close");
      expect(accepted).toHaveLength(1);
    } finally {
      for (const socket of accepted) socket.destroy();
      server.close();
    }
  });
});
